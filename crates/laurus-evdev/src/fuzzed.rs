use evdev::{AbsoluteAxisCode as Axis, EventType, InputEvent, MiscCode, SynchronizationCode};
use laurus_fuzz::{Fuzzer, Verdict};
use laurus_platform::Motion;

use crate::{
    feeler::{Lies, Sensing},
    lamp::{most_of, order_of, share_of},
};

const BYTES_OF_AN_EVENT: usize = 8;

fn told(event: (u16, u16, i32)) -> Vec<u8> {
    let (kind, code, value) = event;
    let mut bytes = Vec::from(kind.to_le_bytes());

    bytes.extend(code.to_le_bytes());
    bytes.extend(value.to_le_bytes());
    bytes
}

fn read([kind, k, code, c, value @ ..]: [u8; BYTES_OF_AN_EVENT]) -> InputEvent {
    InputEvent::new(
        u16::from_le_bytes([kind, k]),
        u16::from_le_bytes([code, c]),
        i32::from_le_bytes(value),
    )
}

#[test]
fn how_a_pad_moved_by_any_numbers_is_told_in_finite_ones() {
    let synchronized = (
        EventType::SYNCHRONIZATION.0,
        SynchronizationCode::SYN_REPORT.0,
        0,
    );
    let stamped = |at| (EventType::MISC.0, MiscCode::MSC_TIMESTAMP.0, at);
    let leans = |axis: Axis, value| (EventType::ABSOLUTE.0, axis.0, value);

    let seed: Vec<u8> = [
        leans(Axis::ABS_Y, 8192),
        leans(Axis::ABS_RY, i32::MIN),
        stamped(-1),
        synchronized,
        leans(Axis::ABS_RZ, i32::MAX),
        stamped(4_000),
        synchronized,
        synchronized,
    ]
    .into_iter()
    .flat_map(told)
    .collect();
    let axes = (0..6).map(|axis| (axis, (1, i32::MIN))).collect();

    Fuzzer::of_bytes([seed]).each(|bytes| {
        let mut sensing = Sensing::of(Lies::AsNintendosDo, &axes).expect("its units");

        let events = bytes.as_chunks::<BYTES_OF_AN_EVENT>().0;

        for motion in events
            .iter()
            .filter_map(|event| sensing.hears(read(*event)))
        {
            assert!(motion.lasts <= Motion::LONGEST);
            assert!(
                motion
                    .radians_a_second
                    .iter()
                    .chain(&motion.gravity)
                    .all(|part| part.is_finite())
            );
        }

        Verdict::Taken
    });
}

#[test]
fn what_a_lamp_says_of_itself_in_any_words_is_an_order_of_three_colours_or_none() {
    Fuzzer::of_text(
        ["red green blue 255", "green blue red white 4294967295"],
        ["red", "green", "blue", "255", "-1", "4294967296"],
    )
    .texts(|text| {
        let most = text.split_whitespace().last().map_or(0, most_of);

        assert_eq!(share_of(u8::MAX, most), most);
        assert_eq!(share_of(0, most), 0);

        let Some(order) = order_of(text) else {
            return Verdict::REFUSED;
        };

        assert_eq!(order.len(), text.split_whitespace().count());
        assert!((0..3).all(|colour| order.contains(&Some(colour))));

        Verdict::Taken
    });
}
