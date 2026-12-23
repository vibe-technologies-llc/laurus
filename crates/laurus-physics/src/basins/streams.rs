use std::f64::consts::TAU;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec2, Vec3Swizzles as _};
use laurus_core::sea::smoothly;

use super::running::Ran;
use crate::stirs::Stir;

const WIDENS_A_METRE: f64 = 0.2;
const TOO_SLOW_TO_FEEL: f64 = 0.05;
const RUNS_UPRIGHT_FROM: f64 = 0.7;
const FOAMS_FROM: f64 = 1.0;
const FOAMS_WHOLLY_FROM: f64 = 6.0;
const NARROWEST_FOAM: f64 = 0.12;
const GOES_ON_ONCE_LANDED: f64 = 0.3;

impl Ran {
    pub const fn runs_down(&self) -> bool {
        self.toward.y < -RUNS_UPRIGHT_FROM
    }

    pub fn seconds_it_falls(&self, from: f64, gravity: f64) -> f64 {
        let falls = self
            .lands_at
            .map_or(0.0, |lands_at| (from - lands_at).max(0.0));

        (2.0 * falls / gravity).sqrt()
    }

    pub(crate) fn foams(&self, opening: Entity, gravity: f64) -> Option<Stir> {
        let lands_at = self.lands_at?;
        let seconds = self.seconds_it_falls(self.from.y, gravity);
        let falls_at = gravity * seconds;
        let churn = smoothly(
            FOAMS_FROM,
            FOAMS_WHOLLY_FROM,
            self.metres_a_second.hypot(falls_at),
        );
        let onward = self.toward.with_y(0.0);
        let aside = onward.cross(DVec3::Y).normalize_or(DVec3::X);
        let thick = if self.runs_down() {
            self.wide
        } else {
            self.high()
        };
        let half = DVec3::new(self.wide, 0.0, thick * GOES_ON_ONCE_LANDED)
            .max(DVec3::splat(NARROWEST_FOAM));

        (churn > 0.0).then(|| Stir {
            whose: opening.to_bits(),
            at: (self.from + onward * self.metres_a_second * seconds).with_y(lands_at),
            right: aside.xz().as_vec2(),
            half: half.xz().as_vec2() * 0.5,
            carried: Vec2::ZERO,
            draught: 0.0,
            churn: churn as f32,
            is_round: self.runs_down(),
            is_a_piece: true,
        })
    }

    fn high(&self) -> f64 {
        let high = self.highest - self.lowest;

        if high > self.wide * f64::EPSILON {
            high
        } else {
            self.wide
        }
    }

    fn aside_of(&self, from_the_mouth: DVec3) -> [f64; 2] {
        if self.toward.y.abs() > RUNS_UPRIGHT_FROM {
            return [from_the_mouth.x.abs(), from_the_mouth.z.abs()];
        }

        let across = self.toward.cross(DVec3::Y).normalize_or(DVec3::X);
        let falls = self
            .lands_at
            .map_or(0.0, |lands_at| (self.from.y - lands_at).max(0.0));
        let is_in_the_fall = (-falls..0.0).contains(&from_the_mouth.y);

        [
            from_the_mouth.dot(across).abs(),
            if is_in_the_fall {
                0.0
            } else {
                from_the_mouth.y.max(-from_the_mouth.y - falls)
            },
        ]
    }

    pub(crate) fn velocity_at(&self, at: DVec3) -> DVec3 {
        let from_the_mouth = at - self.from;
        let along = from_the_mouth.dot(self.toward);
        let high = self.high();

        if along < 0.0 {
            let square_metres = self.wide * high + TAU * from_the_mouth.length_squared();
            let speed = self.cubic_metres_a_second.abs() / square_metres;
            let into = self.toward * self.wide.min(high) * 0.5 - from_the_mouth;

            return if speed < TOO_SLOW_TO_FEEL {
                DVec3::ZERO
            } else {
                into.normalize_or(self.toward) * speed
            };
        }

        let widened = along * WIDENS_A_METRE;
        let [across, up] = self.aside_of(from_the_mouth);

        if across * 2.0 > self.wide + widened || up * 2.0 > high + widened {
            return DVec3::ZERO;
        }

        let thinned = (self.wide * high / ((self.wide + widened) * (high + widened))).sqrt();
        let speed = self.metres_a_second * thinned;

        if speed < TOO_SLOW_TO_FEEL {
            DVec3::ZERO
        } else {
            self.toward * speed
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::super::running::Ran;

    const DOOR: Ran = Ran {
        cubic_metres_a_second: 2.44,
        metres_a_second: 4.0,
        toward: DVec3::X,
        from: DVec3::new(0.0, 0.5, 0.0),
        wide: 1.0,
        lowest: 0.0,
        highest: 1.0,
        lands_at: Some(0.4),
        basins: [None; 2],
    };

    #[test]
    fn a_stream_is_fastest_where_it_leaves_its_opening_and_slows_and_widens_from_there() {
        let speed = |x: f64, z: f64| DOOR.velocity_at(DVec3::new(x, 0.4, z)).length();

        assert!((speed(0.0, 0.0) - 4.0).abs() < 1e-9);
        assert!((speed(5.0, 0.0) - 2.0).abs() < 1e-9);
        assert_eq!(speed(0.5, 0.7), 0.0);
        assert!(speed(5.0, 0.7) > 1.9);
        assert_eq!(speed(500.0, 0.0), 0.0);
    }

    #[test]
    fn what_is_behind_an_opening_is_drawn_to_it_the_harder_the_nearer_it_is() {
        let drawn = |z: f64| DOOR.velocity_at(DVec3::new(-1.0, 0.5, z));

        assert!(drawn(1.0).z < 0.0 && drawn(1.0).x > 0.0, "{}", drawn(1.0));
        assert!(drawn(0.0).length() > drawn(1.0).length());
        assert!(DOOR.velocity_at(DVec3::new(-9.0, 0.5, 0.0)).length() < 0.05);
    }

    #[test]
    fn a_stream_that_falls_into_a_room_is_felt_where_it_lands() {
        let falls = Ran {
            lands_at: Some(-2.0),
            ..DOOR
        };

        assert!(falls.velocity_at(DVec3::new(1.0, -2.3, 0.0)).x > 2.0);
        assert_eq!(falls.velocity_at(DVec3::new(1.0, -4.0, 0.0)), DVec3::ZERO);
        assert_eq!(DOOR.velocity_at(DVec3::new(1.0, -2.3, 0.0)), DVec3::ZERO);
    }
}
