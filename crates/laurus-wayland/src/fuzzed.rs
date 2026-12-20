use laurus_color::{ImageDescription, Luminances, Primaries};
use laurus_fuzz::{Fuzzer, Verdict};
use laurus_platform::{Event, Press};
use wayland_protocols::wp::color_management::v1::client::wp_color_manager_v1::TransferFunction;

use crate::{
    described::{
        Told, Wire, dimmest_told, primaries_told,
        tests::{KWIN_DISPLAY, as_kwin_accepts},
        transfer_named, transfer_of_power,
    },
    typing::{Typing, layout_in, tests::FRENCH_AND_ENGLISH},
    uris,
};

const THIS_MACHINE: &[u8] = b"workbench";
const MOST_FILES: usize = 1024;
const LONGEST_PATH: usize = 4096;
const CODES: std::ops::Range<u32> = 0..96;
const HELD: [[u32; 3]; 4] = [[0; 3], [1, 0, 0], [0, 0, 2], [u32::MAX, 0x80, 1]];
const NUMBERS_OF_A_DISPLAY: usize = 24;
const CURVES: [TransferFunction; 5] = [
    TransferFunction::Gamma22,
    TransferFunction::St2084Pq,
    TransferFunction::ExtLinear,
    TransferFunction::CompoundPower24,
    TransferFunction::Hlg,
];

fn numbers_in(bytes: &[u8]) -> [u32; NUMBERS_OF_A_DISPLAY] {
    let mut numbers = [0; NUMBERS_OF_A_DISPLAY];

    for (number, bytes) in numbers.iter_mut().zip(bytes.as_chunks().0) {
        *number = u32::from_le_bytes(*bytes);
    }

    numbers
}

fn told_in(bytes: &[u8]) -> Told {
    let numbers = numbers_in(bytes);
    let (primaries, rest) = numbers.split_at(8);
    let (target, rest) = rest.split_at(8);
    let millionths = |of: &[u32]| {
        let mut millionths = [0; 8];

        for (number, told) in millionths.iter_mut().zip(of) {
            *number = told.cast_signed();
        }

        primaries_told(millionths)
    };

    Told {
        primaries: Some(millionths(primaries)),
        transfer: CURVES
            .get(rest[0] as usize)
            .copied()
            .and_then(transfer_named)
            .or_else(|| transfer_of_power(rest[0])),
        luminances: Some(Luminances {
            minimum: dimmest_told(rest[1]),
            maximum: f64::from(rest[2]),
            reference: f64::from(rest[3]),
        }),
        target_primaries: (rest[4] & 1 != 0).then(|| millionths(target)),
        target_range: (rest[4] & 2 != 0).then(|| (dimmest_told(rest[5]), f64::from(rest[6]))),
    }
}

fn display(curve: u32, brightest: u32, parts: u32) -> Vec<u8> {
    let told = KWIN_DISPLAY.map(i32::cast_unsigned);
    let light = [curve, 100, brightest, 203, parts, 50, brightest / 2, 0];

    told.iter()
        .chain(&told)
        .chain(&light)
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

fn parts_of(primaries: Primaries) -> [f64; 8] {
    let Primaries {
        red,
        green,
        blue,
        white,
    } = primaries;

    [
        red.x, red.y, green.x, green.y, blue.x, blue.y, white.x, white.y,
    ]
}

fn is_finite(described: &ImageDescription) -> bool {
    let of_the_target = described
        .target
        .into_iter()
        .flat_map(|target| parts_of(target.primaries));

    parts_of(described.primaries)
        .into_iter()
        .chain(of_the_target)
        .chain([
            described.peak(),
            described.headroom(),
            described.luminances.minimum,
            described.luminances.reference,
        ])
        .all(f64::is_finite)
}

#[test]
fn files_listed_in_any_bytes_are_paths_from_the_root() {
    Fuzzer::of_bytes([
        &b"# dropped\r\nfile:///home/one/a%20picture.png\r\nfile://workbench/tmp/two\r\n"[..],
        b"file:/srv/a%25b\nhttps://example.org/a\nfile://localhost/c\n",
    ])
    .each(|bytes| {
        let (files, _) = uris::listed(THIS_MACHINE, bytes);

        assert!(files.len() <= MOST_FILES);

        for file in &files {
            let path = file.as_os_str().as_encoded_bytes();

            assert!(file.is_absolute(), "{}", file.display());
            assert!(!path.contains(&0) && path.len() <= LONGEST_PATH);
        }

        if files.is_empty() {
            Verdict::REFUSED
        } else {
            Verdict::Taken
        }
    });
}

#[test]
fn a_keymap_of_any_bytes_types_letters_or_is_refused() {
    Fuzzer::of_bytes([FRENCH_AND_ENGLISH.as_bytes()]).each(|bytes| {
        let layout = match layout_in(bytes) {
            Ok(layout) => layout,
            Err(_) => return Verdict::REFUSED,
        };

        let mut typing = Typing::default();
        let mut events = Vec::new();

        typing.speak(layout, None);
        typing.repeats(25, 600);

        for (held, group) in HELD.into_iter().zip([0, 1, 7, u32::MAX]) {
            typing.modify(held, group, &mut events);

            for code in CODES {
                typing.press(code, Press::Pressed, &mut events);
                typing.typed_by(code);
            }
        }

        typing.let_go(&mut events);

        assert!(events.iter().all(|event| match event {
            Event::Typed { what } => !what.is_control(),
            _ => true,
        }));

        Verdict::Taken
    });
}

#[test]
fn a_display_told_in_any_numbers_is_described_soundly_or_not_at_all() {
    let accepted = as_kwin_accepts();

    Fuzzer::of_bytes([
        display(0, 200, 3),
        display(1, 10_000, 1),
        display(22_000, 600, 2),
        display(3, 80, 0),
    ])
    .each(|bytes| {
        let told = told_in(bytes);

        let Some(described) = told.description(&accepted) else {
            return Verdict::REFUSED;
        };

        assert!(described.is_sound() && is_finite(&described), "{told:?}");

        if let Ok(wire) = Wire::of(&described, &accepted) {
            assert_eq!(Some(primaries_told(wire.primaries)), told.primaries);
        }

        Verdict::Taken
    });
}
