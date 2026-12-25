use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use bevy_ecs::entity::Entity;
use laurus_interface::{Panel, Words};
use laurus_physics::{Boat, Body, Seating, Solid, Vehicle, Walker, Wheel};
use laurus_scene::{Id, Known, KnownAs, Lamp, Place, Registry, Scene, View, Written};
use laurus_script::{
    Dice, Faults, Gives, Hook, LONGEST_TEXT, Later, MOST_IN_A_LIST, MOST_IN_A_TABLE, Said, Script,
    Scripting, Scripts, Takes, Told, Verb, hook_written, part_example, scripts_answer,
};

use crate::{
    ahead,
    attending::THAT_ONLY_ASK,
    beheld, brought, cables, choices,
    course::{self, Wished},
    cutscenes, decals, driving, eased_fields, figures, films, flooding,
    game::Game,
    interface, jolts, late, lights, minds, motion, music, navigation, net,
    panning::{self, Pans},
    particles, players,
    prefabs::PrefabFiles,
    project_tables::{self, ProjectTables},
    ragdolls, record, regions,
    roots::Roots,
    shared_values, sighting, sketches, slowing,
    sound::led,
    speech, sprites, stories, talkover, verbs, voices,
    watch::Watcher,
    weather,
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FILE: &str = "example.rhai";
const LANTERN: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.lantern]\nlamp = {}\n";

const PRICES: &str = "apple = 2\npear = 3\n";

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-examples-{}-{}",
            process::id(),
            SCRATCHES.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");
        fs::write(folder.join("lantern.toml"), LANTERN).expect("a prefab");
        fs::write(folder.join("prices.toml"), PRICES).expect("a table");

        Self(folder)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn id(id: &str) -> Id {
    Id::new(id).expect("an id")
}

fn at(at: [f64; 3]) -> Written {
    Written::default().with(&Place {
        at,
        ..Place::default()
    })
}

fn below(parent: &str, place: [f64; 3]) -> Written {
    Written {
        parent: Some(id(parent)),
        ..at(place)
    }
}

fn small_world() -> Scene {
    let entities = [
        (
            "floor",
            at([0.0, -0.5, 0.0]).with(&Solid {
                size: [40.0, 1.0, 40.0],
                ..Solid::default()
            }),
        ),
        (
            "crate",
            at([0.0, 0.5, -3.0])
                .with(&Solid::default())
                .with(&Body::default()),
        ),
        ("guard", at([3.0, 0.0, 0.0]).with(&Walker::default())),
        ("door", at([0.0, 0.0, -6.0])),
        (
            "eyes",
            at([0.0, 0.0, 6.0])
                .with(&View::default())
                .with(&Pans::default()),
        ),
        ("lamp", at([0.0, 3.0, 0.0]).with(&Lamp::default())),
        (
            "label",
            Written::default()
                .with(&Panel::default())
                .with(&Words::default()),
        ),
        (
            "car",
            at([8.0, 0.6, 0.0])
                .with(&Solid {
                    size: [1.6, 0.4, 3.6],
                    ..Solid::default()
                })
                .with(&Body::default())
                .with(&Vehicle::default()),
        ),
        (
            "seat",
            below("car", [-0.4, 0.6, 0.2]).with(&Seating::default()),
        ),
        (
            "wheel-1",
            below("car", [-0.8, -0.2, -1.2]).with(&Wheel::default()),
        ),
        (
            "wheel-2",
            below("car", [0.8, -0.2, -1.2]).with(&Wheel::default()),
        ),
        (
            "wheel-3",
            below("car", [-0.8, -0.2, 1.2]).with(&Wheel::default()),
        ),
        (
            "wheel-4",
            below("car", [0.8, -0.2, 1.2]).with(&Wheel::default()),
        ),
        (
            "boat",
            at([-8.0, 0.6, 0.0])
                .with(&Solid {
                    size: [1.8, 0.8, 4.8],
                    ..Solid::default()
                })
                .with(&Body::default())
                .with(&Boat::default()),
        ),
        (
            "scripted",
            at([0.0, 0.0, 2.0]).with(&Script {
                file: FILE.to_owned(),
                ..Script::default()
            }),
        ),
    ];

    Scene {
        entities: entities
            .into_iter()
            .map(|(name, written)| (id(name), written))
            .collect(),
        ..Scene::default()
    }
}

fn faults_of(game: &Game) -> Vec<String> {
    game.world
        .resource::<Faults>()
        .0
        .iter()
        .map(|(_, error)| {
            let mut said = error.to_string();
            let mut cause = std::error::Error::source(error);

            while let Some(because) = cause {
                said.push_str(": ");
                said.push_str(&because.to_string());
                cause = because.source();
            }

            said
        })
        .collect()
}

fn played(scratch: &Scratch, text: &str, called: Option<Hook>) -> Result<Game, Vec<String>> {
    let mut game = Game::default();

    game.world.insert_resource(PrefabFiles::within(Roots::of(
        &scratch.0.join("scene.toml"),
        None,
        &scratch.0,
    )));
    game.world.insert_resource(ProjectTables::within(
        Roots::of(&scratch.0.join("scene.toml"), None, &scratch.0),
        &Watcher::default(),
    ));
    game.world
        .resource_mut::<Scripts>()
        .read(FILE, text)
        .map_err(|error| vec![error.to_string()])?;
    game.begin(&small_world())
        .map_err(|error| vec![error.to_string()])?;

    if let Some(hook) = called {
        let floor = game
            .world
            .resource::<Known>()
            .entity(&id("floor"))
            .expect("a floor");
        let given: Vec<Said> = hook
            .takes()
            .iter()
            .map(|(name, takes)| match *name {
                "player" => Said::Count(1),
                _ => sample(*takes, floor),
            })
            .collect();

        scripts_answer(&mut game.world, hook, &given);
    }

    for _ in 0..3 {
        game.advance(A_SIXTIETH);
    }

    let faults = faults_of(&game);

    if faults.is_empty() {
        Ok(game)
    } else {
        Err(faults)
    }
}

fn sample(takes: Takes, entity: Entity) -> Said {
    match takes {
        Takes::Flag => Said::Flag(true),
        Takes::Number => Said::Number(0.25),
        Takes::Text | Takes::Passed | Takes::Ids => Said::Text("open".to_owned()),
        Takes::Vector | Takes::VectorOrEntity => Said::Vector(glam::DVec3::Y),
        Takes::Table => Said::Table(BTreeMap::new()),
        Takes::Entity | Takes::EntityOrNothing => Said::Entity(entity),
        Takes::Anything => Said::Nothing,
    }
}

fn within_a_hook(example: &str) -> String {
    format!("fn begins() {{\n{example}\n}}\n")
}

fn skipped_in_quotes(letters: &[char], mut at: usize) -> usize {
    let quote = letters[at];

    at += 1;

    while at < letters.len() && letters[at] != quote {
        at += usize::from(letters[at] == '\\') + 1;
    }

    at + 1
}

fn given_at(letters: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    let mut commas = 0;
    let mut is_empty = true;
    let mut at = open;

    while at < letters.len() {
        match letters[at] {
            '"' | '`' => {
                is_empty = false;
                at = skipped_in_quotes(letters, at);

                continue;
            }

            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 1 => return Some(if is_empty { 0 } else { commas + 1 }),
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 1 => commas += 1,
            letter if depth >= 1 && !letter.is_whitespace() => is_empty = false,
            _ => {}
        }

        at += 1;
    }

    None
}

fn calls(example: &str, name: &str, given: usize) -> bool {
    let letters: Vec<char> = example.chars().collect();
    let named: Vec<char> = name.chars().collect();
    let is_a_letter = |letter: char| letter.is_alphanumeric() || letter == '_';

    (0..letters.len()).any(|at| {
        let after = at + named.len();
        let before = at.checked_sub(1).map(|before| letters[before]);

        letters[at..].starts_with(&named)
            && letters.get(after) == Some(&'(')
            && before.is_none_or(|before| !is_a_letter(before))
            && given_at(&letters, after)
                .is_some_and(|counted| counted + usize::from(before == Some('.')) == given)
    })
}

fn called_as(hook: Hook) -> String {
    let written = hook_written(hook).pop().expect("it is written somehow");

    written
        .split_once(" gives ")
        .map_or_else(|| written.clone(), |(called, _)| called.to_owned())
}

fn says_one_line(says: &str) -> bool {
    !says.is_empty() && !says.contains('\n') && says.ends_with('.')
}

#[test]
fn an_example_is_found_to_call_a_verb_only_with_as_many_as_it_takes() {
    assert!(calls("tell(find(\"door\"), \"open, now\");", "tell", 2));
    assert!(calls(
        "let label = find(\"label\");\n\nlabel.fade(0.0, 0.5, \"out\");",
        "fade",
        4
    ));
    assert!(calls("make();", "make", 0));
    assert!(calls("let one = make(\"one\");", "make", 1));
    assert!(calls("rumble(0.4, [1, 2].len(), `${1, 2}`);", "rumble", 3));

    assert!(!calls("tell(find(\"door\"));", "tell", 2));
    assert!(!calls("remake();", "make", 0));
    assert!(!calls("make;", "make", 0));
}

#[test]
fn every_verb_hook_and_handle_says_what_it_does_and_shows_it_in_an_example() {
    let scripting = Game::default().scripting();
    let mut untold = Vec::new();

    for verb in &scripting.verbs {
        if !says_one_line(verb.says) || !calls(verb.example, verb.name, verb.takes.len()) {
            untold.push(verb.signature().to_string());
        }
    }

    for hook in &scripting.hooks {
        if !says_one_line(hook.says()) || !hook.example().starts_with(called_as(*hook).as_str()) {
            untold.push(hook.name().to_owned());
        }
    }

    for handle in &scripting.handles {
        if !says_one_line(handle.says) {
            untold.push(handle.name.to_owned());
        }

        for member in handle.members {
            if !says_one_line(member.says) || !member.example.contains(member.name) {
                untold.push(member.written_of(handle));
            }
        }
    }

    for part in &scripting.parts {
        if !says_one_line(part.says) {
            untold.push(part.name.to_owned());
        }

        for field in part.fields {
            if !says_one_line(field.says) {
                untold.push(format!("{}.{}", part.name, field.name));
            }
        }
    }

    assert!(untold.is_empty(), "{untold:#?}");
}

#[test]
fn every_example_runs_in_a_small_world() {
    let scratch = Scratch::new();
    let scripting = Game::default().scripting();
    let mut wrong = Vec::new();

    let mut runs = |what: String, text: String, called: Option<Hook>| {
        if let Err(faults) = played(&scratch, &text, called) {
            wrong.push((what, text, faults));
        }
    };

    for verb in &scripting.verbs {
        runs(
            verb.signature().to_string(),
            within_a_hook(verb.example),
            None,
        );
    }

    for hook in &scripting.hooks {
        let called = (*hook != Hook::Begins).then_some(*hook);

        runs(hook.name().to_owned(), hook.example().to_owned(), called);
    }

    for handle in &scripting.handles {
        for member in handle.members {
            runs(
                member.written_of(handle),
                within_a_hook(member.example),
                None,
            );
        }
    }

    for part in &scripting.parts {
        runs(
            part.name.to_owned(),
            within_a_hook(&part_example(part)),
            None,
        );
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_verb_that_gives_what_it_did_not_say_is_refused() {
    const LIES: Verb = Verb {
        name: "lies",
        takes: &[],
        gives: laurus_script::Gives::Number,
        refuses: &[],
        says: "Gives a word where it says a number.",
        example: "lies();",
        does: |_, _| Ok(Said::Text("seven".to_owned())),
    };

    let mut game = Game::default();

    game.verbs(&[LIES]);
    game.world
        .resource_mut::<Scripts>()
        .read(FILE, &within_a_hook("lies();"))
        .expect("a script");
    game.begin(&small_world()).expect("it begins");

    let faults = faults_of(&game);

    assert_eq!(faults.len(), 1);
    assert!(
        faults[0].contains("lies gave what is not a number"),
        "{faults:?}"
    );
}

#[test]
fn the_description_lists_every_verb_the_runtime_registers() {
    let game = Game::default();
    let scripting = game.scripting();

    let known = |verbs: &[Verb]| -> BTreeSet<(&'static str, usize)> {
        verbs
            .iter()
            .map(|verb| (verb.name, verb.takes.len()))
            .collect()
    };

    let described = known(&scripting.verbs);
    let registered = known(game.world.resource::<Scripts>().verbs());
    let declared: BTreeSet<_> = [
        laurus_script::VERBS,
        verbs::VERBS,
        brought::VERBS,
        players::VERBS,
        lights::VERBS,
        course::VERBS,
        ahead::VERBS,
        choices::VERBS_OF_SETTINGS,
        choices::VERBS_OF_ACTIONS,
        late::VERBS,
        slowing::VERBS,
        weather::VERBS,
        jolts::VERBS,
        eased_fields::VERBS,
        sketches::VERBS,
        beheld::VERBS,
        record::VERBS,
        project_tables::VERBS,
        net::VERBS,
        net::with_others::VERBS,
        motion::VERBS,
        motion::VERBS_OF_MORPHS,
        motion::VERBS_OF_LANDINGS,
        figures::VERBS,
        interface::VERBS,
        interface::VERBS_OF_HANDLING,
        films::VERBS,
        led::VERBS,
        cutscenes::VERBS,
        stories::VERBS,
        sprites::VERBS,
        sprites::PAINTING_VERBS,
        driving::VERBS,
        navigation::VERBS,
        minds::VERBS,
        music::VERBS,
        ragdolls::VERBS,
        flooding::VERBS,
        regions::VERBS,
        panning::VERBS,
        sighting::VERBS,
        shared_values::VERBS,
        particles::VERBS,
        decals::VERBS,
        speech::VERBS,
        voices::VERBS,
        cables::VERBS,
        talkover::VERBS,
    ]
    .into_iter()
    .flat_map(known)
    .collect();

    assert_eq!(described, registered);
    assert_eq!(described, declared);
    assert_eq!(scripting.verbs.len(), described.len());
    assert!(scripting.parts.iter().any(|part| part.name == "walker"));
    assert_eq!(scripting.hooks, Hook::ALL);
}

#[test]
fn the_reference_of_one_name_says_all_that_is_called_so_and_nothing_else() {
    let scripting = Game::default().scripting();
    let of = |name: &str| scripting.reference_of(name).expect(name);

    let begins = of("begins");
    let lamp = of("lamp");

    assert!(begins.contains("fn begins()"), "{begins}");
    assert!(!begins.contains("each_frame"), "{begins}");
    assert!(lamp.contains("lumens"), "{lamp}");
    assert_eq!(scripting.reference_of("nobody"), None);

    for name in scripting.verb_names() {
        assert!(of(name).contains(name), "{name}");
    }
}

#[test]
fn the_reference_says_every_verb_hook_handle_and_part_in_markdown_and_in_html() {
    let scripting: Scripting = Game::default().scripting();

    let markdown = scripting.reference_in_markdown();
    let html = scripting.reference_in_html();

    for name in scripting
        .verb_names()
        .into_iter()
        .map(|name| format!("verb-{name}"))
        .chain(
            scripting
                .hooks
                .iter()
                .map(|hook| format!("hook-{}", hook.name())),
        )
        .chain(
            scripting
                .handles
                .iter()
                .map(|handle| format!("handle-{}", handle.name)),
        )
        .chain(
            scripting
                .parts
                .iter()
                .map(|part| format!("part-{}", part.name)),
        )
    {
        assert!(
            markdown.contains(&format!("<a id=\"{name}\"></a>")),
            "{name}"
        );
        assert!(html.contains(&format!(" id=\"{name}\">")), "{name}");
    }

    let in_markdown = |says: &str| says.replace('<', "\\<");
    let in_html = |says: &str| {
        says.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };

    for verb in &scripting.verbs {
        assert!(markdown.contains(verb.example), "{}", verb.name);
        assert!(markdown.contains(&in_markdown(verb.says)), "{}", verb.name);
    }

    for part in &scripting.parts {
        assert!(markdown.contains(&in_markdown(part.says)), "{}", part.name);
        assert!(html.contains(&in_html(part.says)), "{}", part.name);

        for field in part.fields {
            assert!(
                markdown.contains(&in_markdown(field.says)),
                "{}.{}",
                part.name,
                field.name
            );
            assert!(
                html.contains(&in_html(field.says)),
                "{}.{}",
                part.name,
                field.name
            );
        }
    }

    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("let door = find(&quot;door&quot;);"));
    assert!(!html.contains("find(\"door\")"));
}

fn asked(verb: &Verb) -> String {
    let given: Vec<&str> = verb
        .takes
        .iter()
        .map(|(_, takes)| match takes {
            Takes::Flag => "true",
            Takes::Number => "0.25",
            Takes::Text | Takes::Passed | Takes::Ids => "\"open\"",
            Takes::Vector => "vec(0, 1, 0)",
            Takes::Table => "#{}",
            Takes::Entity | Takes::EntityOrNothing | Takes::VectorOrEntity => "who",
            Takes::Anything => "()",
        })
        .collect();

    format!(
        "fn told(what, with_it) {{
    for who in [\"crate\", \"guard\", \"label\", \"car\", \"seat\", \"boat\", \"scripted\"] {{
        let who = find(who);

        try {{ {}({}) }} catch {{ }}
    }}
}}
",
        verb.name,
        given.join(", ")
    )
}

#[test]
fn a_verb_the_condition_of_a_mark_may_call_leaves_the_world_as_it_was() {
    let scratch = Scratch::new();
    let scripting = Game::default().scripting();

    for name in laurus_script::THAT_ONLY_ASK.iter().chain(THAT_ONLY_ASK) {
        let forms: Vec<&Verb> = scripting.verbs_named(name).collect();

        assert!(!forms.is_empty(), "there is no verb {name}");

        for verb in forms {
            assert_ne!(verb.gives, Gives::Nothing, "{verb}");

            let mut game = played(&scratch, &asked(verb), None).expect("a game");

            let stands = |game: &mut Game| {
                let registry = game.registry().clone();
                let world = &mut game.world;
                let waits = (
                    world.resource::<Told>().0.len(),
                    world.resource::<Later>().waiting.len(),
                    world.resource::<Wished>().0.len(),
                );

                (
                    Scene::of(world, &registry),
                    world.resource::<Dice>().0,
                    waits,
                )
            };

            let before = stands(&mut game);

            scripts_answer(
                &mut game.world,
                Hook::Told,
                &[Said::Text("ask".to_owned()), Said::Nothing],
            );

            let after = stands(&mut game);

            assert_eq!(faults_of(&game), Vec::<String>::new(), "{verb}");
            assert!(before == after, "{verb} changes the world");
        }
    }
}

fn scripted_at(game: &Game) -> [f64; 3] {
    let scripted = game
        .world
        .resource::<Known>()
        .entity(&id("scripted"))
        .expect("the scripted one");

    game.world.get::<Place>(scripted).expect("a place").at
}

#[test]
fn a_table_a_script_cannot_take_ends_the_call_and_leaves_the_script_on_and_is_told_once() {
    let scratch = Scratch::new();
    let text = "let tried = 0;\n\nfn each_frame(seconds) {\n    tried += 1;\n    me.place.at.x = tried;\n    table_of(\"nothing.toml\");\n    me.place.at.x = 100;\n}\n";

    let Err(faults) = played(&scratch, text, None) else {
        panic!("the call is said to have failed");
    };

    let mut game = Game::default();

    game.world.insert_resource(PrefabFiles::within(Roots::of(
        &scratch.0.join("scene.toml"),
        None,
        &scratch.0,
    )));
    game.world.insert_resource(ProjectTables::within(
        Roots::of(&scratch.0.join("scene.toml"), None, &scratch.0),
        &Watcher::default(),
    ));
    game.world
        .resource_mut::<Scripts>()
        .read(FILE, text)
        .expect("a script");
    game.begin(&small_world()).expect("begun");

    for _ in 0..3 {
        game.advance(A_SIXTIETH);
    }

    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(faults[0].contains("nothing.toml"), "{faults:#?}");
    assert!(scripted_at(&game)[0] >= 3.0);
}

#[test]
fn a_fault_of_another_kind_after_a_table_was_refused_still_switches_the_script_off() {
    let scratch = Scratch::new();
    let text = "let tried = 0;\n\nfn each_frame(seconds) {\n    tried += 1;\n    me.place.at.x = tried;\n    try { table_of(\"nothing.toml\"); } catch {}\n    missing_function();\n}\n";

    let Err(faults) = played(&scratch, text, None) else {
        panic!("the script is said to have failed");
    };

    assert_eq!(faults.len(), 1, "{faults:#?}");
    assert!(faults[0].contains("missing_function"), "{faults:#?}");
}

#[test]
fn a_table_as_full_as_one_may_be_is_taken_by_a_script() {
    let scratch = Scratch::new();
    let listed = vec!["0"; MOST_IN_A_LIST].join(",");
    let text = "x".repeat(LONGEST_TEXT);
    let entries: String = (0..MOST_IN_A_TABLE - 2)
        .map(|at| format!("k{at} = 0\n"))
        .collect();

    fs::write(
        scratch.0.join("full.toml"),
        format!("list = [{listed}]\ntext = \"{text}\"\n{entries}"),
    )
    .expect("a table");

    let game = played(
        &scratch,
        "fn begins() {\n    let full = table_of(\"full.toml\");\n    me.place.at = vec(full.list.len(), full.text.len(), full.len());\n}\n",
        None,
    )
    .expect("taken");

    assert_eq!(
        scripted_at(&game),
        [
            MOST_IN_A_LIST as f64,
            LONGEST_TEXT as f64,
            MOST_IN_A_TABLE as f64
        ]
    );
}

#[test]
fn what_a_table_holds_is_handed_out_as_a_copy() {
    let scratch = Scratch::new();

    let game = played(
        &scratch,
        "fn begins() {\n    let one = table_of(\"prices.toml\");\n    one.apple = 9;\n    me.place.at = vec(one.apple, table_of(\"prices.toml\").apple, 0);\n}\n",
        None,
    )
    .expect("taken");

    assert_eq!(scripted_at(&game), [9.0, 2.0, 0.0]);
}

#[test]
fn entities_are_asked_for_by_a_name_they_are_known_as_in_a_stable_order() {
    let script = r#"fn begins() {
    let enemies = all_known_as("enemy");

    if enemies.len() != 2 { throw "two are"; }
    if enemies[0] != find("bat") || enemies[1] != find("guard") { throw "out of order"; }
    if all_known_as("nobody").len() != 0 { throw "nobody is"; }
    if !find("bat").is_known_as("flying") || find("guard").is_known_as("flying") { throw "which"; }
    if find("plain").is_known_as("enemy") { throw "the plain one"; }

    find("plain").also_known_as("enemy");
    find("plain").also_known_as("enemy");
    find("guard").no_longer_known_as("enemy");

    if find("guard").no_longer_known_as("enemy") { throw "gone twice"; }
    if find("plain").known_as.names != ["enemy"] { throw "as set"; }
    if all_known_as("enemy").len() != 2 { throw "after"; }

    find("plain").no_longer_known_as("enemy");

    if find("plain").known_as != () { throw "the last takes the part"; }

    me.known_as = #{ names: ["box"] };
    me.known_as.names += "crate";

    if !me.is_known_as("crate") { throw "added to as any field"; }

    let refused = 0;

    try { all_known_as("Enemy"); } catch { refused += 1; }
    try { me.also_known_as("two words"); } catch { refused += 1; }
    try { me.known_as = #{ names: ["a/b"] }; } catch { refused += 1; }
    try { me.known_as.names = [1]; } catch { refused += 1; }
    try {
        for n in 0..20 { me.also_known_as("n" + n); }
    } catch { refused += 1; }

    if refused != 5 { throw "refused " + refused; }
}
"#;
    let scene = Scene::read(
        "laurus = \"scene\"\nversion = 1\n\n[entities.box]\nscript = { file = \"a.rhai\" }\n\n[entities.guard]\nknown_as = { names = [\"guard\", \"enemy\"] }\n\n[entities.bat]\nknown_as = { names = [\"enemy\", \"flying\"] }\n\n[entities.plain]\nplace = {}\n",
        &Registry::default(),
    )
    .expect("a scene");
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", script)
        .expect("a script");
    game.begin(&scene).expect("it begins");
    game.advance(std::time::Duration::from_millis(20));

    assert!(faults_of(&game).is_empty(), "{:?}", faults_of(&game));

    let holder = Id::new("box").expect("an id");
    let holder = game
        .world
        .resource::<Known>()
        .entity(&holder)
        .expect("it is known");
    let known = game.world.get::<KnownAs>(holder).expect("named");

    assert_eq!(known.names.len(), laurus_scene::MOST_NAMES);
    assert_eq!(&known.names[..2], ["box", "crate"]);
}
