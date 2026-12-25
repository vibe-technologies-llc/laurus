use glam::{DVec3, Mat3, Vec3};
use laurus_render::{Eye, ItsOwn, Met, Placing, Placings, Plumb, Plumbs};

use crate::{
    culled::{Frame, PICTURE, Yard, from, shot_of, standing},
    gpu_is_skipped,
};

const FLOOR: u32 = 7;
const BLOCK: u32 = 8;
const OVER_IT: u32 = 9;
const NEAR: f32 = 1e-3;
const NOWHERE_NEAR_THE_ORIGIN: DVec3 = DVec3::new(48_000.0, 0.0, -31_000.0);

fn of(thing: u32, placing: Placing) -> Placing {
    Placing {
        whose: u64::from(thing) << 32,
        ..placing
    }
}

fn falls(at: DVec3, passes: usize) -> Plumb {
    Plumb {
        from: at,
        toward: Vec3::NEG_Y,
        farthest: 100.0,
        climbs: 0.0,
        itself: None,
        passes,
    }
}

fn with_its_own(at: DVec3, high: f32, passes: usize) -> Plumb {
    Plumb {
        itself: Some(ItsOwn {
            from: at,
            toward: Vec3::Y,
            high,
        }),
        ..falls(at, passes)
    }
}

impl Yard {
    fn met(&mut self, placings: Vec<Placing>, plumbs: Plumbs, about: DVec3) -> Vec<Met> {
        let mut standing = Placings::new();

        standing.stand_as(&mut Vec::new(), placings);

        let frame = Frame {
            placings: standing,
            crowds: vec![self.crowd(20, about)],
            view: from(about + DVec3::new(0.0, 2.0, 60.0), Vec3::Z),
            size: PICTURE,
            seconds: 0.0,
        };
        let sounded = self
            .studio
            .sounds(&self.world, &mut Eye::new(), &shot_of(&frame), &plumbs)
            .expect("lines that were let down");

        assert_eq!(sounded.number, plumbs.number);

        sounded.met
    }
}

fn is_met(met: Met, wanted: (u32, f32, Vec3)) -> bool {
    matches!(
        met,
        Met::Something { thing, gap, facing, .. }
            if thing == wanted.0
                && (gap - wanted.1).abs() < NEAR
                && facing.distance(wanted.2) < NEAR
    )
}

#[test]
fn a_line_let_down_meets_what_is_beneath_behind_the_eye_too_and_passes_what_it_is_told_to() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();

    for about in [DVec3::ZERO, NOWHERE_NEAR_THE_ORIGIN] {
        let floor = of(FLOOR, standing(0, yard.of.floor, about, Vec3::ONE));
        let block = of(
            BLOCK,
            standing(0, yard.of.block, about + DVec3::Y * 3.0, Vec3::ONE),
        );

        let met = yard.met(
            vec![floor, block],
            Plumbs {
                number: 3,
                things: vec![vec![], vec![BLOCK, OVER_IT], vec![FLOOR, BLOCK]],
                lines: vec![
                    falls(about + DVec3::Y * 10.0, 0),
                    falls(about + DVec3::Y * 10.0, 1),
                    falls(about + DVec3::Y * 10.0, 2),
                    falls(about + DVec3::new(3.0, 0.5, 0.0), 0),
                    Plumb {
                        toward: Vec3::NEG_X,
                        ..falls(about + DVec3::new(4.0, 3.0, 0.0), 0)
                    },
                ],
            },
            about,
        );

        assert!(is_met(met[0], (BLOCK, 6.0, Vec3::Y)), "{met:?}");
        assert!(is_met(met[1], (FLOOR, 10.0, Vec3::Y)), "{met:?}");
        assert_eq!(met[2], Met::Nothing);
        assert!(is_met(met[3], (FLOOR, 0.5, Vec3::Y)), "{met:?}");
        assert!(is_met(met[4], (BLOCK, 3.0, Vec3::X)), "{met:?}");
    }
}

#[test]
fn what_falls_is_measured_from_its_own_underside_and_rises_where_it_is_sunk() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();

    let floor = of(FLOOR, standing(0, yard.of.floor, DVec3::ZERO, Vec3::ONE));
    let over = |high: f64| {
        of(
            BLOCK,
            standing(0, yard.of.block, DVec3::Y * high, Vec3::ONE),
        )
    };
    let raised = over(3.0);
    let sunk = over(0.75);
    let leans = Mat3::from_rotation_z(0.3);
    let slope = Placing {
        turned: leans * Mat3::from_diagonal(Vec3::new(4.0, 0.5, 4.0)),
        ..of(
            OVER_IT,
            standing(0, yard.of.block, DVec3::new(0.0, -3.0, 0.0), Vec3::ONE),
        )
    };

    let let_down = |from: f64, x: f64| Plumbs {
        number: 0,
        things: vec![vec![BLOCK]],
        lines: vec![with_its_own(DVec3::new(x, from, 0.0), 2.5, 0)],
    };
    let from_above = yard.met(
        vec![floor.clone(), raised.clone()],
        let_down(1.9, 0.0),
        DVec3::ZERO,
    );
    let beside = yard.met(
        vec![floor.clone(), raised.clone()],
        let_down(1.9, 1.5),
        DVec3::ZERO,
    );
    let from_within = yard.met(vec![floor, sunk], let_down(-0.3, 0.0), DVec3::ZERO);
    let on_a_slope = yard.met(vec![slope, raised], let_down(1.9, 0.0), DVec3::ZERO);

    assert!(
        is_met(from_above[0], (FLOOR, 2.0, Vec3::Y)),
        "{from_above:?}"
    );
    assert_eq!(beside[0], Met::IsNotThere);
    assert!(
        is_met(from_within[0], (FLOOR, -0.25, Vec3::Y)),
        "{from_within:?}"
    );
    assert!(
        is_met(
            on_a_slope[0],
            (OVER_IT, 5.0 - 0.5 / 0.3_f32.cos(), leans * Vec3::Y)
        ),
        "{on_a_slope:?}"
    );
}

#[test]
fn what_is_cut_out_and_what_is_strewn_is_fallen_through() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();

    let floor = of(FLOOR, standing(0, yard.of.floor, DVec3::ZERO, Vec3::ONE));
    let leaves = of(
        OVER_IT,
        standing(0, yard.of.ragged, DVec3::Y * 4.0, Vec3::ONE),
    );
    let lines = (0..700)
        .map(|number| {
            let aside = DVec3::new(f64::from(number % 28), 0.0, f64::from(number / 28)) * 0.05;

            falls(DVec3::new(-0.7, 8.0, -0.6) + aside, 0)
        })
        .collect();

    let met = yard.met(
        vec![floor, leaves],
        Plumbs {
            number: 0,
            things: Vec::new(),
            lines,
        },
        DVec3::ZERO,
    );

    assert_eq!(met.len(), 700);
    assert!(
        met.iter().all(|met| is_met(*met, (FLOOR, 8.0, Vec3::Y))),
        "{met:?}"
    );
}
