use std::{fs, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With};
use laurus_interface::Words;
use laurus_scene::{Id, Lamp, MadeFrom, Name};
use laurus_script::{Said, Telling, Told, script_keeps_the};

use super::{
    Scratch,
    middle::Weather,
    played::{Played, entity, place},
};
use crate::{game::Game, scenario::Scenario};

const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const LONGER_THAN_THE_HOST_IS_GIVEN: u64 = 1500;
const A_HALL: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.someone-1]
place = {}
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [3.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.chest]
name = "the chest"
place.at = [0.0, 0.5, -4.0]
sprite.columns = 4
flipbook = { clips = "waves 0-3 6", clip = "waves" }

[entities.lid]
parent = "chest"
place.at = [0.0, 0.4, 0.0]
sprite.columns = 4
flipbook = { clips = "waves 0-3 6", clip = "waves" }

[entities.clasp]
parent = "lid"
place.at = [0.0, 0.1, 0.2]
lamp.lumens = 3.0

[entities.shelf]
place.at = [2.0, 1.5, -4.0]

[entities.cup]
parent = "shelf"
place.at = [0.3, 0.0, 0.0]
sprite.columns = 4
flipbook = { clips = "waves 0-3 6", clip = "waves" }

[entities.score]
words.says = "none"

[entities.keeper]
script.file = "keeps.rhai"
"#;
const A_LANTERN: &str = r#"
laurus = "scene"
version = 1

[entities.glass]
place.at = [0.0, 0.2, 0.0]
lamp.lumens = 40.0
"#;
const A_LABEL: &str = r#"
laurus = "scene"
version = 1

[entities.line]
words.says = "a line"
"#;
const KEEPS: &str = r##"
let lantern = ();
let id = "";

fn told(what, with_it) {
    if what == "take away" && find("chest") != () { remove(find("chest")); }
    if what == "bring" { lantern = bring("lantern.toml", vec(0, 2, -4)); }
    if what == "bring one more" { bring("lantern.toml", vec(9, 2, 9)); }
    if what == "bring three" { for x in 0..3 { bring("lantern.toml", vec(x * 2, 2, -4)); } }
    if what == "bring one hung from" { bring("lantern.toml", find("shelf")); }
    if what == "label" { bring("label.toml", vec(0, 0, 0)); }
    if what == "clear the score" { remove(find("score")); }

    if what == "hang" {
        let cup = find("cup");

        cup.parent = find("chest");
        cup.place.at = vec(0, 1, 0);
    }

    if what == "hang from its own" {
        let cup = find("cup");

        cup.parent = bring("lantern.toml", vec(0, 2, -4));
    }

    if what == "hang the shelf from the cup" {
        let cup = find("cup");
        let shelf = find("shelf");

        cup.parent = ();
        shelf.parent = cup;
    }

    if what == "take off the clasp" {
        let clasp = find("clasp");

        clasp.parent = ();
    }

    if what == "hang the lid from its clasp" {
        let lid = find("lid");

        lid.parent = find("clasp");
    }

    if what == "hang the chest from the cup" {
        let chest = find("chest");

        chest.parent = find("cup");
    }

    if what == "let go" {
        let cup = find("cup");

        cup.parent = ();
    }

    if what == "bring for a moment" {
        let brief = bring("lantern.toml", vec(0, 2, -4));

        brief.goes_after(0.05);
    }

    if what == "make" {
        let mine = make("mine");

        mine.place.at = vec(1, 1, 1);
    }

    if what == "name" {
        let chest = find("chest");

        chest.name = "mine";
    }
}

fn each_frame(seconds) {
    if lantern != () && exists(lantern) { id = lantern.id; }
}
"##;

fn a_hall(at: &Scratch) -> Game {
    for (file, text) in [
        ("hall.toml", A_HALL),
        ("lantern.toml", A_LANTERN),
        ("label.toml", A_LABEL),
        ("keeps.rhai", KEEPS),
    ] {
        fs::write(at.0.join(file), text).expect("a file");
    }

    Scenario::open(&at.0.join("hall.toml"), &at.folders(), Game::default())
        .expect("a scene")
        .game
}

fn a_hall_played(name: &str, weather: Weather, frames: u32) -> ([Scratch; 2], Played) {
    let folders = ["here", "there"].map(|side| Scratch::new(&format!("{name}-{side}-{frames}")));
    let [host, guest] = folders.each_ref().map(a_hall);

    let mut played = Played::by(host, guest, weather).at_frames_a_second(frames);

    played.is_seated();
    (folders, played)
}

fn is_told(game: &mut Game, what: &str) {
    let to = entity(game, "keeper").expect("known");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it: Said::Nothing,
    });
}

fn hangs_from(game: &Game, text: &str) -> Option<Entity> {
    let entity = entity(game, text).expect("known");

    game.world.get::<ChildOf>(entity).map(ChildOf::parent)
}

fn called(game: &Game, text: &str) -> Option<String> {
    let entity = entity(game, text).expect("known");

    game.world.get::<Name>(entity).map(|name| name.0.clone())
}

fn brought(game: &mut Game, file: &str) -> Vec<(Entity, String)> {
    let mut brought = game.world.query::<(Entity, &Id, &MadeFrom)>();

    let mut brought: Vec<_> = brought
        .iter(&game.world)
        .filter(|(_, _, from)| from.0 == file)
        .map(|(entity, id, _)| (entity, id.to_string()))
        .collect();

    brought.sort_by(|(_, one), (_, other)| one.cmp(other));
    brought
}

fn lanterns(game: &mut Game) -> Vec<(Entity, String)> {
    brought(game, "lantern.toml")
}

fn ids(game: &mut Game) -> Vec<String> {
    lanterns(game).into_iter().map(|(_, id)| id).collect()
}

fn lights(game: &mut Game) -> usize {
    let mut lights = game.world.query_filtered::<(), With<Lamp>>();

    lights.iter(&game.world).count()
}

#[test]
fn what_a_script_of_who_joined_takes_away_alone_comes_back_with_all_below_it() {
    for frames in FRAMES_A_SECOND {
        let (_folders, mut played) = a_hall_played("taken-away", Weather::FAR_OFF, frames);

        is_told(&mut played.guest, "take away");
        played.milliseconds(700);

        for text in ["chest", "lid", "clasp"] {
            assert_eq!(entity(&played.guest, text), None, "{text} at {frames}");
            assert!(entity(&played.host, text).is_some(), "{text} at {frames}");
        }

        played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN - 700);

        for text in ["chest", "lid", "clasp"] {
            assert_eq!(place(&played.guest, text), place(&played.host, text));
        }

        assert_eq!(called(&played.guest, "chest").as_deref(), Some("the chest"));
        assert_eq!(hangs_from(&played.guest, "chest"), None);

        for (below, above) in [("lid", "chest"), ("clasp", "lid")] {
            assert_eq!(
                hangs_from(&played.guest, below),
                entity(&played.guest, above),
                "{below} at {frames}"
            );
        }

        assert_eq!(lights(&mut played.guest), 1);
    }
}

#[test]
fn what_a_script_of_who_joined_makes_alone_goes_and_the_host_never_hears_of_it() {
    for frames in FRAMES_A_SECOND {
        let (_folders, mut played) = a_hall_played("made", Weather::FAR_OFF, frames);

        for what in ["make", "bring", "bring one hung from"] {
            is_told(&mut played.guest, what);
        }

        played.milliseconds(700);

        assert!(entity(&played.guest, "mine").is_some());
        assert_eq!(lanterns(&mut played.guest).len(), 2);

        played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN - 700);

        for game in [&mut played.guest, &mut played.host] {
            assert_eq!(entity(game, "mine"), None);
            assert_eq!(lanterns(game).len(), 0);
            assert_eq!(lights(game), 1);
        }
    }
}

#[test]
fn what_a_script_of_who_joined_hangs_elsewhere_or_names_alone_goes_back_to_what_the_host_has() {
    let hung_at_every_rate = FRAMES_A_SECOND.map(|frames| ("hang", frames));
    let hung_otherwise = [("hang from its own", 30), ("let go", 60)];

    for (what, frames) in hung_at_every_rate.into_iter().chain(hung_otherwise) {
        let (_folders, mut played) = a_hall_played("hung", Weather::FAR_OFF, frames);

        is_told(&mut played.guest, what);
        is_told(&mut played.guest, "name");
        played.milliseconds(700);

        let shelf = entity(&played.guest, "shelf");

        assert_ne!(hangs_from(&played.guest, "cup"), shelf, "{what}");
        assert_eq!(called(&played.guest, "chest").as_deref(), Some("mine"));

        if what == "hang" {
            assert_eq!(place(&played.guest, "cup").to_array(), [0.0, 1.0, 0.0]);
        }

        played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN - 700);

        assert_eq!(hangs_from(&played.guest, "cup"), shelf, "{what}");
        assert_eq!(place(&played.guest, "cup"), place(&played.host, "cup"));
        assert_eq!(called(&played.guest, "chest").as_deref(), Some("the chest"));
        assert_eq!(
            hangs_from(&played.host, "cup"),
            entity(&played.host, "shelf")
        );
    }
}

#[derive(Clone, Copy, Debug)]
enum First {
    WhoJoined,
    TheHost,
}

fn both_are_told(
    played: &mut Played,
    what: &[&str],
    first: First,
    mut holds: impl FnMut(&mut Game, bool),
) {
    let [apart, after] = [250, 1500];
    let ends = |played: &Played, milliseconds: u64| {
        played.middle.now() + Duration::from_millis(milliseconds)
    };

    for what in what {
        match first {
            First::WhoJoined => is_told(&mut played.guest, what),
            First::TheHost => is_told(&mut played.host, what),
        }
    }

    let until = ends(played, apart);

    while played.middle.now() < until {
        played.frame();
        holds(&mut played.guest, matches!(first, First::WhoJoined));
    }

    for what in what {
        match first {
            First::WhoJoined => is_told(&mut played.host, what),
            First::TheHost => is_told(&mut played.guest, what),
        }
    }

    let until = ends(played, after);

    while played.middle.now() < until {
        played.frame();
        holds(&mut played.guest, true);
    }
}

#[test]
fn what_scripts_of_both_take_away_hang_elsewhere_or_name_stays_so_without_a_flicker() {
    for frames in FRAMES_A_SECOND {
        for first in [First::WhoJoined, First::TheHost] {
            let (_folders, mut played) = a_hall_played("both", Weather::FAR_OFF, frames);

            let shelf = entity(&played.guest, "shelf");
            let chest = entity(&played.guest, "chest");

            let hangs = |game: &mut Game| hangs_from(game, "cup") == chest;
            let is_named = |game: &mut Game| called(game, "chest").as_deref() == Some("mine");
            let is_let_go = |game: &mut Game| hangs_from(game, "cup").is_none();
            let is_gone = |game: &mut Game| entity(game, "chest").is_none();

            for (what, holds) in [
                (
                    ["hang", "name"],
                    [&hangs, &is_named] as [&dyn Fn(&mut Game) -> bool; 2],
                ),
                (["let go", "take away"], [&is_let_go, &is_gone]),
            ] {
                let mut has_come_to = [false; 2];

                both_are_told(&mut played, &what, first, |guest, is_done_here| {
                    let holds = holds.map(|holds| holds(guest));

                    for (has_come, holds) in has_come_to.iter_mut().zip(holds) {
                        *has_come |= is_done_here || holds;
                    }

                    assert_eq!(holds, has_come_to, "{what:?} {first:?} at {frames}");
                });
            }

            assert_eq!(entity(&played.guest, "shelf"), shelf);
            assert_eq!(place(&played.guest, "cup"), place(&played.host, "cup"));
        }
    }
}

#[test]
fn what_scripts_of_both_bring_is_one_thing_from_first_to_last_though_each_counts_its_own() {
    for frames in FRAMES_A_SECOND {
        for first in [First::WhoJoined, First::TheHost] {
            let (_folders, mut played) = a_hall_played("brought", Weather::FAR_OFF, frames);

            is_told(&mut played.guest, "bring one more");
            played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN);

            let mut seen = 0;
            let mut last = None;

            both_are_told(&mut played, &["bring"], first, |guest, is_done_here| {
                let lanterns = lanterns(guest);

                assert!(
                    lanterns.len() == 1 || !is_done_here && seen == 0,
                    "{lanterns:?} {first:?} at {frames}"
                );
                assert_eq!(lights(guest), 1 + lanterns.len());

                seen = lanterns.len();
                last = lanterns.first().map(|(entity, _)| *entity);
            });

            let [here, there] = [&mut played.guest, &mut played.host].map(lanterns);

            assert_eq!(here[0].1, there[0].1);
            assert_eq!(Some(here[0].0), last);
            assert_eq!(
                script_keeps_the(
                    &played.guest.world,
                    entity(&played.guest, "keeper").expect("known"),
                    "id"
                ),
                Some(Said::Text(there[0].1.clone()))
            );
        }
    }
}

#[test]
fn each_of_several_brought_on_both_is_the_one_that_stands_where_it_does() {
    for first in [First::WhoJoined, First::TheHost] {
        let (_folders, mut played) = a_hall_played("three", Weather::FOUL, 60);

        is_told(&mut played.guest, "bring one more");
        played.milliseconds(300);

        both_are_told(&mut played, &["bring three"], first, |guest, _| {
            assert!(lanterns(guest).len() <= 4);
        });

        let there = ids(&mut played.host);

        assert_eq!(ids(&mut played.guest), there, "{first:?}");
        assert_eq!(there.len(), 3);

        for text in there {
            assert_eq!(place(&played.guest, &text), place(&played.host, &text));
            assert_eq!(
                hangs_from(&played.guest, &format!("{text}/glass")),
                entity(&played.guest, &text)
            );
        }
    }
}

#[test]
fn what_is_brought_for_a_moment_on_both_is_not_seen_a_second_time_when_the_host_tells_of_it() {
    for frames in FRAMES_A_SECOND {
        let (_folders, mut played) = a_hall_played("a-moment", Weather::FAR_OFF, frames);

        let mut comings = 0;
        let mut was = 0;

        both_are_told(
            &mut played,
            &["bring for a moment"],
            First::WhoJoined,
            |guest, _| {
                let is = lanterns(guest).len();

                comings += usize::from(is > was);
                was = is;
            },
        );

        assert_eq!((comings, was), (1, 0), "at {frames}");
    }
}

#[test]
fn what_both_hang_from_one_another_never_hangs_from_itself_and_ends_as_the_host_has_it() {
    let (_folders, mut played) = a_hall_played("round", Weather::FAR_OFF, 60);

    for [there, here] in [
        ["name", "hang the shelf from the cup"],
        ["nothing", "take off the clasp"],
        ["name", "hang the lid from its clasp"],
        ["hang", "hang the chest from the cup"],
    ] {
        is_told(&mut played.host, there);
        played.milliseconds(50);
        is_told(&mut played.guest, here);

        if here == "take off the clasp" {
            played.milliseconds(300);

            continue;
        }

        played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN);

        let above = |game: &Game| {
            ["cup", "shelf", "chest", "lid", "clasp"].map(|text| {
                hangs_from(game, text)
                    .and_then(|above| game.world.get::<Id>(above))
                    .map(ToString::to_string)
            })
        };

        assert_eq!(above(&played.guest), above(&played.host), "{here}");
    }

    assert_eq!(place(&played.guest, "cup"), place(&played.host, "cup"));
}

#[test]
fn what_scripts_of_both_make_under_one_id_is_one_thing_whoever_made_it_first() {
    for frames in FRAMES_A_SECOND {
        for first in [First::WhoJoined, First::TheHost] {
            let (_folders, mut played) = a_hall_played("one-id", Weather::FAR_OFF, frames);
            let mut last = None;

            both_are_told(&mut played, &["make"], first, |guest, is_done_here| {
                let mine = entity(guest, "mine");

                assert!(mine.is_some() || !is_done_here && last.is_none());
                assert!(last.is_none() || mine == last, "{first:?} at {frames}");

                last = mine;
            });

            assert_eq!(place(&played.guest, "mine"), place(&played.host, "mine"));
        }
    }
}

#[test]
fn what_shows_on_the_screen_of_who_joined_alone_stays_theirs() {
    let (_folders, mut played) = a_hall_played("a-label", Weather::FAR_OFF, 60);

    is_told(&mut played.guest, "label");
    is_told(&mut played.guest, "clear the score");
    played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN);

    assert_eq!(brought(&mut played.guest, "label.toml").len(), 1);
    assert_eq!(brought(&mut played.host, "label.toml").len(), 0);
    assert_eq!(entity(&played.guest, "score"), None);

    is_told(&mut played.host, "bring");
    played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN);

    let mut lines = played.guest.world.query::<&Words>();

    assert_eq!(brought(&mut played.guest, "label.toml").len(), 1);
    assert_eq!(ids(&mut played.guest), ids(&mut played.host));
    assert_eq!(lines.iter(&played.guest.world).count(), 1);
}

#[test]
fn what_hangs_from_what_goes_does_not_go_with_it_where_the_host_has_it_elsewhere() {
    let (_folders, mut played) = a_hall_played("carried", Weather::FAR_OFF, 60);

    is_told(&mut played.guest, "bring");
    played.milliseconds(700);

    let guest = &mut played.guest;
    let [cup, shelf] = ["cup", "shelf"].map(|text| entity(guest, text).expect("known"));
    let (lantern, _) = lanterns(guest)[0].clone();

    guest.world.entity_mut(cup).insert(ChildOf(lantern));
    played.milliseconds(LONGER_THAN_THE_HOST_IS_GIVEN - 700);

    assert_eq!(lanterns(&mut played.guest).len(), 0);
    assert_eq!(entity(&played.guest, "cup"), Some(cup));
    assert_eq!(hangs_from(&played.guest, "cup"), Some(shelf));
}
