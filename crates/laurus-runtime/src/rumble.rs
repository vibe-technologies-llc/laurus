use std::time::Duration;

use bevy_ecs::{
    resource::Resource,
    system::{Res, ResMut},
    world::World,
};
use laurus_platform::Rumble;
use laurus_scene::Clock;

const MOST_AT_ONCE: usize = 32;
const NOT_WORTH_TELLING: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug)]
struct Felt {
    rumble: Rumble,
    is_new: bool,
}

#[derive(Debug, Default, Resource)]
pub struct Rumbling {
    felt: Vec<Felt>,
}

#[derive(Debug, Default)]
pub struct Told(Rumble);

fn is_covered_by(one: Rumble, other: Rumble) -> bool {
    one.low <= other.low && one.high <= other.high && one.lasts <= other.lasts
}

impl Rumbling {
    pub fn feels(&mut self, rumble: Rumble) {
        if rumble.is_nothing()
            || self
                .felt
                .iter()
                .any(|felt| is_covered_by(rumble, felt.rumble))
        {
            return;
        }

        self.felt.retain(|felt| !is_covered_by(felt.rumble, rumble));

        if self.felt.len() < MOST_AT_ONCE {
            self.felt.push(Felt {
                rumble,
                is_new: true,
            });
        }
    }

    fn wears_off(&mut self, passed: Duration) {
        for felt in &mut self.felt {
            if felt.is_new {
                felt.is_new = false;
            } else {
                felt.rumble.lasts = felt.rumble.lasts.saturating_sub(passed);
            }
        }

        self.felt.retain(|felt| !felt.rumble.is_nothing());
    }

    pub fn now(&self) -> Rumble {
        let rumbles = || self.felt.iter().map(|felt| felt.rumble);

        let low = rumbles().map(|rumble| rumble.low).fold(0.0, f32::max);
        let high = rumbles().map(|rumble| rumble.high).fold(0.0, f32::max);

        let until_it_changes = rumbles()
            .filter(|rumble| rumble.low == low || rumble.high == high)
            .map(|rumble| rumble.lasts)
            .min();

        until_it_changes.map_or(Rumble::NOTHING, |lasts| Rumble { low, high, lasts })
    }
}

pub fn rumbles_wear_off(clock: Res<'_, Clock>, mut rumbling: ResMut<'_, Rumbling>) {
    if clock.is_paused {
        rumbling.felt.clear();
    } else {
        rumbling.wears_off(clock.passed_outside);
    }
}

pub fn felt_in(world: &World, share: f32) -> Rumble {
    if world.resource::<Clock>().is_paused {
        return Rumble::NOTHING;
    }

    let rumble = world.resource::<Rumbling>().now();

    Rumble {
        low: rumble.low * share,
        high: rumble.high * share,
        lasts: rumble.lasts,
    }
}

impl Told {
    pub fn news(&mut self, now: Rumble, passed: Duration) -> Option<Rumble> {
        let mut last = self.0;

        last.lasts = last.lasts.saturating_sub(passed);

        let is_still = now.is_nothing() && last.is_nothing();
        let is_as_it_was = (now.low, now.high) == (last.low, last.high)
            && now.lasts.abs_diff(last.lasts) < NOT_WORTH_TELLING;

        if is_still || is_as_it_was {
            self.0 = last;

            return None;
        }

        let now = if now.is_nothing() {
            Rumble::NOTHING
        } else {
            now
        };

        self.0 = now;

        Some(now)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_platform::Rumble;
    use laurus_scene::{Clock, Scene};
    use laurus_script::{Faults, Script, Scripts};

    use super::{Rumbling, Told, felt_in};
    use crate::game::Game;

    const A_TENTH: Duration = Duration::from_millis(100);

    fn played(script: &str) -> Game {
        let mut game = Game::default();

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", script)
            .expect("a script");
        game.world.spawn(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });
        game.begin(&Scene::default()).expect("it begins");

        assert!(game.world.resource::<Faults>().0.is_empty());

        game
    }

    fn motors(rumble: Rumble) -> [f32; 2] {
        [rumble.low, rumble.high]
    }

    #[test]
    fn a_script_shakes_the_pad_and_it_wears_off() {
        let mut game = played("fn begins() { rumble(1.0, 0.5, 0.25); rumble(0.25, 0.0, 1); }");

        let whole = felt_in(&game.world, 1.0);
        let turned_down = felt_in(&game.world, 0.5);

        assert_eq!(motors(whole), [1.0, 0.5]);
        assert_eq!(whole.lasts, Duration::from_millis(250));
        assert_eq!(motors(turned_down), [0.5, 0.25]);
        assert!(felt_in(&game.world, 0.0).is_nothing());

        for _ in 0..4 {
            game.advance(A_TENTH);
        }

        assert_eq!(motors(felt_in(&game.world, 1.0)), [0.25, 0.0]);

        for _ in 0..8 {
            game.advance(A_TENTH);
        }

        assert!(felt_in(&game.world, 1.0).is_nothing());
    }

    #[test]
    fn a_game_that_is_paused_shakes_nothing_and_does_not_take_it_up_again() {
        let mut game = played("fn begins() { rumble(1.0, 1.0, 9); }");

        game.world.resource_mut::<Clock>().is_paused = true;

        assert!(felt_in(&game.world, 1.0).is_nothing());

        game.advance(A_TENTH);
        game.world.resource_mut::<Clock>().is_paused = false;
        game.advance(A_TENTH);

        assert!(felt_in(&game.world, 1.0).is_nothing());
    }

    #[test]
    fn what_is_asked_for_every_frame_is_held_once() {
        let mut rumbling = Rumbling::default();

        for _ in 0..1000 {
            rumbling.feels(Rumble::new(0.5, 0.5, 9.0));
            rumbling.wears_off(A_TENTH);
        }

        assert!(rumbling.felt.len() <= 2, "{}", rumbling.felt.len());

        for step in 0..1000 {
            let share = step as f32 / 1000.0;

            rumbling.feels(Rumble::new(share, 1.0 - share, 9.0));
        }

        assert!(rumbling.felt.len() <= super::MOST_AT_ONCE);
    }

    #[test]
    fn a_pad_is_told_only_of_what_changes() {
        let mut told = Told::default();
        let long = Rumble::new(0.5, 0.5, 1.0);

        assert_eq!(told.news(Rumble::NOTHING, A_TENTH), None);
        assert_eq!(told.news(long, A_TENTH), Some(long));

        let worn = Rumble {
            lasts: Duration::from_millis(900),
            ..long
        };

        assert_eq!(told.news(worn, A_TENTH), None);
        assert_eq!(told.news(long, A_TENTH), Some(long));
        assert_eq!(
            told.news(Rumble { high: 0.0, ..long }, A_TENTH)
                .map(|rumble| rumble.high),
            Some(0.0)
        );
        assert_eq!(told.news(Rumble::NOTHING, A_TENTH), Some(Rumble::NOTHING));
        assert_eq!(told.news(Rumble::NOTHING, A_TENTH), None);
    }
}
