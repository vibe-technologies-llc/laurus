use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use bevy_ecs::{
    resource::Resource,
    system::{Res, ResMut},
    world::World,
};
use laurus_input::Player;
use laurus_platform::{Event, Gamepads, PadId, PadState, Press, Rumble};
use laurus_scene::Clock;

use crate::game::Bound;

const MOST_AT_ONCE: usize = 32;
const NOT_WORTH_TELLING: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug)]
struct Felt {
    rumble: Rumble,
    by: Option<Player>,
    is_new: bool,
}

#[derive(Debug, Default, Resource)]
pub struct Rumbling {
    felt: Vec<Felt>,
}

#[derive(Debug, Default)]
struct Told(Rumble);

#[derive(Debug, Default)]
pub struct Shaking {
    states: BTreeMap<PadId, PadState>,
    played_with: BTreeSet<PadId>,
    told: BTreeMap<PadId, Told>,
    told_whoever_plays: Told,
    who_played_then: BTreeSet<PadId>,
}

fn is_covered_by(one: Rumble, other: Rumble) -> bool {
    one.low <= other.low && one.high <= other.high && one.lasts <= other.lasts
}

fn strongest(rumbles: &[Rumble]) -> Rumble {
    let felt = || rumbles.iter().filter(|rumble| !rumble.is_nothing());

    let low = felt().map(|rumble| rumble.low).fold(0.0, f32::max);
    let high = felt().map(|rumble| rumble.high).fold(0.0, f32::max);

    let until_it_changes = felt()
        .filter(|rumble| rumble.low == low || rumble.high == high)
        .map(|rumble| rumble.lasts)
        .min();

    until_it_changes.map_or(Rumble::NOTHING, |lasts| Rumble { low, high, lasts })
}

impl Rumbling {
    pub fn feels(&mut self, rumble: Rumble) {
        self.is_felt(None, rumble);
    }

    pub fn is_felt_by(&mut self, player: Player, rumble: Rumble) {
        self.is_felt(Some(player), rumble);
    }

    fn is_felt(&mut self, by: Option<Player>, rumble: Rumble) {
        let is_covered = self
            .felt
            .iter()
            .any(|felt| felt.by == by && is_covered_by(rumble, felt.rumble));

        if rumble.is_nothing() || is_covered {
            return;
        }

        self.felt
            .retain(|felt| felt.by != by || !is_covered_by(felt.rumble, rumble));

        if self.felt.iter().filter(|felt| felt.by == by).count() < MOST_AT_ONCE {
            self.felt.push(Felt {
                rumble,
                by,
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
        self.felt_by(None)
    }

    fn felt_by(&self, by: Option<Player>) -> Rumble {
        let rumbles: Vec<Rumble> = self
            .felt
            .iter()
            .filter(|felt| felt.by == by)
            .map(|felt| felt.rumble)
            .collect();

        strongest(&rumbles)
    }
}

pub fn rumbles_wear_off(clock: Res<'_, Clock>, mut rumbling: ResMut<'_, Rumbling>) {
    if clock.is_paused {
        rumbling.felt.clear();
    } else {
        rumbling.wears_off(clock.passed_outside);
    }
}

fn turned_down(rumble: Rumble, share: f32) -> Rumble {
    Rumble {
        low: rumble.low * share,
        high: rumble.high * share,
        ..rumble
    }
}

pub fn felt_in(world: &World, share: f32) -> Rumble {
    if world.resource::<Clock>().is_paused {
        return Rumble::NOTHING;
    }

    turned_down(world.resource::<Rumbling>().now(), share)
}

pub fn felt_by_one(world: &World, share: f32, there: &[PadId]) -> BTreeMap<PadId, Rumble> {
    if world.resource::<Clock>().is_paused {
        return BTreeMap::new();
    }

    let rumbling = world.resource::<Rumbling>();
    let controls = &world.resource::<Bound>().0;

    there
        .iter()
        .filter_map(|pad| {
            let rumble = rumbling.felt_by(Some(controls.whose(*pad)?));

            (!rumble.is_nothing()).then(|| (*pad, turned_down(rumble, share)))
        })
        .collect()
}

impl Told {
    fn news(&mut self, now: Rumble, passed: Duration) -> Option<Rumble> {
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

const fn puts_the_pad_down(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            press: Press::Pressed,
            ..
        } | Event::PointerButton {
            press: Press::Pressed,
            ..
        }
    )
}

impl Shaking {
    pub fn hears(&mut self, events: &[Event], whose: impl Fn(PadId) -> Option<Player>) {
        for event in events {
            if puts_the_pad_down(event) {
                self.played_with
                    .retain(|pad| whose(*pad).is_some_and(|player| player != Player::FIRST));
            }

            match event {
                Event::Focused(false) => self.states.clear(),

                Event::PadGone { pad } => {
                    self.states.remove(pad);
                    self.played_with.remove(pad);
                }

                event => {
                    if let Some(pad) = event.struck_on() {
                        self.is_struck(pad, event);
                    }
                }
            }
        }
    }

    fn is_struck(&mut self, pad: PadId, event: &Event) {
        let mut state = self.states.remove(&pad).unwrap_or_default();

        state.hears(event);

        if state.is_played_with() {
            self.played_with.insert(pad);
        }

        if state != PadState::default() {
            self.states.insert(pad, state);
        }
    }

    pub fn shakes(
        &mut self,
        pads: &mut impl Gamepads,
        (of_whoever_plays, of_one): (Rumble, &BTreeMap<PadId, Rumble>),
        passed: Duration,
    ) {
        if let Some(news) = self.told_whoever_plays.news(of_whoever_plays, passed) {
            self.who_played_then = if news.is_nothing() {
                BTreeSet::new()
            } else {
                self.played_with.clone()
            };
        }

        let there = pads.there().to_vec();

        self.told.retain(|pad, _| there.contains(pad));

        for pad in there {
            let as_whoever_plays = self
                .who_played_then
                .contains(&pad)
                .then_some(of_whoever_plays);
            let as_who_it_is = of_one
                .get(&pad)
                .copied()
                .filter(|_| self.played_with.contains(&pad));

            let felt: Vec<Rumble> = as_whoever_plays.into_iter().chain(as_who_it_is).collect();
            let told = self.told.entry(pad).or_default();

            if let Some(news) = told.news(strongest(&felt), passed) {
                pads.rumble(pad, news);
            }
        }
    }

    pub fn lets_go(&mut self, pads: &mut impl Gamepads) {
        self.shakes(pads, (Rumble::NOTHING, &BTreeMap::new()), Duration::ZERO);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_input::Player;
    use laurus_platform::{
        Event, Gamepads, Key, PadButton, PadId, PadLight, Press, Rumble, WiredPad, Wirings,
    };
    use laurus_scene::{Clock, Scene};
    use laurus_script::{Faults, Script, Scripts};

    use super::{Rumbling, Shaking, Told, felt_by_one, felt_in};
    use crate::game::{Bound, Game};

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

    const A: PadId = PadId(1);
    const B: PadId = PadId(2);

    struct Shaken {
        there: Vec<PadId>,
        told: Vec<(PadId, [f32; 2])>,
    }

    impl Gamepads for Shaken {
        fn pump(&mut self, _: bool, _: &mut Vec<Event>) {}

        fn there(&self) -> &[PadId] {
            &self.there
        }

        fn rumble(&mut self, pad: PadId, rumble: Rumble) {
            self.told.push((pad, motors(rumble)));
        }

        fn feel_motion(&mut self, _: bool) {}

        fn light(&mut self, _: PadId, _: Option<PadLight>) {}

        fn wired(&self) -> &[WiredPad] {
            &[]
        }

        fn are_wired_as(&mut self, _: Wirings) {}
    }

    struct Held {
        game: Game,
        pads: Shaken,
        shaking: Shaking,
    }

    impl Held {
        fn playing(script: &str, pads: &[PadId]) -> Self {
            let mut held = Self {
                game: played(script),
                pads: Shaken {
                    there: vec![A, B],
                    told: Vec::new(),
                },
                shaking: Shaking::default(),
            };

            for pad in pads {
                held.hears(
                    &[Press::Pressed, Press::Released].map(|press| Event::PadButton {
                        pad: *pad,
                        button: PadButton::South,
                        press,
                    }),
                );
            }

            held
        }

        fn hears(&mut self, events: &[Event]) {
            let controls = &mut self.game.world.resource_mut::<Bound>().0;

            self.shaking.hears(events, |pad| controls.whose(pad));

            for event in events {
                controls.hear(event);
            }

            self.game.advance(A_TENTH);
        }

        fn strikes_a_key(&mut self) {
            self.hears(&[Event::Key {
                key: Key::KeyW,
                press: Press::Pressed,
            }]);
        }

        fn shaken(&mut self) -> Vec<(PadId, [f32; 2])> {
            let world = &self.game.world;
            let of_whoever_plays = felt_in(world, 1.0);
            let of_one = felt_by_one(world, 1.0, &self.pads.there);

            self.shaking
                .shakes(&mut self.pads, (of_whoever_plays, &of_one), A_TENTH);

            std::mem::take(&mut self.pads.told)
        }

        fn feels(&mut self, by: Option<Player>, rumble: Rumble) {
            let mut rumbling = self.game.world.resource_mut::<Rumbling>();

            match by {
                Some(player) => rumbling.is_felt_by(player, rumble),
                None => rumbling.feels(rumble),
            }
        }
    }

    #[test]
    fn a_rumble_for_nobody_by_name_goes_to_the_pads_played_with_since_a_key_was_struck() {
        let mut held = Held::playing("", &[A, B]);

        held.strikes_a_key();
        held.hears(&[Event::PadButton {
            pad: B,
            button: PadButton::South,
            press: Press::Pressed,
        }]);
        held.feels(None, Rumble::new(1.0, 0.5, 9.0));

        assert_eq!(held.shaken(), [(B, [1.0, 0.5])]);

        held.shaking.lets_go(&mut held.pads);

        assert_eq!(held.pads.told, [(B, [0.0, 0.0])]);
    }

    #[test]
    fn a_rumble_for_one_player_shakes_their_pad_alone_and_adds_to_what_everybody_feels() {
        let mut held = Held::playing("fn begins() { asks_for_players(2); }", &[A, B]);
        let two = Player::numbered(2);

        held.feels(two, Rumble::new(1.0, 0.0, 9.0));

        assert_eq!(held.shaken(), [(B, [1.0, 0.0])]);

        held.feels(None, Rumble::new(0.5, 0.5, 9.0));

        assert_eq!(held.shaken(), [(A, [0.5, 0.5]), (B, [1.0, 0.5])]);
    }

    #[test]
    fn a_key_puts_down_the_first_players_pad_and_nobody_elses() {
        let mut held = Held::playing("fn begins() { asks_for_players(2); }", &[A, B]);

        held.strikes_a_key();
        held.feels(Some(Player::FIRST), Rumble::new(1.0, 1.0, 9.0));
        held.feels(Player::numbered(2), Rumble::new(0.0, 1.0, 9.0));

        assert_eq!(held.shaken(), [(B, [0.0, 1.0])]);
    }

    #[test]
    fn whoever_plays_alone_is_the_first_player_with_every_pad_they_play_with() {
        let mut held = Held::playing(
            "fn begins() { rumble(1, 0, 9, 1); rumble(0, 1, 9, 2); }",
            &[A],
        );

        assert_eq!(held.shaken(), [(A, [1.0, 0.0])]);
    }
}
