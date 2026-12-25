use laurus_scene::Scene;
use laurus_script::{Said, Scripts, Telling, Told};

use super::{
    middle::FAR_OFF,
    played::{Played, entity},
};
use crate::{game::Game, panning::times_it_cut};

const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const CUTS: &str = r#"
fn told(what, with_it) {
    if what == "theirs" { cut_to(find("eyes-2")); }
    if what == "another" { cut_to(find("eyes-1")); }
}
"#;
const TWO_WHO_SEE: &str = r#"
laurus = "scene"
version = 1
flat.falls = false

[entities.someone-1]
place.at = [0.0, 0.0, 0.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
view = {}
pans = {}

[entities.someone-2]
place.at = [3.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
view = {}
pans = {}

[entities.game]
script.file = "game.rhai"
"#;

fn begun() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("game.rhai", CUTS)
        .expect("a script");

    let scene = Scene::read(TWO_WHO_SEE, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn two_who_see(frames: u32) -> Played {
    let mut played = Played::by(begun(), begun(), FAR_OFF).at_frames_a_second(frames);

    played.is_seated();
    played
}

fn is_told(game: &mut Game, what: &str) {
    let to = entity(game, "game").expect("known");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it: Said::Nothing,
    });
}

fn cuts(game: &Game, eyes: &str) -> u32 {
    times_it_cut(&game.world, entity(game, eyes).expect("known"))
}

#[test]
fn a_cut_a_script_asks_for_on_the_host_is_one_for_who_joined_too_and_only_once() {
    for frames in FRAMES_A_SECOND {
        let mut played = two_who_see(frames);

        let before = cuts(&played.guest, "eyes-2");

        is_told(&mut played.host, "theirs");

        assert!(played.until(|played| cuts(&played.guest, "eyes-2") != before));

        played.milliseconds(1500);

        assert_eq!(cuts(&played.guest, "eyes-2"), before + 1, "{frames}");
    }
}

#[test]
fn a_view_who_joined_does_not_look_through_is_not_cut_by_the_host() {
    let mut played = two_who_see(60);

    let before = cuts(&played.guest, "eyes-1");
    let on_the_host = cuts(&played.host, "eyes-1");

    is_told(&mut played.host, "another");
    played.milliseconds(1500);

    assert_eq!(cuts(&played.host, "eyes-1"), on_the_host + 1);
    assert_eq!(cuts(&played.guest, "eyes-1"), before);
}

#[test]
fn a_cut_the_scripts_of_both_ask_for_is_one_cut_for_who_joined_whichever_asked_first() {
    for frames in FRAMES_A_SECOND {
        for guest_leads in [true, false] {
            let mut played = two_who_see(frames);

            let before = cuts(&played.guest, "eyes-2");

            let (first, then) = if guest_leads {
                (&mut played.guest, &mut played.host)
            } else {
                (&mut played.host, &mut played.guest)
            };

            is_told(first, "theirs");

            if guest_leads {
                is_told(then, "theirs");
            } else {
                played.milliseconds(500);
                is_told(&mut played.guest, "theirs");
            }

            played.milliseconds(1500);

            assert_eq!(
                cuts(&played.guest, "eyes-2"),
                before + 1,
                "{frames} {guest_leads}"
            );
        }
    }
}
