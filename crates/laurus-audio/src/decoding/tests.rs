use std::{f64::consts::TAU, io::Cursor, time::Duration};

use super::Decoding;
use crate::{
    Clip, Error, RATE,
    ogg::{FRAMES_OF_A_PACKET, Recording},
};

const A_TONE: &[u8] = include_bytes!("../../tests/tone.opus");
const OPUS_FILM: &[u8] = include_bytes!("../../../laurus-video/tests/opus.webm");
const FLAC_FILM: &[u8] = include_bytes!("../../../laurus-video/tests/flac.mkv");
const CHANNELS: usize = 2;
const PACKED_WITH_A_COUNT: u8 = 3;
const ONE_FRAME_AND_PADDING: u8 = 0x41;
const BYTES_A_FULL_LENGTH_OF_PADDING_ADDS: usize = 254;
const PLACES_A_FILE_IS_CUT_AT: usize = 150;
const FILES_DAMAGED: usize = 150;
const FRAMES_OF_ITS_PACKETS: usize = 960;
const FRAMES_BEFORE_IT_IS_HEARD: usize = 288;
const MOST_FRAMES_OF_A_PACKET: usize = 5_760;

struct Dice(u32);

impl Dice {
    fn below(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;

        self.0 as usize % sides
    }

    fn byte(&mut self) -> u8 {
        self.below(256) as u8
    }
}

fn decoding(bytes: Vec<u8>) -> crate::Result<Decoding> {
    Decoding::of(Box::new(Cursor::new(bytes)), Some("opus"))
}

fn heard_on(decoding: &mut Decoding, from: f64) -> Vec<f32> {
    let mut samples = Vec::new();
    let mut heard = Vec::new();

    while let Some(begins) = decoding.next(&mut samples).expect("sound") {
        let early = ((from - begins) * f64::from(RATE)).round().max(0.0) as usize;

        heard.extend(samples.iter().skip(early * CHANNELS));
    }

    heard
}

fn heard_from(decoding: &mut Decoding, from: f64) -> Vec<f32> {
    decoding.seek(from).expect("a place in the sound");

    heard_on(decoding, from)
}

fn whole(recording: &Recording) -> Vec<f32> {
    heard_on(
        &mut decoding(recording.written()).expect("a recording"),
        0.0,
    )
}

fn frames_of(recording: &Recording) -> usize {
    recording.packets.len() * FRAMES_OF_A_PACKET
        - usize::from(recording.skipped)
        - recording.padding as usize
}

fn padded_out(mut recording: Recording) -> Recording {
    for packet in &mut recording.packets {
        let frame = packet.split_off(1);

        packet[0] |= PACKED_WITH_A_COUNT;
        packet.extend([ONE_FRAME_AND_PADDING, u8::MAX, 0]);
        packet.extend(frame);
        packet.extend([0; BYTES_A_FULL_LENGTH_OF_PADDING_ADDS]);
    }

    recording
}

fn farthest(one: &[f32], other: &[f32]) -> f32 {
    assert_eq!(one.len(), other.len());

    one.iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f32::max)
}

fn is_an_error_or_so_many_frames_at_most(bytes: Vec<u8>, most: usize) -> bool {
    let is_bearable = Clip::read(bytes.clone(), Some("opus")).map_or(true, |clip| {
        clip.frames() <= most && clip.strength().is_finite()
    });
    let mut samples = Vec::new();

    if let Ok(mut decoding) = decoding(bytes) {
        for from in [0.1, 0.0] {
            if decoding.seek(from).is_err() {
                continue;
            }

            while let Ok(Some(begins)) = decoding.next(&mut samples) {
                assert!(begins.is_finite());
            }
        }
    }

    is_bearable
}

#[test]
fn a_tone_in_opus_is_as_long_as_it_was_made_and_lies_where_it_was_made() {
    let clip = Clip::read(A_TONE.to_vec(), Some("opus")).expect("a clip");
    let strays_by = |shift: i64| {
        let middle = 4_800..43_200;
        let frames = middle.len() as f64;
        let power: f64 = middle
            .map(|frame| {
                let at = f64::from(frame) / f64::from(RATE);
                let rising = 0.3 * (TAU * (300.0 * at + 200.0 * at * at)).sin();
                let heard = clip.sample((i64::from(frame) + shift) as usize, 1);

                (f64::from(heard) - rising).powi(2)
            })
            .sum();

        (power / frames).sqrt()
    };

    assert_eq!(
        (clip.rate(), clip.channels(), clip.frames()),
        (RATE, CHANNELS, RATE as usize)
    );
    assert!(strays_by(0) < 0.005, "{}", strays_by(0));
    assert!(strays_by(0) < strays_by(1));
    assert!(strays_by(0) < strays_by(-1));
}

#[test]
fn what_opus_puts_around_a_sound_is_never_heard_wherever_its_count_begins() {
    let bare = Recording {
        skipped: 0,
        ..Recording::of_packets(90)
    };

    let all = whole(&bare);

    assert_eq!(all.len(), frames_of(&bare) * CHANNELS);

    for (skipped, padding, begins, packets_of_a_page) in [
        (0, 1, 0, 20),
        (312, 648, 0, 1),
        (312, 648, 0, 90),
        (312, 2_000, 480_000_123, 20),
        (3_840, 959, 0, 7),
        (u16::MAX, 10_000, 5_000, 45),
    ] {
        let recording = Recording {
            skipped,
            padding,
            begins,
            packets_of_a_page,
            ..bare.clone()
        };
        let heard = &all[usize::from(skipped) * CHANNELS..][..frames_of(&recording) * CHANNELS];
        let lasts = decoding(recording.written()).expect("a recording").lasts();

        let strays_by = farthest(&whole(&recording), heard);

        assert!(
            strays_by == 0.0,
            "{skipped} {padding} {packets_of_a_page}: {strays_by}"
        );
        assert_eq!(
            lasts.map(|lasts| lasts.as_micros()),
            Some(frames_of(&recording) as u128 * 1_000_000 / u128::from(RATE))
        );
    }
}

#[test]
fn opus_is_the_same_from_anywhere_in_it_as_it_is_read_whole() {
    let ends_in_a_page_a_search_lands_on = (14, 0, 105);

    for (lasts, begins, packets_of_a_page) in
        [(3, 0, 1), (9, 96_000, 47), ends_in_a_page_a_search_lands_on]
    {
        let recording = Recording {
            begins,
            packets_of_a_page,
            ..padded_out(Recording::lasting(lasts as usize))
        };
        let all = whole(&recording);
        let mut decoding = decoding(recording.written()).expect("a recording");

        assert_eq!(decoding.lasts(), Some(Duration::from_secs(lasts)));

        for from in (0..lasts * 2).map(|half| half as f64 * 0.5 + 0.207) {
            let heard = heard_from(&mut decoding, from);
            let frame = (from * f64::from(RATE)).round() as usize;

            let strays_by = farthest(&heard, &all[frame * CHANNELS..]);

            assert!(
                strays_by < 1e-4,
                "{strays_by} from {from} of {lasts} in pages of {packets_of_a_page}"
            );
        }

        assert!(farthest(&heard_from(&mut decoding, 0.0), &all) == 0.0);
    }
}

#[test]
fn opus_is_as_loud_as_its_header_asks_and_in_as_many_channels() {
    let twice_in_decibels = 20.0 * 2_f64.log10();
    let plain = Recording::of_packets(20);

    let loud = Recording {
        gain: (twice_in_decibels * 256.0).round() as i16,
        ..plain.clone()
    };
    let in_one = Recording {
        channels: 1,
        ..plain.clone()
    };
    let strength = |recording: &Recording| {
        Clip::read(recording.written(), Some("opus"))
            .expect("a clip")
            .strength()
    };

    let louder = strength(&loud) / strength(&plain);

    assert!((louder - 2.0).abs() < 0.01, "{louder}");
    assert_eq!(
        Clip::read(in_one.written(), None)
            .expect("a clip")
            .channels(),
        1
    );
}

#[test]
fn an_opus_header_that_makes_no_sense_is_refused() {
    let plain = Recording::of_packets(10);
    let read = |recording: &Recording| Clip::read(recording.written(), Some("opus")).err();
    let mapped = |channels: u8, mapping: &[u8]| Recording {
        channels,
        mapping: mapping.to_vec(),
        ..plain.clone()
    };
    let is_skipped_whole = Recording {
        skipped: u16::MAX,
        ..plain.clone()
    };

    assert!(matches!(
        read(&mapped(6, &[1, 4, 2, 0, 4, 1, 2, 3, 5])),
        Some(Error::TooManyChannels { channels: 6 })
    ));
    assert!(matches!(read(&is_skipped_whole), Some(Error::HoldsNoSound)));

    for nonsense in [
        mapped(0, &[0]),
        mapped(3, &[0]),
        mapped(255, &[0]),
        mapped(2, &[1, 0, 0, 0, 1]),
        mapped(2, &[1, 1, 2, 0, 1]),
        mapped(2, &[1, 1, 1, 9, 9]),
        mapped(255, &[255, 255, 255]),
        mapped(2, &[]),
        Recording {
            version: 200,
            ..plain.clone()
        },
    ] {
        assert!(read(&nonsense).is_some());
    }
}

#[test]
fn an_opus_file_cut_short_anywhere_is_an_error_or_what_was_left_of_it() {
    let recording = Recording {
        packets_of_a_page: 4,
        ..Recording::of_packets(15)
    };
    let bytes = recording.written();
    let most = recording.packets.len() * FRAMES_OF_A_PACKET;

    for cut in 0..PLACES_A_FILE_IS_CUT_AT {
        let left = bytes[..bytes.len() * cut / PLACES_A_FILE_IS_CUT_AT].to_vec();

        assert!(is_an_error_or_so_many_frames_at_most(left, most));
    }

    let without_its_last_byte = bytes[..bytes.len() - 1].to_vec();
    let left = Clip::read(without_its_last_byte, Some("opus")).expect("what was left");

    assert_eq!(
        left.frames(),
        3 * 4 * FRAMES_OF_A_PACKET - usize::from(recording.skipped)
    );
}

#[test]
fn an_opus_file_with_bytes_gone_wrong_is_an_error_or_a_sound() {
    let mut dice = Dice(0x9e37_79b9);
    let recording = Recording {
        packets_of_a_page: 4,
        ..Recording::of_packets(15)
    };
    let most = recording.packets.len() * MOST_FRAMES_OF_A_PACKET;

    for _ in 0..FILES_DAMAGED {
        let mut bytes = recording.written();

        for _ in 0..=dice.below(6) {
            let at = dice.below(bytes.len());

            bytes[at] ^= 1 << dice.below(8);
        }

        assert!(is_an_error_or_so_many_frames_at_most(bytes, most));
    }
}

#[test]
fn an_opus_file_of_packets_gone_wrong_is_an_error_or_a_sound() {
    let mut dice = Dice(0x2545_f491);

    for kind_of_packet in 0..=u8::MAX {
        let mut recording = Recording {
            skipped: dice.below(2_000) as u16,
            padding: dice.below(2_000) as u64,
            begins: dice.below(2_000) as u64,
            packets_of_a_page: 1 + dice.below(8),
            ..Recording::of_packets(12)
        };

        let most = recording.packets.len() * MOST_FRAMES_OF_A_PACKET;

        for packet in &mut recording.packets {
            match dice.below(5) {
                0 => packet[0] = kind_of_packet,
                1 => packet.truncate(dice.below(packet.len())),

                2 => {
                    let at = dice.below(packet.len());

                    packet[at] = dice.byte();
                }

                3 => {
                    *packet = (0..dice.below(1_300)).map(|_| dice.byte()).collect();
                    packet.insert(0, kind_of_packet);
                }

                _ => {}
            }
        }

        assert!(is_an_error_or_so_many_frames_at_most(
            recording.written(),
            most
        ));
    }
}

#[test]
fn the_sound_of_a_film_is_heard_whichever_codec_it_is_kept_in() {
    let crossings = |clip: &Clip| {
        (1..clip.frames())
            .filter(|frame| (clip.sample(frame - 1, 0) < 0.0) != (clip.sample(*frame, 0) < 0.0))
            .count()
    };

    let tone_hertz = 480.0;
    let made_to_last = Duration::from_millis(500);

    for (bytes, extension, rate, channels) in [
        (OPUS_FILM, "webm", 48_000, 2),
        (FLAC_FILM, "mkv", 16_000, 1),
    ] {
        let clip = Clip::read(bytes.to_vec(), Some(extension)).expect("the sound of a film");
        let expected_crossings = 2.0 * tone_hertz * clip.lasts().as_secs_f64();

        assert_eq!(clip.rate(), rate);
        assert_eq!(clip.channels(), channels);
        assert!(
            clip.lasts() >= made_to_last,
            "{extension} lasts {:?}",
            clip.lasts()
        );
        assert!(
            clip.lasts() < made_to_last + Duration::from_millis(30),
            "{extension} lasts {:?}",
            clip.lasts()
        );
        assert!(
            clip.strength() > 0.05,
            "{extension} is as weak as {}",
            clip.strength()
        );
        assert!(
            (crossings(&clip) as f64 - expected_crossings).abs() < expected_crossings * 0.05,
            "{extension} crosses {} times",
            crossings(&clip)
        );
    }
}

#[test]
fn a_film_whose_packets_do_not_say_how_long_they_last_loses_nothing_of_its_beginning() {
    let film = Box::new(Cursor::new(OPUS_FILM.to_vec()));
    let mut decoding = Decoding::of(film, Some("webm")).expect("the sound of a film");
    let mut first = Vec::new();

    let begins = decoding.next(&mut first).expect("sound");

    assert_eq!(begins, Some(0.0));
    assert_eq!(
        first.len() / CHANNELS,
        FRAMES_OF_ITS_PACKETS - FRAMES_BEFORE_IT_IS_HEARD
    );
}
