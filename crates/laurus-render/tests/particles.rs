use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Quat, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{
    Aged, Area, Begins, Cover, Effort, Emitter, Fog, Knot, Lamp, Lit as LitBy, MOST_PARTICLES,
    Outlines, Puffs, Scene, Shot, Sky, Spot, View,
};

use crate::{
    effects::coursed,
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, floor, held, mean_nits},
};

pub(crate) const A_PICTURE: Size = Size {
    width: 96,
    height: 96,
};
const BRIGHT_DAY: Sky = Sky {
    toward_the_sun: Vec3::Y,
    lux_above_the_air: 128.0,
    ..NIGHT
};
const LAMP: Lamp = Lamp {
    at: DVec3::new(0.0, 5.0, 0.0),
    toward: Vec3::NEG_Y,
    candela: Vec3::splat(160.0),
    radius: 0.01,
    cone: None,
    pattern: None,
};
pub(crate) const RASTERIZED: Effort = Effort {
    lit: LitBy::Rasterized,
    ..Effort::LIVE
};
const WAYS_OF_LIGHTING: [Effort; 3] = [Effort::REFERENCE, Effort::LIVE, RASTERIZED];

pub(crate) fn alike(aged: Aged) -> Puffs {
    Puffs {
        life: 10.0,
        varies: 0.0,
        begins: Begins::AtAPoint,
        speed: 0.0,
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
    }
}

pub(crate) const fn knot(seconds: f64, births: f64, at: DVec3) -> Knot {
    Knot {
        seconds,
        births,
        at,
        turned: Quat::IDENTITY,
        blown: DVec3::ZERO,
        lagging: DVec3::ZERO,
    }
}

pub(crate) fn one_at(whose: u64, at: DVec3, puffs: Puffs, seconds: f64) -> Emitter {
    Emitter {
        whose,
        number: whose as u32,
        puffs,
        trail: vec![
            knot(0.0, 0.0, at),
            knot(0.0, 1.0, at),
            knot(seconds, 1.0, at),
        ],
        meets: None,
        course: None,
    }
}

pub(crate) fn from_above() -> View {
    held(DVec3::new(0.0, 12.0, 0.0), Vec3::NEG_Y, Vec3::Z, NO_STOPS)
}

fn floor_at(height: f32, reflects: f32) -> Square {
    Square {
        centre: Vec3::Y * height,
        ..floor(reflects)
    }
}

pub(crate) fn solid(half: f32, reflects: f32) -> Aged {
    Aged {
        half,
        colour: Vec3::splat(reflects),
        opacity: 1.0,
        nits: 0.0,
    }
}

fn middle(light: &[[f32; 4]], half: u32) -> Vec3 {
    let Size { width, height } = A_PICTURE;
    let near = |at: u32, across: u32| at + half >= across / 2 && at < across / 2 + half;

    let found: Vec<[f32; 4]> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|(x, y)| near(*x, width) && near(*y, height))
        .map(|(x, y)| light[(y * width + x) as usize])
        .collect();

    mean_nits(&found)
}

#[test]
fn a_puff_is_as_bright_as_a_surface_of_the_same_reflectance_lit_and_seen_from_the_same_side() {
    if gpu_is_skipped() {
        return;
    }

    let mut surface = Lit::of(&[floor_at(1.0, 0.5)]).seen_at(A_PICTURE);
    let mut puffed = Lit::of(&[floor_at(-20.0, 0.0)]).seen_at(A_PICTURE);

    puffed.emitters = vec![vec![one_at(1, DVec3::Y, alike(solid(1.0, 0.5)), 1.0)]];

    for effort in WAYS_OF_LIGHTING {
        for (lamps, sky) in [(vec![LAMP], NIGHT), (vec![], BRIGHT_DAY)] {
            let views = || repeat_n(from_above(), 48);
            let wanted = middle(&surface.filmed(&lamps, sky, effort, views()), 4);
            let found = middle(&puffed.filmed(&lamps, sky, effort, views()), 4);

            assert!(wanted.min_element() > 0.0);
            assert!(
                ((found - wanted) / wanted).abs().max_element() < 0.02,
                "{found} against {wanted} by {:?} with {} lamps",
                effort.lit,
                lamps.len()
            );
        }
    }

    surface.heard_nothing();
    puffed.heard_nothing();
}

#[test]
fn an_emitter_with_nothing_alive_changes_no_pixel() {
    if gpu_is_skipped() {
        return;
    }

    let spent = Emitter {
        trail: vec![
            knot(0.0, 0.0, DVec3::Y),
            knot(0.0, 9.0, DVec3::Y),
            knot(11.0, 9.0, DVec3::Y),
        ],
        ..one_at(1, DVec3::Y, alike(solid(1.0, 0.5)), 1.0)
    };
    let unborn = Emitter {
        trail: vec![knot(0.0, 0.0, DVec3::Y), knot(3.0, 0.0, DVec3::Y)],
        ..spent.clone()
    };

    for effort in WAYS_OF_LIGHTING {
        let filmed = |emitters: Vec<Emitter>| {
            let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_PICTURE);

            lit.emitters = vec![emitters];

            let light = lit.filmed(&[LAMP], NIGHT, effort, repeat_n(from_above(), 6));

            assert_eq!(lit.particles.particles, 0);

            light
        };

        let without = filmed(Vec::new());
        let with = filmed(vec![spent.clone(), unborn.clone()]);

        assert_eq!(without, with, "{:?}", effort.lit);
    }
}

#[test]
fn as_many_are_drawn_as_live_and_the_most_there_may_be_are_those_nearest() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let puffs = Puffs {
        begins: Begins::InABox(Vec3::splat(0.2)),
        ..alike(Aged {
            half: 0.01,
            ..solid(0.01, 0.5)
        })
    };
    let steady = |whose: u64, at: DVec3, rate: f64| Emitter {
        trail: vec![knot(-20.0, 0.0, at), knot(5.0, rate * 25.0, at)],
        ..one_at(whose, at, puffs, 1.0)
    };

    lit.emitters = vec![vec![steady(1, DVec3::Y, 30.0)]];
    lit.filmed(&[], NIGHT, Effort::LIVE, repeat_n(from_above(), 2));

    assert_eq!(lit.particles.particles, 300);
    assert_eq!(lit.particles.left_out, 0);

    let behind = steady(3, DVec3::Y * 40.0, 100.0);
    let most = f64::from(MOST_PARTICLES);

    lit.emitters = vec![vec![
        steady(1, DVec3::Y, most / 10.0 * 0.75),
        steady(2, DVec3::Y * 4.0, most / 10.0 * 0.5),
        behind,
    ]];
    lit.filmed(&[], NIGHT, RASTERIZED, repeat_n(from_above(), 2));

    assert_eq!(lit.particles.emitters, 2);
    assert_eq!(lit.particles.particles, MOST_PARTICLES);
    assert_eq!(lit.particles.left_out, MOST_PARTICLES / 4);

    lit.heard_nothing();
}

#[test]
fn what_is_nearer_lies_over_what_is_farther_however_many_there_are() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let glowing = |colour: Vec3| Aged {
        half: 0.5,
        colour,
        opacity: 1.0,
        nits: 1.0,
    };
    let mut puffs = alike(glowing(Vec3::X));

    puffs.aged[2] = glowing(Vec3::Z);

    let [low, high] = [DVec3::Y * 0.6, DVec3::Y * 6.0];

    for effort in [Effort::LIVE, RASTERIZED] {
        let mut seen_going = |from: DVec3, to: DVec3| {
            let (count, seconds) = (9000.0, 9.99);

            lit.emitters = vec![vec![Emitter {
                trail: vec![knot(0.0, 0.0, from), knot(seconds, count, to)],
                ..one_at(1, from, puffs, 1.0)
            }]];

            let light = lit.filmed(&[], NIGHT, effort, repeat_n(from_above(), 4));

            assert_eq!(lit.particles.particles, 9000);

            middle(&light, 3)
        };

        let youngest_nearest = seen_going(low, high);
        let oldest_nearest = seen_going(high, low);

        assert!(
            youngest_nearest.x > 0.9 && youngest_nearest.z < 0.1,
            "{youngest_nearest}"
        );
        assert!(
            oldest_nearest.z > 0.9 && oldest_nearest.x < 0.1,
            "{oldest_nearest}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn a_puff_behind_a_surface_is_not_seen_and_one_half_in_it_is_half_there() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let glowing = Aged {
        half: 0.8,
        colour: Vec3::ONE,
        opacity: 0.5,
        nits: 10.0,
    };

    let mut seen_at = |height: f64| {
        lit.emitters = vec![vec![one_at(1, DVec3::Y * height, alike(glowing), 1.0)]];

        middle(
            &lit.filmed(&[], NIGHT, RASTERIZED, repeat_n(from_above(), 8)),
            2,
        )
        .x
    };

    let [clear, half, hidden] = [2.0, 0.0, -1.0].map(&mut seen_at);

    assert!((clear - 5.0).abs() < 0.1, "{clear}");
    assert!((half - 2.5).abs() < 0.1, "{half}");
    assert!(hidden.abs() < f32::EPSILON, "{hidden}");
}

#[test]
fn a_puff_is_lost_in_fog_as_a_surface_there_is() {
    if gpu_is_skipped() {
        return;
    }

    let fog = Fog {
        lost_a_metre: 0.1,
        reflects: Vec3::ZERO,
        forward: 0.0,
        level: 1e6,
        thins_over: 1.0,
    };
    let glowing = Aged {
        nits: 10.0,
        ..solid(1.0, 1.0)
    };
    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);

    lit.fog = Some(fog);
    lit.emitters = vec![vec![one_at(1, DVec3::Y * 2.0, alike(glowing), 1.0)]];

    for effort in WAYS_OF_LIGHTING {
        let found = middle(
            &lit.filmed(&[], NIGHT, effort, repeat_n(from_above(), 8)),
            2,
        )
        .x;
        let wanted = 10.0 * (-1.0_f32).exp();

        assert!((found - wanted).abs() < wanted * 0.02, "{found} {wanted}");
    }
}

#[test]
fn a_spark_that_flies_leaves_no_ghost_where_it_was() {
    if gpu_is_skipped() {
        return;
    }

    let spark = Aged {
        half: 0.03,
        colour: Vec3::ONE,
        opacity: 1.0,
        nits: 100.0,
    };
    let flying = Puffs {
        speed: 1.0,
        ..alike(spark)
    };
    let aside = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    let mut lit = Lit::of(&[floor(0.2)]).seen_at(A_PICTURE);

    let flown = |seconds: f64| {
        let mut emitter = one_at(1, DVec3::new(-0.5, 1.0, 0.0), flying, seconds);

        for knot in &mut emitter.trail {
            knot.turned = aside;
        }

        vec![emitter]
    };

    lit.emitters = (0..31)
        .map(|frame| flown(f64::from(frame) / 60.0))
        .collect();

    for effort in [Effort::LIVE, RASTERIZED] {
        let light = lit.filmed(&[LAMP], NIGHT, effort, repeat_n(from_above(), 31));
        let row: Vec<f32> = (0..A_PICTURE.width)
            .map(|x| {
                (A_PICTURE.height / 2 - 4..A_PICTURE.height / 2 + 4)
                    .map(|y| light[(y * A_PICTURE.width + x) as usize][1])
                    .fold(0.0, f32::max)
            })
            .collect();
        let brightest = (0..row.len())
            .max_by(|one, other| row[*one].total_cmp(&row[*other]))
            .expect("a row");
        let empty = row[4].max(row[A_PICTURE.width as usize - 5]);

        let elsewhere = row
            .iter()
            .enumerate()
            .filter(|(at, _)| at.abs_diff(brightest) > 8)
            .map(|(_, light)| *light)
            .fold(0.0, f32::max);

        assert!(brightest.abs_diff(48) <= 2, "{brightest}");
        assert!(row[brightest] > 20.0, "{}", row[brightest]);
        assert!(
            elsewhere < empty * 1.2,
            "{elsewhere} against {empty} by {:?}",
            effort.lit
        );
    }
}

#[test]
fn no_particle_is_ever_outside_the_ball_an_emitter_is_culled_by() {
    if gpu_is_skipped() {
        return;
    }

    let spark = Aged {
        half: 0.05,
        colour: Vec3::ONE,
        opacity: 1.0,
        nits: 100.0,
    };
    let thrown = Puffs {
        life: 2.0,
        varies: 0.3,
        begins: Begins::InABall(Vec3::new(0.4, 0.1, 0.4)),
        speed: 3.0,
        spread: 0.8,
        weight: 0.6,
        drag: 0.7,
        swirls: 0.3,
        streaks: 0.05,
        ..alike(spark)
    };
    let wind = DVec3::new(4.0, 0.0, 0.0);

    let led = |seconds: f64| Knot {
        blown: wind * seconds,
        lagging: wind / f64::from(thrown.drag),
        ..knot(
            seconds,
            300.0 * (seconds + 2.0),
            DVec3::new(0.0, 60.0 + seconds, seconds * 2.0),
        )
    };
    let emitter = Emitter {
        trail: (0..=8).map(|at| led(f64::from(at) * 0.25 - 2.0)).collect(),
        ..one_at(1, DVec3::ZERO, thrown, 1.0)
    };

    let (centre, radius) = emitter.ball().expect("a ball");
    let away = f64::from(radius) * 6.0;
    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);

    lit.emitters = vec![vec![emitter]];

    for toward in [Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y] {
        let up = toward.any_orthonormal_vector();
        let view = View {
            vertical_field: 0.5,
            ..held(centre - toward.as_dvec3() * away, toward, up, NO_STOPS)
        };
        let light = lit.filmed(&[], NIGHT, RASTERIZED, repeat_n(view, 2));
        let across = f64::from(A_PICTURE.width);
        let tangent = f64::from(view.vertical_field * 0.5).tan();

        let a_pixel = tangent * away * 2.0 / across;

        let farthest = light
            .iter()
            .enumerate()
            .filter(|(_, light)| light[1] > 0.01)
            .map(|(at, _)| {
                let [x, y] = [at as f64 % across, (at as f64 / across).floor()]
                    .map(|at| ((at + 0.5) / across * 2.0 - 1.0) * tangent);

                let slant = x.hypot(y);

                away * slant / slant.hypot(1.0)
            })
            .fold(0.0, f64::max);

        assert!(
            farthest <= f64::from(radius) + a_pixel * 2.0,
            "{farthest} of {radius}"
        );
        assert!(
            farthest > f64::from(radius) * 0.35,
            "{farthest} of {radius}"
        );
    }

    lit.heard_nothing();
}

fn glowing_spot(half: f32) -> Aged {
    Aged {
        half,
        colour: Vec3::ONE,
        opacity: 1.0,
        nits: 100.0,
    }
}

fn let_go_once_at(at: DVec3, turned: Quat, puffs: Puffs) -> Emitter {
    let mut emitter = one_at(1, at, puffs, 1.0);

    for knot in &mut emitter.trail {
        knot.turned = turned;
    }

    emitter
}

fn apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    one.iter()
        .flatten()
        .zip(other.iter().flatten())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f32::max)
}

fn moved_since_it_let_go(
    (from, turned_then): (DVec3, Quat),
    (to, turned_now): (DVec3, Quat),
    puffs: Puffs,
) -> Emitter {
    let mut emitter = let_go_once_at(from, turned_then, puffs);

    let last = emitter.trail.last_mut().expect("a knot");

    last.at = to;
    last.turned = turned_now;

    emitter
}

#[test]
fn what_a_carried_emitter_let_go_is_about_where_it_is_and_the_way_it_is_turned_now() {
    if gpu_is_skipped() {
        return;
    }

    let flung = Puffs {
        speed: 0.2,
        ..alike(glowing_spot(0.05))
    };
    let carried = Puffs {
        carried: true,
        ..flung
    };
    let then = (
        DVec3::new(-0.3, 1.0, 0.0),
        Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
    );
    let now = (
        DVec3::new(0.2, 1.0, 0.0),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
    );
    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);

    let mut seen = |emitter: Emitter| {
        lit.emitters = vec![vec![emitter]];

        lit.filmed(&[], NIGHT, RASTERIZED, repeat_n(from_above(), 2))
    };

    let stayed = seen(moved_since_it_let_go(then, now, flung));
    let went_along = seen(moved_since_it_let_go(then, now, carried));
    let where_it_was = seen(let_go_once_at(then.0, then.1, flung));
    let where_it_is = seen(let_go_once_at(now.0, now.1, flung));

    assert!(where_it_is.iter().any(|light| light[1] > 1.0));
    assert!(apart(&where_it_was, &where_it_is) > 0.5);
    assert!(apart(&stayed, &where_it_was) < 0.01);
    assert!(apart(&went_along, &where_it_is) < 0.01);

    lit.heard_nothing();
}

fn motion_written(lit: &mut Lit, frames: [(View, Emitter); 2]) -> Vec<[f32; 4]> {
    let cover = Cover {
        world_in: Area {
            at: [0, 0],
            size: A_PICTURE,
        },
        overlays: &[],
        outlines: Outlines::default(),
        helped: None,
        glances: &[],
    };
    let emitters = frames.each_ref().map(|(_, emitter)| vec![emitter.clone()]);
    let shots = frames
        .iter()
        .zip(&emitters)
        .map(|((view, _), emitters)| Shot {
            scene: Scene {
                placings: &lit.placings,
                emitters,
                sky: NIGHT,
                ..Scene::default()
            },
            view: *view,
            effort: Effort::LIVE,
            size: A_PICTURE,
            since_the_last: Duration::from_millis(16),
            reveals: None,
        });

    lit.studio.peeks_at(Some(Spot {
        pass: "mingled",
        nth: 0,
        through: "motion_now",
    }));

    let filmed = lit
        .studio
        .filmed_under(
            &lit.world,
            shots,
            &ImageDescription::UNDESCRIBED,
            Some((&cover, A_PICTURE)),
        )
        .expect("frames that ran");

    filmed.developed
}

#[test]
fn the_motion_written_for_a_carried_particle_is_that_of_its_emitter() {
    if gpu_is_skipped() {
        return;
    }

    let still = alike(glowing_spot(0.2));
    let carried = Puffs {
        carried: true,
        ..still
    };
    let [from, to] = [0.0, 0.1].map(|x| DVec3::new(x, 1.0, 0.0));
    let stood = |at: DVec3, puffs: Puffs| let_go_once_at(at, Quat::IDENTITY, puffs);

    let moved =
        |puffs: Puffs| moved_since_it_let_go((from, Quat::IDENTITY), (to, Quat::IDENTITY), puffs);
    let eye_at = |x: f64| View {
        position: DVec3::new(x, 12.0, 0.0),
        ..from_above()
    };
    let middle = |developed: &[[f32; 4]]| {
        developed[(A_PICTURE.height / 2 * A_PICTURE.width + A_PICTURE.width / 2) as usize]
    };
    let mut lit = Lit::of(&[]).seen_at(A_PICTURE);

    for by_steps in [false, true] {
        let told_as = |emitter: Emitter| {
            if by_steps { coursed(emitter) } else { emitter }
        };

        let went_along = motion_written(
            &mut lit,
            [
                (eye_at(0.0), told_as(stood(from, carried))),
                (eye_at(0.0), told_as(stood(to, carried))),
            ],
        );
        let was_passed_by = motion_written(
            &mut lit,
            [
                (eye_at(0.1), told_as(stood(to, still))),
                (eye_at(0.0), told_as(stood(to, still))),
            ],
        );
        let stayed = motion_written(
            &mut lit,
            [
                (eye_at(0.0), told_as(stood(from, still))),
                (eye_at(0.0), told_as(moved(still))),
            ],
        );

        let [went_along, was_passed_by, stayed] =
            [went_along, was_passed_by, stayed].map(|developed| [middle(&developed)]);

        assert!(
            apart(&went_along, &was_passed_by) < 0.01,
            "{went_along:?} against {was_passed_by:?}, by steps: {by_steps}"
        );
        assert!(
            apart(&went_along, &stayed) > 0.05,
            "{went_along:?} against {stayed:?}, by steps: {by_steps}"
        );
    }

    lit.heard_nothing();
}
