use std::time::Duration;

use glam::{Quat, Vec3};
use laurus_platform::Motion;

use super::Steady;

const SAMPLES_A_SECOND: usize = 250;
const EVERY: Duration = Duration::from_millis(4);

struct Made {
    steady: Steady,
    held: Quat,
    drift: Vec3,
    trembles: f32,
    heard: usize,
}

impl Made {
    fn held(held: Quat) -> Self {
        Self {
            steady: Steady::default(),
            held,
            drift: Vec3::ZERO,
            trembles: 0.0,
            heard: 0,
        }
    }

    fn drifting(self, drift: [f32; 3]) -> Self {
        Self {
            drift: Vec3::from(drift),
            ..self
        }
    }

    fn turns(&mut self, in_the_room: Vec3, seconds: f32) -> [f32; 2] {
        let mut all = [0.0; 2];

        for _ in 0..(seconds * SAMPLES_A_SECOND as f32).round() as usize {
            let at = self.heard as f32 / SAMPLES_A_SECOND as f32;
            let trembles =
                Vec3::new((at * 57.0).sin(), (at * 71.0).cos(), (at * 63.0).sin()) * self.trembles;
            let turning = in_the_room + trembles;

            self.heard += 1;
            self.held =
                (Quat::from_scaled_axis(turning.map(f32::to_radians) * EVERY.as_secs_f32())
                    * self.held)
                    .normalize();

            let from_the_pad = self.held.inverse();
            let by = self.steady.turns(&Motion {
                radians_a_second: (from_the_pad * turning + self.drift)
                    .map(f32::to_radians)
                    .to_array(),
                gravity: (from_the_pad * Vec3::NEG_Y).to_array(),
                lasts: EVERY,
            });

            for (all, by) in all.iter_mut().zip(by) {
                *all += by;
            }
        }

        all
    }

    fn rests(&mut self, seconds: f32) -> [f32; 2] {
        self.turns(Vec3::ZERO, seconds)
    }
}

fn is_near(found: [f32; 2], wanted: [f32; 2], within: f32) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() <= within)
}

#[test]
fn a_pad_turned_about_the_room_turns_the_eye_alike_however_it_is_tilted() {
    let to_the_right = Vec3::new(0.0, -90.0, 0.0);
    let on_its_way_to_upright = [0.0, 30.0, 60.0, 80.0];

    for tilted in on_its_way_to_upright {
        for rolled in [-40.0_f32, 0.0, 25.0] {
            let held = Quat::from_rotation_x(f32::to_radians(tilted))
                * Quat::from_rotation_z(rolled.to_radians());
            let mut pad = Made::held(held);

            pad.rests(1.1);

            let turned = pad.turns(to_the_right, 1.0);

            assert!(
                is_near(turned, [90.0, 0.0], 0.5),
                "{turned:?} by a pad tilted {tilted} and rolled {rolled}"
            );
        }
    }
}

#[test]
fn a_pad_raised_raises_the_eye_and_one_rolled_turns_nothing() {
    let mut pad = Made::held(Quat::from_rotation_x(0.4));

    pad.rests(1.1);

    let raised = pad.turns(Vec3::X * 40.0, 0.5);
    let rolled = Made::held(Quat::IDENTITY).turns(Vec3::Z * 40.0, 0.5);

    assert!(is_near(raised, [0.0, -20.0], 0.3), "{raised:?}");
    assert!(is_near(rolled, [0.0, 0.0], 0.3), "{rolled:?}");
}

#[test]
fn a_constant_drift_is_gone_once_the_pad_lay_for_a_second() {
    let mut pad = Made::held(Quat::IDENTITY).drifting([1.5, -4.0, 0.7]);

    pad.trembles = 0.05;

    let until_then = pad.rests(1.1);
    let after = pad.rests(30.0);
    let turned = pad.turns(Vec3::new(0.0, -45.0, 0.0), 2.0);

    assert!(until_then[0].abs() < 5.0, "{until_then:?}");
    assert!(is_near(after, [0.0, 0.0], 0.3), "{after:?}");
    assert!(is_near(turned, [90.0, 0.0], 0.6), "{turned:?}");
}

#[test]
fn a_drift_under_what_is_heard_moves_nothing_before_the_pad_ever_lay() {
    let mut pad = Made::held(Quat::IDENTITY).drifting([0.4, 0.9, 0.3]);

    pad.trembles = 0.8;

    let held = pad.rests(2.5);

    assert!(is_near(held, [0.0, 0.0], 0.4), "{held:?}");
}

#[test]
fn a_slow_turn_on_purpose_is_kept_whole_and_is_no_drift() {
    for degrees_a_second in [0.8, 2.0, 5.0] {
        let mut pad = Made::held(Quat::from_rotation_x(0.5)).drifting([0.3, 0.6, -0.2]);

        pad.trembles = 0.05;
        pad.rests(2.0);
        pad.trembles = 0.8;

        let turned = pad.turns(Vec3::new(0.0, -degrees_a_second, 0.0), 20.0);
        let after = pad.rests(5.0);
        let asked = degrees_a_second * 20.0;

        assert!(
            is_near(turned, [asked, 0.0], 0.05 * asked + 0.5),
            "{turned:?} of {asked}"
        );
        assert!(is_near(after, [0.0, 0.0], 0.6), "{after:?}");
    }
}

#[test]
fn a_drift_that_creeps_while_the_pad_is_held_is_followed() {
    let mut pad = Made::held(Quat::IDENTITY);

    pad.rests(1.1);
    pad.trembles = 0.8;

    for _ in 0..20 {
        pad.drift.y += 0.1;
        pad.rests(6.0);
    }

    let rests = pad.rests(10.0);

    assert!(is_near(rests, [0.0, 0.0], 1.0), "{rests:?}");
}

#[test]
fn a_slow_turn_is_eased_and_nothing_of_it_is_lost_while_a_quick_one_is_not_kept_back() {
    let settled = || {
        let mut pad = Made::held(Quat::IDENTITY);

        pad.rests(1.1);
        pad
    };
    let one_sample = EVERY.as_secs_f32();
    let mut slow = settled();
    let mut quick = settled();

    let slow_at_first = slow.turns(Vec3::Y * -1.5, one_sample);
    let quick_at_first = quick.turns(Vec3::Y * -90.0, one_sample);

    slow.turns(Vec3::Y * -1.5, 1.0 - one_sample);

    let slow_after = slow.rests(0.5);

    assert!(slow_at_first[0] < 0.1 * 1.5 * one_sample);
    assert!((quick_at_first[0] - 90.0 * one_sample).abs() < 1e-3);
    assert!(
        slow_after[0] > 0.05 && slow_after[0] < 0.1,
        "{slow_after:?}"
    );
}

#[test]
fn what_no_pad_can_say_turns_nothing_and_breaks_nothing() {
    let mut steady = Steady::default();

    for wrong in [f32::NAN, f32::INFINITY, f32::MAX] {
        let turned = steady.turns(&Motion {
            radians_a_second: [wrong, 0.0, 0.0],
            gravity: [0.0, wrong, 0.0],
            lasts: Duration::from_secs(9),
        });

        assert!(turned.iter().all(|by| !by.is_nan()), "{turned:?}");
    }

    let mut pad = Made {
        steady,
        ..Made::held(Quat::IDENTITY)
    };

    pad.rests(1.2);

    let turned = pad.turns(Vec3::Y * -30.0, 1.0);

    assert!(is_near(turned, [30.0, 0.0], 0.5), "{turned:?}");
}
