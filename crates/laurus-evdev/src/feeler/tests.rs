use std::{collections::BTreeMap, time::Duration};

use evdev::{AbsoluteAxisCode as Axis, EventType, InputEvent, MiscCode, SynchronizationCode};
use laurus_platform::Motion;

use super::{A_DEGREE, AXES, Lies, Sensing};

const IN_A_G: i32 = 8192;
const IN_A_DEGREE: i32 = 1024;

fn scaled(in_a_g: i32, in_a_degree: i32) -> BTreeMap<u16, (i32, i32)> {
    AXES.iter()
        .enumerate()
        .map(|(at, axis)| (axis.0, (if at < 3 { in_a_g } else { in_a_degree }, 0)))
        .collect()
}

fn leans(axis: Axis, value: i32) -> InputEvent {
    InputEvent::new(EventType::ABSOLUTE.0, axis.0, value)
}

fn stamped(micros: u32) -> [InputEvent; 2] {
    [
        InputEvent::new(
            EventType::MISC.0,
            MiscCode::MSC_TIMESTAMP.0,
            micros.cast_signed(),
        ),
        InputEvent::new(
            EventType::SYNCHRONIZATION.0,
            SynchronizationCode::SYN_REPORT.0,
            0,
        ),
    ]
}

fn told(sensing: &mut Sensing, events: impl IntoIterator<Item = InputEvent>) -> Vec<Motion> {
    events
        .into_iter()
        .filter_map(|event| sensing.hears(event))
        .collect()
}

fn is_near(found: [f32; 3], wanted: [f32; 3]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < 1e-3)
}

#[test]
fn a_reading_is_told_in_radians_a_second_and_by_the_pads_own_clock_past_its_end() {
    let mut sensing =
        Sensing::of(Lies::AlongTheSeam, &scaled(IN_A_G, IN_A_DEGREE)).expect("its units");
    let first = [
        leans(Axis::ABS_Y, IN_A_G),
        leans(Axis::ABS_RY, 90 * IN_A_DEGREE),
    ];

    let motions = told(
        &mut sensing,
        first
            .into_iter()
            .chain(stamped(u32::MAX - 1_000))
            .chain(stamped(2_999))
            .chain(stamped(900_000_000)),
    );

    assert_eq!(motions.len(), 3);
    assert!(is_near(motions[0].gravity, [0.0, -1.0, 0.0]));
    assert!(is_near(
        motions[0].radians_a_second,
        [0.0, 90.0 * A_DEGREE, 0.0]
    ));
    assert_eq!(motions[0].lasts, Duration::ZERO);
    assert_eq!(motions[1].lasts, Duration::from_micros(4_000));
    assert_eq!(motions[1].gravity, motions[0].gravity);
    assert_eq!(motions[2].lasts, Motion::LONGEST);
}

#[test]
fn a_nintendo_pad_lies_and_turns_as_any_other_once_it_is_told() {
    let mut sensing = Sensing::of(Lies::of(0x057e, ""), &scaled(4096, 14_247)).expect("its units");

    let lies_flat = leans(Axis::ABS_Z, 4096);
    let turned_from_above = leans(Axis::ABS_RZ, 90 * 14_247);
    let nose_raised = leans(Axis::ABS_RY, -30 * 14_247);

    let motion = told(
        &mut sensing,
        [lies_flat, turned_from_above, nose_raised]
            .into_iter()
            .chain(stamped(5_000)),
    )[0];

    assert!(is_near(motion.gravity, [0.0, -1.0, 0.0]), "{motion:?}");
    assert!(
        is_near(
            motion.radians_a_second,
            [30.0 * A_DEGREE, 90.0 * A_DEGREE, 0.0]
        ),
        "{motion:?}"
    );
    assert_eq!(Lies::of(0x054c, "nintendo"), Lies::AsNintendosDo);
    assert_eq!(Lies::of(0x054c, "playstation"), Lies::AlongTheSeam);
}

#[test]
fn what_says_no_unit_of_its_turning_is_not_felt_and_one_of_no_weight_is() {
    let turns_alone = Sensing::of(Lies::AlongTheSeam, &scaled(0, IN_A_DEGREE));

    assert!(Sensing::of(Lies::AlongTheSeam, &scaled(IN_A_G, 0)).is_err());
    assert!(Sensing::of(Lies::AlongTheSeam, &BTreeMap::new()).is_err());

    let motions = told(
        &mut turns_alone.expect("its units"),
        [leans(Axis::ABS_Y, 7)].into_iter().chain(stamped(1)),
    );

    assert!(is_near(motions[0].gravity, [0.0; 3]));
}
