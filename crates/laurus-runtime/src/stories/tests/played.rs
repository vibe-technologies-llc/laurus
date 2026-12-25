use std::{collections::BTreeSet, time::Duration};

use bevy_ecs::{entity::Entity, query::With, world::Mut};
use laurus_core::{Asking, Asks, ReadId};
use laurus_input::Player;
use laurus_interface::{Interface, Panel, Speech, Words};
use laurus_platform::{
    Button as PointerButton, Event, Key, Lean, PadButton, PadId, Position, Press, Side, Size,
};
use laurus_render::Area;
use laurus_scene::{
    CastFile, Clock, Id, Known, Place, Registry, Scene, StoryFile, story::MOST_LINES,
};
use laurus_script::{Faults, Said, Scripts, script_keeps_the};
use toml::Table;

use crate::{
    Wound,
    course::Kept,
    cutscenes::Cutscene,
    game::{Bound, Game},
    interface::{Gesture, Wishes},
    person::{ON_FOOT, Person},
    reading::is_asked_of,
    regions::with_the_regions,
    rehearsal::tape::Tape,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
    sound::{SentTo, Sound, VOICES},
    stories::{
        Picked, Picks, Story, StoryFiles, VoiceOfAStory, heard_as_it_stands, lines_said,
        shown::{Chooses, Pressed, is_shown_as_it_stands},
    },
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const STEPS_A_SECOND: u64 = 60;
const SCREEN: Size = Size {
    width: 1920,
    height: 1080,
};

pub const A_TALK: &str = r#"laurus = "story"
version = 1
cast = "people.toml"
begins = "greets"

[nodes.greets]
is = "talk"
to = "asks"
lines = [
    { who = "mira", says = "You came back.", voice = "greets.ogg", mood = "glad", seconds = 0.5, goes_on = true },
    { who = "mira", says = "Sit down." },
]

[nodes.asks]
is = "question"
who = "mira"
says = "Will you help?"
answers = [
    { id = "pays", says = "Here is gold.", when = "gold >= 3", to = "takes" },
    { id = "helps", says = "I will.", to = "promises" },
    { id = "buys", says = "I am rich.", when = "gold > 100" },
]

[nodes.takes]
is = "set"
name = "gold"
by = -3
to = "promises"

[nodes.promises]
is = "set"
name = "promised"
to = "weighs"

[nodes.weighs]
is = "if"
when = "promised and gold < 1"
to = "opens"
otherwise = "leaves"

[nodes.opens]
is = "told"
word = "gate"
to = "watches"

[nodes.watches]
is = "staged"
cutscene = "arrival"
to = "leaves"

[nodes.leaves]
is = "jump"
file = "farewell.toml"
"#;

const FAREWELL: &str = r#"laurus = "story"
version = 1
begins = "ends"

[nodes.ends]
is = "talk"
lines = [{ says = "Farewell.", seconds = 0.25, goes_on = true }]
"#;

const ROUND: &str = r#"laurus = "story"
version = 1
begins = "a"

[nodes.a]
is = "if"
when = "never"
to = "b"
otherwise = "b"

[nodes.b]
is = "set"
name = "round"
by = 1
to = "a"
"#;

const PEOPLE: &str = r#"laurus = "cast"
version = 1

[people.mira]
name = "Mira"
portrait = "mira.png"
moods = { glad = "mira-glad.png" }
"#;

pub const LOCKS: &str = r#"laurus = "story"
version = 1
begins = "asks"

[nodes.asks]
is = "question"
says = "What will you?"
answers = [
    { id = "ask", says = "Ask.", once = true, locked = { says = "You have asked." }, to = "heard" },
    { id = "buy", says = "Buy.", when = "gold >= 100", locked = { says = "Too poor." } },
    { id = "hidden", says = "Never seen.", when = "gold >= 100" },
    { id = "stay", says = "Stay.", to = "heard" },
]

[nodes.heard]
is = "talk"
to = "asks"
lines = [{ says = "Heard.", seconds = 0.25, goes_on = true }]
"#;

const LISTS: &str = r#"
let seen = [];
let taken = "unasked";

fn each_frame(seconds) {
    seen = story_answers(me).map(|answer| `${answer.id} ${answer.locked} ${answer.why}`);
    taken = answer_story(me, "buy");
}
"#;

pub const A_LOCKED_ROOM: &str = r#"laurus = "scene"
version = 1

[entities.talk]
script = { file = "lists.rhai" }
story = { file = "locks.toml" }
"#;

const HEARS: &str = r#"
let gold = 3;
let heard = [];

fn told(what, with_it) { heard.push(`told ${what}`); }
fn ends(what) { heard.push(`ends ${what.id}`); }
fn comes_to(node) { heard.push(node); }
"#;

pub const A_ROOM: &str = r#"laurus = "scene"
version = 1

[entities.talk]
script = { file = "hears.rhai" }
story = { file = "talk.toml" }

[entities.mira]
place.at = [1.0, 0.0, -2.0]

[entities.crate]
place.at = [0.0, 0.0, -5.0]

[entities.arrival]
cutscene = { lasts = 1 }

[entities.rises]
parent = "arrival"
lane = { of = "crate", sets = "place.at", keys = "0 0 0 -5\n1 0 6 -5" }
"#;

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn entity(game: &Game, named: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&id(named))
        .expect("it is known")
}

pub fn knows_its_stories(game: &mut Game) {
    let mut files = game.world.resource_mut::<StoryFiles>();

    for (file, text) in [
        ("talk.toml", A_TALK),
        ("farewell.toml", FAREWELL),
        ("round.toml", ROUND),
        ("locks.toml", LOCKS),
    ] {
        files.holds(file, StoryFile::read(text).expect("a story"));
    }

    files.holds_a_cast("people.toml", CastFile::read(PEOPLE).expect("a cast"));
    game.world
        .resource_mut::<Scripts>()
        .read("hears.rhai", HEARS)
        .expect("a script");
    game.world
        .resource_mut::<Scripts>()
        .read("lists.rhai", LISTS)
        .expect("a script");
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    knows_its_stories(&mut game);

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

pub fn story(game: &Game) -> &Story {
    game.world
        .get::<Story>(entity(game, "talk"))
        .expect("a story")
}

pub fn changes(game: &mut Game, change: impl FnOnce(&mut Story)) {
    let talk = entity(game, "talk");
    let mut story: Mut<'_, Story> = game.world.get_mut(talk).expect("a story");

    change(&mut story);
}

pub fn steps(game: &mut Game, steps: u64) {
    for _ in 0..steps {
        game.advance(A_SIXTIETH);
    }
}

fn until(game: &mut Game, is_so: impl Fn(&Game) -> bool) {
    for _ in 0..20 * STEPS_A_SECOND {
        if is_so(game) {
            return;
        }

        game.advance(A_SIXTIETH);
    }

    panic!("it never came to it: {:?}", story(game));
}

fn heard(game: &Game) -> Vec<String> {
    match script_keeps_the(&game.world, entity(game, "talk"), "heard") {
        Some(Said::List(heard)) => heard
            .into_iter()
            .filter_map(|one| match one {
                Said::Text(text) => Some(text),
                _ => None,
            })
            .collect(),

        heard => panic!("{heard:?} is no list"),
    }
}

fn hears(game: &mut Game, events: &[Event]) {
    game.hear(events, Area::whole(SCREEN), &|_| None);
    game.advance(A_SIXTIETH);
}

fn presses(game: &mut Game, key: Key) {
    for press in [Press::Pressed, Press::Released] {
        hears(game, &[Event::Key { key, press }]);
    }

    steps(game, 2);
}

pub fn buttons(game: &mut Game) -> Vec<(Entity, Pressed)> {
    game.world
        .query::<(Entity, &Pressed)>()
        .iter(&game.world)
        .map(|(entity, pressed)| (entity, pressed.clone()))
        .collect()
}

pub fn button(game: &mut Game, chooses: &Chooses) -> Entity {
    buttons(game)
        .into_iter()
        .find(|(_, pressed)| pressed.chooses == *chooses)
        .map(|(button, _)| button)
        .expect("its button is shown")
}

pub fn words_shown(game: &mut Game) -> Vec<String> {
    let mut shown: Vec<(i32, String)> = game
        .world
        .query::<(&Panel, &Words)>()
        .iter(&game.world)
        .map(|(panel, words)| (panel.rank, words.says.clone()))
        .filter(|(_, says)| !says.is_empty())
        .collect();

    shown.sort();
    shown.into_iter().map(|(_, says)| says).collect()
}

fn snapshot(game: &mut Game) -> Scene {
    game.world
        .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
}

fn comes_to_its_question(game: &mut Game) {
    changes(game, |story| story.plays = true);
    until(game, |game| story(game).line == 1);
    changes(game, |story| story.asked = "on".to_owned());
    until(game, |game| story(game).node == "asks");
}

#[test]
fn a_talk_is_played_with_its_question_its_condition_what_it_sets_and_its_cutscene() {
    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);

    assert_eq!(story(&game).offers, "pays\nhelps");

    changes(&mut game, |story| story.answered = "pays".to_owned());
    until(&mut game, |game| story(game).node == "watches");

    let arrival = entity(&game, "arrival");

    assert!(game.world.get::<Cutscene>(arrival).expect("it").plays);

    until(&mut game, |game| story(game).now == "farewell.toml");
    until(&mut game, |game| !story(game).plays);
    steps(&mut game, 2);

    let kept = &game.world.resource::<Kept>().0;
    let crate_at = game
        .world
        .get::<Place>(entity(&game, "crate"))
        .expect("a place")
        .at;

    assert_eq!(kept.get("gold"), Some(&Said::Number(0.0)));
    assert_eq!(kept.get("promised"), Some(&Said::Flag(true)));
    assert_eq!(crate_at, [0.0, 6.0, -5.0]);
    assert_eq!(
        *story(&game),
        Story {
            file: "talk.toml".to_owned(),
            questions: 1,
            ..Story::default()
        }
    );

    let heard = heard(&game);
    let (told, come_to): (Vec<&str>, Vec<&str>) = heard
        .iter()
        .map(String::as_str)
        .partition(|heard| heard.contains(' '));

    assert_eq!(
        come_to,
        [
            "greets", "asks", "takes", "promises", "weighs", "opens", "watches", "leaves", "ends",
        ]
    );
    assert_eq!(told, ["told gate", "ends arrival", "ends talk"]);

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn a_story_ends_in_one_snapshot_at_every_frame_rate() {
    let answered_at = |game: &mut Game, had: &mut BTreeSet<u64>| {
        let steps = game.world.resource::<Clock>().steps;

        for (at, change) in [
            (1, Does::Plays),
            (90, Does::GoesOn),
            (150, Does::Answers("pays")),
        ] {
            if steps >= at && had.insert(at) {
                changes(game, |story| match change {
                    Does::Plays => story.plays = true,
                    Does::GoesOn => story.asked = "on".to_owned(),
                    Does::Answers(id) => story.answered = id.to_owned(),
                });
            }
        }
    };
    let played = |frames_a_second: u32| {
        let mut game = begun(A_ROOM);
        let mut had = BTreeSet::new();

        while game.world.resource::<Clock>().steps < 6 * STEPS_A_SECOND {
            answered_at(&mut game, &mut had);
            game.advance(Duration::from_secs(1) / frames_a_second);
        }

        steps(&mut game, 2);

        let kept = game.world.resource::<Kept>().clone();

        (snapshot(&mut game), kept)
    };

    let [slow, usual, fast] = [30, 60, 144].map(played);

    assert_eq!(slow, usual);
    assert_eq!(usual, fast);
    assert_eq!(usual.1.0.get("gold"), Some(&Said::Number(0.0)));
    assert_eq!(
        usual.0.entities[&id("crate")]
            .part::<Place>()
            .expect("it")
            .at,
        [0.0, 6.0, -5.0]
    );
}

#[derive(Clone, Copy)]
enum Does {
    Plays,
    GoesOn,
    Answers(&'static str),
}

fn saved(game: &mut Game, scene: &Scene) -> Table {
    with_the_regions(&mut game.world, |regions, world| {
        names_what_has_none(world, regions);
    });

    let everyone: Vec<Entity> = game
        .world
        .query::<(Entity, &Id)>()
        .iter(&game.world)
        .map(|(entity, _)| entity)
        .collect();

    section_of(&mut game.world, scene, &everyone)
}

fn come_back(scene: &str, section: &Table, kept: Kept) -> Game {
    let mut back = Game::default();

    knows_its_stories(&mut back);
    back.world.insert_resource(kept);

    let scene = Scene::read(scene, back.registry()).expect("a scene");
    let changed = changes_in(section, back.registry())
        .and_then(|changes| changes.made_to(scene))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, section);
    back.comes_to_life();
    back
}

#[test]
fn a_save_made_in_the_middle_of_a_question_comes_back_to_it_and_what_is_shown_is_in_no_save() {
    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);
    steps(&mut game, 2);

    let scene = Scene::read(A_ROOM, game.registry()).expect("a scene");
    let was = story(&game).clone();
    let kept = game.world.resource::<Kept>().clone();
    let section = saved(&mut game, &scene);

    let mut back = come_back(A_ROOM, &section, kept);

    assert_eq!(*story(&back), was);
    assert_eq!(was.node, "asks");
    assert!(!section.to_string().contains("panel"), "{section}");

    steps(&mut back, 2);

    assert_eq!(
        words_shown(&mut back),
        ["Mira", "Will you help?", "Here is gold.", "I will."]
    );

    let pays = button(&mut back, &Chooses::Answer(id("pays")));

    back.world
        .resource_mut::<Wishes>()
        .asks(pays, Asks::ChoosesIt);
    until(&mut back, |game| story(game).node == "watches");
    until(&mut back, |game| !story(game).plays);

    assert_eq!(
        back.world.resource::<Kept>().0.get("gold"),
        Some(&Said::Number(0.0))
    );
}

#[test]
fn a_save_made_in_the_middle_of_a_cutscene_a_story_plays_goes_on_after_it() {
    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);
    changes(&mut game, |story| story.answered = "pays".to_owned());
    until(&mut game, |game| story(game).node == "watches");
    steps(&mut game, 20);

    let scene = Scene::read(A_ROOM, game.registry()).expect("a scene");
    let kept = game.world.resource::<Kept>().clone();
    let section = saved(&mut game, &scene);

    let mut back = come_back(A_ROOM, &section, kept);

    assert_eq!(story(&back).node, "watches");

    until(&mut back, |game| story(game).now == "farewell.toml");
    until(&mut back, |game| !story(game).plays);
}

#[test]
fn a_line_is_gone_on_from_and_an_answer_chosen_by_the_keys_alone() {
    let mut game = begun(A_ROOM);

    changes(&mut game, |story| story.plays = true);
    until(&mut game, |game| story(game).line == 1);
    steps(&mut game, 3);

    assert_eq!(words_shown(&mut game), ["Mira", "Sit down."]);

    presses(&mut game, Key::Enter);

    assert_eq!(story(&game).node, "asks");

    presses(&mut game, Key::Enter);

    assert_eq!(story(&game).node, "asks", "one press more answers nothing");

    presses(&mut game, Key::ArrowDown);
    presses(&mut game, Key::Enter);

    until(&mut game, |game| !story(game).plays);

    let kept = &game.world.resource::<Kept>().0;

    assert_eq!(kept.get("promised"), Some(&Said::Flag(true)));
    assert_eq!(kept.get("gold"), None, "it was the second that was chosen");
}

#[test]
fn an_answer_is_chosen_by_the_pointer_and_read_and_chosen_by_a_screen_reader() {
    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);
    steps(&mut game, 3);

    let helps = button(&mut game, &Chooses::Answer(id("helps")));
    let reading = game
        .world
        .resource::<Interface>()
        .reads(&game.world, String::new());

    let read = reading
        .parts
        .iter()
        .find(|part| part.id.0 == helps.to_bits())
        .expect("the answer is read");

    assert_eq!(read.name, "I will.");
    assert!(
        reading
            .parts
            .iter()
            .any(|part| part.speaks_up && format!("{part:?}").contains("Will you help?")),
        "{reading:#?}"
    );

    is_asked_of(
        &mut game.world,
        Asking {
            of: read.id,
            what: Asks::ChoosesIt,
        },
    );
    steps(&mut game, 3);

    assert_ne!(story(&game).node, "asks");
}

#[test]
fn a_story_is_skipped_to_its_question_by_a_key_unless_it_says_it_cannot_be() {
    let mut game = begun(A_ROOM);

    changes(&mut game, |story| {
        story.plays = true;
        story.skips = false;
    });
    steps(&mut game, 3);
    presses(&mut game, Key::Backspace);

    assert_eq!(story(&game).node, "greets");

    changes(&mut game, |story| story.skips = true);
    steps(&mut game, 2);
    presses(&mut game, Key::Backspace);

    assert_eq!(story(&game).node, "asks");

    presses(&mut game, Key::Backspace);

    assert_eq!(story(&game).node, "asks");
}

#[test]
fn skipping_past_a_cutscene_leaves_the_world_as_its_end_would() {
    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);
    changes(&mut game, |story| story.answered = "pays".to_owned());
    until(&mut game, |game| story(game).node == "watches");
    steps(&mut game, 10);
    changes(&mut game, |story| story.asked = "skip".to_owned());
    steps(&mut game, 3);

    let crate_at = game
        .world
        .get::<Place>(entity(&game, "crate"))
        .expect("a place")
        .at;

    assert!(!story(&game).plays);
    assert_eq!(crate_at, [0.0, 6.0, -5.0]);
}

#[test]
fn a_story_that_goes_round_and_round_neither_hangs_a_step_nor_stops_the_game() {
    let mut game = begun(&A_ROOM.replace("talk.toml", "round.toml"));

    changes(&mut game, |story| story.plays = true);
    steps(&mut game, 120);
    changes(&mut game, |story| story.asked = "skip".to_owned());
    steps(&mut game, 2);

    assert!(story(&game).plays);
    assert!(game.world.resource::<Clock>().steps >= 120);
    assert!(matches!(
        game.world.resource::<Kept>().0.get("round"),
        Some(Said::Number(round)) if *round > 120.0
    ));
}

fn voices(game: &mut Game) -> Vec<(String, bool, Option<f64>)> {
    game.world
        .query_filtered::<(&Sound, Option<&SentTo>), With<VoiceOfAStory>>()
        .iter(&game.world)
        .map(|(sound, sent)| {
            (
                sound.file.clone(),
                sound.everywhere,
                sent.map(|sent| sent.0),
            )
        })
        .collect()
}

#[test]
fn a_line_is_heard_where_who_says_it_stands_and_from_its_middle_after_a_save() {
    let mut game = begun(A_ROOM);

    changes(&mut game, |story| story.plays = true);
    steps(&mut game, 13);

    let scene = Scene::read(A_ROOM, game.registry()).expect("a scene");
    let seconds = story(&game).seconds;
    let section = saved(&mut game, &scene);

    let mut back = come_back(A_ROOM, &section, Kept::default());

    steps(&mut back, 1);

    let come_back = voices(&mut back);
    let stands = story(&game).clone();
    let alone = heard_as_it_stands(&mut game.world, &stands).expect("it has a voice");

    assert_eq!(voices(&mut game), [("greets.ogg".to_owned(), false, None)]);
    assert_eq!(alone.file, "greets.ogg");
    assert_eq!(alone.group, VOICES);
    assert!(alone.everywhere);
    assert_eq!(come_back.len(), 1);
    assert!(
        come_back[0].2.is_some_and(|sent| sent >= seconds),
        "{come_back:?}"
    );

    changes(&mut game, |story| story.asked = "skip".to_owned());
    steps(&mut game, 2);

    assert_eq!(voices(&mut game), []);
}

#[test]
fn a_story_told_in_subtitles_says_its_lines_there_and_shows_what_can_be_answered() {
    let mut game = begun(&A_ROOM.replace(
        "story = { file = \"talk.toml\" }",
        "story = { file = \"talk.toml\", shown_as = \"subtitles\" }",
    ));

    changes(&mut game, |story| story.plays = true);
    steps(&mut game, 3);

    assert_eq!(lines_said(&game.world)[0].says, "Mira: You came back.");
    assert!(!lines_said(&game.world)[0].always, "it has a voice");
    assert_eq!(words_shown(&mut game), Vec::<String>::new());

    changes(&mut game, |story| story.asked = "skip".to_owned());
    steps(&mut game, 3);

    assert_eq!(lines_said(&game.world)[0].says, "Mira: Will you help?");
    assert!(lines_said(&game.world)[0].always, "it has none");
    assert_eq!(words_shown(&mut game), ["Here is gold.", "I will."]);
}

#[test]
fn a_story_a_script_shows_lays_out_nothing_and_is_led_by_its_verbs() {
    let mut game = Game::default();

    knows_its_stories(&mut game);
    game.world
        .resource_mut::<Scripts>()
        .read(
            "hears.rhai",
            r#"
let gold = 0;
let said = [];
let answered = [];

fn begins() { play_story(me); }

fn each_frame(seconds) {
    if story_node(me) == "greets" {
        let line = story_line(me);

        if said.is_empty() || said[said.len() - 1] != line.says {
            said.push(line.says);
        }

        if line.portrait == "mira.png" { go_on_with_story(me); }
    } else if story_node(me) == "asks" {
        answered = [];

        for answer in story_answers(me) { answered.push(answer.id); }

        answered.push(answer_story(me, "pays"));
        answered.push(answer_story(me, "helps"));
    }
}
"#,
        )
        .expect("a script");

    let scene = Scene::read(
        &A_ROOM.replace(
            "file = \"talk.toml\" }",
            "file = \"talk.toml\", shown_as = \"nothing\" }",
        ),
        game.registry(),
    )
    .expect("a scene");

    game.begin(&scene).expect("it begins");
    until(&mut game, |game| story(game).node == "watches");

    let talk = entity(&game, "talk");
    let kept = |name| script_keeps_the(&game.world, talk, name);
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(
        kept("said"),
        Some(Said::List(
            ["You came back.", "Sit down."]
                .map(|says| Said::Text(says.to_owned()))
                .to_vec()
        ))
    );
    assert_eq!(
        kept("answered"),
        Some(Said::List(vec![
            Said::Text("helps".to_owned()),
            Said::Flag(false),
            Said::Flag(true)
        ]))
    );
    assert!(buttons(&mut game).is_empty());
}

#[test]
fn who_plays_stands_still_while_a_story_that_holds_them_plays() {
    let scene = format!(
        "{A_ROOM}\n[entities.someone]\nplace.at = [0.0, 0.0, 3.0]\nwalker = {{}}\nperson.is_played = true\n\n[entities.eyes]\nparent = \"someone\"\nplace.at = [0.0, 1.6, 0.0]\nview = {{}}\n"
    );
    let is_on_foot = |game: &Game| game.world.resource::<Bound>().0.is_in(ON_FOOT);
    let mut game = begun(&scene);

    steps(&mut game, 3);

    assert!(game.world.get::<Person>(entity(&game, "someone")).is_some());
    assert!(is_on_foot(&game));

    changes(&mut game, |story| story.plays = true);
    steps(&mut game, 3);

    assert!(!is_on_foot(&game));

    changes(&mut game, |story| story.holds = false);
    steps(&mut game, 3);

    assert!(is_on_foot(&game));
}

#[test]
fn a_talk_with_every_line_it_may_have_is_gone_through_without_a_word_to_say() {
    let lines = "{},".repeat(MOST_LINES);
    let mut game = begun(A_ROOM);

    game.world.insert_resource(Speech::default());
    game.world.resource_mut::<StoryFiles>().holds(
        "talk.toml",
        StoryFile::read(&format!(
            "laurus = \"story\"\nversion = 1\nbegins = \"a\"\n[nodes.a]\nis = \"talk\"\nlines = [{lines}]"
        ))
        .expect("a story"),
    );
    changes(&mut game, |story| story.plays = true);
    steps(&mut game, 1);

    for _ in 0..=MOST_LINES {
        changes(&mut game, |story| story.asked = "on".to_owned());
        steps(&mut game, 1);
    }

    assert!(!story(&game).plays);
}

#[test]
fn a_story_is_shown_as_it_stands_with_no_step_of_the_world_taken() {
    let mut game = begun(A_ROOM);

    let asks = Story {
        file: "talk.toml".to_owned(),
        node: "asks".to_owned(),
        offers: "pays\nhelps".to_owned(),
        ..Story::default()
    };

    is_shown_as_it_stands(&mut game.world, Some(&asks));

    assert_eq!(
        words_shown(&mut game),
        ["Mira", "Will you help?", "Here is gold.", "I will."]
    );
    assert!(!story(&game).plays);

    let greets = Story {
        node: "greets".to_owned(),
        line: 1,
        ..asks
    };

    is_shown_as_it_stands(&mut game.world, Some(&greets));

    assert_eq!(words_shown(&mut game), ["Mira", "Sit down."]);

    is_shown_as_it_stands(&mut game.world, None);

    assert!(words_shown(&mut game).is_empty());
}

fn comes_to_what_is_locked(game: &mut Game) {
    changes(game, |story| story.plays = true);
    steps(game, 3);
}

fn gives_and_comes_back(game: &mut Game, answer: &str) {
    changes(game, |story| story.answered = answer.to_owned());
    until(game, |game| story(game).node == "heard");
    until(game, |game| {
        story(game).node == "asks" && !story(game).enters
    });
    steps(game, 3);
}

fn listed(game: &Game) -> Vec<String> {
    match script_keeps_the(&game.world, entity(game, "talk"), "seen") {
        Some(Said::List(seen)) => seen
            .into_iter()
            .filter_map(|one| match one {
                Said::Text(text) => Some(text),
                _ => None,
            })
            .collect(),

        seen => panic!("{seen:?} is no list"),
    }
}

#[test]
fn a_locked_answer_is_shown_with_why_and_neither_keys_a_reader_nor_a_script_can_give_it() {
    let mut game = begun(A_LOCKED_ROOM);

    comes_to_what_is_locked(&mut game);

    assert_eq!(
        words_shown(&mut game),
        ["What will you?", "Ask.", "Buy.", "Too poor.", "Stay."]
    );
    assert_eq!(buttons(&mut game).len(), 2);
    assert_eq!(
        listed(&game),
        ["ask false ", "buy true Too poor.", "stay false "]
    );
    assert_eq!(
        script_keeps_the(&game.world, entity(&game, "talk"), "taken"),
        Some(Said::Flag(false))
    );

    let reading = game
        .world
        .resource::<Interface>()
        .reads(&game.world, String::new());
    let locked = reading
        .parts
        .iter()
        .find(|part| format!("{} {}", part.name, part.says).contains("Too poor."))
        .expect("the locked answer is read");

    assert_eq!(locked.name, "Buy. engine.stories.locked Too poor.");

    is_asked_of(
        &mut game.world,
        Asking {
            of: locked.id,
            what: Asks::ChoosesIt,
        },
    );

    for _ in 0..4 {
        presses(&mut game, Key::ArrowDown);

        let stands_on = game
            .world
            .resource::<Interface>()
            .reads(&game.world, String::new())
            .stands_on;

        assert_ne!(stands_on, Some(locked.id));
    }

    assert_eq!(story(&game).node, "asks");
}

#[test]
fn an_answer_given_once_stays_given_when_the_story_is_begun_anew_or_the_game_is_loaded() {
    let mut game = begun(A_LOCKED_ROOM);

    comes_to_what_is_locked(&mut game);
    gives_and_comes_back(&mut game, "ask");

    assert_eq!(story(&game).offers, "stay");
    assert_eq!(
        listed(&game),
        [
            "ask true You have asked.",
            "buy true Too poor.",
            "stay false "
        ]
    );

    changes(&mut game, |story| story.is_put_back());
    comes_to_what_is_locked(&mut game);

    assert_eq!(story(&game).offers, "stay");

    let scene = Scene::read(A_LOCKED_ROOM, game.registry()).expect("a scene");
    let kept = game.world.resource::<Kept>().clone();
    let section = saved(&mut game, &scene);

    let mut back = come_back(A_LOCKED_ROOM, &section, kept);

    changes(&mut back, |story| story.is_put_back());
    comes_to_what_is_locked(&mut back);

    assert_eq!(story(&back).offers, "stay");
}

fn a_reader_chooses(game: &mut Game, chooses: &Chooses) {
    let of = ReadId(button(game, chooses).to_bits());

    is_asked_of(
        &mut game.world,
        Asking {
            of,
            what: Asks::ChoosesIt,
        },
    );
}

fn taped(game: &mut Game) -> Tape {
    let recorded = game.recorded();

    Tape::of(&recorded, &game.world.resource::<Bound>().0)
}

fn picks_on(tape: &Tape) -> Vec<Gesture> {
    tape.moments
        .values()
        .flat_map(|moment| &moment.does)
        .filter(|gesture| matches!(gesture, Gesture::Answers { .. } | Gesture::GoesOn(_)))
        .cloned()
        .collect()
}

fn where_it_ends(game: &mut Game) -> (Story, Kept, [f64; 3]) {
    let crate_at = game
        .world
        .get::<Place>(entity(game, "crate"))
        .expect("a place")
        .at;

    (
        story(game).clone(),
        game.world.resource::<Kept>().clone(),
        crate_at,
    )
}

fn replayed(tape: &Tape) -> (Story, Kept, [f64; 3]) {
    let mut game = begun(A_ROOM);
    let mut wound = Wound::of(tape.clone());

    changes(&mut game, |story| story.plays = true);

    for step in 0..tape.steps {
        wound.asks_what_is_due_at(step, &mut game);
        game.advance(A_SIXTIETH);
    }

    where_it_ends(&mut game)
}

#[test]
fn what_a_reader_presses_in_a_story_is_on_the_tape_and_played_again_with_it() {
    let played = |frames_a_second: u32| {
        let mut game = begun(A_ROOM);
        let mut had = BTreeSet::new();

        changes(&mut game, |story| story.plays = true);
        game.record();

        while game.world.resource::<Clock>().steps < 6 * STEPS_A_SECOND {
            let at = game.world.resource::<Clock>().steps;

            if at >= 90 && had.insert(90) {
                a_reader_chooses(&mut game, &Chooses::ToGoOn);
            }

            if at >= 150 && had.insert(150) {
                a_reader_chooses(&mut game, &Chooses::Answer(id("pays")));
            }

            game.advance(Duration::from_secs(1) / frames_a_second);
        }

        steps(&mut game, 2);

        let tape = taped(&mut game);

        (where_it_ends(&mut game), tape)
    };

    let [slow, usual, fast] = [30, 60, 144].map(played);
    let (ends, tape) = usual;
    let written = tape.written();
    let read = Tape::in_text(&written).expect("a text").expect("a tape");

    assert_eq!(slow.0, ends);
    assert_eq!(fast.0, ends);
    assert_eq!(ends.0.answered_by, 1);
    assert_eq!(ends.1.0.get("gold"), Some(&Said::Number(0.0)));
    assert_eq!(
        picks_on(&tape),
        [
            Gesture::GoesOn(id("talk")),
            Gesture::Answers {
                story: id("talk"),
                answer: id("pays"),
                by: None,
            },
        ]
    );
    assert!(written.contains("goes_on = \"talk\""), "{written}");
    assert!(
        written.contains("answers = [\"talk\", \"pays\"]"),
        "{written}"
    );
    assert_eq!(replayed(&read), ends);
}

#[test]
fn a_game_replayed_frame_by_frame_hears_what_a_reader_pressed() {
    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);
    steps(&mut game, 3);

    let mut again = begun(A_ROOM);

    comes_to_its_question(&mut again);
    steps(&mut again, 3);
    game.record();
    a_reader_chooses(&mut game, &Chooses::Answer(id("pays")));
    steps(&mut game, 30);

    for taped in game.recorded() {
        again.replay(&taped);
    }

    assert_eq!(story(&again), story(&game));
    assert_eq!(story(&again).answered_by, 1);
}

fn pointer_presses(game: &mut Game, of: Entity) {
    let [x, y] = game
        .world
        .resource::<Interface>()
        .place_to_press(of)
        .expect("it may be pressed");

    let at = Position {
        x: x.into(),
        y: y.into(),
    };
    let button = |press| Event::PointerButton {
        button: PointerButton::Left,
        press,
    };

    hears(
        game,
        &[Event::PointerEntered { at }, button(Press::Pressed)],
    );
    hears(game, &[button(Press::Released)]);
}

#[test]
fn an_answer_pressed_by_pointer_is_on_the_tape_and_one_chosen_by_keys_is_there_once() {
    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);
    steps(&mut game, 3);
    game.record();

    let helps = button(&mut game, &Chooses::Answer(id("helps")));

    pointer_presses(&mut game, helps);

    assert_eq!(
        picks_on(&taped(&mut game)),
        [Gesture::Answers {
            story: id("talk"),
            answer: id("helps"),
            by: None,
        }]
    );

    let mut game = begun(A_ROOM);

    comes_to_its_question(&mut game);
    steps(&mut game, 3);
    game.record();
    presses(&mut game, Key::ArrowDown);
    presses(&mut game, Key::Enter);

    assert_ne!(story(&game).node, "asks");

    let tape = taped(&mut game);

    assert_eq!(picks_on(&tape), []);
    assert!(
        tape.moments
            .values()
            .any(|moment| moment.holds.contains_key("choose")),
        "{tape:?}"
    );
}

fn pad_hears(game: &mut Game, event: Event) {
    hears(game, &[event]);
    steps(game, 2);
}

fn taps_the_pad(game: &mut Game, button: PadButton) {
    for press in [Press::Pressed, Press::Released] {
        pad_hears(
            game,
            Event::PadButton {
                pad: PadId(1),
                button,
                press,
            },
        );
    }
}

fn leans_the_stick_down(game: &mut Game) {
    for up in [-1.0, 0.0] {
        pad_hears(
            game,
            Event::PadStick {
                pad: PadId(1),
                side: Side::Left,
                to: Lean { right: 0.0, up },
            },
        );
    }
}

fn stands_on(game: &mut Game) -> Option<Chooses> {
    let on = game
        .world
        .resource::<Interface>()
        .reads(&game.world, String::new())
        .stands_on?;

    buttons(game)
        .into_iter()
        .find(|(button, _)| button.to_bits() == on.0)
        .map(|(_, pressed)| pressed.chooses)
}

#[test]
fn answers_are_chosen_by_a_pads_stick_and_button_from_the_first_to_the_last() {
    let mut game = begun(A_LOCKED_ROOM);
    let answer = |text: &str| Some(Chooses::Answer(id(text)));

    pad_hears(&mut game, Event::PadCame { pad: PadId(1) });
    comes_to_what_is_locked(&mut game);
    leans_the_stick_down(&mut game);

    assert_eq!(stands_on(&mut game), answer("ask"));

    leans_the_stick_down(&mut game);

    assert_eq!(
        stands_on(&mut game),
        answer("stay"),
        "the locked one is passed"
    );

    taps_the_pad(&mut game, PadButton::South);
    until(&mut game, |game| story(game).node == "heard");

    assert_eq!(story(&game).answered_by, 1);
}

#[test]
fn the_press_of_a_pad_that_goes_on_from_a_line_does_not_give_the_first_answer() {
    let mut game = begun(A_ROOM);

    pad_hears(&mut game, Event::PadCame { pad: PadId(1) });
    changes(&mut game, |story| story.plays = true);
    until(&mut game, |game| story(game).line == 1);
    steps(&mut game, 3);
    taps_the_pad(&mut game, PadButton::South);
    until(&mut game, |game| story(game).node == "asks");
    taps_the_pad(&mut game, PadButton::South);

    assert_eq!(story(&game).node, "asks");
    assert_eq!(story(&game).answered, "");
}

#[test]
fn a_scene_written_before_anyone_could_answer_leaves_it_to_the_host() {
    let game = begun(A_ROOM);

    assert_eq!(story(&game).chosen_by, "host");
}

fn picks_from_afar(game: &mut Game, player: u8, answer: &str) {
    Picks::takes(
        &mut game.world,
        Picked {
            story: id("talk"),
            chooses: Chooses::Answer(id(answer)),
            by: Player::numbered(player),
            question: Some(1),
        },
    );
}

#[test]
fn of_two_answers_at_once_the_hosts_is_taken_first_and_else_the_one_that_arrived_first() {
    let room = A_ROOM.replace("talk.toml\" }", "talk.toml\", chosen_by = \"anyone\" }");

    let mut game = begun(&room);

    comes_to_its_question(&mut game);
    steps(&mut game, 3);

    let helps = button(&mut game, &Chooses::Answer(id("helps")));

    game.world
        .resource_mut::<Wishes>()
        .asks(helps, Asks::ChoosesIt);
    picks_from_afar(&mut game, 2, "pays");
    steps(&mut game, 1);

    assert_eq!(story(&game).answered, "helps");
    assert_eq!(story(&game).answered_by, 1);

    let mut game = begun(&room);

    comes_to_its_question(&mut game);
    steps(&mut game, 3);
    picks_from_afar(&mut game, 3, "helps");
    picks_from_afar(&mut game, 2, "pays");
    steps(&mut game, 1);

    assert_eq!(story(&game).answered, "helps");
    assert_eq!(story(&game).answered_by, 3);
}
