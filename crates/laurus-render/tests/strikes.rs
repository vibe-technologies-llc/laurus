use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Quat, Vec3};
use laurus_color::ImageDescription;
use laurus_render::{
    Aged, AtASurface, Begins, Cut, Effort, Emitter, Eye, Inside, Knot, MOST_PARTICLES, Material,
    Meets, Placing, Puffs, Scene, Shot, Splash, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, floor, held, matt},
    particles::{A_PICTURE, RASTERIZED, alike, knot, one_at},
};

const A_STEP: f64 = 1.0 / 60.0;
const METRES_SEEN: f64 = 4.0;
const FROM: f64 = 40.0;
const MIDDLE: DVec3 = DVec3::new(0.0, 1.0, 0.0);
const HELD_STILL_FOR: usize = 64;
const LIT_AT_ALL: f32 = 0.05;

const fn glowing(half: f32) -> Aged {
    Aged {
        half,
        colour: Vec3::ONE,
        opacity: 1.0,
        nits: 100.0,
    }
}

const fn meets(does: AtASurface) -> Meets {
    Meets {
        does,
        keeps_along: 1.0,
        keeps_against: 0.5,
        solid: 0.0,
        most_strikes: 0,
        seconds_a_step: A_STEP,
        splash: None,
    }
}

fn beside(middle: DVec3) -> View {
    View {
        vertical_field: 2.0 * ((METRES_SEEN * 0.5 / FROM) as f32).atan(),
        ..held(middle + DVec3::Z * FROM, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    }
}

fn wall(x: f32, faces: Vec3) -> Square {
    Square {
        centre: Vec3::X * x,
        right: Vec3::Y * 20.0,
        up: faces.cross(Vec3::Y) * 20.0,
        material: matt(0.0, 0.0),
    }
}

fn block(centre: Vec3, half: f32) -> [Square; 6] {
    [
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        Vec3::NEG_X,
        Vec3::NEG_Y,
        Vec3::NEG_Z,
    ]
    .map(|axis| Square {
        centre: centre + axis * half,
        right: axis.any_orthonormal_vector() * half,
        up: axis.cross(axis.any_orthonormal_vector()) * half,
        material: matt(0.0, 0.0),
    })
}

fn room_open_to_the_eye(centre: Vec3, half: f32) -> Vec<Square> {
    let [right, up, front, left, down, _] = block(centre, half);

    [right, up, front, left, down]
        .into_iter()
        .map(|Square { right, up, .. }| Square {
            centre: centre - right.cross(up) / half,
            right,
            up,
            material: matt(0.0, 0.0),
        })
        .collect()
}

fn screen(z: f32) -> Square {
    Square {
        centre: Vec3::Z * z,
        right: Vec3::X * 20.0,
        up: Vec3::Y * 20.0,
        material: matt(0.0, 0.0),
    }
}

fn turned(emitter: Emitter, toward: Vec3) -> Emitter {
    let turned = Quat::from_rotation_arc(Vec3::Y, toward);

    Emitter {
        trail: emitter
            .trail
            .into_iter()
            .map(|knot| Knot { turned, ..knot })
            .collect(),
        ..emitter
    }
}

fn thrown(at: DVec3, way: Vec3, seconds: f64, puffs: Puffs, meets: Option<Meets>) -> Emitter {
    let puffs = Puffs {
        speed: way.length(),
        ..puffs
    };

    turned(
        Emitter {
            meets,
            course: None,
            ..one_at(1, at, puffs, seconds)
        },
        way.normalize(),
    )
}

fn sprayed(
    (at, toward): (DVec3, Vec3),
    count: f64,
    seconds: f64,
    puffs: Puffs,
    meets: Option<Meets>,
) -> Emitter {
    let emitter = Emitter {
        whose: 1,
        number: 7,
        puffs,
        trail: vec![
            knot(0.0, 0.0, at),
            knot(0.0, count, at),
            knot(seconds, count, at),
        ],
        meets,
        course: None,
    };

    turned(emitter, toward)
}

fn over_the_frames(rate: f64, until: f64, at: impl Fn(f64) -> Emitter) -> Vec<Vec<Emitter>> {
    let frames = (until * rate).round() as u32;

    (1..=frames)
        .map(|frame| vec![at(f64::from(frame) / rate)])
        .collect()
}

fn filmed(lit: &mut Lit, view: View, emitters: Vec<Vec<Emitter>>) -> Vec<[f32; 4]> {
    let frames = emitters.len();

    lit.emitters = emitters;

    let light = lit.filmed(&[], NIGHT, RASTERIZED, repeat_n(view, frames));

    lit.heard_nothing();

    light
}

fn filmed_by(lit: &mut Lit, eye: &mut Eye, emitters: &[Vec<Emitter>]) -> Vec<[f32; 4]> {
    let shots = emitters.iter().map(|emitters| Shot {
        scene: Scene {
            placings: &lit.placings,
            emitters,
            sky: NIGHT,
            ..Scene::default()
        },
        view: beside(MIDDLE),
        effort: RASTERIZED,
        size: A_PICTURE,
        since_the_last: Duration::MAX,
        reveals: None,
    });

    lit.studio
        .filmed_through(&lit.world, eye, shots, &ImageDescription::UNDESCRIBED)
        .expect("frames that ran")
        .light
}

fn set_at(lit: &mut Lit, slot: u32, at: DVec3) {
    let placing = lit.placings.get(slot).expect("a placing").clone();

    lit.placings.change(slot, Placing { at, ..placing });
}

fn lit_places(light: &[[f32; 4]], middle: DVec3) -> Vec<(DVec3, f64)> {
    let across = f64::from(A_PICTURE.width);

    light
        .iter()
        .enumerate()
        .filter(|(_, light)| light[1] > LIT_AT_ALL)
        .map(|(at, light)| {
            let [x, y] = [at as f64 % across, (at as f64 / across).floor()]
                .map(|at| (at + 0.5) / across - 0.5);

            (
                middle + DVec3::new(x, -y, 0.0) * METRES_SEEN,
                f64::from(light[1]),
            )
        })
        .collect()
}

fn centre_of(light: &[[f32; 4]], middle: DVec3) -> DVec3 {
    let places = lit_places(light, middle);
    let whole: f64 = places.iter().map(|(_, light)| light).sum();

    assert!(whole > 0.0, "nothing is seen");

    places
        .iter()
        .map(|(place, light)| *place * *light)
        .sum::<DVec3>()
        / whole
}

fn is_near(found: DVec3, wanted: DVec3, by: f64) -> bool {
    (found - wanted).truncate().length() < by
}

fn whole_life(seconds: f32, half: f32) -> Puffs {
    Puffs {
        life: seconds,
        ..alike(glowing(half))
    }
}

#[test]
fn what_bounces_keeps_the_shares_of_its_speed_that_are_said() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let bounces = Meets {
        keeps_along: 0.25,
        ..meets(AtASurface::Bounces)
    };
    let from = DVec3::new(-1.0, 1.0, 0.0);

    let light = filmed(
        &mut lit,
        beside(MIDDLE),
        over_the_frames(60.0, 1.5, |seconds| {
            thrown(
                from,
                Vec3::new(2.0, -2.0, 0.0),
                seconds,
                whole_life(9.0, 0.06),
                Some(bounces.clone()),
            )
        }),
    );
    let wanted = DVec3::new(0.0 + 0.5, 1.0, 0.0);
    let found = centre_of(&light, MIDDLE);

    assert!(is_near(found, wanted, 0.02), "{found} for {wanted}");
}

#[test]
fn drops_thrown_at_a_wall_strike_it_and_none_is_seen_behind_it_though_the_wall_is_not_in_view() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[wall(1.0, Vec3::NEG_X)]).seen_at(A_PICTURE);
    let puffs = Puffs {
        speed: 4.0,
        spread: 0.3,
        ..whole_life(9.0, 0.02)
    };
    let before = beside(MIDDLE);
    let behind = beside(MIDDLE + DVec3::X * (1.1 + METRES_SEEN * 0.5));

    for does in [
        AtASurface::Bounces,
        AtASurface::Slides,
        AtASurface::Stays,
        AtASurface::Goes,
    ] {
        let mut seen = |view: View, meets: Option<Meets>| {
            let light = filmed(
                &mut lit,
                view,
                over_the_frames(60.0, 0.8, |seconds| {
                    sprayed(
                        (MIDDLE - DVec3::X, Vec3::X),
                        400.0,
                        seconds,
                        puffs,
                        meets.clone(),
                    )
                }),
            );

            lit_places(&light, DVec3::ZERO).len()
        };

        assert!(seen(behind, None) > 40);
        assert_eq!(seen(behind, Some(meets(does))), 0, "{does:?}");
        assert_eq!(
            seen(before, Some(meets(does))) > 10,
            matches!(does, AtASurface::Bounces | AtASurface::Slides),
            "{does:?}"
        );
    }
}

#[test]
fn what_strikes_a_wall_behind_the_eye_comes_back_before_it() {
    if gpu_is_skipped() {
        return;
    }

    let screen = Square {
        centre: Vec3::Z * (FROM as f32 + 4.0),
        right: Vec3::NEG_X * 20.0,
        up: Vec3::Y * 20.0,
        material: matt(0.0, 0.0),
    };
    let mut lit = Lit::of(&[screen]).seen_at(A_PICTURE);
    let springs = Meets {
        keeps_against: 1.0,
        ..meets(AtASurface::Bounces)
    };

    let mut seen = |meets: Option<Meets>| {
        let light = filmed(
            &mut lit,
            beside(MIDDLE),
            over_the_frames(60.0, 2.0, |seconds| {
                thrown(
                    MIDDLE + DVec3::Z * (FROM + 2.0),
                    Vec3::Z * 10.0,
                    seconds,
                    whole_life(9.0, 0.06),
                    meets.clone(),
                )
            }),
        );

        lit_places(&light, MIDDLE).len()
    };

    assert_eq!(seen(None), 0);
    assert!(seen(Some(springs)) > 4);
}

#[test]
fn what_flies_strikes_at_the_same_places_at_every_frame_rate_and_when_it_is_seen_only_at_the_end() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&room_open_to_the_eye(MIDDLE.as_vec3(), 0.9)).seen_at(A_PICTURE);
    let bounces = Meets {
        keeps_along: 0.95,
        keeps_against: 0.9,
        solid: 1.0,
        ..meets(AtASurface::Bounces)
    };

    let until = 4.0;
    let mut ends_at = |frames: Vec<f64>| {
        let light = filmed(
            &mut lit,
            beside(MIDDLE),
            frames
                .into_iter()
                .chain(repeat_n(until, HELD_STILL_FOR))
                .map(|seconds| {
                    vec![thrown(
                        MIDDLE,
                        Vec3::new(3.0, 2.0, 0.0),
                        seconds,
                        Puffs {
                            weight: 1.0,
                            drag: 0.2,
                            ..whole_life(9.0, 0.05)
                        },
                        Some(bounces.clone()),
                    )]
                })
                .collect(),
        );

        centre_of(&light, MIDDLE)
    };
    let at = |rate: f64| -> Vec<f64> {
        (1..=(until * rate) as u32)
            .map(|frame| f64::from(frame) / rate)
            .collect()
    };

    let wanted = ends_at(at(60.0));

    for rate in [24.0, 30.0, 144.0, 250.0] {
        let found = ends_at(at(rate));

        assert!(
            is_near(found, wanted, 0.005),
            "{found} for {wanted} at {rate}"
        );
    }

    let found = ends_at(Vec::new());

    assert!(
        is_near(found, wanted, 0.005),
        "{found} for {wanted} at once"
    );
}

#[test]
fn what_is_born_inside_a_block_comes_out_of_it_and_strikes_another_from_outside() {
    if gpu_is_skipped() {
        return;
    }

    let squares: Vec<Square> = block(Vec3::new(-1.0, 1.0, 0.0), 0.4)
        .into_iter()
        .chain(block(Vec3::new(1.2, 1.0, 0.0), 0.4))
        .collect();
    let mut lit = Lit::of(&squares).seen_at(A_PICTURE);
    let bounces = Meets {
        keeps_against: 1.0,
        ..meets(AtASurface::Bounces)
    };

    let light = filmed(
        &mut lit,
        beside(MIDDLE),
        over_the_frames(60.0, 1.0, |seconds| {
            thrown(
                MIDDLE - DVec3::X,
                Vec3::X * 2.0,
                seconds,
                whole_life(9.0, 0.06),
                Some(bounces.clone()),
            )
        }),
    );
    let wanted = MIDDLE + DVec3::X * 0.6;
    let found = centre_of(&light, MIDDLE);

    assert!(is_near(found, wanted, 0.02), "{found} for {wanted}");
}

#[test]
fn smoke_spreads_along_the_ceiling_it_rises_against_and_none_goes_through() {
    if gpu_is_skipped() {
        return;
    }

    let ceiling = Square {
        centre: Vec3::Y * 1.5,
        right: Vec3::X * 20.0,
        up: Vec3::Z * 20.0,
        material: matt(0.0, 0.0),
    };
    let mut lit = Lit::of(&[ceiling]).seen_at(A_PICTURE);
    let rising = Puffs {
        speed: 1.5,
        spread: 0.1,
        weight: -0.02,
        drag: 0.5,
        ..whole_life(9.0, 0.05)
    };

    let light = filmed(
        &mut lit,
        beside(MIDDLE),
        over_the_frames(60.0, 1.8, |seconds| {
            sprayed(
                (DVec3::Y * 0.2, Vec3::Y),
                200.0,
                seconds,
                rising,
                Some(Meets {
                    solid: 1.0,
                    ..meets(AtASurface::Slides)
                }),
            )
        }),
    );
    let places = lit_places(&light, MIDDLE);
    let highest = places.iter().map(|(at, _)| at.y).fold(f64::MIN, f64::max);
    let lowest = places.iter().map(|(at, _)| at.y).fold(f64::MAX, f64::min);
    let widest = places.iter().map(|(at, _)| at.x.abs()).fold(0.0, f64::max);

    assert!(highest < 1.53, "{highest}");
    assert!(lowest > 1.3, "{lowest}");
    assert!(widest > 0.6, "{widest}");
}

#[test]
fn a_door_that_is_shut_stops_them_and_one_that_opens_lets_go_what_lay_on_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0), screen(-0.5)]).seen_at(A_PICTURE);
    let mut eye = Eye::new();

    let mut goes_on = |lit: &mut Lit, from: u32, to: u32| {
        let emitters: Vec<Vec<Emitter>> = (from..=to)
            .map(|frame| {
                vec![thrown(
                    MIDDLE,
                    Vec3::NEG_Z * 2.0,
                    f64::from(frame) * A_STEP,
                    Puffs {
                        weight: 0.5,
                        ..whole_life(9.0, 0.06)
                    },
                    Some(meets(AtASurface::Stays)),
                )]
            })
            .collect();

        centre_of(&filmed_by(lit, &mut eye, &emitters), MIDDLE)
    };

    let against = goes_on(&mut lit, 1, 60);

    lit.placings.leave(1);

    let dropped = goes_on(&mut lit, 61, 84);

    assert!(
        is_near(against, DVec3::new(0.0, 0.85, 0.0), 0.05),
        "{against}"
    );
    assert!((0.3..0.65).contains(&dropped.y), "{dropped}");
}

#[test]
fn what_stays_goes_along_with_the_thing_it_struck() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[screen(-0.5)]).seen_at(A_PICTURE);
    let mut eye = Eye::new();

    for frame in 1..=90_u32 {
        let seconds = f64::from(frame) * A_STEP;
        let by = (seconds - 0.5).max(0.0);
        let emitter = thrown(
            MIDDLE,
            Vec3::NEG_Z * 2.0,
            seconds,
            whole_life(9.0, 0.06),
            Some(meets(AtASurface::Stays)),
        );

        set_at(&mut lit, 0, DVec3::new(-by, by * 0.5, -0.5));

        let light = filmed_by(&mut lit, &mut eye, &[vec![emitter]]);

        if frame % 30 == 0 && frame > 30 {
            let wanted = DVec3::new(-by, 1.0 + by * 0.5, 0.0);
            let found = centre_of(&light, MIDDLE);

            assert!(is_near(found, wanted, 0.05), "{found} for {wanted}");
        }
    }

    lit.heard_nothing();
}

#[test]
fn what_strikes_lets_a_splash_go_outward_from_what_it_struck_and_no_more_than_there_may_be() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[wall(0.5, Vec3::NEG_X)]).seen_at(A_PICTURE);
    let drops = Puffs {
        speed: 1.0,
        spread: 0.2,
        ..whole_life(0.6, 0.03)
    };
    let splash = |count: u32| Splash {
        drops: count,
        of: Box::new(Emitter {
            whose: 2,
            number: 3,
            puffs: drops,
            trail: vec![knot(0.0, 0.0, DVec3::ZERO), knot(9.0, 0.0, DVec3::ZERO)],
            meets: None,
            course: None,
        }),
    };
    let goes = Meets {
        splash: Some(splash(16)),
        ..meets(AtASurface::Goes)
    };

    let light = filmed(
        &mut lit,
        beside(MIDDLE),
        over_the_frames(60.0, 1.0, |seconds| {
            thrown(
                MIDDLE - DVec3::X * 0.5,
                Vec3::X * 2.0,
                seconds,
                whole_life(3.0, 0.03),
                Some(goes.clone()),
            )
        }),
    );
    let found = centre_of(&light, MIDDLE);

    assert!(lit_places(&light, MIDDLE).len() > 8);
    assert!(is_near(found, DVec3::new(0.02, 1.0, 0.0), 0.1), "{found}");

    let most = f64::from(MOST_PARTICLES);
    let many = Meets {
        splash: Some(splash(64)),
        ..meets(AtASurface::Goes)
    };

    filmed(
        &mut lit,
        beside(MIDDLE),
        over_the_frames(60.0, 0.6, |seconds| {
            sprayed(
                (MIDDLE - DVec3::X * 0.5, Vec3::X),
                most * 0.9,
                seconds,
                Puffs {
                    speed: 2.0,
                    spread: 0.5,
                    ..whole_life(3.0, 0.03)
                },
                Some(many.clone()),
            )
        }),
    );

    assert_eq!(lit.particles.particles, (most * 0.9) as u32);
    assert_eq!(lit.particles.left_out, 0);
}

#[test]
fn a_pane_stops_them_and_a_surface_cut_away_does_not_and_water_is_met_from_above_alone() {
    if gpu_is_skipped() {
        return;
    }

    let faced = |material: Material, faces: Vec3| Square {
        material,
        ..wall(0.5, faces)
    };
    let pane = Material {
        transmission: 1.0,
        ..matt(1.0, 0.0)
    };
    let mut cut = matt(0.0, 0.0);

    cut.colour.factor[3] = 0.2;
    cut.cut = Cut::Below(0.5);

    let water = Material {
        inside: Inside::Filled {
            left: Vec3::ONE,
            after_metres: 1.0,
        },
        waves: 1.0,
        ..pane
    };

    for (square, stops) in [
        (faced(pane, Vec3::NEG_X), true),
        (faced(pane, Vec3::X), true),
        (faced(cut, Vec3::NEG_X), false),
        (faced(water, Vec3::NEG_X), true),
        (faced(water, Vec3::X), false),
    ] {
        let mut lit = Lit::of(&[square]).seen_at(A_PICTURE);

        let light = filmed(
            &mut lit,
            beside(MIDDLE),
            over_the_frames(60.0, 0.75, |seconds| {
                thrown(
                    MIDDLE - DVec3::X * 0.5,
                    Vec3::X * 2.0,
                    seconds,
                    whole_life(3.0, 0.03),
                    Some(meets(AtASurface::Goes)),
                )
            }),
        );

        assert_eq!(lit_places(&light, MIDDLE).is_empty(), stops);
    }
}

#[test]
fn what_meets_nothing_flies_as_if_it_had_not_asked_and_what_does_not_ask_is_the_same_to_the_bit() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.3)]).seen_at(A_PICTURE);
    let blown = Puffs {
        speed: 1.2,
        spread: 0.6,
        varies: 0.4,
        drag: 0.8,
        weight: 0.1,
        swirls: 0.3,
        begins: Begins::InABall(Vec3::splat(0.1)),
        ..whole_life(3.0, 0.06)
    };
    let at = |x: f64, whose: u64, seconds: f64, meets: Option<Meets>| Emitter {
        whose,
        ..sprayed(
            (DVec3::new(x, 1.2, 0.0), Vec3::Y),
            30.0,
            seconds,
            blown,
            meets,
        )
    };
    let bounces = || Some(meets(AtASurface::Bounces));

    let plain = filmed(
        &mut lit,
        beside(MIDDLE),
        over_the_frames(60.0, 0.5, |seconds| at(0.0, 1, seconds, None)),
    );
    let asked = filmed(
        &mut lit,
        beside(MIDDLE),
        over_the_frames(60.0, 0.5, |seconds| at(0.0, 1, seconds, bounces())),
    );
    let farthest = plain
        .iter()
        .zip(&asked)
        .map(|(plain, asked)| (plain[1] - asked[1]).abs())
        .fold(0.0, f32::max);

    assert!(farthest < 0.5, "{farthest}");

    let with_another: Vec<Vec<Emitter>> = (1..=30)
        .map(|frame| {
            let seconds = f64::from(frame) / 60.0;

            vec![at(-1.2, 1, seconds, None), at(1.2, 2, seconds, bounces())]
        })
        .collect();
    let alone: Vec<Vec<Emitter>> = with_another.iter().map(|both| both[..1].to_vec()).collect();
    let with_another = filmed(&mut lit, beside(MIDDLE), with_another);
    let alone = filmed(&mut lit, beside(MIDDLE), alone);
    let left_half = |light: &[[f32; 4]]| -> Vec<[f32; 4]> {
        light
            .chunks(A_PICTURE.width as usize)
            .flat_map(|row| row[..A_PICTURE.width as usize / 4].to_vec())
            .collect()
    };

    assert_eq!(left_half(&with_another), left_half(&alone));
}

#[test]
fn a_spark_that_bounces_leaves_no_ghost_where_it_was_nor_beyond_what_it_struck() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[
        Square {
            centre: Vec3::new(0.0, 0.0, -1.0),
            right: Vec3::X * 20.0,
            up: Vec3::Y * 20.0,
            material: matt(0.2, 1.0),
        },
        wall(0.5, Vec3::NEG_X),
    ])
    .seen_at(A_PICTURE);
    let springs = Meets {
        keeps_against: 1.0,
        ..meets(AtASurface::Bounces)
    };

    for effort in [Effort::LIVE, RASTERIZED] {
        lit.emitters = over_the_frames(60.0, 34.0 / 60.0, |seconds| {
            thrown(
                MIDDLE - DVec3::X * 0.5,
                Vec3::X * 2.0,
                seconds,
                whole_life(9.0, 0.03),
                Some(springs.clone()),
            )
        });

        let frames = lit.emitters.len();
        let light = lit.filmed(&[], NIGHT, effort, repeat_n(beside(MIDDLE), frames));
        let is = MIDDLE + DVec3::X * (0.5 - (34.0 / 60.0 - 0.5) * 2.0);
        let empty = light[10][1];
        let elsewhere = lit_places(&light, MIDDLE)
            .into_iter()
            .filter(|(at, _)| (*at - is).truncate().length() > 0.3)
            .map(|(_, light)| light)
            .fold(0.0, f64::max);

        assert!(empty > 0.5, "{empty}");
        assert!(
            elsewhere < f64::from(empty) * 1.3,
            "{elsewhere} against {empty} by {:?}",
            effort.lit
        );
    }

    lit.heard_nothing();
}

#[test]
fn no_particle_that_meets_things_is_ever_outside_the_ball_an_emitter_is_culled_by() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit =
        Lit::of(&[floor(0.0), wall(0.5, Vec3::NEG_X), wall(-0.4, Vec3::X)]).seen_at(A_PICTURE);
    let wild = Puffs {
        speed: 3.0,
        spread: std::f32::consts::PI,
        weight: 1.0,
        drag: 0.5,
        swirls: 0.3,
        streaks: 0.05,
        ..whole_life(1.2, 0.05)
    };

    for does in [AtASurface::Bounces, AtASurface::Slides] {
        let at = |seconds: f64| {
            let mut emitter = sprayed(
                (MIDDLE, Vec3::Y),
                800.0,
                seconds,
                wild,
                Some(Meets {
                    keeps_against: 1.0,
                    ..meets(does)
                }),
            );

            for knot in &mut emitter.trail {
                knot.blown = DVec3::X * 0.5 * knot.seconds;
                knot.lagging = DVec3::X;
            }

            emitter
        };
        let (centre, radius) = at(1.1).ball().expect("a ball");
        let wide = f64::from(radius) * 2.4;
        let away = 400.0;

        let view = View {
            vertical_field: 2.0 * ((wide * 0.5 / away) as f32).atan(),
            ..held(centre + DVec3::Z * away, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
        };
        let light = filmed(&mut lit, view, over_the_frames(60.0, 1.1, at));
        let farthest = lit_places(&light, DVec3::ZERO)
            .iter()
            .map(|(at, _)| at.length() / METRES_SEEN * wide)
            .fold(0.0, f64::max);

        assert!(
            farthest > f64::from(radius) * 0.08,
            "{farthest} of {radius}"
        );
        assert!(
            farthest <= f64::from(radius) * 1.03,
            "{farthest} of {radius}"
        );
    }
}

#[test]
fn a_wall_that_is_moved_while_no_time_passes_is_struck_where_it_now_stands() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[wall(0.0, Vec3::NEG_X)]).seen_at(A_PICTURE);
    let mut eye = Eye::new();
    let springs = Meets {
        keeps_against: 1.0,
        ..meets(AtASurface::Bounces)
    };
    let held = vec![thrown(
        MIDDLE,
        Vec3::X * 2.0,
        0.75,
        whole_life(9.0, 0.06),
        Some(springs),
    )];

    for (stands, wanted) in [(1.0, 0.5), (0.5, -0.5), (1.25, 1.0)] {
        set_at(&mut lit, 0, DVec3::X * stands);

        let light = filmed_by(&mut lit, &mut eye, &vec![held.clone(); 8]);
        let found = centre_of(&light, MIDDLE);

        assert!(
            is_near(found, DVec3::new(wanted, 1.0, 0.0), 0.03),
            "{found} for {wanted}"
        );
    }

    lit.heard_nothing();
}
