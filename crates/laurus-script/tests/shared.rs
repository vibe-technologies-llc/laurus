use laurus_scene::Place;
use laurus_script::{Error, Faults, Hook, Script, Scripts, span_of};

use crate::stood::{Stood, id};

const SWINGS: &str = r#"
use "steps.rhai";

let gone = 0;

fn each_frame(seconds) {
    gone += a_step();
    me.goes_to(gone);
}
"#;

const STEPS: &str = r#"
use "places.rhai";

fn a_step() { 2 }
fn each_frame(seconds) { me.place.at.y = 100; }
"#;

const PLACES: &str = r#"
fn goes_to(x) { this.place.at = vec(x, 0, 0); }
"#;

fn read(stood: &mut Stood, file: &str, text: &str) -> Result<(), Error> {
    stood.world.resource_mut::<Scripts>().read(file, text)
}

fn asked_for(stood: &mut Stood) -> Vec<String> {
    stood
        .world
        .resource_scope(|world, scripts: bevy_ecs::world::Mut<'_, Scripts>| scripts.not_read(world))
        .into_iter()
        .collect()
}

#[test]
fn a_script_uses_the_functions_of_another_and_those_of_what_that_one_uses() {
    let mut stood = Stood::default();

    let swing = stood
        .world
        .spawn((
            id("swing"),
            Place::default(),
            Script {
                file: "swings.rhai".to_owned(),
                ..Script::default()
            },
        ))
        .id();

    assert_eq!(asked_for(&mut stood), ["swings.rhai"]);

    read(&mut stood, "swings.rhai", SWINGS).expect("a script that waits");
    stood.frames(1);

    assert_eq!(asked_for(&mut stood), ["steps.rhai"]);
    assert_eq!(stood.at(swing).x, 0.0);

    read(&mut stood, "steps.rhai", STEPS).expect("a script that waits");

    assert_eq!(asked_for(&mut stood), ["places.rhai"]);

    read(&mut stood, "places.rhai", PLACES).expect("a script");
    stood.frames(3);

    assert_eq!(asked_for(&mut stood), Vec::<String>::new());
    assert_eq!(stood.at(swing).to_array(), [6.0, 0.0, 0.0]);

    read(&mut stood, "steps.rhai", &STEPS.replace("{ 2 }", "{ 10 }")).expect("a script");
    stood.frames(1);

    assert_eq!(stood.at(swing).x, 16.0);

    stood.nothing_went_wrong();
}

#[test]
fn what_goes_wrong_in_what_is_used_is_said_of_the_file_it_is_written_in() {
    let mut stood = Stood::default();

    stood.write("helps.rhai", "\n\nfn fails() {\n  find(3)\n}");
    stood.write(
        "a.rhai",
        "use \"helps.rhai\"; fn each_frame(seconds) { fails(); }",
    );
    stood.put("one", "a.rhai", &[]);
    stood.frames(1);

    let faults = &stood.world.resource::<Faults>().0;

    assert!(
        matches!(
            faults.as_slice(),
            [(_, Error::WentWrong { file, at, .. })] if file == "helps.rhai" && at.line == 4
        ),
        "{faults:?}"
    );
}

#[test]
fn what_goes_wrong_is_said_of_the_file_whose_function_of_that_name_takes_as_many_as_were_given() {
    const HELPS: &str = "

fn turns(by) {
  find(by)
}
fn turns(by, over) {
  turns(by)
}
";
    const MIXED: &str = "use \"helps.rhai\";
fn turns() {
  find(3)
}
";

    for (hook, file, line) in [
        ("fn begins() { turns(); }", "a.rhai", 3),
        ("fn begins() { turns(3); }", "helps.rhai", 4),
        ("fn begins() { me.turns(3); }", "helps.rhai", 4),
        ("fn begins() { turns(3, [1, 2]); }", "helps.rhai", 4),
        ("fn begins() { turns(3, max(1, 2)); }", "helps.rhai", 4),
        ("fn begins() { call(Fn(\"turns\"), 3); }", "helps.rhai", 4),
        ("fn begins() { Fn(\"turns\").call(); }", "a.rhai", 3),
    ] {
        let mut stood = Stood::default();

        stood.write("helps.rhai", HELPS);
        stood.write("a.rhai", &format!("{MIXED}{hook}"));
        stood.put("one", "a.rhai", &[]);
        stood.frames(1);

        let faults = &stood.world.resource::<Faults>().0;

        assert!(
            matches!(
                faults.as_slice(),
                [(_, error)] if error.file() == file && error.at().line == line
            ),
            "{hook}: {faults:?}"
        );
    }
}

#[test]
fn what_went_wrong_is_said_in_words_alone_and_where_it_did_is_found_in_the_text() {
    let mut stood = Stood::default();
    let text = "fn begins() {\n    let a = 1 / 0;\n}";

    stood.write("a.rhai", text);
    stood.put("one", "a.rhai", &[]);
    stood.write(
        "b.rhai",
        "fn begins() { helps(); } fn helps() { throw \"no way\"; }",
    );
    stood.put("other", "b.rhai", &[]);
    stood.write(
        "c.rhai",
        "fn begins() { let it = find(\"one\"); it.nothing = 3; }",
    );
    stood.put("third", "c.rhai", &[]);
    stood.write("d.rhai", "fn begins() { loop {} }");
    stood.put("fourth", "d.rhai", &[]);
    stood.frames(1);

    let faults = &stood.world.resource::<Faults>().0;
    let words: Vec<String> = faults.iter().map(|(_, error)| error.words()).collect();
    let (_, first) = &faults[0];

    assert_eq!(first.file(), "a.rhai");
    assert_eq!(first.hook(), Some(Hook::Begins));
    assert_eq!(&text[span_of(text, first.at())], "/");
    assert_eq!(
        words,
        [
            "Division by zero: 1 / 0",
            "no way",
            "there is no part or property nothing",
            "Too many operations",
        ]
    );
}

#[test]
fn what_is_used_and_is_not_there_is_said_and_a_ring_of_files_is_no_trouble() {
    let mut stood = Stood::default();

    stood
        .world
        .resource_mut::<Scripts>()
        .is_missing("nowhere.rhai");

    assert!(matches!(
        read(&mut stood, "a.rhai", "use \"nowhere.rhai\";"),
        Err(Error::TakesWhatIsNotThere { file, taken })
            if file == "a.rhai" && taken == "nowhere.rhai"
    ));

    stood.write("ring.rhai", "use \"rung.rhai\"; fn one() { 1 }");
    stood.write("rung.rhai", "use \"ring.rhai\"; fn other() { one() + 1 }");
    stood.write(
        "b.rhai",
        "use \"ring.rhai\"; fn begins() { me.place.at.x = other(); }",
    );

    let one = stood.put("one", "b.rhai", &[]);

    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(stood.at(one).x, 2.0);

    let refused = (0..40).find_map(|number| {
        read(
            &mut stood,
            &format!("{number}.rhai"),
            &format!("use \"{}.rhai\";", number + 1),
        )
        .err()
    });

    assert!(
        matches!(refused, Some(Error::TakesTooMany { most: 32, .. })),
        "{refused:?}"
    );
}
