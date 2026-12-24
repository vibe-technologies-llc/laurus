use std::{thread::sleep, time::Duration};

use laurus_audio::Ears;
use laurus_scene::{Id, Known, Written};

use super::{A_FRAME, game_of, hosted, joins, placed};
use crate::{
    cutscenes::AtTheScreen,
    game::Game,
    sound::{Sound, Sounds},
    voices::{
        AlsoHeardIn,
        tests::{Folder, a_tone, asked},
    },
    watch::Watcher,
};

const MOST_SECONDS: f64 = 12.0;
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

    fn line(&mut self) -> Option<bevy_ecs::world::Mut<'_, Sound>> {
        let line = self
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new("line").expect("an id"))?;

        self.game.world.get_mut::<Sound>(line)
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
