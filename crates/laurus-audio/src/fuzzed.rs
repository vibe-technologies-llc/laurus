use std::io::Cursor;

use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    clip::Clip,
    decoding::{CHANNELS, Decoding, RATES},
    ogg::{
        BYTES_OF_A_PAGE_BEFORE_ITS_LACES, Recording, WHERE_A_PAGE_COUNTS_ITS_LACES,
        WHERE_A_PAGE_IS_SUMMED, summed as page_summed,
    },
    wave::wave,
};

const FLAC: &[u8] = include_bytes!("../tests/tone.flac");
const MP3: &[u8] = include_bytes!("../tests/tone.mp3");
const VORBIS: &[u8] = include_bytes!("../../../scenes/sounds/tap.ogg");

const LONGEST_CLIP: u64 = 512 << 20;
const MOST_BYTES: usize = 1 << 14;
const PIECES_HEARD_AFTER_A_SEEK: usize = 4;

fn ogg_with_right_sums(bytes: &[u8]) -> Vec<u8> {
    let mut whole = bytes.to_vec();
    let mut at = 0;

    while let Some(length) = whole.get(at..).and_then(length_of_the_page_in) {
        let page = &mut whole[at..at + length];

        page[WHERE_A_PAGE_IS_SUMMED..][..4].fill(0);

        let sum = page_summed(page);

        page[WHERE_A_PAGE_IS_SUMMED..][..4].copy_from_slice(&sum.to_le_bytes());
        at += length;
    }

    whole
}

fn length_of_the_page_in(bytes: &[u8]) -> Option<usize> {
    let laces = usize::from(*bytes.get(WHERE_A_PAGE_COUNTS_ITS_LACES)?);
    let before = BYTES_OF_A_PAGE_BEFORE_ITS_LACES + laces;
    let of_the_body: usize = bytes
        .get(BYTES_OF_A_PAGE_BEFORE_ITS_LACES..before)?
        .iter()
        .map(|lace| usize::from(*lace))
        .sum();

    (before + of_the_body <= bytes.len()).then_some(before + of_the_body)
}

fn over(seeds: impl IntoIterator<Item = Vec<u8>>) -> Fuzzer<'static> {
    Fuzzer::of_bytes(seeds)
        .within(LONGEST_CLIP)
        .no_larger_than(MOST_BYTES)
}

fn is_heard_or_refused(bytes: &[u8], extension: &str) -> Verdict {
    let read = Clip::read(bytes.to_vec(), Some(extension));

    if let Ok(clip) = &read {
        let every_sample = (0..clip.frames())
            .flat_map(|frame| (0..clip.channels()).map(move |channel| (frame, channel)));

        assert!(clip.frames() > 0 && clip.strength().is_finite());
        assert!(RATES.contains(&clip.rate()) && CHANNELS.contains(&clip.channels()));

        for (frame, channel) in every_sample {
            assert!(clip.sample(frame, channel).abs() <= 4.0);
        }
    }

    for seconds in [0.0, 0.05, -1.0, 1e12] {
        is_heard_from(bytes, extension, seconds);
    }

    Verdict::of(&read)
}

fn is_heard_from(bytes: &[u8], extension: &str, seconds: f64) {
    let Ok(mut decoding) = Decoding::of(Box::new(Cursor::new(bytes.to_vec())), Some(extension))
    else {
        return;
    };
    let mut samples = Vec::new();

    if decoding.seek(seconds).is_err() {
        return;
    }

    for _ in 0..PIECES_HEARD_AFTER_A_SEEK {
        match decoding.next(&mut samples) {
            Ok(Some(begins)) => assert!(begins.is_finite()),
            Ok(None) | Err(_) => break,
        }
    }
}

#[test]
fn a_wave_of_any_bytes_is_a_sound_or_refused() {
    let samples: Vec<i16> = (0..400).map(|at| (at * 977) as i16).collect();
    let seeds = [wave(1, 8_000, &samples), wave(2, 48_000, &samples)];

    over(seeds).each(|bytes| is_heard_or_refused(bytes, "wav"));
}

#[test]
fn an_mp3_of_any_bytes_is_a_sound_or_refused() {
    over([MP3.to_vec()]).each(|bytes| is_heard_or_refused(bytes, "mp3"));
}

#[test]
fn a_vorbis_file_of_any_bytes_is_a_sound_or_refused() {
    over([VORBIS.to_vec()])
        .sealed_by(ogg_with_right_sums)
        .each(|bytes| is_heard_or_refused(bytes, "ogg"));
}

#[test]
fn an_opus_file_of_any_bytes_is_a_sound_or_refused() {
    let recording = Recording {
        packets_of_a_page: 2,
        ..Recording::of_packets(6)
    };

    over([recording.written()])
        .sealed_by(ogg_with_right_sums)
        .each(|bytes| is_heard_or_refused(bytes, "opus"));
}

#[test]
fn a_flac_file_of_any_bytes_is_a_sound_or_refused() {
    over([FLAC.to_vec()])
        .sealed_by(flac_with_right_sums)
        .each(|bytes| is_heard_or_refused(bytes, "flac"));
}

fn flac_with_right_sums(bytes: &[u8]) -> Vec<u8> {
    const FIRST_FRAME: usize = 42;

    let mut whole = bytes.to_vec();

    let mut begins: Vec<usize> = whole
        .windows(2)
        .enumerate()
        .skip(FIRST_FRAME)
        .filter(|(_, sync)| sync[0] == 0xFF && sync[1] & 0xFE == 0xF8)
        .map(|(at, _)| at)
        .collect();

    begins.push(whole.len());

    for ends in begins.windows(2) {
        let frame = &mut whole[ends[0]..ends[1]];
        let Some(header) = bytes_of_a_flac_header(frame).filter(|header| header + 3 <= frame.len())
        else {
            continue;
        };
        let last = frame.len() - 2;

        frame[header] = summed(&frame[..header], 0x07, 8) as u8;

        let sum = summed(&frame[..last], 0x8005, 16) as u16;

        frame[last..].copy_from_slice(&sum.to_be_bytes());
    }

    whole
}

fn bytes_of_a_flac_header(frame: &[u8]) -> Option<usize> {
    let [_, _, sizes, _, number, ..] = frame else {
        return None;
    };
    let of_the_number = (number.leading_ones() as usize).max(1);

    let of_the_block = match sizes >> 4 {
        6 => 1,
        7 => 2,
        _ => 0,
    };
    let of_the_rate = match sizes & 15 {
        12 => 1,
        13 | 14 => 2,
        _ => 0,
    };

    Some(4 + of_the_number + of_the_block + of_the_rate)
}

fn summed(bytes: &[u8], by: u32, width: u32) -> u32 {
    let highest = 1 << (width - 1);
    let kept = (1 << width) - 1;

    bytes.iter().fold(0, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte) << (width - 8), |sum, _| {
            (sum << 1 ^ if sum & highest == 0 { 0 } else { by }) & kept
        })
    })
}

#[test]
fn a_sealed_file_is_the_one_it_was_made_from() {
    assert_eq!(flac_with_right_sums(FLAC), FLAC);
    assert_eq!(ogg_with_right_sums(VORBIS), VORBIS);
}
