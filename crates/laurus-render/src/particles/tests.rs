use glam::{DVec3, Quat, Vec2, Vec3};

use super::{Aged, Begins, Berth, Emitter, Knot, Lately, MOST_EMITTERS, Puffs, Seen, those_shown};
use crate::eye::Basis;

const LIVES: f32 = 2.0;
const HALF: f32 = 0.1;

fn seen_from(eye: DVec3, basis: &Basis) -> Seen<'_> {
    Seen {
        basis,
        eye,
        exposure: 1.0,
    }
}

const fn looking_along_z() -> Basis {
    Basis {
        forward: Vec3::NEG_Z,
        right: Vec3::X,
        down: Vec3::NEG_Y,
        tangents: Vec2::ONE,
    }
}

const fn lately(emitters: &[Emitter]) -> Lately<'_> {
    Lately {
        emitters,
        something_moved: false,
    }
}

fn steady(whose: u64, at: DVec3) -> Emitter {
    let knot = |seconds: f64, births: f64| Knot {
        seconds,
        births,
        at,
        turned: Quat::IDENTITY,
        blown: DVec3::ZERO,
        lagging: DVec3::ZERO,
    };
    let aged = Aged {
        half: HALF,
        colour: Vec3::ONE,
        opacity: 1.0,
        nits: 0.0,
    };

    Emitter {
        whose,
        number: 0,
        puffs: Puffs {
            life: LIVES,
            varies: 0.0,
            begins: Begins::AtAPoint,
            speed: 1.0,
            spread: 0.0,
            weight: 0.0,
            drag: 0.0,
            swirls: 0.0,
            spin: 0.0,
            streaks: 0.0,
            ripe: 0.5,
            aged: [aged; 3],
            ragged: 0.0,
            pages: None,
            carried: false,
        },
        trail: vec![knot(-f64::from(LIVES), 0.0), knot(0.0, 10.0)],
        meets: None,
        course: None,
    }
}

#[test]
fn an_emitter_none_of_whose_particles_can_be_in_view_is_not_drawn() {
    let basis = looking_along_z();
    let seen = seen_from(DVec3::ZERO, &basis);

    let ahead = steady(1, DVec3::new(0.0, 0.0, -10.0));
    let behind = steady(2, DVec3::new(0.0, 0.0, 10.0));
    let aside = steady(3, DVec3::new(30.0, 0.0, -10.0));
    let reaching_in = steady(4, DVec3::new(11.0, 0.0, -10.0));

    let (shown, told) = those_shown(&[behind, aside, reaching_in, ahead], 0, &seen);

    assert_eq!(
        shown
            .iter()
            .map(|emitter| emitter.whose)
            .collect::<Vec<_>>(),
        [1, 4]
    );
    assert_eq!((told.emitters, told.particles, told.left_out), (2, 20, 0));
}

#[test]
fn no_more_emitters_are_drawn_than_there_may_be_and_each_keeps_its_slot() {
    let basis = looking_along_z();
    let seen = seen_from(DVec3::ZERO, &basis);
    let many: Vec<Emitter> = (0..MOST_EMITTERS as u64 + 20)
        .map(|whose| steady(whose, DVec3::new(0.0, 0.0, -10.0 - whose as f64)))
        .collect();

    let (first, told) = those_shown(&many, 0, &seen);
    let mut berth = Berth::default();

    let wafted = berth.wafts(&first, lately(&[]), None, &seen);

    berth.saw(wafted, told);

    let held = berth.slots.clone();

    assert_eq!(first.len(), MOST_EMITTERS);
    assert_eq!(told.left_out, 200);
    assert_eq!(held.len(), MOST_EMITTERS);

    let (second, told) = those_shown(&many[10..], 0, &seen);

    let wafted = berth.wafts(&second, lately(&first), None, &seen);

    berth.saw(wafted, told);

    let mut slots: Vec<u32> = berth.slots.values().copied().collect();

    slots.sort_unstable();

    assert!(slots.iter().copied().eq(0..MOST_EMITTERS as u32));
    assert!(
        berth
            .slots
            .iter()
            .all(|(whose, slot)| held.get(whose).is_none_or(|held| held == slot))
    );
}

#[test]
fn a_carried_emitter_is_culled_by_where_it_is_and_not_by_where_it_has_been() {
    let [then, now] = [DVec3::ZERO, DVec3::new(100.0, 0.0, 0.0)];
    let mut moved = steady(1, then);

    moved.trail.last_mut().expect("a knot").at = now;

    let mut carried = moved.clone();

    carried.puffs.carried = true;

    let (left_behind, reaching_back) = moved.ball().expect("a ball");
    let (with_it, about_it) = carried.ball().expect("a ball");

    assert_eq!(left_behind, then.lerp(now, 0.5));
    assert_eq!(with_it, now);
    assert!(about_it < 5.0, "{about_it}");
    assert!(reaching_back > 50.0, "{reaching_back}");
}
