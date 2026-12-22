use std::{
    collections::BTreeSet,
    ffi::{CStr, CString},
};

use ash::vk;

use super::{AntiLagStage, Latency, Lowering, Marks, PresentWait, Step};
use crate::{
    require::{
        ANTI_LAG, EXTENSIONS_TO_WAIT_FOR_PRESENTS, EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND, Feature,
        Features, REFLEX,
    },
    swapchain::Presents,
};

fn named(names: &[&CStr]) -> BTreeSet<CString> {
    names.iter().copied().map(Into::into).collect()
}

fn first() -> (Vec<&'static CStr>, Features) {
    (
        EXTENSIONS_TO_WAIT_FOR_PRESENTS.to_vec(),
        Feature::TO_WAIT_FOR_PRESENTS.into_iter().collect(),
    )
}

fn second() -> (Vec<&'static CStr>, Features) {
    (
        EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND.to_vec(),
        Feature::TO_WAIT_FOR_PRESENTS_SECOND.into_iter().collect(),
    )
}

fn both(
    (mut names, features): (Vec<&'static CStr>, Features),
    (more, others): (Vec<&'static CStr>, Features),
) -> (Vec<&'static CStr>, Features) {
    names.extend(more);

    (names, features.and(others))
}

fn anti_lag() -> (Vec<&'static CStr>, Features) {
    (vec![ANTI_LAG], Features::NONE.with(Feature::AntiLag))
}

fn reflex() -> (Vec<&'static CStr>, Features) {
    (vec![REFLEX], Features::NONE)
}

fn chosen((names, features): (Vec<&'static CStr>, Features), tells_more: bool) -> Lowering {
    Lowering::offered(&named(&names), features, tells_more)
}

const fn lowering(waits: Option<PresentWait>, marks: Option<Marks>) -> Lowering {
    Lowering { waits, marks }
}

fn lowered(lowering: Lowering) -> Latency {
    let mut latency = Latency::new();

    latency.made_anew(lowering, Presents::InTurn);
    latency.turned(true);

    latency
}

fn a_frame(latency: &mut Latency) -> Vec<Step> {
    a_frame_with(latency, 2)
}

fn a_frame_with(latency: &mut Latency, on_their_way: u32) -> Vec<Step> {
    let mut steps = latency.before_input(on_their_way);

    steps.extend(latency.before_submitting());
    steps.extend(latency.before_presenting());
    steps.extend(latency.presented());

    steps
}

const fn marked(marker: vk::LatencyMarkerNV, present: u64) -> Step {
    Step::Mark { marker, present }
}

#[test]
fn a_path_is_chosen_for_what_the_device_offers_and_none_for_what_it_does_not() {
    let nothing = (Vec::new(), Features::NONE);

    let cases = [
        (chosen(nothing.clone(), true), Lowering::NOTHING),
        (
            chosen(first(), true),
            lowering(Some(PresentWait::First), None),
        ),
        (
            chosen(both(first(), second()), true),
            lowering(Some(PresentWait::Second), None),
        ),
        (
            chosen(both(first(), second()), false),
            lowering(Some(PresentWait::First), None),
        ),
        (chosen(second(), false), Lowering::NOTHING),
        (
            chosen(anti_lag(), true),
            lowering(None, Some(Marks::AntiLag)),
        ),
        (
            chosen(both(first(), anti_lag()), true),
            lowering(Some(PresentWait::First), Some(Marks::AntiLag)),
        ),
        (
            chosen(both(second(), reflex()), true),
            lowering(Some(PresentWait::Second), Some(Marks::Reflex)),
        ),
        (chosen(reflex(), true), Lowering::NOTHING),
        (
            chosen(both(both(first(), reflex()), anti_lag()), true),
            lowering(Some(PresentWait::First), Some(Marks::Reflex)),
        ),
        (
            chosen((vec![ANTI_LAG], Features::NONE), true),
            Lowering::NOTHING,
        ),
        (
            chosen(
                (
                    EXTENSIONS_TO_WAIT_FOR_PRESENTS.to_vec(),
                    Features::NONE.with(Feature::PresentId),
                ),
                true,
            ),
            Lowering::NOTHING,
        ),
        (
            chosen((vec![EXTENSIONS_TO_WAIT_FOR_PRESENTS[0]], first().1), true),
            Lowering::NOTHING,
        ),
    ];

    for (index, (chosen, meant)) in cases.into_iter().enumerate() {
        assert_eq!(chosen, meant, "case {index}");
    }
}

#[test]
fn what_a_path_needs_is_what_is_asked_of_the_device() {
    let waits = [None, Some(PresentWait::First), Some(PresentWait::Second)];
    let marks = [None, Some(Marks::AntiLag), Some(Marks::Reflex)];

    for waits in waits {
        for marks in marks {
            let path = lowering(waits, marks);
            let names: Vec<_> = path.extensions().collect();

            let again = Lowering::offered(&named(&names), path.features(), true);

            let meant = if waits.is_none() && marks == Some(Marks::Reflex) {
                Lowering::NOTHING
            } else {
                path
            };

            assert_eq!(again, meant, "{path:?}");
            assert_eq!(names.is_empty(), path.is_nothing(), "{path:?}");
        }
    }
}

#[test]
fn reflex_is_marked_in_the_order_nvidia_asks_with_the_id_each_frame_is_presented_by() {
    let mut latency = lowered(lowering(Some(PresentWait::First), Some(Marks::Reflex)));

    let frame = |present| {
        vec![
            Step::Sleep,
            marked(vk::LatencyMarkerNV::SIMULATION_START, present),
            marked(vk::LatencyMarkerNV::INPUT_SAMPLE, present),
            marked(vk::LatencyMarkerNV::SIMULATION_END, present),
            marked(vk::LatencyMarkerNV::RENDERSUBMIT_START, present),
            marked(vk::LatencyMarkerNV::RENDERSUBMIT_END, present),
            marked(vk::LatencyMarkerNV::PRESENT_START, present),
            marked(vk::LatencyMarkerNV::PRESENT_END, present),
        ]
    };

    let mut third = frame(3);

    third.insert(0, Step::WaitFor { present: 1 });

    assert_eq!(a_frame(&mut latency), frame(1));
    assert_eq!(a_frame(&mut latency), frame(2));
    assert_eq!(a_frame(&mut latency), third);
}

#[test]
fn anti_lag_is_told_of_input_and_of_the_present_by_one_index_a_frame() {
    let mut latency = lowered(lowering(None, Some(Marks::AntiLag)));

    let frame = |frame| {
        vec![
            Step::AntiLag {
                stage: AntiLagStage::Input,
                frame,
            },
            Step::AntiLag {
                stage: AntiLagStage::Present,
                frame,
            },
        ]
    };

    assert_eq!(a_frame(&mut latency), frame(1));
    assert_eq!(a_frame(&mut latency), frame(2));
    assert_eq!(latency.turned(false), [Step::AntiLagOff]);
    assert_eq!(a_frame(&mut latency), []);
}

#[test]
fn the_frame_before_the_last_is_waited_for_and_never_one_of_a_swapchain_before() {
    let path = lowering(Some(PresentWait::Second), None);

    let mut latency = lowered(path);

    let waited = |latency: &mut Latency| {
        a_frame(latency).into_iter().find_map(|step| match step {
            Step::WaitFor { present } => Some(present),
            _ => None,
        })
    };

    assert_eq!(waited(&mut latency), None);
    assert_eq!(waited(&mut latency), None);
    assert_eq!(waited(&mut latency), Some(1));
    assert_eq!(waited(&mut latency), Some(2));

    assert_eq!(latency.made_anew(path, Presents::InTurn), []);

    assert_eq!(waited(&mut latency), None);
    assert_eq!(waited(&mut latency), None);
    assert_eq!(waited(&mut latency), Some(5));

    latency.made_anew(path.without_waits(), Presents::InTurn);

    assert_eq!(waited(&mut latency), None);
    assert_eq!(latency.lowering().waits, None);
}

#[test]
fn as_many_frames_are_let_on_their_way_as_is_asked_each_time() {
    let mut latency = lowered(lowering(Some(PresentWait::Second), None));

    let waited = [2, 2, 2, 3, 3, 4, 2, 2].map(|on_their_way| {
        a_frame_with(&mut latency, on_their_way)
            .into_iter()
            .find_map(|step| match step {
                Step::WaitFor { present } => Some(present),
                _ => None,
            })
    });

    assert_eq!(
        waited,
        [
            None,
            None,
            Some(1),
            Some(1),
            Some(2),
            Some(2),
            Some(5),
            Some(6)
        ]
    );
}

#[test]
fn a_frame_begun_again_without_a_present_between_is_not_held_back_twice() {
    let mut latency = lowered(lowering(Some(PresentWait::First), Some(Marks::Reflex)));

    a_frame(&mut latency);
    a_frame(&mut latency);

    assert_eq!(
        latency.before_input(2).first(),
        Some(&Step::WaitFor { present: 1 })
    );
    assert_eq!(latency.before_input(2), []);

    latency.presented();

    assert_eq!(
        latency.before_input(2).first(),
        Some(&Step::WaitFor { present: 2 })
    );
}

#[test]
fn reflex_is_told_each_time_latency_is_turned_and_each_time_a_swapchain_is_made() {
    let path = lowering(Some(PresentWait::First), Some(Marks::Reflex));

    let mut latency = Latency::new();

    assert_eq!(
        latency.made_anew(path, Presents::InTurn),
        [Step::SleepMode { is_low: false }]
    );
    assert_eq!(latency.turned(false), []);
    assert_eq!(a_frame(&mut latency), []);
    assert_eq!(latency.turned(true), [Step::SleepMode { is_low: true }]);
    assert_eq!(latency.turned(true), []);
    assert_eq!(
        latency.made_anew(path, Presents::InTurn),
        [Step::SleepMode { is_low: true }]
    );
    assert_eq!(latency.turned(false), [Step::SleepMode { is_low: false }]);
}

#[test]
fn a_swapchain_that_shows_pictures_out_of_their_turn_waits_for_none_and_is_marked_still() {
    let path = lowering(Some(PresentWait::First), Some(Marks::AntiLag));

    for presents in [Presents::TheNewest, Presents::AtOnce] {
        let mut latency = Latency::new();

        latency.made_anew(path, presents);
        latency.turned(true);

        for frame in 1..=4 {
            assert_eq!(
                a_frame(&mut latency),
                [
                    Step::AntiLag {
                        stage: AntiLagStage::Input,
                        frame,
                    },
                    Step::AntiLag {
                        stage: AntiLagStage::Present,
                        frame,
                    },
                ],
                "{presents:?}"
            );
        }
    }
}
