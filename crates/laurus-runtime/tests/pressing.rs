use std::{fs, path::PathBuf, time::Duration};

use laurus_interface::Interface;
use laurus_platform::{Button, Modifiers, PadButton, PadId, Position};
use laurus_runtime::{
    Bound, Deck, Event, Fell, Game, Gesture, Key, Opened, Press, Rehearsal, Rehearsed, Scenario,
    Source, Tape, Taped,
};
use laurus_scene::{Id, Known, Name};

use crate::staging::Scratch;

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Pressed\"\nopens = \"menu.toml\"\n";

const MENU: &str = r#"
laurus = "scene"
version = 1

[entities.menu]
panel = { stands = "top-left", wide = 400.0, gap = 10.0 }

[entities.go]
parent = "menu"
panel = { rank = 1, wide = 200.0, high = 60.0 }
button = { tells = "go" }
script.file = "told.rhai"

[entities.off]
parent = "menu"
panel = { rank = 2, wide = 200.0, high = 60.0 }
button = { tells = "off", is_on = false }

[entities.gone]
parent = "menu"
panel = { rank = 3, wide = 200.0, high = 60.0, shown = false }
button = { tells = "gone" }

[entities.name]
parent = "menu"
panel = { rank = 4, wide = 300.0, high = 60.0 }
button = {}
field = {}
words = { says = "" }

[entities.word]
parent = "menu"
panel = { rank = 5, wide = 300.0, high = 60.0 }
button = {}
field = { is_secret = true }
words = { says = "" }

[entities.thing]
parent = "menu"
panel = { rank = 6, wide = 200.0, high = 60.0 }
button = {}
drags = { kind = "thing" }

[entities.place]
parent = "menu"
panel = { rank = 7, wide = 200.0, high = 60.0 }
takes = { kinds = "thing" }
script.file = "place.rhai"

[entities.list]
parent = "menu"
panel = { rank = 8, wide = 200.0, high = 60.0 }
scrolls = {}

[entities.first]
parent = "list"
panel = { rank = 1, wide = 200.0, high = 60.0 }
button = { tells = "first" }
script.file = "told.rhai"

[entities.second]
parent = "list"
panel = { rank = 2, wide = 200.0, high = 60.0 }
button = { tells = "second" }
script.file = "told.rhai"

[entities.below]
panel = { stands = "bottom-left", wide = 200.0, high = 60.0 }
button = { tells = "below" }

[entities.cover]
panel = { stands = "bottom-left", wide = 260.0, high = 90.0, rank = 2, opacity = 1.0 }

[entities.modal]
panel = { stands = "right", wide = 300.0, high = 300.0, keeps_to_itself = true, shown = false }

[entities.close]
parent = "modal"
panel = { wide = 200.0, high = 60.0 }
button = { tells = "close" }
script.file = "close.rhai"
"#;

const TOLD: &str = "fn told(what, about) { me.name = what; }\n";
const PLACE: &str = "fn sets_down(thing, place) { me.name = \"taken\"; }\n";
const CLOSE: &str =
    "fn told(what, about) { let modal = find(\"modal\"); modal.panel.shown = false; }\n";

const PRESSES: &str = r#"
fn a_button_is_pressed_and_hears_it() {
    click(find("go"));
    claim_equal(find("go").name, "go");
}

fn what_cannot_be_pressed_says_why() {
    for one in [["off", "off"], ["gone", "not shown"], ["below", "lies over it"], ["second", "out of its panel"]] {
        let why = "";

        try { click(find(one[0])); } catch(error) { why = `${error}`; }

        claim(why.contains(one[1]));
    }

    let why = "";

    try { click(find("menu")); } catch(error) { why = `${error}`; }

    claim(why.contains("no button"));
}

fn a_panel_that_keeps_to_itself_holds_the_others() {
    let modal = find("modal");

    modal.panel.shown = true;
    let why = "";

    try { click(find("go")); } catch(error) { why = `${error}`; }

    claim(why.contains("keeps to itself"));
    click(find("close"));
    claim(!modal.panel.shown);
    click(find("go"));
    claim_equal(find("go").name, "go");
}

fn a_field_is_typed_into() {
    let why = "";

    try { write("early"); } catch(error) { why = `${error}`; }

    claim(why.contains("no field"));

    let name = find("name");

    click(name);
    write("Ada Lovelace");
    key("Backspace");
    claim_equal(name.words.says, "Ada Lovelac");
    key("Control+KeyA");
    write("Grace");
    claim_equal(name.words.says, "Grace");
    key("Control+Enter");
}

fn a_thing_is_carried_to_its_place() {
    drag(find("thing"), find("place"));
    claim_equal(find("place").name, "taken");
}

fn the_wheel_brings_a_row_into_its_panel() {
    let second = find("second");
    let first = find("first");

    click(first);
    let at = pointer_at();
    claim(at != ());
    wheel(3.0);
    click(second);
    claim_equal(second.name, "second");
}

fn a_key_that_is_none_is_refused() {
    let why = "";

    try { key("Control+Nothing"); } catch(error) { why = `${error}`; }

    claim(why.contains("no key"));
}
"#;

const SMALL: &str = r#"
let screen = [640, 360];

fn a_screen_of_another_size_lays_out_as_a_window_of_it_would() {
    click(find("go"));
    claim_equal(find("go").name, "go");
    point(960.0, 540.0);
    claim_near(pointer_at().x, 960.0, 1.0);
}
"#;

const NO_SCREEN: &str = "let screen = [1.5, 10];\nfn never() {}\n";

struct Project(Scratch);

impl Project {
    fn holding(files: &[(&str, &str)]) -> Self {
        let project = Self(Scratch::with_a_scene());

        for (file, text) in [
            ("project.toml", PROJECT),
            ("menu.toml", MENU),
            ("told.rhai", TOLD),
            ("place.rhai", PLACE),
            ("close.rhai", CLOSE),
        ]
        .into_iter()
        .chain(files.iter().copied())
        {
            let path = project.0.path(file);

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        }

        project
    }

    fn plays(&self) -> Vec<Rehearsed> {
        let opened = Opened::at(&self.0.path("")).expect("a project");

        Rehearsal::of(opened, &self.0.folders(), || Ok(Game::default()))
            .expect("a rehearsal")
            .plays(None, |_| {})
            .expect("tests")
    }

    fn holds_all(&self) {
        for rehearsed in self.plays() {
            assert!(
                rehearsed.came.fell().is_none(),
                "{:?}: {}",
                rehearsed.case,
                rehearsed
                    .came
                    .fell()
                    .map_or_else(String::new, ToString::to_string)
            );
        }
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.path(file)
    }
}

#[test]
fn a_test_presses_types_drags_and_is_refused_as_a_person_would_be() {
    Project::holding(&[("tests/menu.rhai", PRESSES)]).holds_all();
}

#[test]
fn a_test_says_the_screen_it_plays_on_and_one_that_is_none_is_refused() {
    Project::holding(&[("tests/menu.rhai", SMALL)]).holds_all();

    let all = Project::holding(&[("tests/menu.rhai", NO_SCREEN)]).plays();

    assert!(matches!(all[0].came.fell(), Some(Fell::NotBegun { .. })));
}

fn middle_of(scenario: &Scenario, id: &str) -> Position {
    let world = &scenario.game.world;
    let of = world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is there");

    let [across, down] = world
        .resource::<Interface>()
        .place_to_press(of)
        .expect("it can be pressed");

    Position {
        x: f64::from(across),
        y: f64::from(down),
    }
}

fn pressed(scenario: &Scenario, id: &str) -> Vec<Vec<Event>> {
    let at = middle_of(scenario, id);
    let button = |press| Event::PointerButton {
        button: Button::Left,
        press,
    };

    vec![
        vec![Event::PointerMoved { to: at }, button(Press::Pressed)],
        vec![button(Press::Released)],
    ]
}

fn pressed_by_the_second(scenario: &Scenario, id: &str) -> Vec<Vec<Event>> {
    let at = middle_of(scenario, id);
    let button = |press| Event::PointerButton {
        button: Button::Right,
        press,
    };

    vec![
        vec![Event::PointerMoved { to: at }, button(Press::Pressed)],
        vec![button(Press::Released)],
    ]
}

fn typed(says: &str) -> Vec<Vec<Event>> {
    vec![vec![Event::Written {
        says: says.to_owned(),
    }]]
}

fn struck(key: Key, held: Modifiers) -> Vec<Vec<Event>> {
    let key = |press| Event::Key { key, press };

    vec![
        vec![Event::Modified(held), key(Press::Pressed)],
        vec![key(Press::Released), Event::Modified(Modifiers::default())],
    ]
}

fn tapped(key: Key) -> Vec<Vec<Event>> {
    struck(key, Modifiers::default())
}

fn pad_tapped(button: PadButton) -> Vec<Vec<Event>> {
    [Press::Pressed, Press::Released]
        .map(|press| {
            vec![Event::PadButton {
                pad: PadId(1),
                button,
                press,
            }]
        })
        .to_vec()
}

fn in_a_window(project: &Project, does: &[&str]) -> (Scenario, Vec<Taped>, Vec<String>, Deck) {
    let deck = Deck::default();
    let mut game = Game::default();

    game.is_taped_on(&deck);

    let mut scenario =
        Scenario::open_undrawn(&project.path("menu.toml"), &project.0.folders(), None, game)
            .expect("a scene");

    scenario.game.record();

    let frame = |scenario: &mut Scenario, events: &[Event]| {
        scenario.advance(Duration::from_micros(16_667), events);
    };

    let mut heard = Vec::new();

    let mut frame = |scenario: &mut Scenario, events: &[Event]| {
        frame(scenario, events);
        heard.push(name_of(&scenario.game, "rebind"));
    };

    frame(&mut scenario, &[]);

    for step in does {
        let events = match step.split_once(' ') {
            Some(("presses", id)) => pressed(&scenario, id),
            Some(("seconds", id)) => pressed_by_the_second(&scenario, id),
            Some(("types", says)) => typed(says),
            Some(("taps", key)) => tapped(Key::named(key).expect("a key")),
            Some(("pads", "shoulder")) => pad_tapped(PadButton::Back),
            Some(("waits", frames)) => vec![Vec::new(); frames.parse().expect("a count")],
            _ if *step == "blurs" => vec![vec![Event::Focused(false)], vec![Event::Focused(true)]],
            _ => struck(
                Key::Enter,
                Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            ),
        };

        for events in events {
            frame(&mut scenario, &events);
        }

        frame(&mut scenario, &[]);
    }

    let recorded = scenario.game.recorded();

    (scenario, recorded, heard, deck)
}

fn played_in_a_window(project: &Project, does: &[&str]) -> (Tape, Deck) {
    let (scenario, recorded, _, deck) = in_a_window(project, does);

    let tape = Tape::of(&recorded, &scenario.game.world.resource::<Bound>().0);

    (tape, deck)
}

#[test]
fn a_tape_holds_presses_and_typing_and_plays_them_again() {
    let project = Project::holding(&[(
        "tests/again.rhai",
        "fn plays_it_again() {\n    plays(\"menu.tape\");\n    claim_equal(find(\"go\").name, \"go\");\n    claim_equal(find(\"name\").words.says, \"Ada\");\n    claim_equal(find(\"word\").words.says, \"\");\n}\n",
    )]);
    let (tape, deck) = played_in_a_window(
        &project,
        &["presses go", "presses name", "types Ada", "done"],
    );

    let does: Vec<&Gesture> = tape
        .moments
        .values()
        .flat_map(|moment| &moment.does)
        .collect();

    assert!(does.contains(&&Gesture::Presses(Id::new("go").expect("an id"))));
    assert!(does.contains(&&Gesture::Says("Ada".to_owned())));
    assert!(does.contains(&&Gesture::Strikes("Control+Enter".to_owned())));
    assert_eq!(deck.tape(), tape);
    assert!(!deck.has_left_out_a_secret());

    tape.write(&project.path("tests/menu.tape"))
        .expect("a tape");

    assert_eq!(
        Tape::read(&project.path("tests/menu.tape")).expect("read"),
        tape
    );

    project.holds_all();
}

#[test]
fn what_is_typed_into_a_field_that_hides_its_letters_is_never_on_a_tape() {
    let project = Project::holding(&[]);
    let (tape, deck) = played_in_a_window(&project, &["presses word", "types hunter2", "done"]);

    assert!(deck.has_left_out_a_secret());
    assert!(!tape.written().contains("hunter2"));
    assert!(!deck.tape().written().contains("hunter2"));
    assert!(
        tape.moments
            .values()
            .flat_map(|moment| &moment.does)
            .all(|does| matches!(does, Gesture::Presses(_)))
    );
}

#[test]
fn a_tape_from_before_reads_as_it_did_and_what_no_tape_says_is_refused() {
    let before = "laurus = \"tape\"\nversion = 1\n\nsteps = 3\nmoments = [\n    { at = 0, holds = { walk = [0.0, 1.0] } },\n]\n";
    let tape = Tape::in_text(before).expect("text").expect("a tape");

    assert!(tape.moments[&0].does.is_empty());

    for does in [
        "{ presses = \"Not an id\" }",
        "{ says = 3 }",
        "{ strikes = \"Control+Nothing\" }",
        "{ takes_back = [1] }",
        "{ takes_back = [-1, 0] }",
        "{ says = \"a\", presses = \"go\" }",
        "{ presses_twice = \"Not an id\" }",
        "{ presses_twice = 3 }",
        "{ presses_twice = [\"go\"] }",
        "{ presses_second = \"\" }",
        "{ presses_second = true }",
        "{ binds = \"\" }",
        "{ binds = \"Nothing\" }",
        "{ binds = 3 }",
        "{ binds = [\"KeyG\"] }",
        "{ binds = \"KeyS+KeyS\" }",
        "{ binds = \"ControlLeft+ShiftLeft+KeyS\" }",
        "{ binds = \"KeyG\", presses = \"go\" }",
        "{ gives_up_binding = false }",
        "{ gives_up_binding = 1 }",
        "{ gives_up_binding = \"true\" }",
        "{ sings = \"a\" }",
        "{}",
    ] {
        let text = format!(
            "laurus = \"tape\"\nversion = 1\n\nsteps = 3\nmoments = [{{ at = 0, does = [{does}] }}]\n"
        );

        assert!(
            Tape::in_text(&text).expect("text").is_err(),
            "{does} was taken"
        );
    }
}

const HEARS_HOW: &str =
    "fn told(what, about, how) { me.name += if how == () { \"+press\" } else { `+${how}` }; }\n";

const HEARS_HOW_AND_STANDS: &str = "fn told(what, about, how) { me.name += `+${how}`; }\nfn stands_on(what, button) { me.name += \"+stood\"; }\n";

const HOW: &str = r#"
[entities.row]
panel = { stands = "top", wide = 200.0, high = 60.0 }
button = { tells = "row" }
script.file = "how.rhai"

[entities.box]
panel = { stands = "bottom", wide = 200.0, high = 60.0 }
button = { tells = "box" }
tick = {}
script.file = "how.rhai"

[entities.still]
panel = { stands = "top-right", wide = 100.0, high = 60.0 }
button = { tells = "still", is_on = false }
script.file = "how.rhai"

[entities.hid]
panel = { stands = "bottom-right", wide = 100.0, high = 60.0, shown = false }
button = { tells = "hid" }
script.file = "how.rhai"
"#;

fn hearing_how(files: &[(&str, &str)]) -> Project {
    let menu = format!("{MENU}{HOW}");
    let mut all = vec![("menu.toml", menu.as_str()), ("how.rhai", HEARS_HOW)];

    all.extend_from_slice(files);

    Project::holding(&all)
}

fn done_on(tape: &Tape) -> Vec<Gesture> {
    tape.moments
        .values()
        .flat_map(|moment| moment.does.clone())
        .collect()
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

#[test]
fn a_double_press_and_one_by_the_second_button_are_on_a_tape_and_played_again() {
    let project = hearing_how(&[(
        "tests/again.rhai",
        "fn plays_it_again() {\n    let row = find(\"row\");\n    plays(\"how.tape\");\n    claim_equal(row.name, \"+press+double+second\");\n}\n",
    )]);
    let (tape, deck) = played_in_a_window(&project, &["presses row", "presses row", "seconds row"]);

    assert_eq!(
        done_on(&tape),
        [
            Gesture::Presses(id("row")),
            Gesture::PressesTwice(id("row")),
            Gesture::PressesSecond(id("row")),
        ]
    );
    assert_eq!(deck.tape(), tape);

    tape.write(&project.path("tests/how.tape")).expect("a tape");

    assert_eq!(
        Tape::read(&project.path("tests/how.tape")).expect("read"),
        tape
    );

    project.holds_all();
}

const BY_HAND: &str = r#"laurus = "tape"
version = 1

steps = 8
moments = [
    { at = 1, does = [{ presses = "row" }] },
    { at = 2, does = [{ presses = "row" }] },
    { at = 3, does = [{ presses_second = "box" }, { presses_twice = "box" }] },
    { at = 4, does = [{ presses_twice = "row" }, { presses_second = "row" }, { presses_twice = "row" }] },
    { at = 5, does = [{ presses_twice = "still" }, { presses_second = "still" }, { presses_twice = "hid" }, { presses_second = "hid" }, { presses_twice = "nobody" }, { presses_second = "nobody" }] },
]
"#;

#[test]
fn a_replayed_double_is_told_without_a_clock_and_two_single_presses_stay_single() {
    let project = hearing_how(&[
        ("tests/how.tape", BY_HAND),
        (
            "tests/again.rhai",
            "fn plays_it_by_hand() {\n    let row = find(\"row\");\n    let one = find(\"box\");\n    plays(\"how.tape\");\n    claim_equal(row.name, \"+press+press+double+second+double\");\n    claim_equal(one.name, \"+second+double\");\n    claim(one.tick.is_ticked);\n    claim_equal(find(\"still\").name, ());\n    claim_equal(find(\"hid\").name, ());\n}\n",
        ),
    ]);

    project.holds_all();
}

const ONLY_SECOND: &str = r#"laurus = "tape"
version = 1

steps = 4
moments = [
    { at = 1, does = [{ presses_second = "box" }, { presses_second = "name" }] },
]
"#;

#[test]
fn a_replayed_press_by_the_second_button_chooses_ticks_types_and_stands_on_nothing() {
    let project = hearing_how(&[
        ("how.rhai", HEARS_HOW_AND_STANDS),
        ("tests/how.tape", ONLY_SECOND),
        (
            "tests/again.rhai",
            "fn plays_a_second_press() {\n    let one = find(\"box\");\n    plays(\"how.tape\");\n    claim_equal(one.name, \"+second\");\n    claim(!one.tick.is_ticked);\n    let why = \"\";\n    try { write(\"x\"); } catch(error) { why = `${error}`; }\n    claim(why.contains(\"no field\"));\n}\n",
        ),
    ]);

    project.holds_all();
}

#[test]
fn a_tape_played_and_recorded_again_gives_the_same_gestures() {
    let project = hearing_how(&[(
        "tests/again.rhai",
        "fn plays_it_again() {\n    plays(\"how.tape\");\n}\n",
    )]);
    let (tape, _) = played_in_a_window(
        &project,
        &[
            "presses row",
            "presses row",
            "seconds box",
            "presses box",
            "presses box",
            "presses box",
        ],
    );

    assert_eq!(
        done_on(&tape),
        [
            Gesture::Presses(id("row")),
            Gesture::PressesTwice(id("row")),
            Gesture::PressesSecond(id("box")),
            Gesture::Presses(id("box")),
            Gesture::PressesTwice(id("box")),
            Gesture::Presses(id("box")),
        ]
    );

    tape.write(&project.path("tests/how.tape")).expect("a tape");

    let deck = Deck::default();
    let opened = Opened::at(&project.path("")).expect("a project");
    let taped = deck.clone();

    let rehearsed = Rehearsal::of(opened, &project.0.folders(), move || {
        let mut game = Game::default();

        game.is_taped_on(&taped);

        Ok(game)
    })
    .expect("a rehearsal")
    .plays(None, |_| {})
    .expect("tests");

    assert!(rehearsed.iter().all(|one| one.came.fell().is_none()));
    assert_eq!(done_on(&deck.tape()), done_on(&tape));
}

fn name_of(game: &Game, button: &str) -> String {
    let Some(of) = game.world.resource::<Known>().entity(&id(button)) else {
        return String::new();
    };

    game.world
        .get::<Name>(of)
        .map(|name| name.0.clone())
        .unwrap_or_default()
}

#[test]
fn what_was_kept_of_frames_with_both_presses_plays_again_telling_each_once() {
    let project = hearing_how(&[]);
    let opened = || {
        let mut scenario = Scenario::open_undrawn(
            &project.path("menu.toml"),
            &project.0.folders(),
            None,
            Game::default(),
        )
        .expect("a scene");

        scenario.advance(Duration::from_micros(16_667), &[]);
        scenario
    };

    let mut played = opened();
    let mut again = opened();

    played.game.record();

    for step in ["presses", "presses", "seconds"] {
        let events = match step {
            "presses" => pressed(&played, "row"),
            _ => pressed_by_the_second(&played, "row"),
        };

        for events in events {
            played.advance(Duration::from_micros(16_667), &events);
        }
    }

    played.advance(Duration::from_micros(16_667), &[]);

    for frame in played.game.recorded() {
        again.game.replay(&frame);
    }

    assert_eq!(name_of(&played.game, "row"), "+press+double+second");
    assert_eq!(name_of(&again.game, "row"), "+press+double+second");
}

const BINDING_MENU: &str = r#"
laurus = "scene"
version = 1

[entities.menu]
panel = { stands = "top-left", wide = 400.0, gap = 10.0 }

[entities.rebind]
parent = "menu"
panel = { rank = 1, wide = 200.0, high = 60.0 }
button = { tells = "rebind" }
script.file = "binds.rhai"

[entities.take]
parent = "menu"
panel = { rank = 2, wide = 200.0, high = 60.0 }
button = { tells = "take" }
script.file = "binds.rhai"
"#;

const BINDS: &str = r#"
fn begins() {
    if me.button.tells == "rebind" {
        asks("jump", "KeyJ, PadNorth");
        asks("duck", "KeyC");
    }
}

fn now_bound() {
    for one in actions() {
        if one.id == "scripted/jump" {
            return `${one.keyboard}/${one.pad}/${one.is_listening}`;
        }
    }
}

fn told(what, with_it) {
    if what == "rebind" { bind("scripted/jump"); return; }
    if what == "take" { settle_clash("take"); return; }
    if what == "tired" { give_up_binding(); return; }

    me.name += `|${what}=${now_bound()}`;
}
"#;

fn binding(files: &[(&str, &str)]) -> Project {
    let mut all = vec![("menu.toml", BINDING_MENU), ("binds.rhai", BINDS)];

    all.extend_from_slice(files);

    Project::holding(&all)
}

fn source(name: &str) -> Source {
    Source::named(name).expect("a source")
}

fn listening_on_a_tape(tape: &Tape) -> Vec<Gesture> {
    let mut done = done_on(tape);

    done.retain(|one| matches!(one, Gesture::Binds(_) | Gesture::GivesUpBinding));
    done
}

fn claims_it_is_told(project: Project, tape: &Tape, told: &str) {
    let case = format!(
        "fn plays_it_again() {{\n    plays(\"bind.tape\");\n    claim_equal(find(\"rebind\").name, {told:?});\n}}\n"
    );

    tape.write(&project.path("tests/bind.tape"))
        .expect("a tape");
    fs::write(project.path("tests/again.rhai"), case).expect("a case");

    assert_eq!(
        &Tape::read(&project.path("tests/bind.tape")).expect("read"),
        tape
    );

    project.holds_all();
}

fn recorded_again(project: &Project, tape: &Tape) -> Tape {
    let case = "fn plays_it_again() {\n    plays(\"bind.tape\");\n}\n";

    tape.write(&project.path("tests/bind.tape"))
        .expect("a tape");
    fs::write(project.path("tests/again.rhai"), case).expect("a case");

    let deck = Deck::default();
    let opened = Opened::at(&project.path("")).expect("a project");
    let taped = deck.clone();

    let rehearsed = Rehearsal::of(opened, &project.0.folders(), move || {
        let mut game = Game::default();

        game.is_taped_on(&taped);

        Ok(game)
    })
    .expect("a rehearsal")
    .plays(None, |_| {})
    .expect("tests");

    assert!(rehearsed.iter().all(|one| one.came.fell().is_none()));

    deck.tape()
}

fn heard_and_played_again(does: &[&str], on_the_tape: &[Gesture]) -> String {
    heard_and_played_again_by(binding(&[]), does, on_the_tape)
}

fn heard_and_played_again_by(project: Project, does: &[&str], on_the_tape: &[Gesture]) -> String {
    let (scenario, recorded, heard, deck) = in_a_window(&project, does);

    let tape = Tape::of(&recorded, &scenario.game.world.resource::<Bound>().0);
    let told = heard.last().expect("a frame").clone();

    assert_eq!(listening_on_a_tape(&tape), on_the_tape);
    assert_eq!(deck.tape(), tape);
    assert_eq!(recorded_again(&project, &tape), tape);

    let settings = project.0.folders().settings;

    claims_it_is_told(project, &tape, &told);

    assert!(fs::read_dir(settings).map_or(true, |mut written| written.next().is_none()));

    told
}

#[test]
fn a_press_bind_waited_for_is_on_a_tape_and_binds_again() {
    let told = heard_and_played_again(
        &["presses rebind", "taps KeyK"],
        &[Gesture::Binds(source("KeyK"))],
    );

    assert_eq!(told, "|bound=K/Pad North/false");
}

#[test]
fn a_pad_button_bind_waited_for_is_on_a_tape_and_binds_again() {
    let told = heard_and_played_again(
        &["presses rebind", "pads shoulder"],
        &[Gesture::Binds(source("PadBack"))],
    );

    assert!(told.starts_with("|bound=J/"), "{told}");
    assert!(!told.contains("North"), "{told}");
}

#[test]
fn a_clash_bound_from_a_tape_is_told_and_waits_to_be_settled() {
    let told = heard_and_played_again(
        &["presses rebind", "taps KeyC", "presses take"],
        &[Gesture::Binds(source("KeyC"))],
    );

    assert_eq!(
        told,
        "|binding clashes=J/Pad North/false|bound=C/Pad North/false"
    );
}

#[test]
fn a_listening_given_up_by_escape_the_settings_key_or_the_focus_is_on_a_tape() {
    for gives_up in ["taps Escape", "taps F10", "blurs"] {
        let told =
            heard_and_played_again(&["presses rebind", gives_up], &[Gesture::GivesUpBinding]);

        assert_eq!(told, "|binding given up=J/Pad North/false", "{gives_up}");
    }
}

#[test]
fn a_listening_ended_by_time_or_by_the_script_leaves_nothing_on_a_tape() {
    let gives_up_itself = BINDS.replace(
        "bind(\"scripted/jump\"); return;",
        "bind(\"scripted/jump\"); after(0.5, \"tired\"); return;",
    );
    let does = ["presses rebind", "waits 700", "taps KeyK"];

    for project in [
        binding(&[]),
        binding(&[("binds.rhai", gives_up_itself.as_str())]),
    ] {
        let told = heard_and_played_again_by(project, &does, &[]);

        assert_eq!(told, "|binding given up=J/Pad North/false");
    }
}

#[test]
fn a_rerun_hears_a_binding_once_and_in_the_frame_it_was_heard() {
    let project = binding(&[]);
    let (played, recorded, heard, _) = in_a_window(
        &project,
        &[
            "presses rebind",
            "taps KeyC",
            "presses take",
            "presses rebind",
            "taps Escape",
        ],
    );
    let mut again = Scenario::open_undrawn(
        &project.path("menu.toml"),
        &project.0.folders(),
        None,
        Game::default(),
    )
    .expect("a scene");

    let replayed: Vec<String> = recorded
        .iter()
        .map(|taped| {
            again.game.replay(taped);
            name_of(&again.game, "rebind")
        })
        .collect();

    assert_eq!(replayed, heard);
    assert_eq!(
        replayed.last().expect("a frame").matches("|bound").count(),
        1
    );
    assert_eq!(
        again.game.world.resource::<Bound>().0.changes(),
        played.game.world.resource::<Bound>().0.changes()
    );
}

const BOUND_BY_HAND: &str = r#"laurus = "tape"
version = 1

steps = 200
moments = [
    { at = 1, does = [{ presses = "rebind" }] },
    { at = 120, does = [{ binds = "KeyG" }] },
    { at = 130, does = [{ presses = "rebind" }] },
    { at = 190, does = [{ gives_up_binding = true }] },
]
"#;

#[test]
fn a_binding_from_a_tape_counts_as_a_press_of_the_person() {
    let answers = BINDS.replace(
        "me.name +=",
        "try { restore_action(with_it.id); me.name += \"+answered\"; } catch (e) {}\n    me.name +=",
    );
    let project = binding(&[("binds.rhai", answers.as_str())]);
    let tape = Tape::in_text(BOUND_BY_HAND).expect("text").expect("a tape");

    claims_it_is_told(
        project,
        &tape,
        "+answered|bound=J/Pad North/false+answered|binding given up=J/Pad North/false",
    );
}

#[test]
fn a_binding_where_nothing_listens_does_nothing_and_is_not_recorded_again() {
    let project = binding(&[]);
    let tape = Tape::in_text(
        "laurus = \"tape\"\nversion = 1\n\nsteps = 4\nmoments = [{ at = 1, does = [{ binds = \"KeyG\" }, { gives_up_binding = true }] }]\n",
    )
    .expect("text")
    .expect("a tape");

    assert!(done_on(&recorded_again(&project, &tape)).is_empty());

    let case = "fn plays_it_to_nobody() {\n    let one = find(\"rebind\");\n    plays(\"bind.tape\");\n    claim_equal(one.name, ());\n}\n";

    fs::write(project.path("tests/again.rhai"), case).expect("a case");
    project.holds_all();
}
