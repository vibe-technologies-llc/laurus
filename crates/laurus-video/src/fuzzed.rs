use std::io::Cursor;

use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    colour::coded,
    converting::Converter,
    decoding::{Decoding, MOST_A_SIDE, checked},
    error::{Error, Result},
    reading::Reading,
    sequence::{Sequence, is_a_key_picture},
};

const OPUS: &[u8] = include_bytes!("../tests/opus.webm");
const FLAC: &[u8] = include_bytes!("../tests/flac.mkv");
const PQ: &[u8] = include_bytes!("../tests/pq.webm");

const MOST_MEMORY: u64 = 1 << 30;
const MOST_BYTES: usize = 1 << 14;
const MOST_PIXELS_FUZZED: u32 = 256 * 256;
const MOST_PACKETS: usize = 64;
const HALF_OF_ONE: u16 = 0x3c00;

fn shown(bytes: &[u8]) -> Result<usize> {
    let mut reading = Reading::of(Box::new(Cursor::new(bytes.to_vec())), Some("webm"))?;

    let sequence = checked(reading.sequence())?;
    let converter =
        Converter::of(coded(sequence.described)?, sequence.bits).ok_or(Error::NoSequence)?;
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
            let read = Sequence::in_obus(bytes).and_then(checked);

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
