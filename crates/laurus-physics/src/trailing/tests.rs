use std::{
    f64::consts::{FRAC_PI_2, PI, TAU},
    iter,
};

use glam::{DQuat, DVec3, Vec3};

use super::{Kin, Led, MOST_BONES_OF_A_TRAIL, Trail, Trails, apart_at_rest, kept_apart};
use crate::cloth::{Blowing, Capsule};

const STEP: f64 = 1.0 / 60.0;

const HAIR: Trails = Trails {
    stiff: 0.2,
    weighs: 0.2,
    slowed: 0.3,
    drag: 1.0,
    thick: 0.02,
    most: 75.0 * PI / 180.0,
};

const STRAP: Trails = Trails {
    stiff: 0.0,
    slowed: 0.05,
    most: PI,
    ..HAIR
};

fn led(bones: &[Vec3]) -> Led<'_> {
    Led {
        seconds: STEP,
        at: DVec3::ZERO,
        turned: DQuat::IDENTITY,
        bones,
        limbs: &[],
        apart: &[],
        blowing: Blowing::default(),
        stream: DVec3::ZERO,
        flutters_from: 0.0,
        nearby: &[],
        is_in_a_plane: false,
    }
}

fn blowing(velocity: DVec3) -> Blowing {
    Blowing {
        velocity,
        blown: DVec3::ZERO,
    }
}

fn long_enough(trail: &Trail, at: DVec3, bones: &[Vec3]) {
    let mut from = at;

    for (end, bone) in trail.ends().zip(bones) {
        let off = (end.distance(from) - f64::from(bone.length())).abs();

        assert!(off < 1e-6, "a bone is off its length by {off}");

        from = end;
    }
}

fn tip(trail: &Trail) -> DVec3 {
    trail.ends().last().expect("a tip")
}

#[test]
fn what_carries_its_weight_stays_as_it_was_made_and_what_carries_none_hangs_down() {
    let bones = [Vec3::new(0.0, 0.0, -0.1); 5];

    let hair = Trail::settled(&HAIR, &led(&bones));
    let strap = Trail::settled(&STRAP, &led(&bones));

    assert!(
        tip(&hair).distance(DVec3::NEG_Z * 0.5) < 1e-4,
        "{}",
        tip(&hair)
    );
    assert!(
        tip(&strap).distance(DVec3::NEG_Y * 0.5) < 0.02,
        "{}",
        tip(&strap)
    );
}

#[test]
fn what_has_settled_stays_at_rest() {
    let bones = [Vec3::new(0.0, -0.05, -0.1); 4];

    for hangs in [
        HAIR,
        STRAP,
        Trails {
            stiff: 0.05,
            ..HAIR
        },
        Trails { stiff: 3.0, ..HAIR },
    ] {
        let led = Led {
            turned: DQuat::from_rotation_x(FRAC_PI_2),
            ..led(&bones)
        };
        let mut trail = Trail::settled(&hangs, &led);

        let began = tip(&trail);

        for _ in 0..600 {
            trail.goes_on(&hangs, &led);

            assert!(tip(&trail).distance(began) < 2e-3, "{hangs:?}");
        }

        assert!(trail.is_at_rest(), "{hangs:?} {}", trail.fastest());
    }
}

#[test]
fn how_far_it_sags_hangs_on_how_stiff_it_is_and_not_on_how_many_bones_it_has() {
    let sags = |count: usize, stiff: f64| {
        let bones = vec![Vec3::new(0.0, 0.0, -0.6 / count as f32); count];
        let led = Led {
            turned: DQuat::from_rotation_z(PI),
            ..led(&bones)
        };

        -tip(&Trail::settled(&Trails { stiff, ..HAIR }, &led)).y
    };

    for stiff in [1.0, 4.0] {
        let [few, more, many] = [3, 6, 12].map(|count| sags(count, stiff));

        assert!((few - more).abs() < more * 0.2, "{few} {more} {many}");
        assert!((many - more).abs() < more * 0.2, "{few} {more} {many}");
    }

    assert!(sags(6, 1.0) > sags(6, 4.0) * 2.0);
}

#[test]
fn no_number_that_can_be_said_makes_it_burst_or_changes_its_lengths() {
    let bones: Vec<Vec3> = (0..7)
        .map(|bone| Vec3::new(0.03, -0.02 * bone as f32, -0.08))
        .collect();
    let limbs = [Capsule::standing([DVec3::Y * -0.6, DVec3::Y * 0.1], 0.1)];

    for stiff in [0.0, 1e-3, 1.0, 1e5] {
        for weighs in [1e-3, 1.0, 1e5] {
            for (slowed, drag) in [(0.0, 0.0), (10.0, 1000.0), (0.0, 1000.0), (10.0, 0.0)] {
                for (thick, most) in [(0.0, 0.0), (100.0, PI), (0.02, 1.0)] {
                    let hangs = Trails {
                        stiff,
                        weighs,
                        slowed,
                        drag,
                        thick,
                        most,
                    };
                    let apart = apart_at_rest(DVec3::ZERO, &bones, &limbs, thick);
                    let shaken = |step: usize| {
                        let turns = step as f64 * 0.21;

                        DVec3::new(turns.sin() * 0.7, (turns * 1.7).cos() * 0.3, turns)
                    };
                    let mut trail = Trail::settled(&hangs, &led(&bones));

                    for step in 0..240 {
                        let at = shaken(step);
                        let limbs = limbs
                            .map(|limb| Capsule::standing(limb.is.map(|end| end + at), limb.round));

                        trail.goes_on(
                            &hangs,
                            &Led {
                                at,
                                turned: DQuat::from_rotation_y(step as f64 * 0.3),
                                limbs: &limbs,
                                apart: &apart,
                                blowing: blowing(DVec3::new(300.0, 0.0, 0.0)),
                                ..led(&bones)
                            },
                        );
                        long_enough(&trail, at, &bones);
                    }

                    let mut fastest = [0.0_f64; 2];

                    for step in 0..1200 {
                        let at = shaken(240);

                        trail.goes_on(&hangs, &Led { at, ..led(&bones) });

                        fastest[usize::from(step >= 600)] =
                            fastest[usize::from(step >= 600)].max(trail.fastest());
                    }

                    assert!(fastest[1] <= fastest[0], "{hangs:?} {fastest:?}");

                    if slowed > 0.0 {
                        assert!(trail.fastest() < 0.2, "{hangs:?} {}", trail.fastest());
                    }
                }
            }
        }
    }
}

#[test]
fn what_is_let_go_never_gathers_more_than_it_fell_by() {
    let bones = [Vec3::new(0.0, 0.0, -0.1); 6];

    for hangs in [
        Trails {
            slowed: 0.0,
            drag: 0.0,
            ..STRAP
        },
        Trails {
            stiff: 0.05,
            slowed: 0.0,
            drag: 0.0,
            most: PI,
            ..HAIR
        },
    ] {
        let mut trail = Trail::as_led(&led(&bones));
        let mut highest = f64::MIN;

        for _ in 0..1200 {
            trail.goes_on(&hangs, &led(&bones));

            let moving: f64 = trail
                .speeds
                .iter()
                .map(|speed| speed.length_squared())
                .sum();
            let height: f64 = trail.ends.iter().map(|end| end.y).sum();

            highest = highest.max(moving * 0.5 + 9.81 * height);
        }

        assert!(highest < 0.2, "{highest}");
    }
}

#[test]
fn one_set_elsewhere_at_once_does_not_whip() {
    let bones = [Vec3::new(0.0, -0.08, -0.04); 5];
    let mut trail = Trail::settled(&HAIR, &led(&bones));

    for step in 0..120 {
        let there = if step < 60 {
            DVec3::ZERO
        } else {
            DVec3::new(4000.0, 30.0, -1.5)
        };
        let turned = DQuat::from_rotation_y(if step < 60 { 0.0 } else { 2.5 });
        let turns = bones.map(|bone| turned.as_quat() * bone);

        trail.goes_on(
            &HAIR,
            &Led {
                at: there,
                turned,
                ..led(&turns)
            },
        );

        assert!(trail.fastest() < 1e-3, "{step} {}", trail.fastest());
    }
}

#[test]
fn it_lags_behind_what_sets_off_and_swings_past_as_that_halts() {
    let bones = [Vec3::new(0.0, -0.08, 0.0); 5];
    let mut trail = Trail::settled(&HAIR, &led(&bones));
    let mut at = DVec3::ZERO;

    let mut goes = |trail: &mut Trail, speed: f64, steps: usize| {
        for _ in 0..steps {
            at += DVec3::X * speed * STEP;
            trail.goes_on(&HAIR, &Led { at, ..led(&bones) });
        }

        tip(trail).x - at.x
    };

    goes(&mut trail, 0.0, 1);

    assert!(goes(&mut trail, 5.0, 10) < -0.1);

    goes(&mut trail, 5.0, 240);

    assert!(goes(&mut trail, 0.0, 14) > 0.05);
}

#[test]
fn a_heavy_one_is_blown_less_and_none_that_does_not_catch_the_air() {
    let bones = [Vec3::new(0.0, -0.1, 0.0); 5];
    let blown = |hangs: Trails| {
        let led = Led {
            blowing: blowing(DVec3::X * 9.0),
            ..led(&bones)
        };

        tip(&Trail::settled(&hangs, &led)).x
    };

    let light = blown(Trails {
        stiff: 0.02,
        weighs: 0.05,
        ..HAIR
    });
    let hair = blown(HAIR);
    let heavy = blown(Trails {
        stiff: 2.0,
        weighs: 2.0,
        ..HAIR
    });

    assert!(light > hair && hair > heavy * 3.0, "{light} {hair} {heavy}");
    assert!(hair > 0.1, "{hair}");
    assert!(blown(Trails { drag: 0.0, ..HAIR }).abs() < 1e-6);
}

#[test]
fn it_is_kept_out_of_a_limb_that_comes_at_it() {
    let bones = [Vec3::new(0.0, -0.08, 0.0); 6];
    let limb = |step: usize| {
        let x = -0.4 + 0.003 * step as f64;

        Capsule::standing([DVec3::new(x, -0.3, -0.5), DVec3::new(x, -0.3, 0.5)], 0.08)
    };

    let apart = apart_at_rest(DVec3::ZERO, &bones, &[limb(0)], HAIR.thick);
    let mut trail = Trail::settled(&HAIR, &led(&bones));

    for step in 0..160 {
        let limbs = [limb(step)];

        trail.goes_on(
            &HAIR,
            &Led {
                limbs: &limbs,
                apart: &apart,
                ..led(&bones)
            },
        );

        for end in trail.ends() {
            assert!(limbs[0].depth_of(end) < 1e-3, "{step}");
        }
    }

    assert!(tip(&trail).x > 0.1);
}

#[test]
fn one_that_lies_within_a_limb_as_it_was_made_is_not_pushed_out_of_it() {
    let bones = [Vec3::new(0.0, -0.05, 0.0); 5];
    let limbs = [Capsule::standing([DVec3::Y * -0.02, DVec3::Y * 0.1], 0.12)];

    let apart = apart_at_rest(DVec3::ZERO, &bones, &limbs, HAIR.thick);

    let trail = Trail::settled(
        &HAIR,
        &Led {
            limbs: &limbs,
            apart: &apart,
            ..led(&bones)
        },
    );

    assert!(tip(&trail).distance(DVec3::NEG_Y * 0.25) < 1e-3);
}

#[test]
fn no_joint_bends_further_than_it_may() {
    let bones = [Vec3::new(0.0, 0.0, -0.1); 5];
    let hangs = Trails { most: 0.2, ..STRAP };
    let mut trail = Trail::as_led(&led(&bones));

    for step in 0..300 {
        let led = Led {
            at: DVec3::X * (step as f64 * 0.2 * TAU).sin() * 0.3,
            ..led(&bones)
        };

        trail.goes_on(&hangs, &led);

        let mut was = DQuat::IDENTITY;

        for turned in trail.turns(&bones) {
            let turned = turned.as_dquat();

            assert!((was.inverse() * turned).to_axis_angle().1 < 0.2 + 1e-3);

            was = turned;
        }
    }
}

#[test]
fn as_many_bones_as_there_may_be_go_on() {
    let bones = [Vec3::new(0.0, 0.0, -0.05); MOST_BONES_OF_A_TRAIL];
    let trail = Trail::settled(&STRAP, &led(&bones));

    long_enough(&trail, DVec3::ZERO, &bones);
}

#[test]
fn how_one_trailed_is_taken_up_and_goes_on_as_it_would_have() {
    let bones = [Vec3::new(0.0, -0.08, 0.0); 5];
    let on = |trail: &mut Trail, step: usize| {
        trail.goes_on(
            &HAIR,
            &Led {
                at: DVec3::Z * (step as f64 * 0.1).sin(),
                ..led(&bones)
            },
        );
    };
    let mut trail = Trail::settled(&HAIR, &led(&bones));

    for step in 0..50 {
        on(&mut trail, step);
    }

    let mut again = Trail::goes_on_as(&led(&bones), &trail.trailed()).expect("the same bones");

    for step in 50..100 {
        on(&mut trail, step);
        on(&mut again, step);

        assert!(tip(&trail).distance(tip(&again)) < 1e-4, "{step}");
    }

    assert!(Trail::goes_on_as(&led(&bones[1..]), &trail.trailed()).is_none());
}

#[test]
fn one_taken_up_on_what_already_goes_is_not_jerked() {
    let bones = [Vec3::new(0.0, 0.0, -0.1); 5];
    let a_step = DVec3::new(0.1, 0.0, 0.05);
    let hangs = Trails { drag: 0.0, ..HAIR };

    let mut trail = Trail::settled(&hangs, &led(&bones));

    let began = tip(&trail);

    for step in 1..=60 {
        let at = a_step * f64::from(step);

        trail.goes_on(&hangs, &Led { at, ..led(&bones) });

        assert!((tip(&trail) - at).distance(began) < 4e-3, "{step}");
    }
}

fn crosses(trail: &Trail, height: f64) -> Option<f64> {
    let ends: Vec<DVec3> = iter::once(DVec3::ZERO).chain(trail.ends()).collect();

    ends.windows(2)
        .find(|bone| bone[0].y >= height && bone[1].y < height)
        .map(|bone| {
            let share = (bone[0].y - height) / (bone[0].y - bone[1].y);

            bone[0].lerp(bone[1], share).x
        })
}

#[test]
fn a_limb_pressed_between_two_others_leaves_it_on_the_side_it_hung_and_throws_it_nowhere() {
    const BEGINS: f64 = -0.4;
    const STEPS_HELD: usize = 60;

    let bones = [Vec3::new(0.0, -0.08, 0.0); 6];
    let across =
        |x: f64, y: f64| Capsule::standing([DVec3::new(x, y, -0.5), DVec3::new(x, y, 0.5)], 0.06);
    let limbs = |x: f64| [across(0.1, -0.1), across(0.1, -0.3), across(x, -0.2)];

    let apart = apart_at_rest(DVec3::ZERO, &bones, &limbs(BEGINS), HAIR.thick);

    for deepest in [0.0, 0.04, 0.08] {
        for speed in [0.5, 1.0, 2.0, 4.0] {
            let mut trail = Trail::settled(&HAIR, &led(&bones));

            let steps = ((deepest - BEGINS) / (speed * STEP)).ceil() as usize;
            let comes = (0..=steps).map(|step| (BEGINS + speed * STEP * step as f64).min(deepest));
            let way: Vec<f64> = comes
                .clone()
                .chain(iter::repeat_n(deepest, STEPS_HELD))
                .chain(comes.rev())
                .collect();

            for (step, x) in way.into_iter().enumerate() {
                let limbs = limbs(x);

                trail.goes_on(
                    &HAIR,
                    &Led {
                        limbs: &limbs,
                        apart: &apart,
                        ..led(&bones)
                    },
                );

                let lies = crosses(&trail, -0.2);

                assert!(
                    lies.is_none_or(|lies| lies > x),
                    "{deepest} {speed} {step}: {lies:?} {x}"
                );
                assert!(
                    trail.fastest() < 2.0,
                    "{deepest} {speed} {step}: {}",
                    trail.fastest()
                );
            }

            long_enough(&trail, DVec3::ZERO, &bones);
        }
    }
}

fn walked_into_one_another(are_kept_apart: bool) -> f64 {
    let bones = [Vec3::new(0.0, -0.1, 0.0); 5];
    let rests: Vec<DVec3> = (0..=5)
        .map(|node| DVec3::new(0.0, -0.1 * f64::from(node), 0.0))
        .collect();
    let beside: Vec<DVec3> = rests.iter().map(|node| *node + DVec3::X * 0.5).collect();
    let braid = Trails {
        thick: 0.04,
        ..STRAP
    };

    let [mut one, mut other] = [0.0, 0.5].map(|at| {
        Trail::settled(
            &braid,
            &Led {
                at: DVec3::X * at,
                ..led(&bones)
            },
        )
    });

    for step in 1..=240_u32 {
        let at = (0.5 - f64::from(step) / 240.0).max(0.01);

        one.goes_on(&braid, &led(&bones));
        other.goes_on(
            &braid,
            &Led {
                at: DVec3::X * at,
                ..led(&bones)
            },
        );

        if are_kept_apart {
            kept_apart(
                &mut [
                    Kin {
                        trail: &mut one,
                        hangs: braid,
                        bones: &bones,
                        rests: &rests,
                    },
                    Kin {
                        trail: &mut other,
                        hangs: braid,
                        bones: &bones,
                        rests: &beside,
                    },
                ],
                STEP,
            );
        }
    }

    long_enough(&one, DVec3::ZERO, &bones);
    long_enough(&other, DVec3::X * 0.01, &bones);

    tip(&other).distance(tip(&one))
}

#[test]
fn chains_that_say_so_keep_clear_of_one_another_by_how_thick_both_are() {
    let through = walked_into_one_another(false);
    let apart = walked_into_one_another(true);

    assert!(through < 0.04, "{through}");
    assert!(apart > 0.075, "{apart}");
}

fn fluttered(bones: &[Vec3], hangs: &Trails, wind: DVec3, from: f64) -> Vec<DVec3> {
    let mut trail = Trail::as_led(&led(bones));

    (0..600_u32)
        .map(|step| {
            let blowing = Blowing {
                velocity: wind,
                blown: wind * (f64::from(step) * STEP),
            };

            trail.goes_on(
                hangs,
                &Led {
                    blowing,
                    flutters_from: from,
                    ..led(bones)
                },
            );
            tip(&trail)
        })
        .skip(300)
        .collect()
}

fn swings_aside(tips: &[DVec3]) -> f64 {
    let (least, most) = tips
        .iter()
        .fold((f64::MAX, f64::MIN), |(least, most), tip| {
            (least.min(tip.z), most.max(tip.z))
        });

    most - least
}

#[test]
fn a_ribbon_flaps_in_a_steady_wind_a_braid_barely_moves_and_nothing_does_in_still_air() {
    let bones = [Vec3::new(0.0, -0.15, 0.0); 6];
    let ribbon = Trails {
        weighs: 0.05,
        drag: 3.0,
        ..STRAP
    };
    let braid = Trails {
        stiff: 0.4,
        weighs: 0.8,
        drag: 0.4,
        ..STRAP
    };
    let wind = DVec3::X * 8.0;

    let [flaps, barely] =
        [ribbon, braid].map(|hangs| swings_aside(&fluttered(&bones, &hangs, wind, 0.0)));
    let still = swings_aside(&fluttered(&bones, &ribbon, DVec3::ZERO, 0.0));

    assert!(flaps > 0.1, "{flaps}");
    assert!(barely < flaps * 0.25, "{barely} {flaps}");
    assert!(still < 1e-9, "{still}");
    assert!(fluttered(&bones, &ribbon, wind, 0.0) != fluttered(&bones, &ribbon, wind, 0.4));
}
