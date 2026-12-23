use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{Cone, Effort, Exposure, Fog, Form, Lamp, Murk, Scene, Shot, View};

use crate::{
    gpu_is_skipped,
    lighting::{
        Chamber, Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, floor, held, matt, mean_nits,
        near,
    },
};

const ABOVE_THE_FLOOR: usize = 60;
const STEPS: usize = 20_000;
const A_PICTURE: Size = Size {
    width: 160,
    height: 160,
};

const SMOKE: Murk = Murk {
    form: Form::Box,
    at: DVec3::new(0.0, 0.5, 0.0),
    turned: Mat3::IDENTITY,
    half: Vec3::new(0.6, 0.3, 0.5),
    lost_a_metre: 1.4,
    reflects: Vec3::ZERO,
    forward: 0.0,
    thins_over: 0.2,
};

fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn filled_at(murk: &Murk, place: DVec3) -> f32 {
    let within = murk.turned.transpose() * (place - murk.at).as_vec3() / murk.half;

    match murk.form {
        Form::Box => (Vec3::ONE - within.abs())
            .to_array()
            .into_iter()
            .zip(murk.half.to_array())
            .map(|(left, half)| eased(left / (murk.thins_over / half).clamp(1e-6, 1.0)))
            .product(),

        Form::Ball => {
            let edge = (murk.thins_over / murk.half.min_element()).clamp(1e-6, 1.0);

            eased((1.0 - within.length()) / edge)
        }
    }
}

fn thick_over(murk: &Murk, from: DVec3, along: DVec3, far: f64) -> f32 {
    let step = far / STEPS as f64;
    let metres: f32 = (0..STEPS)
        .map(|index| filled_at(murk, from + along * (step * (index as f64 + 0.5))))
        .sum();

    murk.lost_a_metre * metres * step as f32
}

fn glowing_floor() -> Lit {
    Lit::of(&[Square {
        material: matt(0.0, 10.0),
        ..floor(0.0)
    }])
}

#[test]
fn what_is_seen_through_murk_is_dimmed_by_as_much_of_it_as_the_look_crosses() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = glowing_floor();
    let turned = Mat3::from_rotation_y(0.4) * Mat3::from_rotation_x(0.5);

    let ball = Murk {
        form: Form::Ball,
        half: Vec3::new(0.5, 0.35, 0.4),
        ..SMOKE
    };
    let around_the_eye = Murk {
        at: DVec3::new(0.1, 1.0, 0.0),
        ..SMOKE
    };
    let sharp = Murk {
        thins_over: 0.0,
        turned,
        ..SMOKE
    };
    let aside = Murk {
        at: DVec3::new(0.45, 0.5, 0.1),
        turned,
        ..ball
    };

    for murks in [
        vec![SMOKE],
        vec![ball],
        vec![around_the_eye],
        vec![sharp],
        vec![aside],
        vec![Murk { turned, ..SMOKE }, aside, around_the_eye, ball],
    ] {
        lit.murks.clone_from(&murks);

        let thick: f32 = murks
            .iter()
            .map(|murk| thick_over(murk, DVec3::Y, DVec3::NEG_Y, 1.0))
            .sum();
        let wanted = 10.0 * (-thick).exp();

        let view = View {
            vertical_field: 0.005,
            ..down_at_the_floor(NO_STOPS)
        };

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let found = mean_nits(&lit.filmed(&[], NIGHT, effort, repeat_n(view, 4)));

            assert!(
                near(found, wanted, 0.01),
                "{found} against {wanted}, {murks:?}"
            );
        }
    }

    lit.heard_nothing();
}

fn smoky_room() -> (Lit, [Lamp; 2], View) {
    let lit = Lit::of(&[
        floor(0.15),
        Square {
            centre: Vec3::new(0.0, 5.0, -5.0),
            right: Vec3::X * 20.0,
            up: Vec3::Y * 10.0,
            material: matt(0.3, 0.0),
        },
    ])
    .seen_at(A_PICTURE);
    let within = Lamp {
        at: DVec3::new(-1.2, 1.4, -1.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(40.0),
        radius: 0.04,
        cone: None,
        pattern: None,
    };
    let beam = Lamp {
        at: DVec3::new(3.0, 4.0, -1.0),
        toward: Vec3::new(-0.8, -1.0, 0.0).normalize(),
        candela: Vec3::splat(1500.0),
        radius: 0.04,
        cone: Some(Cone {
            inner: 0.12,
            outer: 0.16,
        }),
        pattern: None,
    };
    let view = View {
        vertical_field: 0.9,
        ..held(
            DVec3::new(0.0, 1.5, 6.0),
            Vec3::NEG_Z,
            Vec3::Y,
            Exposure::Held { stops: 5.0 },
        )
    };

    (lit, [within, beam], view)
}

fn filling_the_room() -> Murk {
    Murk {
        at: DVec3::new(0.0, 1.5, -1.0),
        half: Vec3::new(4.0, 1.5, 3.0),
        lost_a_metre: 0.12,
        reflects: Vec3::splat(0.9),
        forward: 0.6,
        thins_over: 0.5,
        ..SMOKE
    }
}

#[test]
fn murk_that_takes_nothing_leaves_a_room_as_bright_as_its_walls() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(0.0, 5.0),
        }
        .squares(),
    );
    let clear = Murk {
        at: DVec3::new(0.2, 0.1, -0.8),
        half: Vec3::new(1.0, 1.2, 0.7),
        lost_a_metre: 0.3,
        reflects: Vec3::ONE,
        forward: 0.6,
        ..SMOKE
    };
    let round = Murk {
        form: Form::Ball,
        at: DVec3::new(-0.4, 0.0, -0.5),
        forward: -0.3,
        ..clear
    };
    let fog = Fog {
        lost_a_metre: 0.05,
        reflects: Vec3::ONE,
        forward: 0.2,
        level: -1.0,
        thins_over: 1.0,
    };

    for (murks, fog) in [
        (vec![clear], None),
        (vec![round], None),
        (vec![clear, round], Some(fog)),
    ] {
        lit.murks = murks;
        lit.fog = fog;

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let view = View {
                vertical_field: 1.2,
                ..held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
            };
            let found = mean_nits(&lit.filmed(&[], NIGHT, effort, repeat_n(view, 48)));

            assert!(near(found, 5.0, 0.02), "{found}, {:?}", lit.murks);
        }
    }

    lit.heard_nothing();
}

#[test]
fn murks_that_stand_in_one_another_and_in_fog_are_one_murk_as_thick_as_all_together() {
    if gpu_is_skipped() {
        return;
    }

    let (mut lit, lamps, view) = smoky_room();
    let alone = filling_the_room();

    let parted = |share: f32| Murk {
        lost_a_metre: alone.lost_a_metre * share,
        ..alone
    };
    let everywhere = |share: f32| Fog {
        lost_a_metre: 0.06 * share,
        reflects: alone.reflects,
        forward: alone.forward,
        level: 0.0,
        thins_over: f32::INFINITY,
    };
    let filling_all = Murk {
        half: Vec3::splat(40.0),
        lost_a_metre: 0.03,
        thins_over: 0.0,
        ..alone
    };

    let mut looked = |murks: Vec<Murk>, fog| {
        lit.murks = murks;
        lit.fog = fog;

        mean_nits(&lit.filmed(&lamps, NIGHT, Effort::REFERENCE, repeat_n(view, 160)))
    };

    for (together, [one, other]) in [
        (
            looked(vec![alone], None),
            [
                looked(vec![parted(0.5), parted(0.5)], None),
                looked(vec![parted(0.2), parted(0.7), parted(0.1)], None),
            ],
        ),
        (
            looked(vec![], Some(everywhere(1.0))),
            [
                looked(vec![filling_all], Some(everywhere(0.5))),
                looked(vec![filling_all, filling_all], None),
            ],
        ),
    ] {
        for found in [one, other] {
            assert!(
                (found / together - Vec3::ONE).abs().max_element() < 0.02,
                "{found} against {together}"
            );
        }
    }

    lit.heard_nothing();
}

#[test]
fn murk_of_nothing_is_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let (mut lit, lamps, view) = smoky_room();

    for effort in [Effort::REFERENCE, Effort::LIVE] {
        lit.murks.clear();

        let without = lit.filmed(&lamps, NIGHT, effort, repeat_n(view, 6));

        lit.murks.push(Murk {
            lost_a_metre: 0.0,
            ..filling_the_room()
        });

        let with = lit.filmed(&lamps, NIGHT, effort, repeat_n(view, 6));

        assert!(with == without);
    }

    lit.heard_nothing();
}

fn in_blocks(picture: &[[f32; 4]], across: usize, block: usize) -> Vec<Vec3> {
    (0..across / block)
        .flat_map(|down| (0..across / block).map(move |over| (over, down)))
        .map(|(over, down)| {
            let pixels: Vec<_> = (0..block * block)
                .map(|at| picture[(down * block + at / block) * across + over * block + at % block])
                .collect();

            mean_nits(&pixels)
        })
        .collect()
}

#[test]
fn lamps_in_and_beside_a_smoky_room_hang_in_it_alike_live_and_traced_to_the_end() {
    if gpu_is_skipped() {
        return;
    }

    let (mut lit, lamps, view) = smoky_room();

    lit.murks = vec![filling_the_room()];

    let effort = Effort {
        bounces: Effort::LIVE.bounces,
        brightest: f32::INFINITY,
        ..Effort::REFERENCE
    };
    let truth = lit.filmed(&lamps, NIGHT, effort, repeat_n(view, 400));
    let live = lit.filmed(&lamps, NIGHT, Effort::LIVE, repeat_n(view, 40));

    lit.murks.clear();

    let clear = lit.filmed(&lamps, NIGHT, effort, repeat_n(view, 100));
    let together = mean_nits(&live) / mean_nits(&truth);

    assert!(
        (together - Vec3::ONE).abs().max_element() < 0.05,
        "{together} of the light"
    );

    let across = A_PICTURE.width as usize;
    let [truth, live, clear] = [&truth, &live, &clear].map(|one| in_blocks(one, across, 16));

    for (index, (wanted, found)) in truth.iter().zip(&live).enumerate().take(ABOVE_THE_FLOOR) {
        assert!(
            (*found - *wanted).abs().max_element() <= wanted.max_element() * 0.25,
            "{found} against {wanted} in block {index}"
        );
    }

    let in_the_beam = 10 * 3 + 6;

    assert!(
        truth[in_the_beam].y > clear[in_the_beam].y * 1.5,
        "{} with smoke and {} without",
        truth[in_the_beam],
        clear[in_the_beam]
    );

    lit.heard_nothing();
}

#[test]
fn murk_that_moves_leaves_no_trail() {
    if gpu_is_skipped() {
        return;
    }

    let (mut lit, lamps, view) = smoky_room();
    let cloud = |x: f64| Murk {
        form: Form::Ball,
        at: DVec3::new(x, 1.5, 0.0),
        half: Vec3::splat(0.8),
        lost_a_metre: 2.0,
        ..filling_the_room()
    };

    let mut last_of = |crossing: &[Option<Murk>]| {
        let shots = crossing.iter().map(|murk| Shot {
            scene: Scene {
                placings: &lit.placings,
                lamps: &lamps,
                sky: NIGHT,
                murks: murk.as_slice(),
                ..Scene::default()
            },
            view,
            effort: Effort::LIVE,
            size: A_PICTURE,
            since_the_last: Duration::MAX,
            reveals: None,
        });

        lit.studio
            .filmed(&lit.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .light
    };

    let crossed: Vec<_> = (0..40)
        .map(|frame| Some(cloud(-3.5 + 0.15 * f64::from(frame))))
        .collect();
    let across = A_PICTURE.width as usize;

    let [with, without] =
        [last_of(&crossed), last_of(&[None; 40])].map(|one| in_blocks(&one, across, 16));

    for down in 0..10 {
        for over in 0..4 {
            let [found, wanted] = [&with, &without].map(|one| one[down * 10 + over]);

            assert!(
                (found - wanted).abs().max_element() <= wanted.max_element() * 0.12 + 0.02,
                "{found} against {wanted} where it was, {over} {down}"
            );
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_lamp_in_smoke_that_is_walked_past_leaves_no_trail() {
    const FRAMES: usize = 60;
    const METRES_A_FRAME: f64 = 3.0 / 60.0;

    if gpu_is_skipped() {
        return;
    }

    let (mut lit, [within, _], view) = smoky_room();

    lit.murks = vec![filling_the_room()];

    let walked = (0..FRAMES).rev().map(|left| View {
        position: view.position - DVec3::X * (left as f64 * METRES_A_FRAME),
        ..view
    });
    let truth = lit.filmed(&[within], NIGHT, Effort::REFERENCE, repeat_n(view, 400));
    let moving = lit.filmed(&[within], NIGHT, Effort::LIVE, walked);

    let across = A_PICTURE.width as usize;
    let [wanted, found] = [&truth, &moving].map(|one| {
        in_blocks(one, across, 16)
            .chunks(across / 16)
            .take(6)
            .skip(3)
            .flat_map(|row| &row[7..])
            .map(|block| block.y)
            .sum::<f32>()
    });

    assert!(
        (found / wanted - 1.0).abs() < 0.12,
        "{found} against {wanted} where the lamp has been"
    );

    lit.heard_nothing();
}
