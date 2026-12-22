use std::{fmt::Write, io::Cursor, sync::Arc, time::Duration};

use laurus_core::av1::Sequence;
use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    colour::coded,
    converting::Converter,
    decoding::{Decoding, MOST_A_SIDE, checked},
    error::{Error, Result},
    pictures::{Coded, Pictures, Step},
    reading::Reading,
    sequence::{in_obus, is_a_key_picture},
    subtitles::{MOST_CUES, MOST_LETTERS_OF_A_CUE, Style, Subtitles},
};

const OPUS: &[u8] = include_bytes!("../tests/opus.webm");
const FLAC: &[u8] = include_bytes!("../tests/flac.mkv");
const PQ: &[u8] = include_bytes!("../tests/pq.webm");
const HIDDEN: &[u8] = include_bytes!("../tests/hidden.webm");
const GRAINED: &[u8] = include_bytes!("../tests/grained.webm");

const SPOKEN: [&str; 3] = [
    "WEBVTT\n\n00:00.000 --> 00:01.500\nThe first words\n\n00:01.500 --> 00:03.000\n<i>over</i> two\n<b>lines</b> &amp; more\n",
    "\u{feff}WEBVTT - with all\r\nKind: captions\r\n\r\nNOTE a note\r\n\r\nSTYLE\r\n::cue { color: red }\r\n\r\nREGION\r\nid:a\r\n\r\nan id\r\n00:00:01.000 --> 00:00:02.000 align:start\r\n<v Ann><u>said</u></v> &lt;here&gt;\r\n",
    "WEBVTT\n\n00:05.000 --> 00:06.000\nlater\n00:00.000 --> 99:00:00.000\nlong\n",
];
const WORDS_OF_SUBTITLES: [&str; 27] = [
    "WEBVTT",
    " --> ",
    "-->",
    "NOTE",
    "STYLE",
    "REGION",
    "<i>",
    "</i>",
    "<b>",
    "</b>",
    "<u>",
    "</u>",
    "<v Ann>",
    "<c.loud>",
    "<00:01.000>",
    "&amp;",
    "&lt;",
    "&gt;",
    "&nbsp;",
    "&",
    "00:00:01.000",
    "00:59.999",
    "999999:59:59.999",
    "\r\n",
    "\n\n",
    "\u{feff}",
    " align:start",
];
const SPOKEN_AT: [f64; 6] = [-1.0, 0.0, 0.75, 1.5, 3600.0, 1e18];
const MOST_MEMORY: u64 = 1 << 30;
const MOST_BYTES: usize = 1 << 14;
const MOST_PIXELS_FUZZED: u32 = 256 * 256;
const MOST_PACKETS: usize = 64;
const HALF_OF_ONE: u16 = 0x3c00;

fn shown(bytes: &[u8]) -> Result<usize> {
    let mut reading = Reading::of(Box::new(Cursor::new(bytes.to_vec())), Some("webm"))?;

    let sequence = checked(reading.sequence())?;
    let tabled = coded(sequence.described)?
        .tabled(sequence.bits)
        .ok_or(Error::NoSequence)?;
    let converter = Converter::of(Arc::new(tabled));
    let mut decoding = Decoding::new(sequence, MOST_PIXELS_FUZZED)?;
    let mut decoded = Vec::new();

    for _ in 0..MOST_PACKETS {
        let Some(packet) = reading.next()? else {
            break;
        };

        assert!(packet.seconds.is_finite() && packet.lasts.is_finite());

        is_a_key_picture(&packet.data);
        decoding.give(packet, &mut decoded)?;
    }

    decoding.drain(&mut decoded)?;

    for one in &decoded {
        let [width, height] = one.planes.size;
        let texels = converter.halves(&one.planes);

        assert!(one.planes.is_whole());
        assert!(width <= MOST_A_SIDE && height <= MOST_A_SIDE);
        assert!(width * height <= MOST_PIXELS_FUZZED);
        assert_eq!(texels.len(), width as usize * height as usize * 8);
        assert!(
            texels
                .as_chunks::<8>()
                .0
                .iter()
                .all(|texel| u16::from_ne_bytes([texel[6], texel[7]]) == HALF_OF_ONE)
        );
    }

    for seconds in [0.1, -1.0, 1e12] {
        if reading.seek(seconds).is_ok() {
            reading.next().ok();
        }
    }

    Ok(decoded.len())
}

fn first_packet_of(bytes: &[u8]) -> Vec<u8> {
    Reading::of(Box::new(Cursor::new(bytes.to_vec())), Some("webm"))
        .and_then(|mut reading| reading.next())
        .ok()
        .flatten()
        .map(|packet| packet.data.into_vec())
        .unwrap_or_default()
}

#[test]
fn a_film_of_any_bytes_is_shown_or_refused() {
    Fuzzer::of_bytes([OPUS, FLAC, PQ])
        .within(MOST_MEMORY)
        .no_larger_than(MOST_BYTES)
        .each(|bytes| Verdict::of(&shown(bytes)));
}

#[test]
fn a_sequence_of_any_bytes_is_read_or_refused() {
    let seeds = [OPUS, FLAC, PQ].map(first_packet_of);

    assert!(seeds.iter().all(|seed| !seed.is_empty()));

    Fuzzer::of_bytes(seeds)
        .no_larger_than(MOST_BYTES)
        .each(|bytes| {
            let read = in_obus(bytes).and_then(checked);

            if let Ok(sequence) = &read {
                assert!(matches!(sequence.bits, 8 | 10 | 12));
                assert!(
                    sequence
                        .most
                        .iter()
                        .all(|side| (1..=MOST_A_SIDE).contains(side))
                );
            }

            Verdict::of(&read)
        });
}

fn every_packet_of(bytes: &[u8]) -> Vec<u8> {
    let mut reading =
        Reading::of(Box::new(Cursor::new(bytes.to_vec())), Some("webm")).expect("a film");
    let mut packets = Vec::new();

    while let Some(packet) = reading.next().expect("a packet") {
        packets.extend_from_slice(&packet.data);
    }

    packets
}

fn is_sound(coded: &Coded, sequence: &Sequence, bytes: &[u8]) {
    let frame = coded.within(bytes);
    let picture = frame.picture;
    let covered = [&picture.tiles.across, &picture.tiles.down]
        .map(|side| side.iter().map(|side| u32::from(*side)).sum::<u32>());

    assert_eq!(frame.tiles.len(), picture.tiles.count());
    assert_eq!(covered, picture.blocks(&sequence.tools));
    assert!(
        picture
            .size
            .iter()
            .zip(sequence.most)
            .all(|(side, most)| (1..=most).contains(side))
    );
    assert!(
        frame
            .tiles
            .iter()
            .all(|(at, size)| *size > 0 && *at as usize + *size as usize <= frame.bytes.len())
    );
    assert!(
        picture.kind.is_intra()
            || picture
                .refers_to
                .iter()
                .all(|slot| frame.before[usize::from(*slot)].is_some())
    );
}

#[test]
fn the_pictures_of_any_bytes_are_told_to_a_card_soundly_or_not_at_all() {
    let seeds = [OPUS, PQ, HIDDEN, GRAINED].map(every_packet_of);

    Fuzzer::of_bytes(seeds)
        .no_larger_than(MOST_BYTES)
        .each(|bytes| {
            let promised = in_obus(bytes).unwrap_or_default();
            let mut sequence = promised;
            let told = Pictures::of(promised).steps(bytes);

            for step in told.iter().flatten() {
                match step {
                    Step::Begins(begun) => sequence = *begun,
                    Step::Decodes(coded) => is_sound(coded, &sequence, bytes),
                    Step::ShowsAgain(picture) => assert!(picture.can_be_shown_later),
                }
            }

            Verdict::of(&told)
        });
}

fn time_written(time: Duration) -> String {
    let millis = time.as_millis();
    let seconds = millis / 1000;

    format!(
        "{:02}:{:02}:{:02}.{:03}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        millis % 1000
    )
}

fn tags_between(was: Style, is: Style, written: &mut String) {
    for (tag, was, is) in [
        ("i", was.italic, is.italic),
        ("b", was.bold, is.bold),
        ("u", was.underlined, is.underlined),
    ] {
        match (was, is) {
            (true, false) => write!(written, "</{tag}>").ok(),
            (false, true) => write!(written, "<{tag}>").ok(),
            _ => None,
        };
    }
}

fn written(subtitles: &Subtitles) -> String {
    let mut written = "WEBVTT\n\n".to_owned();

    for cue in subtitles.cues() {
        let mut style = Style::default();

        written.push_str(&time_written(cue.from));
        written.push_str(" --> ");
        written.push_str(&time_written(cue.to));
        written.push('\n');

        for span in &cue.spans {
            tags_between(style, span.style, &mut written);
            style = span.style;

            for letter in span.text.chars() {
                match letter {
                    '&' => written.push_str("&amp;"),
                    '<' => written.push_str("&lt;"),
                    '>' => written.push_str("&gt;"),
                    _ => written.push(letter),
                }
            }
        }

        tags_between(style, Style::default(), &mut written);
        written.push_str("\n\n");
    }

    written
}

#[test]
fn subtitles_of_any_text_are_read_and_written_as_the_same_or_refused() {
    let read = Subtitles::read(SPOKEN[1]).expect("subtitles");

    assert_eq!(Subtitles::read(&written(&read)).ok(), Some(read));

    Fuzzer::of_text(SPOKEN, WORDS_OF_SUBTITLES).texts(|text| {
        let read = Subtitles::read(text);

        if let Ok(subtitles) = &read {
            let cues = subtitles.cues();

            assert!(cues.len() <= MOST_CUES);
            assert!(cues.is_sorted_by_key(|cue| cue.from));
            assert!(cues.iter().all(|cue| cue.from < cue.to));
            assert!(
                cues.iter()
                    .all(|cue| cue.plain().chars().count() <= MOST_LETTERS_OF_A_CUE)
            );
            assert!(
                cues.iter()
                    .flat_map(|cue| &cue.spans)
                    .all(|span| !span.text.is_empty())
            );

            for seconds in SPOKEN_AT {
                let said = subtitles.at(seconds);

                assert!(said.iter().all(|cue| {
                    cue.from.as_secs_f64() <= seconds && seconds < cue.to.as_secs_f64()
                }));
            }

            assert_eq!(
                Subtitles::read(&written(subtitles)).as_ref().ok(),
                Some(subtitles)
            );
        }

        Verdict::of(&read)
    });
}
