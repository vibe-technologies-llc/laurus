use std::{env, fs, ops::Range, path::PathBuf, process};

use laurus_runtime::Game;
use laurus_script::{Hook, Scripting, Sort, Wrong};

use super::{
    Scripts, offered,
    offered::{Hint, Offers},
    reading::{Lexed, Read},
    tab::{Tab, WAITS},
    told::{self, Entry, Goes, Told},
};

const DOOR: &str = "let opens_by = 1.2;
let is_open = false;

fn begins() {
    asks(\"open\", \"KeyE\");
}

fn swings(by) {
    me.place.bearing = by;
}

fn each_frame(seconds) {
    let lamp = find(\"lamp\");
    let at = stands_at(me);

    if pressed(\"open\") { is_open = !is_open; }

    swings(opens_by);
}
";

fn scripting() -> Scripting {
    Game::default().scripting()
}

fn offered(scripting: &Scripting, source: &str, caret: usize) -> Offers {
    let lexed = Lexed::of(scripting, source);

    offered::offered(&Read::of(scripting, source, &lexed), caret)
}

fn hint_at(scripting: &Scripting, source: &str, caret: usize) -> Option<Hint> {
    let lexed = Lexed::of(scripting, source);

    offered::hint_at(&Read::of(scripting, source, &lexed), caret)
}

fn told_at(scripting: &Scripting, source: &str, offset: usize) -> Option<(Range<usize>, Told)> {
    let lexed = Lexed::of(scripting, source);

    told::told_at(&Read::of(scripting, source, &lexed), offset)
}

fn goes_from(scripting: &Scripting, source: &str, offset: usize) -> Option<Goes> {
    let lexed = Lexed::of(scripting, source);

    told::goes_from(&Read::of(scripting, source, &lexed), offset)
}

fn after(source: &str, what: &str) -> usize {
    source.find(what).expect("it is there") + what.len()
}

fn written_into(source: &str, at: usize, typed: &str) -> (String, usize) {
    let mut written = source.to_owned();

    written.insert_str(at, typed);

    (written, at + typed.len())
}

fn labels(scripting: &Scripting, source: &str, caret: usize) -> Vec<String> {
    offered(scripting, source, caret)
        .offers
        .into_iter()
        .map(|offer| offer.label)
        .collect()
}

fn folder(named: &str) -> PathBuf {
    let folder = env::temp_dir().join(format!("laurus-scripts-{named}-{}", process::id()));

    fs::create_dir_all(&folder).expect("a folder");

    folder
}

#[test]
fn at_the_top_hooks_and_verbs_are_offered_and_a_hook_already_written_is_not() {
    let scripting = scripting();

    let (top, caret) = written_into(DOOR, DOOR.len(), "\nea");

    let offered = offered(&scripting, &top, caret);

    let at_the_top: Vec<_> = offered
        .offers
        .iter()
        .map(|offer| offer.label.as_str())
        .collect();
    let step = offered
        .offers
        .iter()
        .find(|offer| offer.label == "each_step")
        .expect("each_step");

    assert_eq!(offered.from, caret - 2);
    assert!(!at_the_top.contains(&"each_frame"), "{at_the_top:?}");
    assert_eq!(step.sort, Sort::Hook);
    assert_eq!(&step.insert[..step.caret], "fn each_step(seconds) {\n    ");

    let (after_fn, caret) = written_into(DOOR, DOOR.len(), "\nfn to");

    assert_eq!(labels(&scripting, &after_fn, caret), ["told", "touches"]);

    let (inside, caret) = written_into(DOOR, after(DOOR, "swings(opens_by);"), "\n    fin");

    assert!(labels(&scripting, &inside, caret).contains(&"find".to_owned()));
    assert!(
        !labels(&scripting, &inside, caret)
            .iter()
            .any(|label| label == "touches")
    );
}

#[test]
fn after_a_dot_the_members_of_what_it_can_tell_are_offered() {
    let scripting = scripting();
    let in_each_frame = after(DOOR, "swings(opens_by);");

    let (of_me, caret) = written_into(DOOR, in_each_frame, "\n    me.");

    let on_me = labels(&scripting, &of_me, caret);

    assert!(
        ["id", "name", "parent", "children", "place", "lamp"]
            .iter()
            .all(|member| on_me.iter().any(|label| label == member))
    );

    let (of_a_part, caret) = written_into(DOOR, in_each_frame, "\n    me.place.be");

    assert_eq!(labels(&scripting, &of_a_part, caret), ["bearing"]);

    let (of_a_vector, caret) = written_into(DOOR, in_each_frame, "\n    at.");

    let on_a_vector = labels(&scripting, &of_a_vector, caret);

    assert!(on_a_vector.iter().any(|label| label == "length"));
    assert!(!on_a_vector.iter().any(|label| label == "place"));

    let (of_what_find_gives, caret) = written_into(DOOR, in_each_frame, "\n    lamp.pare");

    assert_eq!(labels(&scripting, &of_what_find_gives, caret), ["parent"]);

    let (unknown, caret) = written_into(DOOR, in_each_frame, "\n    opens_by.");

    assert!(labels(&scripting, &unknown, caret).is_empty());

    let (in_a_table, caret) = written_into(DOOR, in_each_frame, "\n    me.lamp = #{ lu");

    let table = offered(&scripting, &in_a_table, caret);

    assert_eq!(table.offers.len(), 1);
    assert_eq!(table.offers[0].insert, "lumens: ");
}

#[test]
fn inside_a_verbs_arguments_its_signature_is_hinted_and_what_is_typed_is_offered() {
    let scripting = scripting();
    let in_each_frame = after(DOOR, "swings(opens_by);");

    let (first, caret) = written_into(DOOR, in_each_frame, "\n    play(\"thud.ogg\"");

    let hint = hint_at(&scripting, &first, caret).expect("a hint");

    assert_eq!(hint.name, "play");
    assert_eq!(hint.argument, 0);

    let (second, caret) = written_into(
        DOOR,
        in_each_frame,
        "\n    play(\"thud.ogg\", stands_at(me), ",
    );

    let hint = hint_at(&scripting, &second, caret).expect("a hint");

    assert_eq!(hint.argument, 2);
    assert!(hint.takes.len() > 2, "{hint:?}");

    let (named, caret) = written_into(DOOR, in_each_frame, "\n    play(\"thud.ogg\", stands_at(m");

    assert_eq!(
        hint_at(&scripting, &named, caret).map(|hint| hint.name),
        Some("stands_at".to_owned())
    );
    assert!(
        labels(&scripting, &named, caret)
            .iter()
            .any(|label| label == "me")
    );

    let (own, caret) = written_into(DOOR, in_each_frame, "\n    swings(");

    assert_eq!(hint_at(&scripting, &own, caret), None);

    let (in_words, caret) = written_into(DOOR, in_each_frame, "\n    print(\"fin");

    assert!(labels(&scripting, &in_words, caret).is_empty());
}

#[test]
fn a_verb_hook_and_member_say_what_they_do_when_pointed_at() {
    let scripting = scripting();

    let (span, verb) = told_at(&scripting, DOOR, after(DOOR, "let lamp = fi")).expect("find");
    let find = scripting.verbs_named("find").next().expect("find");

    assert_eq!(&DOOR[span], "find");
    assert_eq!(verb.says, find.says);
    assert_eq!(verb.example, find.example);
    assert_eq!(verb.gives, Some(find.gives.to_string()));
    assert_eq!(verb.written[0], find.signature().to_string());

    let (_, hook) = told_at(&scripting, DOOR, after(DOOR, "fn each_fr")).expect("each_frame");

    assert_eq!(hook.says, Hook::EachFrame.says());
    assert_eq!(hook.takes, ["seconds: a number"]);

    let (_, member) = told_at(&scripting, DOOR, after(DOOR, "me.place.bear")).expect("bearing");

    assert!(member.written[0].starts_with("place.bearing"), "{member:?}");

    let (_, parent) = told_at(&scripting, "fn begins() { me.parent }", 18).expect("parent");
    let entity = scripting.handle_named("entity").expect("entity");
    let said = entity
        .members
        .iter()
        .find(|member| member.name == "parent")
        .expect("parent");

    assert_eq!(parent.says, said.says);
    assert_eq!(parent.example, said.example);
    assert_eq!(told_at(&scripting, DOOR, after(DOOR, "let is_op")), None);
}

#[test]
fn a_name_defined_in_the_file_is_gone_to_and_one_the_engine_knows_opens_its_reference() {
    let scripting = scripting();

    let variable = goes_from(&scripting, DOOR, after(DOOR, "swings(opens"));
    let function = goes_from(&scripting, DOOR, after(DOOR, "    swin"));
    let local = goes_from(&scripting, DOOR, DOOR.rfind("is_open").expect("is_open"));
    let parameter = goes_from(&scripting, DOOR, after(DOOR, "bearing = b"));

    let by = DOOR.find("by)").expect("by");
    let defined_at = |what: &str| {
        let at = DOOR.find(what).expect("it is there");

        Some(Goes::Within(at..at + what.len()))
    };

    assert_eq!(variable, defined_at("opens_by"));
    assert_eq!(function, defined_at("swings"));
    assert_eq!(local, defined_at("is_open"));
    assert_eq!(parameter, Some(Goes::Within(by..by + 2)));
    assert_eq!(
        goes_from(&scripting, DOOR, after(DOOR, "let lamp = fi")),
        Some(Goes::To(Entry::Verb("find")))
    );
    assert_eq!(
        goes_from(&scripting, DOOR, after(DOOR, "fn each_fr")),
        Some(Goes::To(Entry::Hook(Hook::EachFrame)))
    );
    assert_eq!(
        goes_from(&scripting, DOOR, after(DOOR, "    m")),
        Some(Goes::To(Entry::Handle("entity")))
    );
    assert_eq!(
        goes_from(&scripting, DOOR, after(DOOR, "me.pla")),
        Some(Goes::To(Entry::Part("place")))
    );
}

#[test]
fn a_tab_undoes_a_gesture_at_a_time_and_its_faults_follow_the_text() {
    let folder = folder("undoes");
    let path = folder.join("door.rhai");

    fs::write(&path, "fn begins() {\n    let a = ;\n}\n").expect("a script");

    let mut tab = Tab::read(&path, 1).expect("a tab");
    let mut scripts = Scripts::default();

    scripts.opens(&path).expect("open");
    scripts.checks(0.0);

    let fault = &scripts.tabs[0].faults;

    assert_eq!(fault.len(), 1);
    assert!(matches!(fault[0].wrong, Wrong::DoesNotRead(_)));
    assert_eq!(&scripts.tabs[0].text[fault[0].span.clone()], ";");

    let tab_in_scripts = &mut scripts.tabs[0];
    let before = tab_in_scripts.text.clone();

    tab_in_scripts.text.insert_str(0, "// a door\n");
    tab_in_scripts.changed_from(before, 0, 1.0, true);

    let moved = tab_in_scripts.faults[0].span.clone();

    assert_eq!(&tab_in_scripts.text[moved], ";");
    assert_eq!(tab_in_scripts.faults[0].at.line, 3);

    scripts.checks(1.0 + WAITS / 2.0);

    assert!(!scripts.tabs[0].is_checked());

    scripts.checks(1.0 + WAITS);

    assert!(scripts.tabs[0].is_checked());

    for (at, letter) in "xyz".chars().enumerate() {
        let before = tab.text.clone();

        tab.text.push(letter);
        tab.changed_from(before, at, at as f64 * 0.1, true);
    }

    let before = tab.text.clone();

    tab.text.push('!');
    tab.changed_from(before, 3, 5.0, true);

    assert!(tab.is_unsaved());
    assert_eq!(tab.undo(4, 6.0), Some(3));
    assert!(tab.text.ends_with("xyz"));
    assert_eq!(tab.undo(3, 6.0), Some(0));
    assert!(!tab.is_unsaved() && !tab.can_undo());
    assert_eq!(tab.redo(0, 6.0), Some(3));
    assert!(tab.text.ends_with("xyz") && tab.can_redo());

    fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_large_script_is_checked_on_a_thread_of_its_own() {
    let folder = folder("large");
    let path = folder.join("large.rhai");
    let large = format!("{}let b = ;\n", "let a = 1;\n".repeat(super::LARGE / 8));

    fs::write(&path, &large).expect("a script");

    let mut scripts = Scripts::default();

    scripts.opens(&path).expect("open");
    scripts.checks(0.0);

    assert!(!scripts.tabs[0].is_checked());

    scripts.waits_for_its_checks();

    let fault = &scripts.tabs[0].faults;

    assert_eq!(fault.len(), 1);
    assert_eq!(fault[0].at.line, super::LARGE / 8 + 1);

    fs::remove_dir_all(&folder).ok();
}
