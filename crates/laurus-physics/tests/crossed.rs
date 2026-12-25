use std::sync::Arc;

use glam::{DAffine3, DVec3};
use laurus_physics::{
    Around, Blowing, Catenary, Hung, Nearby, Past, Physics, Strung, Wears, Weave, go_on_together,
};

use crate::yard::{A_SECOND, Yard, at, slab};

const STEP: f64 = 1.0 / A_SECOND as f64;
const HALF_AS_THICK: f32 = 0.01;

const MEETS_NOTHING: Wears = Wears {
    weighs: 0.3,
    stiff: 0.0,
    drag: 0.0,
    thick: HALF_AS_THICK,
    friction: 0.6,
    meets_itself: false,
    meets_cloths: false,
    meets_cables: false,
};

const FIRST_OF_A_HASH: u64 = 0xcbf2_9ce4_8422_2325;
const TIMES_A_HASH: u64 = 0x0100_0000_01b3;

fn still(nearby: &[Nearby]) -> Around<'_> {
    Around {
        seconds: STEP,
        holders: &[],
        limbs: &[],
        nearby,
        blowing: Blowing::default(),
    }
}

fn nearby(yard: &Yard, hung: &Hung) -> Vec<Nearby> {
    let [least, most] = hung.reach();

    yard.world.resource::<Physics>().nearby(
        [least - DVec3::ONE, most + DVec3::ONE],
        Past::default(),
        |_| false,
    )
}

fn loose(wears: Wears, from: DVec3, goes: DVec3, strands: u32) -> Hung {
    let at: Vec<DVec3> = (0..=strands)
        .map(|corner| from + goes * (f64::from(corner) / f64::from(strands)))
        .collect();

    Hung::strung(&Strung {
        at: &at,
        metres: goes.length() as f32,
        wears,
        holders: &[],
        is_held_at: [false, false],
        shares: None,
        plane: None,
    })
    .expect("it has two corners and more")
}

fn sheet(wears: Wears, stands: DAffine3) -> Hung {
    const SIDE: u32 = 12;

    let points: Vec<[f32; 3]> = (0..=SIDE)
        .flat_map(|row| (0..=SIDE).map(move |column| [column, row]))
        .map(|[column, row]| [column as f32 * 0.125 - 0.75, 0.0, row as f32 * 0.125 - 0.75])
        .collect();
    let triangles: Vec<[u32; 3]> = (0..SIDE)
        .flat_map(|row| (0..SIDE).map(move |column| row * (SIDE + 1) + column))
        .flat_map(|from| {
            [
                [from, from + SIDE + 1, from + 1],
                [from + 1, from + SIDE + 1, from + SIDE + 2],
            ]
        })
        .collect();

    let weave = Weave::of(&points, &triangles).expect("a sheet is a cloth");

    Hung::new(Arc::new(weave), wears, &stands, &[], &[])
}

fn hashed(all: &[&Hung]) -> u64 {
    all.iter()
        .flat_map(|hung| {
            let hangs = hung.how_it_hangs();

            hangs.at.into_iter().chain(hangs.speeds)
        })
        .flat_map(|three| three.to_array())
        .flat_map(|part| part.to_bits().to_le_bytes())
        .fold(FIRST_OF_A_HASH, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(TIMES_A_HASH)
        })
}

#[test]
fn ropes_and_cloths_that_say_nothing_hang_to_the_bit_as_they_did_before_ropes_met() {
    let mut yard = Yard::with_ground();

    yard.put((at([0.0, 0.25, 0.0]), slab([0.5, 0.5, 0.5])));

    let cloth = Wears {
        weighs: 0.25,
        thick: 0.02,
        meets_itself: true,
        meets_cloths: true,
        ..MEETS_NOTHING
    };
    let mut hung = [
        loose(
            MEETS_NOTHING,
            DVec3::new(-1.0, 1.0, 0.0),
            DVec3::new(2.5, 0.25, 0.125),
            16,
        ),
        loose(
            MEETS_NOTHING,
            DVec3::new(0.125, 1.25, -1.0),
            DVec3::Z * 2.0,
            14,
        ),
        sheet(cloth, DAffine3::from_translation(DVec3::Y)),
        sheet(
            cloth,
            DAffine3::from_translation(DVec3::new(0.25, 1.5, 0.0)),
        ),
    ];

    for _ in 0..3 * A_SECOND {
        yard.steps(1);

        let near = hung.each_ref().map(|hung| nearby(&yard, hung));
        let [one, other, below, above] = &mut hung;

        one.goes_on(&still(&near[0]));
        other.goes_on(&still(&near[1]));
        go_on_together(&mut [(below, still(&near[2])), (above, still(&near[3]))]);
    }

    let [one, other, below, above] = &hung;

    assert_eq!(
        [hashed(&[one, other]), hashed(&[below, above])],
        [10_599_560_810_129_113_977, 16_565_404_132_222_960_648],
        "hashes of what hangs"
    );
}

const MEETS_ITSELF: Wears = Wears {
    meets_itself: true,
    ..MEETS_NOTHING
};
const MEETS_CABLES: Wears = Wears {
    meets_cables: true,
    ..MEETS_NOTHING
};

fn held(wears: Wears, ends: [DVec3; 2], metres: f64, strands: u32) -> Hung {
    let hangs = Catenary::between(ends, metres, DVec3::NEG_Y);
    let at: Vec<DVec3> = (0..=strands)
        .map(|corner| hangs.at(f64::from(corner) / f64::from(strands)))
        .collect();

    Hung::strung(&Strung {
        at: &at,
        metres: metres as f32,
        wears,
        holders: &ends.map(DAffine3::from_translation),
        is_held_at: [true, true],
        shares: None,
        plane: None,
    })
    .expect("it has two corners and more")
}

fn nearest([a, b]: [DVec3; 2], [c, d]: [DVec3; 2]) -> f64 {
    const PLACES: u32 = 24;

    (0..=PLACES)
        .map(|place| a.lerp(b, f64::from(place) / f64::from(PLACES)))
        .map(|at| {
            let along = d - c;
            let share = ((at - c).dot(along) / along.length_squared()).clamp(0.0, 1.0);

            at.distance(c + along * share)
        })
        .fold(f64::INFINITY, f64::min)
}

fn corners(hung: &Hung) -> Vec<DVec3> {
    hung.how_it_hangs().corners().collect()
}

fn nearest_to_itself(hung: &Hung) -> f64 {
    let way = corners(hung);

    (0..way.len() - 1)
        .flat_map(|one| (one + 2..way.len() - 1).map(move |other| [one, other]))
        .map(|pair| {
            let [one, other] = pair.map(|from| [way[from], way[from + 1]]);

            nearest(one, other)
        })
        .fold(f64::INFINITY, f64::min)
}

fn apart(one: &Hung, other: &Hung) -> f64 {
    apart_as_they_lie(&corners(one), &corners(other))
}

fn apart_as_they_lie(one: &[DVec3], other: &[DVec3]) -> f64 {
    one.windows(2)
        .flat_map(|own| {
            other
                .windows(2)
                .map(|its| nearest([own[0], own[1]], [its[0], its[1]]))
        })
        .fold(f64::INFINITY, f64::min)
}

fn goes_on(yard: &mut Yard, all: &mut [(&mut Hung, &[DAffine3])]) {
    yard.steps(1);

    let near: Vec<Vec<Nearby>> = all.iter().map(|(hung, _)| nearby(yard, hung)).collect();
    let mut together: Vec<(&mut Hung, Around<'_>)> = all
        .iter_mut()
        .zip(&near)
        .map(|((hung, holders), near)| {
            (
                &mut **hung,
                Around {
                    holders,
                    ..still(near)
                },
            )
        })
        .collect();

    go_on_together(&mut together);
}

fn thrown_at(hung: &mut Hung, speed: DVec3) {
    let mut hangs = hung.how_it_hangs();

    hangs.speeds.fill(speed.as_vec3());

    assert!(hung.hangs_as(&hangs));
}

fn highest(hung: &Hung) -> f64 {
    corners(hung).iter().map(|at| at.y).fold(0.0, f64::max)
}

fn how_flat_it_lies(hung: &Hung) -> f64 {
    let way = corners(hung);
    let middle = way.iter().sum::<DVec3>() / way.len() as f64;

    let spreads = |along: DVec3| {
        way.iter()
            .map(|at| (*at - middle).dot(along).powi(2))
            .sum::<f64>()
            / way.len() as f64
    };
    let across: Vec<f64> = (0..36)
        .map(|turn| f64::from(turn).to_radians() * 5.0)
        .map(|turned| spreads(DVec3::new(turned.cos(), 0.0, turned.sin())))
        .collect();
    let [least, most] = across
        .iter()
        .fold([f64::INFINITY, 0.0], |[least, most], one| {
            [least.min(*one), f64::max(most, *one)]
        });

    (least / most).sqrt()
}

#[test]
fn a_rope_let_fall_upright_lies_in_a_heap_that_is_not_in_one_plane_and_rests() {
    let mut yard = Yard::with_ground();
    let mut rope = loose(
        MEETS_ITSELF,
        DVec3::new(0.0, 4.2, 0.0),
        DVec3::NEG_Y * 4.0,
        27,
    );
    let mut nearest = f64::INFINITY;

    for _ in 0..20 * A_SECOND {
        goes_on(&mut yard, &mut [(&mut rope, &[])]);
        nearest = nearest.min(nearest_to_itself(&rope));
    }

    let highest = highest(&rope);
    let flat = how_flat_it_lies(&rope);

    assert!(nearest > 0.01, "{nearest}");
    assert!((0.025..0.12).contains(&highest), "{highest}");
    assert!(flat > 0.2, "{flat}");
    assert!(rope.is_at_rest(), "{}", rope.fastest());
}

#[test]
fn a_rope_laid_across_a_taut_one_is_held_up_by_it_and_both_rest() {
    let mut yard = Yard::with_ground();
    let ends = [DVec3::new(-1.0, 1.5, 0.0), DVec3::new(1.0, 1.5, 0.0)];
    let holders = ends.map(DAffine3::from_translation);
    let mut taut = held(MEETS_CABLES, ends, 2.0, 14);
    let mut over = loose(
        MEETS_CABLES,
        DVec3::new(0.03, 1.7, -0.9),
        DVec3::Z * 1.8,
        12,
    );
    let mut least = f64::INFINITY;

    for _ in 0..45 * A_SECOND {
        goes_on(&mut yard, &mut [(&mut taut, &holders), (&mut over, &[])]);
        least = least.min(apart(&taut, &over));
    }

    assert!(least > 0.015, "{least}");
    assert!(highest(&over) > 1.3, "{}", highest(&over));
    assert!(taut.is_at_rest() && over.is_at_rest());
}

#[test]
fn a_rope_thrown_across_another_at_ten_metres_a_second_does_not_pass() {
    for goes in [DVec3::Z, DVec3::new(0.0, -0.6, 0.8), DVec3::NEG_Y] {
        for aside in [0.0, 0.03, 0.071] {
            let mut yard = Yard::empty();
            let ends = [DVec3::new(-1.0, 2.0, 0.0), DVec3::new(1.0, 2.0, 0.0)];
            let holders = ends.map(DAffine3::from_translation);
            let mut taut = held(MEETS_CABLES, ends, 2.05, 14);
            let along = goes.cross(DVec3::X);
            let mut thrown = loose(
                MEETS_CABLES,
                DVec3::new(aside, 2.0, 0.0) - goes * 0.5 - along * 0.9,
                along * 1.8,
                12,
            );

            thrown_at(&mut thrown, goes * 10.0);

            let mut nearest = f64::INFINITY;

            for _ in 0..A_SECOND {
                goes_on(&mut yard, &mut [(&mut taut, &holders), (&mut thrown, &[])]);
                nearest = nearest.min(apart(&taut, &thrown));
            }

            let at = corners(&thrown)[6];

            assert!(nearest > 0.002, "{goes} {aside}: {nearest}");
            assert!(at.y > 1.0 && at.z.abs() < 1.0, "{goes} {aside}: {at}");
        }
    }
}

#[test]
fn a_loop_round_a_taut_rope_stays_as_it_is_pulled() {
    let mut yard = Yard::empty();
    let ends = [DVec3::new(-1.0, 1.5, 0.0), DVec3::new(1.0, 1.5, 0.0)];
    let holders = ends.map(DAffine3::from_translation);
    let below = [DVec3::new(0.02, 0.85, -0.1), DVec3::new(0.02, 0.85, 0.1)];

    let mut taut = held(MEETS_CABLES, ends, 2.1, 14);
    let mut around = Hung::strung(&Strung {
        at: &(-5..=5)
            .map(|corner| {
                let along = f64::from(corner) * 0.15;

                DVec3::new(0.02, 1.6 - along.abs(), (along * 0.2).clamp(-0.1, 0.1))
            })
            .collect::<Vec<_>>(),
        metres: 1.5,
        wears: MEETS_CABLES,
        holders: &below.map(DAffine3::from_translation),
        is_held_at: [true, true],
        shares: None,
        plane: None,
    })
    .expect("a loop");
    let mut least = f64::INFINITY;

    for step in 0..20 * A_SECOND {
        let pulled = DVec3::Y * (step as f64 * STEP * 0.05).min(0.15);
        let below = below.map(|end| DAffine3::from_translation(end - pulled));

        goes_on(
            &mut yard,
            &mut [(&mut taut, &holders), (&mut around, &below)],
        );
        least = least.min(apart(&taut, &around));
    }

    assert!(least > 0.012, "{least}");
    assert!(highest(&around) > corners(&taut)[7].y);
    assert!(corners(&taut)[7].y < 1.45);
}

#[test]
fn a_cloth_let_fall_over_a_line_sags_on_it_and_weighs_it_down() {
    let ends = [DVec3::new(-1.5, 1.5, 0.0), DVec3::new(1.5, 1.5, 0.0)];
    let holders = ends.map(DAffine3::from_translation);
    let cloth = Wears {
        weighs: 0.3,
        drag: 1.2,
        thick: 0.02,
        meets_cloths: true,
        ..MEETS_NOTHING
    };

    let [without, with] = [false, true].map(|falls_on_it| {
        let mut yard = Yard::with_ground();
        let mut line = held(MEETS_CABLES, ends, 3.06, 20);
        let mut over = sheet(
            if falls_on_it {
                cloth
            } else {
                Wears {
                    meets_cloths: false,
                    ..cloth
                }
            },
            DAffine3::from_translation(DVec3::Y * 1.35),
        );

        for _ in 0..20 * A_SECOND {
            goes_on(&mut yard, &mut [(&mut line, &holders), (&mut over, &[])]);
        }

        assert!(line.is_at_rest() && over.is_at_rest(), "{falls_on_it}");

        let line = corners(&line);

        (line[10].y, line[5].y, highest(&over))
    });

    let (middle, beside_its_edge, highest) = with;

    assert!(without.2 < 0.03, "{without:?}");
    assert!(
        (middle + 0.03..middle + 0.12).contains(&highest),
        "{with:?}"
    );
    assert!(beside_its_edge < without.1 - 0.01, "{with:?} {without:?}");
}

#[test]
fn ropes_laid_through_one_another_part_and_are_never_flung() {
    let mut yard = Yard::with_ground();
    let lies = |goes: DVec3| loose(MEETS_CABLES, DVec3::Y * 0.011 - goes * 0.5, goes, 10);
    let mut ropes = [DVec3::X, DVec3::X, DVec3::Z, DVec3::new(0.8, 0.0, 0.6)].map(lies);
    let mut fastest = 0.0_f32;

    for _ in 0..10 * A_SECOND {
        let [one, along, across, aslant] = &mut ropes;

        goes_on(
            &mut yard,
            &mut [(one, &[]), (along, &[]), (across, &[]), (aslant, &[])],
        );
        fastest = ropes.iter().map(Hung::fastest).fold(fastest, f32::max);
    }

    let nearest = (0..ropes.len())
        .flat_map(|one| (0..one).map(move |other| [one, other]))
        .map(|[one, other]| apart(&ropes[one], &ropes[other]))
        .fold(f64::INFINITY, f64::min);

    assert!(fastest < 1.0, "{fastest}");
    assert!(nearest > 0.015, "{nearest}");
    assert!(ropes.iter().all(Hung::is_at_rest));
}

#[test]
fn a_rope_at_rest_wakes_as_another_falls_on_it_and_one_nothing_touches_sleeps_on() {
    let mut yard = Yard::with_ground();
    let mut lies = loose(
        MEETS_CABLES,
        DVec3::new(-0.6, 0.011, 0.0),
        DVec3::X * 1.2,
        8,
    );

    for _ in 0..3 * A_SECOND {
        goes_on(&mut yard, &mut [(&mut lies, &[])]);
    }

    assert!(lies.is_at_rest());

    let lay = lies.how_it_hangs();
    let mut falls = loose(MEETS_CABLES, DVec3::new(0.04, 0.6, -0.6), DVec3::Z * 1.2, 8);

    goes_on(&mut yard, &mut [(&mut lies, &[])]);

    assert_eq!(lies.how_it_hangs(), lay);

    for _ in 0..5 * A_SECOND {
        goes_on(&mut yard, &mut [(&mut lies, &[]), (&mut falls, &[])]);
    }

    assert_ne!(lies.how_it_hangs(), lay);
    assert!(highest(&falls) > 0.025);
    assert!(lies.is_at_rest() && falls.is_at_rest());
}

fn overhand(strands: u32) -> (Vec<DVec3>, f64) {
    const LOOKS: u32 = 2000;
    const SIZE: f64 = 0.1;
    const TAILS: f64 = 0.7;

    let on_the_knot = |share: f64| {
        let turned = std::f64::consts::FRAC_PI_3 + share * std::f64::consts::TAU;

        DVec3::new(
            turned.sin() + 2.0 * (2.0 * turned).sin(),
            2.0 * (2.0 * turned).cos() - turned.cos(),
            -1.2 * (3.0 * turned).sin(),
        ) * SIZE
    };
    let way: Vec<DVec3> = (0..=LOOKS)
        .map(|look| on_the_knot(f64::from(look) / f64::from(LOOKS)))
        .collect();
    let [begins, ends] =
        [way[1] - way[0], way[way.len() - 1] - way[way.len() - 2]].map(DVec3::normalize);

    let first = way[0] - begins * TAILS;
    let last = way[way.len() - 1] + ends * TAILS;

    let whole: Vec<DVec3> = std::iter::once(first).chain(way).chain([last]).collect();
    let metres: f64 = whole.windows(2).map(|two| two[0].distance(two[1])).sum();

    let at = (0..=strands)
        .map(|corner| {
            let mut left = metres * f64::from(corner) / f64::from(strands);

            for two in whole.windows(2) {
                let long = two[0].distance(two[1]);

                if left <= long {
                    return two[0].lerp(two[1], left / long);
                }

                left -= long;
            }

            last
        })
        .collect();

    (at, metres)
}

fn tied(wears: Wears, fine: f64, is_held_at: [bool; 2]) -> (Hung, [DVec3; 2], f64) {
    let metres = overhand(8).1;
    let (at, _) = overhand((metres / fine).ceil() as u32);
    let ends = [at[0], at[at.len() - 1]];
    let holders: Vec<DAffine3> = ends
        .into_iter()
        .zip(is_held_at)
        .filter(|(_, is_held)| *is_held)
        .map(|(end, _)| DAffine3::from_translation(end))
        .collect();

    let rope = Hung::strung(&Strung {
        at: &at,
        metres: metres as f32,
        wears,
        holders: &holders,
        is_held_at,
        shares: None,
        plane: None,
    })
    .expect("a knot");

    (rope, ends, metres)
}

fn how_far_apart_its_ends_hang(wears: Wears, fine: f64) -> f64 {
    let mut yard = Yard::empty();
    let (mut rope, [end, _], metres) = tied(wears, fine, [true, false]);
    let holders = [DAffine3::from_translation(end)];

    for _ in 0..20 * A_SECOND {
        goes_on(&mut yard, &mut [(&mut rope, &holders)]);
    }

    let way = corners(&rope);

    way[0].distance(way[way.len() - 1]) / metres
}

#[test]
fn a_simple_knot_that_is_tied_to_begin_with_stays_tied_as_it_hangs() {
    for fine in [0.15, 0.05] {
        let [through_itself, tied] =
            [MEETS_NOTHING, MEETS_ITSELF].map(|wears| how_far_apart_its_ends_hang(wears, fine));

        assert!(through_itself > 0.98, "{fine}: {through_itself}");
        assert!(tied < 0.95, "{fine}: {tied}");
    }
}

#[test]
fn a_simple_knot_that_is_tied_to_begin_with_stays_tied_as_it_is_pulled_a_little() {
    const SHARE_OF_ITS_LENGTH_IT_IS_DRAWN_TO: f64 = 0.84;

    for (wears, is_tied) in [(MEETS_NOTHING, false), (MEETS_ITSELF, true)] {
        let mut yard = Yard::empty();
        let (mut rope, ends, metres) = tied(wears, 0.15, [true, true]);
        let along = (ends[1] - ends[0]).normalize();
        let middle = ends[0].midpoint(ends[1]);

        for step in 0..20 * A_SECOND {
            let share = (step as f64 * STEP / 6.0).min(1.0);
            let far = ends[0].distance(ends[1]) * (1.0 - share)
                + metres * SHARE_OF_ITS_LENGTH_IT_IS_DRAWN_TO * share;
            let holders =
                [-0.5, 0.5].map(|end| DAffine3::from_translation(middle + along * (far * end)));

            goes_on(&mut yard, &mut [(&mut rope, &holders)]);
        }

        let doubles_back = corners(&rope)
            .windows(2)
            .any(|two| (two[1] - two[0]).dot(along) < 0.0);

        assert_eq!(doubles_back, is_tied);
    }
}
