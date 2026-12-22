use std::collections::BTreeSet;

use super::*;

const WHOLE: Size = Size {
    width: 1920,
    height: 1080,
};
const SMALL: Size = Size {
    width: 160,
    height: 90,
};
const BLOCKS_OF_A_TIER: usize = 75;
const STEPS_WALKED: u32 = 300;
const METRES_A_STEP: f64 = 4.0;

fn standing(x: f64, size: Size) -> Standing {
    Standing {
        eye: DVec3::new(x, 1.7, 0.0),
        about: Vec3::ZERO,
        size,
        is_settling: false,
    }
}

fn stirred(by: &Disturbed, lamps: Vec<Ball>) -> Stirred<'_> {
    Stirred {
        is_still: by.is_nothing() && lamps.is_empty(),
        by,
        lamps,
        is_lit_otherwise: false,
    }
}

const fn nothing() -> Disturbed {
    Disturbed::Within(Vec::new())
}

fn stood_for(mut known: Known, frames: u32, standing: &Standing) -> Known {
    for _ in 0..frames {
        known = known
            .followed(standing, &stirred(&nothing(), Vec::new()))
            .next;
    }

    known
}

fn near(x: f64) -> Ball {
    Ball {
        centre: DVec3::new(x, 1.0, 0.0),
        radius: 0.5,
    }
}

#[test]
fn all_that_an_eye_can_ask_for_is_lit_at_once_by_the_coarsest_and_soon_by_every_tier() {
    for size in [WHOLE, SMALL] {
        let standing = standing(0.0, size);
        let once = Known::default()
            .followed(&standing, &stirred(&nothing(), Vec::new()))
            .next;
        let soon = stood_for(Known::default(), 40, &standing);

        let lit = |known: &Known, tier: u8| {
            known
                .held
                .iter()
                .filter(|(at, held)| at.0 == tier && held.lit > 0)
                .count()
        };

        assert_eq!(lit(&once, TIERS as u8 - 1), BLOCKS_OF_A_TIER);
        assert!(
            (standing.finest_tier()..TIERS as u8).all(|tier| lit(&soon, tier) == BLOCKS_OF_A_TIER),
            "{size:?}"
        );
    }
}

#[test]
fn eyes_near_one_another_ask_for_the_same_probes() {
    let one = stood_for(Known::default(), 40, &standing(0.0, WHOLE));
    let held = one.held.len();
    let lit_before: u32 = one.held.values().map(|held| held.lit).sum();

    let both = stood_for(one, 1, &standing(0.3, SMALL));
    let lit_for_the_other: u32 = both.held.values().map(|held| held.lit).sum::<u32>() - lit_before;

    assert_eq!(both.held.len(), held);
    assert!(
        lit_for_the_other <= FEWEST_BLOCKS_LIT_BY_A_SMALL_EYE as u32,
        "{lit_for_the_other}"
    );
}

#[test]
fn an_eye_that_walks_far_holds_no_more_than_there_is_room_for_and_no_place_twice() {
    let mut known = Known::default();

    for step in 0..STEPS_WALKED {
        known = known
            .followed(
                &standing(f64::from(step) * METRES_A_STEP, WHOLE),
                &stirred(&nothing(), Vec::new()),
            )
            .next;

        let slots: BTreeSet<u32> = known.held.values().map(|held| held.slot).collect();
        let asked_for_now = known
            .held
            .values()
            .filter(|held| held.asked == known.turn)
            .count();

        assert_eq!(slots.len(), known.held.len());
        assert_eq!(asked_for_now, BLOCKS_OF_A_TIER * TIERS);
        assert!(slots.last() < Some(&(known.rows * BLOCKS_ACROSS_THE_ATLAS)));
    }

    assert_eq!(known.rows, MOST_ROWS);
}

#[test]
fn probes_of_a_still_world_rest_and_are_lit_again_once_something_moves() {
    let standing = standing(0.0, WHOLE);
    let rested = stood_for(Known::default(), 3000, &standing);

    let still = rested
        .clone()
        .followed(&standing, &stirred(&nothing(), Vec::new()));
    let moving = rested.followed(
        &standing,
        &stirred(&Disturbed::Within(vec![near(0.0)]), Vec::new()),
    );

    assert_eq!(still.blocks, 0);
    assert_eq!(moving.blocks as usize, BLOCKS_LIT_A_FRAME);
}

#[test]
fn what_was_heard_is_forgotten_beside_a_lamp_that_changed_and_far_from_it_kept() {
    let standing = standing(0.0, WHOLE);
    let rested = stood_for(Known::default(), 3000, &standing);

    let changed = rested
        .followed(&standing, &stirred(&nothing(), vec![near(0.0)]))
        .next;
    let lit_about = |x: i32| changed.held[&(0, [x, 0, 0])].lit;

    assert!(
        lit_about(0) <= ROUNDS_HEEDED_ONCE_LIT_OTHERWISE + 1,
        "{}",
        lit_about(0)
    );
    assert!(
        lit_about(2) >= ROUNDS_HEEDED_WHILE_THINGS_MOVE,
        "{}",
        lit_about(2)
    );
}
