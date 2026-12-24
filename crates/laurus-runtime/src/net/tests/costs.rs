use std::path::{Path, PathBuf};

use laurus_net::Conditions;
use laurus_platform::{Key as Pressed, Press};

use super::{
    middle::{FAIR, FOUL},
    played::{Played, presses, someone},
    seeds::seed,
};
use crate::{
    game::Game, net::Net, prefabs::PrefabFiles, project::Opened, roots::Roots, scenario::Scenario,
    stage::Folders,
};

const WITH_MUCH_GOING_ON: [&str; 8] = [
    "breaking", "cove", "crowd", "drive", "rubble", "smash", "wreck", "yard",
];
const WHERE_WHO_JOINS_STANDS: [f64; 3] = [0.0, 2.0, 6.0];
const SECONDS_LOOKED_AT: u64 = 10;

fn of_the_repository(name: &str, who_joins_plays: bool) -> Game {
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let path = scenes.join(name).with_extension("toml");
    let nowhere = || PathBuf::from("nowhere");

    let folders = Folders {
        sources: scenes,
        library: nowhere(),
        settings: nowhere(),
        saves: nowhere(),
        upscalers: nowhere(),
        packs: nowhere(),
    };
    let game = Game::default();

    let roots = Roots::of(&path, Opened::around(&path).as_ref(), &folders.sources);
    let mut prefabs = PrefabFiles::within(roots);

    let mut scene = prefabs
        .opened(&path, game.registry())
        .expect("a scene of the repository");

    if who_joins_plays {
        scene.entities.extend(someone(2, WHERE_WHO_JOINS_STANDS));
    }

    Scenario::of_what_is_edited(&path, &scene, &prefabs, &folders, game)
        .expect("it begins")
        .game
}

fn told_at_first_and_a_second(name: &str, plays: bool, network: Conditions) -> [u64; 2] {
    let mut played = Played::by(
        of_the_repository(name, plays),
        of_the_repository(name, plays),
        network,
    );

    assert!(played.until(|played| played.guest.world.resource::<Net>().is_told_the_world()));

    let first = played.middle.bytes_from_the_host;

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);
    played.milliseconds(SECONDS_LOOKED_AT * 1000);

    let since = played.middle.bytes_from_the_host - first;

    [first as u64, since as u64 / SECONDS_LOOKED_AT]
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_who_joined_is_told_of_the_scenes_with_much_going_on() {
    for name in WITH_MUCH_GOING_ON {
        for (plays, does) in [(true, "plays"), (false, "watches")] {
            for (network, kind) in [(FAIR, "fair"), (FOUL, "foul")] {
                let [first, a_second] = told_at_first_and_a_second(name, plays, network);

                eprintln!(
                    "{name}, who joined {does}, {kind} by the seed {}: {first} bytes at first, {a_second} a second",
                    seed()
                );
            }
        }
    }
}
