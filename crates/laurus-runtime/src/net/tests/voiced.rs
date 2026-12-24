use std::{thread::sleep, time::Duration};

use bevy_ecs::{
    component::{Component, Mutable},
    world::Mut,
};
use laurus_audio::Ears;
use laurus_platform::{Event, Key as Pressed, Press};
use laurus_scene::{Id, Known, Scene, Written};

use super::{A_FRAME, game_of, hosted, joins, placed};
use crate::{
    cutscenes::{AtTheScreen, Cutscene},
    game::{Bound, Game},
    sound::{Sound, Sounds},
    voices::{
        AlsoHeardIn,
        tests::{Folder, a_tone, asked},
    },
    watch::Watcher,
};

const MOST_SECONDS: f64 = 5.0;
const SKIPPED_AT: f64 = 0.7;
const EARS: Ears = Ears {
    at: glam::DVec3::ZERO,
    ahead: glam::Vec3::NEG_Z,
    up: glam::Vec3::Y,
};

struct Listener {
    game: Game,
    sounds: Sounds,
    is_nobody: bool,
}

impl Listener {
    fn of(game: Game, folder: &Folder, language: Option<&'static str>) -> Self {
        let roots = folder.roots();

        let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));
        let mut game = game;

        sounds.is_heard_in(asked(language));
        sounds.bring(&["line.wav".to_owned()].into());
        game.world.insert_resource(asked(language));

        Self {
            game,
            sounds,
            is_nobody: false,
        }
    }

    fn passes(&mut self, frame: Duration) {
        self.game.advance(frame);

        if self.is_nobody {
            self.sounds.counts(&mut self.game.world, frame);
        } else {
            self.sounds
                .hear(&mut self.game.world, None, (&EARS, 1.0), &[], frame);
        }

        self.sounds.wait_for_what_is_being_read();
    }

    fn part_of<T: Component<Mutability = Mutable>>(&mut self, name: &str) -> Option<Mut<'_, T>> {
        let of = self
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(name).expect("an id"))?;

        self.game.world.get_mut::<T>(of)
    }

    fn line(&mut self) -> Option<Mut<'_, Sound>> {
        self.part_of("line")
    }

    fn cutscene(&mut self) -> Option<Mut<'_, Cutscene>> {
        self.part_of("farewell")
    }

    fn taps(&mut self, key: Pressed) {
        for press in [Press::Pressed, Press::Released] {
            self.game
                .world
                .resource_mut::<Bound>()
                .0
                .hear(&Event::Key { key, press });
        }
    }

    fn plays(&mut self) -> bool {
        self.line().is_some_and(|line| line.plays)
    }

    fn others(&self) -> usize {
        self.game
            .world
            .get_resource::<AlsoHeardIn>()
            .map_or(0, |also| also.others.len())
    }
}

const A_FAREWELL: &str = r#"laurus = "scene"
version = 1

[entities.farewell]
cutscene = { plays = false, lasts = 1.2 }

[entities.says]
parent = "farewell"
cue = { begins = 0.2, lasts = 1.0, of = "line" }

[entities.line]
place.at = [0.0, 0.0, -1.0]
sound = { file = "line.wav", plays = false, everywhere = true, group = "voices" }
"#;

fn seconds_rung_on(is_skipped: bool, frames_a_second: u32) -> f64 {
    let folder = three_languages();
    let mut begun = Game::default();

    let scene = Scene::read(A_FAREWELL, begun.registry()).expect("a scene");

    begun.begin(&scene).expect("it begins");

    let mut host = Listener::of(begun, &folder, None);
    let mut client = Listener::of(game_of(Vec::new()), &folder, Some("de"));

    let at = hosted(&mut host.game);

    host.passes(A_FRAME);
    joins(&mut client.game, at);

    let frame = Duration::from_secs(1) / frames_a_second;
    let mut since_it_began = None;
    let mut rung_on = 0.0;

    for _ in 0..(MOST_SECONDS / frame.as_secs_f64()) as u32 {
        host.passes(frame);
        client.passes(frame);
        sleep(Duration::from_millis(1));

        let Some(since) = &mut since_it_began else {
            if client.others() > 0 && client.line().is_some() {
                host.cutscene().expect("a cutscene").plays = true;
                since_it_began = Some(0.0);
            }

            continue;
        };

        let asks_now = is_skipped && *since < SKIPPED_AT;

        *since += frame.as_secs_f64();

        if asks_now && *since >= SKIPPED_AT {
            for listener in [&mut host, &mut client] {
                listener.taps(Pressed::Enter);
            }
        }

        let is_over =
            *since > SKIPPED_AT + 0.3 && client.cutscene().is_some_and(|cutscene| !cutscene.plays);

        if is_over && !client.sounds.speaking(&client.game.world).is_empty() {
            rung_on += frame.as_secs_f64();
        }
    }

    rung_on
}

#[test]
fn a_longer_line_rings_on_at_who_joined_past_the_end_of_a_cutscene_and_not_past_a_skip() {
    for frames_a_second in [30, 60, 144] {
        let said_out = seconds_rung_on(false, frames_a_second);
        let skipped = seconds_rung_on(true, frames_a_second);

        assert!(
            (said_out - 0.6).abs() < 0.2,
            "{said_out} at {frames_a_second}"
        );
        assert!(skipped < 1e-9, "{skipped} at {frames_a_second}");
    }
}

fn a_line_that_waits() -> Vec<(&'static str, Written)> {
    vec![(
        "line",
        placed([0.0, 0.0, -1.0]).with(&Sound {
            file: "line.wav".to_owned(),
            plays: false,
            everywhere: true,
            group: "voices".to_owned(),
            ..Sound::default()
        }),
    )]
}

fn three_languages() -> Folder {
    Folder::holding([
        ("line.wav", a_tone(1.0, 300.0)),
        ("line.de.wav", a_tone(1.6, 300.0)),
        ("line.fr.wav", a_tone(0.5, 300.0)),
    ])
}

fn lasts_for_both(
    [host_in, client_in]: [Option<&'static str>; 2],
    is_served: bool,
    frames_a_second: u32,
) -> [f64; 2] {
    let folder = three_languages();
    let mut host = Listener::of(game_of(a_line_that_waits()), &folder, host_in);
    let mut client = Listener::of(game_of(Vec::new()), &folder, client_in);

    host.is_nobody = is_served;

    if is_served {
        host.game
            .world
            .insert_resource(AtTheScreen { is_nobody: true });
    }

    let at = hosted(&mut host.game);

    host.passes(A_FRAME);
    joins(&mut client.game, at);

    let frame = Duration::from_secs(1) / frames_a_second;
    let mut passed = 0.0;
    let mut has_begun = false;
    let mut lasted = [0.0; 2];

    while passed < MOST_SECONDS {
        host.passes(frame);
        client.passes(frame);
        sleep(Duration::from_millis(1));
        passed += frame.as_secs_f64();

        if !has_begun {
            if host.others() > 0 && client.others() > 0 && client.line().is_some() {
                host.line().expect("a line").plays = true;
                has_begun = true;
            }

            continue;
        }

        let plays = [host.plays(), client.plays()];

        for (lasted, plays) in lasted.iter_mut().zip(plays) {
            if plays {
                *lasted += frame.as_secs_f64();
            }
        }

        if lasted.iter().all(|lasted| *lasted > 0.0) && plays == [false; 2] {
            break;
        }
    }

    lasted
}

#[test]
fn a_line_lasts_as_long_for_whoever_plays_together_though_each_hears_it_in_their_own_language() {
    for frames_a_second in [30, 60, 144] {
        for (heard_in, is_served, seconds) in [
            ([None, Some("de")], false, 1.6),
            ([Some("de"), None], false, 1.6),
            ([Some("fr"), None], false, 1.0),
            ([Some("fr"), Some("fr")], false, 0.5),
            ([Some("en"), Some("fr")], true, 0.5),
        ] {
            let lasted = lasts_for_both(heard_in, is_served, frames_a_second);

            for lasted in lasted {
                assert!(
                    (lasted - seconds).abs() < 0.12,
                    "{lasted} for {seconds} in {heard_in:?} at {frames_a_second}"
                );
            }
        }
    }
}
