use glam::DVec3;
use laurus_physics::{Blow, Striker};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck<'a> {
    pub blow: &'a Blow,
    pub joules: f64,
    pub strikers: &'a [Striker],
    pub went: DVec3,
    pub kilograms: Option<f64>,
    pub breaks_over: f64,
    pub near: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Through {
    pub blow: Blow,
    pub joules: f64,
    pub given_back: f64,
}

pub fn joules_of(striker: &Striker, velocity: DVec3) -> f64 {
    0.5 * striker.kilograms * velocity.length_squared()
}

impl Struck<'_> {
    pub fn goes_through(&self) -> Through {
        let as_it_is = Through {
            blow: *self.blow,
            joules: self.joules,
            given_back: 0.0,
        };

        let kilograms: f64 = self.strikers.iter().map(|one| one.kilograms).sum();
        let brought: DVec3 = self.strikers.iter().map(|one| one.impulse).sum();

        let Some(along) = brought.try_normalize().filter(|_| kilograms > 0.0) else {
            return as_it_is;
        };

        let came_at = self
            .strikers
            .iter()
            .map(|one| one.came_at().dot(along) * one.kilograms)
            .sum::<f64>()
            / kilograms;
        let closing = came_at - self.went.dot(along);

        if closing <= 0.0 {
            return as_it_is;
        }

        let of_the_whole = self.kilograms.map_or(0.0, |kilograms| kilograms.recip());
        let whole = brought.length();
        let share = (whole / self.blow.impulse.length().max(whole)).min(1.0);

        let gives_way_after =
            (self.breaks_over * share).min(closing / (kilograms.recip() + of_the_whole));
        let still_closing = closing - gives_way_after * (kilograms.recip() + of_the_whole);
        let shoves = if self.near > 0.0 {
            still_closing / (kilograms.recip() + self.near.recip())
        } else {
            0.0
        };

        let given_back = ((whole - gives_way_after - shoves) / whole).clamp(0.0, 1.0);
        let held_by_the_ground = if self.kilograms.is_none() {
            along * gives_way_after
        } else {
            DVec3::ZERO
        };

        let got_back: f64 = self
            .strikers
            .iter()
            .map(|one| joules_of(one, goes_on_at(one, given_back)) - joules_of(one, one.velocity))
            .sum();

        Through {
            blow: Blow {
                impulse: self.blow.impulse - brought * given_back - held_by_the_ground,
                ..*self.blow
            },
            joules: (self.joules - got_back).max(0.0),
            given_back,
        }
    }
}

pub fn goes_on_at(striker: &Striker, given_back: f64) -> DVec3 {
    striker.velocity + striker.impulse * (given_back / striker.kilograms)
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;
    use glam::DVec3;
    use laurus_physics::{Blow, Striker};

    use super::{Struck, goes_on_at};

    const NEAR: f64 = 60.0;

    fn thrown_at(speed: f64, bounce: f64, kilograms: f64) -> Striker {
        Striker {
            entity: Entity::from_bits(1),
            kilograms,
            velocity: DVec3::NEG_Z * -bounce * speed,
            impulse: DVec3::NEG_Z * (1.0 + bounce) * speed * kilograms,
        }
    }

    fn joules(kilograms: f64, velocity: DVec3) -> f64 {
        0.5 * kilograms * velocity.length_squared()
    }

    #[test]
    fn what_strikes_loses_what_breaking_took_and_what_the_pieces_were_shoved_by() {
        for bounce in [0.0, 0.4] {
            let ball = thrown_at(15.0, bounce, 150.0);
            let blow = Blow {
                at: DVec3::ZERO,
                impulse: ball.impulse,
            };

            let through = Struck {
                blow: &blow,
                joules: joules(150.0, ball.came_at()) - joules(150.0, ball.velocity),
                strikers: &[ball],
                went: DVec3::ZERO,
                kilograms: None,
                breaks_over: 150.0,
                near: NEAR,
            }
            .goes_through();

            let goes_on = goes_on_at(&ball, through.given_back);
            let pieces = through.blow.impulse / NEAR;

            let left = joules(150.0, goes_on) + joules(NEAR, pieces);

            assert!(
                (goes_on.z - 14.0 * -150.0 / 210.0).abs() < 1e-9,
                "{goes_on}"
            );
            assert!((pieces - goes_on).length() < 1e-9, "{pieces}");
            assert!(left < joules(150.0, ball.came_at()), "{left}");
        }
    }

    #[test]
    fn what_only_just_breaks_a_thing_is_stopped_by_it_and_does_not_bounce() {
        let ball = thrown_at(1.0, 0.5, 100.0);
        let blow = Blow {
            at: DVec3::ZERO,
            impulse: ball.impulse,
        };

        let through = Struck {
            blow: &blow,
            joules: 0.0,
            strikers: &[ball],
            went: DVec3::ZERO,
            kilograms: None,
            breaks_over: 140.0,
            near: NEAR,
        }
        .goes_through();

        assert!(goes_on_at(&ball, through.given_back).length() < 1e-9);
        assert!(through.blow.impulse.length() < 1e-9);
    }

    #[test]
    fn a_loose_thing_and_what_strikes_it_carry_together_what_they_carried() {
        const WEIGHS: f64 = 80.0;

        let ball = thrown_at(12.0, 0.2, 40.0);
        let went = DVec3::X * 2.0;
        let blow = Blow {
            at: DVec3::ZERO,
            impulse: ball.impulse,
        };

        let through = Struck {
            blow: &blow,
            joules: 0.0,
            strikers: &[ball],
            went,
            kilograms: Some(WEIGHS),
            breaks_over: 100.0,
            near: 20.0,
        }
        .goes_through();

        let before = ball.came_at() * 40.0 + went * WEIGHS;
        let after =
            goes_on_at(&ball, through.given_back) * 40.0 + went * WEIGHS + through.blow.impulse;

        assert!((before - after).length() < 1e-9, "{before} {after}");
        assert!(through.given_back > 0.0);
    }

    #[test]
    fn a_blow_nobody_struck_goes_wholly_into_the_pieces() {
        let blow = Blow {
            at: DVec3::ZERO,
            impulse: DVec3::Z * 300.0,
        };

        let through = Struck {
            blow: &blow,
            joules: f64::INFINITY,
            strikers: &[],
            went: DVec3::ZERO,
            kilograms: None,
            breaks_over: 100.0,
            near: NEAR,
        }
        .goes_through();

        assert_eq!(through.blow, blow);
        assert_eq!(through.given_back, 0.0);
        assert_eq!(through.joules, f64::INFINITY);
    }
}
