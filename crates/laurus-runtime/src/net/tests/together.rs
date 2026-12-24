use bevy_ecs::world::Mut;
use glam::DVec3;
use laurus_interface::{ENGLISH, Speech, Tongue, Vocabulary, Words};
use laurus_net::Conditions;
use laurus_platform::{Key as Pressed, Press};
use laurus_render::View as Seen;
use laurus_scene::{Clock, Lamp, Place, Registry, Scene, Sky, Whole};
use laurus_script::Scripts;

use super::{
    leaves,
    middle::{FAIR, FAR_OFF, FOUL},
    played::{A_FRAME, Played, entity, place, presses},
    seeds::over_seeds,
};
use crate::{
    cutscenes::{
        AtTheScreen, Cutscene, SKIPPING_WAITS, SKIPPING_WAITS_FOR_YOU, filmed,
        tests::{WALKS, read, walking},
        voices_of,
    },
    game::Game,
    motion::Motion,
    net::Net,
    sound::Sound,
    speech::engine::{EngineWords, in_english, words_in},
    subtitles::WaitNoted,
};

const LASTS: f64 = 6.0;
const ACTS_BEGIN: [f64; 3] = [0.33, 2.13, 3.4];
const NOTES: &str = r#"
fn notes(what) {
    let notes = find(if joined() { "heard-there" } else { "notes" });

    notes.words.says += what + " ";
}

fn told(what, with_it) { notes(what); }
fn ends(what) { notes("over"); }
"#;
const A_STAGE: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 30

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 400.0]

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

[entities.arrival]
cutscene = { lasts = 6 }
script = { file = "notes.rhai" }

[entities.near]
parent = "arrival"
place.at = [0.0, 2.0, 10.0]
view = {}
shot = {}

[entities.far]
parent = "arrival"
place = { at = [10.0, 2.0, 0.0], bearing = 90 }
view = {}
shot = { begins = 2, eases_over = 3 }

[entities.lights-up]
parent = "arrival"
lane = { of = "lamp", sets = "lamp.lumens", keys = "0 100\n6 700" }

[entities.dusk]
parent = "arrival"
lane = { sets = "sky.sun_height", keys = "0 30\n5 5" }

[entities.rises]
parent = "arrival"
lane = { of = "crate", sets = "place.at", keys = "0 0 0 -5\n6 0 6 -5" }

[entities.hums]
parent = "arrival"
cue = { begins = 1, lasts = 2, of = "engine" }

[entities.birds-sing]
parent = "arrival"
cue = { begins = 2.5, of = "birds", goes_on = true }

[entities.first]
parent = "arrival"
prompt = { begins = 0, tells = "first" }

[entities.last]
parent = "arrival"
prompt = { begins = 5.5, tells = "last" }

[entities.lamp]
lamp = { lumens = 5 }

[entities.crate]
place.at = [0.0, 0.0, -5.0]

[entities.engine]
sound = { file = "engine.ogg", plays = false }

[entities.birds]
sound = { file = "birds.ogg", plays = false, loops = true }

[entities.notes]
words = {}

[entities.heard-there]
words = {}
"#;

fn a_stage(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    begun(&mut game, &scene);
    game
}

fn begun(game: &mut Game, scene: &Scene) {
    game.world
        .resource_mut::<Scripts>()
        .read("notes.rhai", NOTES)
        .expect("a script");
    game.begin(scene).expect("it begins");
}

fn begins(game: &mut Game) {
    let arrival = entity(game, "arrival").expect("the arrival");

    game.world
        .get_mut::<Cutscene>(arrival)
        .expect("a cutscene")
        .plays = true;
}

fn rolls_at(game: &Game) -> Option<f64> {
    let arrival = entity(game, "arrival")?;

    game.world
        .get::<Cutscene>(arrival)
        .filter(|cutscene| cutscene.plays)
        .map(|cutscene| cutscene.seconds)
}

fn lumens(game: &Game) -> f64 {
    let lamp = entity(game, "lamp").expect("the lamp");

    game.world.get::<Lamp>(lamp).expect("a lamp").lumens.into()
}

fn sun(game: &mut Game) -> f32 {
    let mut skies = game.world.query::<(&Whole, &Sky)>();

    skies
        .iter(&game.world)
        .next()
        .map(|(_, sky)| sky.sun_height)
        .expect("a sky")
}

fn hums(game: &Game, what: &str) -> bool {
    let sound = entity(game, what).expect("a sound");

    game.world.get::<Sound>(sound).expect("a sound").plays
}

fn noted(game: &Game, on: &str) -> String {
    let notes = entity(game, on).expect("the notes");

    game.world.get::<Words>(notes).expect("words").says.clone()
}

fn is_seen_from(game: &Game) -> Seen {
    filmed(&game.world, None).expect("it is filmed").view
}

fn taps_skip(played: &mut Played, game: impl Fn(&mut Played) -> &mut Game) {
    presses(game(played), Pressed::Enter, Press::Pressed);
    played.frames(3);
    presses(game(played), Pressed::Enter, Press::Released);
}

fn voices(game: &mut Game) -> [u8; 2] {
    let arrival = entity(game, "arrival").expect("the arrival");
    let voices = voices_of(&game.world, arrival);

    [voices.asked, voices.of]
}

fn as_it_ended(game: &mut Game) -> (f64, DVec3, [bool; 2], String, u32) {
    let sun = sun(game);

    (
        lumens(game),
        place(game, "crate").map(|metres| (metres * 1.0e6).round()),
        [hums(game, "engine"), hums(game, "birds")],
        noted(game, "notes"),
        sun.to_bits(),
    )
}

fn two_before_a_stage(scene: &str, network: Conditions) -> Played {
    let mut played = Played::by(a_stage(scene), a_stage(scene), network);

    played.is_seated();
    played
}

#[test]
fn both_see_the_same_cutscene_evenly_a_little_later_there_and_it_ends_the_same() {
    over_seeds(8, rolls_evenly_a_little_later);
}

fn rolls_evenly_a_little_later() {
    let mut played = two_before_a_stage(A_STAGE, FAR_OFF);

    begins(&mut played.host);

    let mut before: Option<f64> = None;
    let mut seen = 0;

    while seen < 320 {
        played.frame();

        let Some(there) = rolls_at(&played.guest) else {
            assert!(before.is_none(), "it stopped at {before:?}");

            continue;
        };
        let steps = (there - before.unwrap_or(there)) / A_FRAME.as_secs_f64();

        assert!(
            steps < 2.2 && (steps > 0.8 || seen < 2),
            "{steps} at {there}"
        );
        assert!(
            (lumens(&played.guest) - 100.0 - 100.0 * there).abs() < 0.01,
            "{} at {there}",
            lumens(&played.guest)
        );
        assert!((place(&played.guest, "crate").y - there).abs() < 1e-3);
        assert_eq!(hums(&played.guest, "engine"), (1.0..3.0).contains(&there));

        if let Some(here) = rolls_at(&played.host) {
            assert!((0.2..0.45).contains(&(here - there)), "{here} {there}");
        }

        before = Some(there);
        seen += 1;
    }

    let (here, there) = (is_seen_from(&played.host), is_seen_from(&played.guest));

    assert!(here.position.distance(there.position) < 1.0);
    assert!(played.until(|played| rolls_at(&played.guest).is_none()));

    played.frames(60);

    let ended = as_it_ended(&mut played.host);

    assert_eq!(as_it_ended(&mut played.guest), ended);
    assert_eq!(ended.0, 700.0);
    assert_eq!(ended.2, [false, true]);
    assert_eq!(ended.3, "first last over ");
    assert_eq!(noted(&played.guest, "heard-there"), ended.3);
}

fn acts(game: &Game) -> (DVec3, f32, Motion) {
    let guard = entity(game, "guard").expect("the guard");
    let entity = game.world.entity(guard);

    (
        place(game, "guard"),
        entity.get::<Place>().expect("placed").bearing,
        entity.get::<Motion>().expect("it moves").clone(),
    )
}

#[test]
fn a_figure_acts_there_as_it_does_here_and_is_the_hosts_again_once_it_is_over() {
    over_seeds(8, acts_as_it_does_here);
}

fn acts_as_it_does_here() {
    let scene = read(&WALKS.replace("plays = true, ", ""));
    let mut alone = walking(&read(WALKS));
    let mut as_it_goes = Vec::new();

    for _ in 0..299 {
        alone.advance(A_FRAME);
        as_it_goes.push((rolls_at(&alone).expect("it plays"), acts(&alone)));
    }

    let mut played = Played::by(walking(&scene), walking(&scene), FAR_OFF);

    assert!(played.until(|played| { played.guest.world.resource::<Net>().is_told_the_world() }));

    begins(&mut played.host);

    let mut seen = 0;

    while seen < 280 {
        played.frame();

        let Some(at) = rolls_at(&played.guest) else {
            continue;
        };

        seen += 1;

        if ACTS_BEGIN.iter().any(|begins| (at - begins).abs() < 0.03) {
            continue;
        }

        let after = as_it_goes
            .partition_point(|(one, _)| *one < at)
            .clamp(1, as_it_goes.len() - 1);
        let [(began, (from, ..)), (ends, (to, ..))] = [&as_it_goes[after - 1], &as_it_goes[after]];

        let share = (at - began) / (ends - began);
        let stands = from.lerp(*to, share);
        let (_, turned, does) = &as_it_goes[if share < 0.5 { after - 1 } else { after }].1;
        let (there, turned_there, does_there) = acts(&played.guest);

        assert!(there.distance(stands) < 0.05, "{there} {stands} at {at}");
        assert!((turned_there - turned).abs() < 2.0, "at {at}");
        assert_eq!(does_there.clip, does.clip, "at {at}");

        let has_an_act_begun = at > ACTS_BEGIN[0];
        let apart = (does_there.seconds - does.seconds).abs();

        assert!(
            !has_an_act_begun || !(0.04..0.76).contains(&apart),
            "{apart} at {at}"
        );
    }

    assert!(played.until(|played| rolls_at(&played.guest).is_none()));

    let guard = entity(&played.host, "guard").expect("the guard");

    played
        .host
        .world
        .get_mut::<Motion>(guard)
        .expect("it moves")
        .clip = "stand".to_owned();

    let ended = |played: &Played| {
        let [(here, turned, _), (there, turned_there, _)] = [&played.host, &played.guest].map(acts);

        here.distance(there) < 1e-3 && (turned - turned_there).abs() < 1e-3
    };

    assert!(played.until(ended));

    played.frames(60);

    assert!(ended(&played));
}

#[test]
fn it_is_skipped_once_all_who_play_asked_and_both_land_where_its_end_would_have() {
    let mut played = two_before_a_stage(A_STAGE, FAR_OFF);

    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 0.5)));

    taps_skip(&mut played, |played| &mut played.guest);
    played.frames(45);

    assert!(rolls_at(&played.host).is_some() && rolls_at(&played.guest).is_some());
    assert_eq!(voices(&mut played.host), [1, 2]);
    assert_eq!(voices(&mut played.guest), [1, 2]);

    presses(&mut played.host, Pressed::Enter, Press::Pressed);
    played.frames(2);

    assert_eq!(rolls_at(&played.host), None);
    assert!(rolls_at(&played.guest).is_some_and(|at| at < 3.0));
    assert!(played.until(|played| rolls_at(&played.guest).is_none()));

    played.frames(60);

    let ended = as_it_ended(&mut played.host);

    assert_eq!(as_it_ended(&mut played.guest), ended);
    assert_eq!(ended.0, 700.0);
    assert_eq!(ended.3, "first last over ");
    assert_eq!(noted(&played.guest, "heard-there"), ended.3);

    begins(&mut played.host);
    played.frames(60);

    assert!(rolls_at(&played.host).is_some() && rolls_at(&played.guest).is_some());
    assert_eq!(voices(&mut played.host), [0, 2]);
}

fn told_to_wait(game: &Game, speech: &Speech) -> Option<EngineWords> {
    WaitNoted::of(&game.world, speech).map(|noted| noted.says)
}

#[test]
fn who_asked_to_skip_is_shown_at_both_ends_while_the_others_are_waited_for() {
    let speech = in_english();
    let mut played = two_before_a_stage(A_STAGE, FAIR);

    let waits =
        |played: &Played| [&played.host, &played.guest].map(|game| told_to_wait(game, speech));

    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 0.3)));
    assert_eq!(waits(&played), [None, None]);

    taps_skip(&mut played, |played| &mut played.guest);
    played.frames(20);

    assert_eq!(
        waits(&played),
        [Some(SKIPPING_WAITS_FOR_YOU), Some(SKIPPING_WAITS)]
    );

    let noted = WaitNoted::of(&played.host.world, speech).expect("it is waited for");

    assert_eq!((noted.voices.asked, noted.voices.of), (1, 2));
    assert!(noted.keys.iter().any(|key| key.called == "Enter"));

    taps_skip(&mut played, |played| &mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_none()));
    assert_eq!(waits(&played), [None, None]);
}

#[test]
fn a_game_that_says_the_wait_for_the_others_empty_shows_it_itself() {
    let table = "laurus = \"words\"\nversion = 1\n\n[engine.cutscenes]\nskipping-waits = \"\"\n";
    let of_the_game = Vocabulary::read(table).expect("a table");
    let speech = Speech::of(
        vec![Tongue {
            language: ENGLISH,
            of_the_game: vec![of_the_game.into()],
            of_the_engine: words_in(ENGLISH),
        }],
        None,
        [].into(),
    );
    let mut played = two_before_a_stage(A_STAGE, FAIR);

    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 0.3)));

    taps_skip(&mut played, |played| &mut played.guest);
    played.frames(20);

    assert_eq!(told_to_wait(&played.guest, &speech), None);
    assert!(told_to_wait(&played.host, &speech).is_some());
}

#[test]
fn nobody_is_waited_for_where_one_plays_alone_or_a_cutscene_is_not_skipped() {
    let speech = in_english();
    let never = A_STAGE.replace("{ lasts = 6 }", "{ lasts = 6, skips = false }");

    let mut alone = a_stage(A_STAGE);
    let mut played = two_before_a_stage(&never, FAIR);

    begins(&mut alone);
    alone.advance(A_FRAME);
    presses(&mut alone, Pressed::Enter, Press::Pressed);

    for _ in 0..3 {
        alone.advance(A_FRAME);

        assert_eq!(told_to_wait(&alone, speech), None);
    }

    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 0.3)));

    taps_skip(&mut played, |played| &mut played.guest);
    played.frames(20);

    assert_eq!(told_to_wait(&played.host, speech), None);
    assert_eq!(told_to_wait(&played.guest, speech), None);
}

#[test]
fn a_scene_may_let_the_host_alone_skip_or_anyone_for_all_and_one_who_left_has_no_voice() {
    let skipped_by = |who: &str| {
        A_STAGE.replace(
            "{ lasts = 6 }",
            &format!("{{ lasts = 6, skipped_by = \"{who}\" }}"),
        )
    };
    let rolls = |played: &Played| rolls_at(&played.guest).is_some_and(|at| at > 0.3);

    let mut by_the_host = two_before_a_stage(&skipped_by("host"), FAIR);

    begins(&mut by_the_host.host);

    assert!(by_the_host.until(rolls));

    taps_skip(&mut by_the_host, |played| &mut played.guest);
    by_the_host.frames(30);

    assert!(rolls_at(&by_the_host.host).is_some());

    taps_skip(&mut by_the_host, |played| &mut played.host);

    assert!(by_the_host.until(|played| rolls_at(&played.guest).is_none()));

    let mut by_anyone = two_before_a_stage(&skipped_by("anyone"), FAIR);

    begins(&mut by_anyone.host);

    assert!(by_anyone.until(rolls));

    taps_skip(&mut by_anyone, |played| &mut played.guest);
    by_anyone.frames(20);

    assert_eq!(rolls_at(&by_anyone.host), None);
    assert_eq!(rolls_at(&by_anyone.guest), None);

    let mut left = two_before_a_stage(A_STAGE, FAIR);

    begins(&mut left.host);

    assert!(left.until(rolls));

    taps_skip(&mut left, |played| &mut played.host);
    left.frames(20);

    assert!(rolls_at(&left.host).is_some());

    leaves(&mut left.guest);
    left.frames(20);

    assert_eq!(rolls_at(&left.host), None);
}

#[test]
fn where_nobody_sits_at_the_host_those_who_joined_skip_among_themselves() {
    let mut played = two_before_a_stage(A_STAGE, FAIR);

    played
        .host
        .world
        .insert_resource(AtTheScreen { is_nobody: true });
    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 0.3)));

    assert_eq!(voices(&mut played.host), [0, 1]);

    taps_skip(&mut played, |played| &mut played.guest);
    played.frames(20);

    assert_eq!(rolls_at(&played.host), None);
    assert_eq!(rolls_at(&played.guest), None);
}

#[test]
fn one_who_joins_in_the_middle_sees_it_from_where_it_is_and_their_own_copy_waits_for_the_hosts() {
    let scene = A_STAGE.replace("{ lasts = 6 }", "{ lasts = 6, plays = true }");
    let mut host = a_stage(&scene);

    for _ in 0..150 {
        host.advance(A_FRAME);
    }

    let mut played = Played::by(host, a_stage(&scene), FAR_OFF);

    played.frames(2);

    let first = (0..200)
        .find_map(|_| {
            played.frame();
            filmed(&played.guest.world, None)?;
            rolls_at(&played.guest)
        })
        .expect("it is seen");
    let here = rolls_at(&played.host).expect("it plays");

    assert!(
        first > 2.5 && (0.1..0.5).contains(&(here - first)),
        "{first} {here}"
    );
    assert!(hums(&played.guest, "birds"));

    played.is_seated();

    assert!(played.until(|played| rolls_at(&played.guest).is_none()));

    played.frames(60);

    assert_eq!(
        as_it_ended(&mut played.guest),
        as_it_ended(&mut played.host)
    );
}

#[test]
fn a_save_made_while_it_plays_comes_back_to_the_same_end_on_either_side() {
    let mut played = two_before_a_stage(A_STAGE, FAIR);
    let saved = |game: &mut Game| {
        game.world
            .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
    };

    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 3.2)));

    let halfway = [saved(&mut played.host), saved(&mut played.guest)];

    assert!(played.until(|played| rolls_at(&played.guest).is_none()));

    played.frames(30);

    let ended = as_it_ended(&mut played.host);

    for saved in halfway {
        let mut again = Game::default();

        begun(&mut again, &saved);

        assert!(rolls_at(&again).is_some_and(|at| at > 3.0));

        for _ in 0..(60.0 * LASTS) as u32 {
            again.advance(A_FRAME);
        }

        assert_eq!(as_it_ended(&mut again), ended);
    }
}

#[test]
fn a_guest_begins_none_by_itself_and_goes_on_alone_with_one_when_the_host_is_gone() {
    let mut played = two_before_a_stage(A_STAGE, FAIR);

    begins(&mut played.guest);
    played.frames(5);

    assert_eq!(rolls_at(&played.guest), None);
    assert_eq!(rolls_at(&played.host), None);

    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 1.0)));

    leaves(&mut played.host);

    assert!(played.until(|played| !played.guest.world.resource::<Net>().joins()));

    let left_at = rolls_at(&played.guest).expect("it plays on");

    for _ in 0..60 {
        played.guest.advance(A_FRAME);
    }

    let after = rolls_at(&played.guest).expect("it plays on");

    assert!((after - left_at - 1.0).abs() < 0.05, "{left_at} {after}");
}

#[test]
fn one_the_host_sends_elsewhere_holds_still_or_stops_does_so_for_all() {
    over_seeds(20, goes_stops_and_holds_still_for_all);
}

fn goes_stops_and_holds_still_for_all() {
    let mut played = two_before_a_stage(A_STAGE, FOUL);
    let sent_to = |game: &mut Game, seconds: f64| {
        let arrival = entity(game, "arrival").expect("the arrival");

        game.world
            .get_mut::<Cutscene>(arrival)
            .expect("a cutscene")
            .seconds = seconds;
    };

    begins(&mut played.host);

    assert!(played.until(|played| rolls_at(&played.guest).is_some_and(|at| at > 0.5)));

    sent_to(&mut played.host, 4.0);
    played.frames(40);

    assert!(rolls_at(&played.guest).is_some_and(|at| (4.2..4.7).contains(&at)));

    sent_to(&mut played.host, 1.0);
    played.frames(40);

    assert!(rolls_at(&played.guest).is_some_and(|at| (1.2..1.7).contains(&at)));

    played.host.world.resource_mut::<Clock>().is_paused = true;
    played.frames(120);

    let [here, there] = [&played.host, &played.guest].map(|game| rolls_at(game).expect("it plays"));

    assert!((here - there).abs() < 0.01, "{here} {there}");

    played.host.world.resource_mut::<Clock>().is_paused = false;

    let arrival = entity(&played.host, "arrival").expect("the arrival");

    played
        .host
        .world
        .get_mut::<Cutscene>(arrival)
        .expect("a cutscene")
        .plays = false;

    assert!(played.until(|played| rolls_at(&played.guest).is_none()));

    played.frames(60);

    let [here, there] = [&played.host, &played.guest].map(lumens);

    assert!(
        here < 300.0 && (here - there).abs() < 1e-3,
        "{here} {there}"
    );
}

#[test]
fn a_host_replayed_from_its_tape_skips_when_it_did() {
    let scene = A_STAGE.replace("{ lasts = 6 }", "{ lasts = 60, plays = true }");
    let mut played = Played::by(a_stage(&scene), a_stage(&scene), FOUL);

    played.host.record();
    played.is_seated();
    taps_skip(&mut played, |played| &mut played.guest);
    played.frames(20);
    taps_skip(&mut played, |played| &mut played.host);
    played.frames(20);

    let mut again = a_stage(&scene);
    let mut played_for = 0;
    let tape = played.host.recorded();

    for taped in &tape {
        again.replay(taped);
        played_for += usize::from(rolls_at(&again).is_some());
    }

    assert!((60..tape.len()).contains(&played_for));
    assert_eq!(rolls_at(&again), None);
    assert_eq!(as_it_ended(&mut again), as_it_ended(&mut played.host));
}
