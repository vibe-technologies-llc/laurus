use std::{sync::Arc, time::Instant};

use glam::{DAffine3, DQuat, DVec3, Vec3};

use super::{Around, Blowing, Capsule, Cloth, Holds, Hung, weave::tests::sheet};

const STEP: f64 = 1.0 / 60.0;
const HIGH: DVec3 = DVec3::new(400.0, 10.0, -2000.0);

fn flag(across: u32, down: u32) -> Hung {
    hung_at(across, down, &DAffine3::from_translation(HIGH), |across| {
        [Vec3::splat(-0.01), Vec3::new(0.01, across, 0.01)]
    })
}

fn hung_at(across: u32, down: u32, stands: &DAffine3, held: impl Fn(f32) -> [Vec3; 2]) -> Hung {
    let [least, most] = held(0.01);

    let holds = Holds {
        least: least.with_y(-(down as f32)),
        most,
        into_the_holder: DAffine3::IDENTITY,
    };

    Hung::new(
        Arc::new(sheet(across, down, 0.05)),
        Cloth::default().wears(1.0),
        stands,
        &[holds],
        &[*stands],
    )
}

fn stretched(hung: &Hung) -> f32 {
    let threads = hung.weave.threads.iter();

    threads
        .map(|thread| {
            let [one, other] = thread.between.map(|corner| hung.at[corner as usize]);

            one.distance(other) / thread.length
        })
        .fold(0.0, f32::max)
}

fn air(speed: f64) -> Blowing {
    Blowing {
        velocity: DVec3::new(speed, 0.0, 0.0),
        blown: DVec3::ZERO,
    }
}

fn blown(hung: &mut Hung, holder: &DAffine3, blowing: Blowing) {
    hung.goes_on(&Around {
        seconds: STEP,
        holders: &[*holder],
        limbs: &[],
        nearby: &[],
        blowing,
    });
}

#[test]
fn a_flag_in_any_wind_keeps_its_size_and_never_gathers_more_than_the_wind_gives() {
    for speed in [0.0, 3.0, 12.0, 45.0, 100.0] {
        let mut hung = flag(30, 20);
        let mut blowing = air(speed);

        let kilograms: f64 = hung
            .lightness
            .iter()
            .filter(|light| **light > 0.0)
            .map(|light| 1.0 / f64::from(*light))
            .sum();
        let highest = kilograms * (0.5 * (speed * 1.6).powi(2) + 9.81 * (HIGH.y + 1.5));

        for _ in 0..60 * 12 {
            blowing = blowing.goes_on(STEP);
            blown(&mut hung, &DAffine3::from_translation(HIGH), blowing);

            assert!(hung.at.iter().all(|at| at.length() < 3.0), "{speed}");
            assert!(hung.energy() <= highest, "{speed}: {}", hung.energy());
        }

        let longest = if speed <= 12.0 { 1.1 } else { 1.4 };

        assert!(stretched(&hung) < longest, "{speed}: {}", stretched(&hung));

        let mean = hung.at.iter().sum::<Vec3>() / hung.at.len() as f32;

        assert!(speed < 10.0 || mean.x > 0.5, "{speed}: {mean}");
    }
}

#[test]
fn a_cloth_that_hangs_in_still_air_loses_what_it_had_and_rests() {
    let mut hung = flag(16, 12);
    let holder = DAffine3::from_translation(HIGH);
    let mut most = f64::INFINITY;

    for second in 0..40 {
        for _ in 0..60 {
            blown(&mut hung, &holder, Blowing::default());
        }

        let energy = hung.energy();

        assert!(energy <= most * 1.001, "{second}: {energy} after {most}");

        most = most.min(energy);
    }

    assert!(hung.is_at_rest(), "{}", hung.fastest());

    let lies = hung.how_it_hangs();

    blown(&mut hung, &holder, Blowing::default());

    assert_eq!(hung.how_it_hangs(), lies);

    let moved = DAffine3::from_translation(HIGH + DVec3::X * 0.1);

    blown(&mut hung, &moved, Blowing::default());

    assert_ne!(hung.how_it_hangs(), lies);
}

#[test]
fn no_corner_is_lost_however_the_holder_is_shaken_and_however_long_a_step_is() {
    let mut chance = 0x9e37_79b9_7f4a_7c15_u64;

    let mut dice = || {
        chance ^= chance << 13;
        chance ^= chance >> 7;
        chance ^= chance << 17;

        (chance >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0
    };
    let mut hung = flag(12, 12);
    let mut at = HIGH;

    for step in 0..2000 {
        let leaps = if step % 97 == 0 { 5000.0 } else { 0.4 };

        at += DVec3::new(dice(), dice(), dice()) * leaps;

        let turned = DQuat::from_euler(glam::EulerRot::YXZ, dice() * 3.0, dice(), dice());
        let holder = DAffine3::from_rotation_translation(turned, at);
        let limb = Capsule::standing([at, at + DVec3::new(dice(), dice(), dice())], 0.3);

        hung.goes_on(&Around {
            seconds: STEP * (1.1 + dice()),
            holders: &[holder],
            limbs: &[limb],
            nearby: &[],
            blowing: air(dice() * 100.0),
        });

        let [least, most] = hung.reach();

        assert!(
            least.distance(at) < 4.0 && most.distance(at) < 4.0,
            "{step}"
        );
        assert!(hung.speeds.iter().all(|speed| speed.is_finite()));
    }
}

#[test]
fn what_is_pinned_is_shown_where_its_holder_is_now_and_the_rest_comes_along() {
    let mut hung = flag(10, 6);
    let holder = |at: f64| {
        DAffine3::from_rotation_translation(
            DQuat::from_rotation_y(at * 0.4),
            HIGH + DVec3::X * at * 0.05,
        )
    };

    for step in 0..60 {
        blown(&mut hung, &holder(f64::from(step)), air(4.0));
    }

    let now = holder(60.5);
    let shown = hung.shown(0.5, &[now], &[], HIGH);

    for pin in &hung.pins {
        let is = shown[pin.corner as usize].as_dvec3() + HIGH;

        assert!(is.distance(now.transform_point3(pin.within)) < 1e-4);
    }

    for thread in &hung.weave.threads {
        let [one, other] = thread.between.map(|corner| shown[corner as usize]);

        assert!(one.distance(other) < thread.length * 1.2);
    }
}

#[test]
fn what_is_bent_puts_every_corner_where_its_cloth_is_and_turns_what_it_faces() {
    let turned = DAffine3::from_rotation_translation(DQuat::from_rotation_y(0.7), HIGH);
    let hung = hung_at(6, 4, &turned, |across| {
        [Vec3::splat(-0.01), Vec3::splat(across)]
    });

    let shown = hung.shown(1.0, &[turned], &[], HIGH);
    let bent = hung.bent_to(&shown);

    for (corner, rows) in bent.iter().enumerate() {
        let rests = hung.weave.rest[corner];
        let moved = Vec3::from(rows.map(|[x, y, z, at]| Vec3::new(x, y, z).dot(rests) + at));
        let faces =
            Vec3::from(rows.map(|[x, y, z, _]| Vec3::new(x, y, z).dot(hung.weave.facing[corner])));

        assert!(moved.distance(shown[corner]) < 1e-4);
        assert!(
            faces.distance(turned.transform_vector3(DVec3::Z).as_vec3()) < 1e-3,
            "{faces}"
        );
    }
}

#[test]
fn a_cloth_over_a_limb_that_swings_stays_out_of_it() {
    let holder = DAffine3::from_translation(HIGH);
    let mut hung = flag(24, 24);
    let mut before = Capsule::standing([HIGH, HIGH], 0.08);
    let mut deepest = 0.0_f64;

    for step in 0..60 * 10 {
        let swings = (f64::from(step) * 0.12).sin();
        let foot = HIGH + DVec3::new(0.6 + swings * 0.5, -1.2, swings * 0.8);
        let limb =
            Capsule::standing([HIGH + DVec3::new(0.6, 0.1, -0.12), foot], 0.08).since(&before);

        before = limb;
        hung.goes_on(&Around {
            seconds: STEP,
            holders: &[holder],
            limbs: &[limb],
            nearby: &[],
            blowing: air(3.0),
        });

        if step > 0 {
            for (at, lightness) in hung.at.iter().zip(&hung.lightness) {
                if *lightness > 0.0 {
                    deepest = deepest.max(limb.depth_of(hung.origin + at.as_dvec3()));
                }
            }
        }
    }

    assert!(deepest < 0.005, "{deepest}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_step_of_a_cloth_costs_by_the_corner() {
    for (across, down) in [(16, 10), (32, 20), (64, 40), (100, 80)] {
        let mut hung = flag(across, down);
        let holder = DAffine3::from_translation(HIGH);
        let limbs = [Capsule::standing([HIGH, HIGH - DVec3::Y], 0.1); 12];

        for (what, limbs) in [("alone", &limbs[..0]), ("over twelve limbs", &limbs[..])] {
            let start = Instant::now();

            for _ in 0..300 {
                hung.goes_on(&Around {
                    seconds: STEP,
                    holders: &[holder],
                    limbs,
                    nearby: &[],
                    blowing: air(6.0),
                });
            }

            let corners = hung.at.len() as f64;
            let nanoseconds = start.elapsed().as_secs_f64() * 1e9 / 300.0;

            println!(
                "{corners} corners {what}: {:.1} us a step, {:.0} ns a corner",
                nanoseconds / 1e3,
                nanoseconds / corners
            );
        }
    }
}
