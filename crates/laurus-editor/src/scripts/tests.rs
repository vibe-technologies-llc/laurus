use std::{
    env, fs,
    ops::Range,
    path::PathBuf,
    process, thread,
    time::{Duration, Instant},
};

use laurus_asset::write_whole;
use laurus_runtime::{Game, Roots};
use laurus_script::{
    Hook, MOST_TAKEN, Scripting, Sort, Where, offered,
    offered::{Hint, Offer, Offers},
    reading::{Lexed, Read},
};

use super::{
    Scripts,
    heard::Heard,
    reach::Reached,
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

    offered::offered(&Read::of(scripting, source, &lexed, &[]), caret)
}

fn hint_at(scripting: &Scripting, source: &str, caret: usize) -> Option<Hint> {
    let lexed = Lexed::of(scripting, source);

    offered::hint_at(&Read::of(scripting, source, &lexed, &[]), caret)
}

fn told_at(scripting: &Scripting, source: &str, offset: usize) -> Option<(Range<usize>, Told)> {
    let lexed = Lexed::of(scripting, source);

    told::told_at(&Read::of(scripting, source, &lexed, &[]), offset)
}

fn goes_from(scripting: &Scripting, source: &str, offset: usize) -> Option<Goes> {
    let lexed = Lexed::of(scripting, source);

    told::goes_from(&Read::of(scripting, source, &lexed, &[]), offset)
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

    assert_eq!(
        labels(&scripting, &after_fn, caret),
        ["told", "told", "touches", "touches"]
    );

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

    let hint = hint_at(&scripting, &own, caret).expect("a hint");

    assert_eq!(hint.takes, ["by"]);
    assert_eq!((hint.gives, hint.argument), (None, 0));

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

fn offered_with(scripting: &Scripting, tab: &Tab, reached: &Reached, caret: usize) -> Vec<Offer> {
    let lexed = Lexed::of(scripting, &tab.text);

    offered::offered(
        &Read::of(scripting, &tab.text, &lexed, &reached.functions),
        caret,
    )
    .offers
}

const LONGEST: Duration = Duration::from_secs(20);
const BETWEEN_LOOKS: Duration = Duration::from_millis(10);

struct Beside {
    folder: PathBuf,
    scripts: Scripts,
    scripting: Scripting,
    now: f64,
}

impl Beside {
    fn with(named: &str, files: &[(&str, &str)]) -> Self {
        let beside = Self {
            folder: folder(named),
            scripts: Scripts::default(),
            scripting: scripting(),
            now: 0.0,
        };

        for (file, text) in files {
            beside.writes(file, text);
        }

        beside
    }

    fn writes(&self, file: &str, text: &str) {
        write_whole(&self.folder.join(file), &[text.as_bytes()]).expect("a script");
    }

    fn opens(&mut self, file: &str) {
        self.scripts.opens(&self.folder.join(file)).expect("open");
    }

    fn types(&mut self, text: &str) {
        self.now += 1.0;

        let tab = self.scripts.front_mut().expect("a tab");
        let before = std::mem::replace(&mut tab.text, text.to_owned());

        tab.changed_from(before, 0, self.now, true);
    }

    fn waits_until(&mut self, holds: impl Fn(&Self) -> bool) {
        let begun = Instant::now();
        let scene = self.folder.join("scene.toml");
        let nowhere = self.folder.join("nowhere");

        loop {
            self.now += 1.0;
            self.scripts
                .gathers(Some(Roots::of(&scene, None, &nowhere)), self.now);

            if holds(self) {
                return;
            }

            assert!(
                begun.elapsed() < LONGEST,
                "{:?} of {:?}",
                self.scripts.reached,
                self.front().text
            );

            thread::sleep(BETWEEN_LOOKS);
        }
    }

    fn front(&self) -> &Tab {
        self.scripts.front().expect("a tab")
    }

    fn reaches(&self, name: &str) -> bool {
        let functions = &self.scripts.reached.functions;

        functions.iter().any(|function| function.name == name)
    }

    fn lacks(&self) -> Vec<(String, String)> {
        let text = &self.front().text;
        let lacking = self.scripts.reached.lacking.iter();

        lacking
            .map(|lacking| {
                (
                    text[lacking.span.clone()].to_owned(),
                    lacking.lacks.to_string(),
                )
            })
            .collect()
    }

    fn goes_from(&self, offset: usize) -> Option<Goes> {
        let text = &self.front().text;
        let lexed = Lexed::of(&self.scripting, text);

        let functions = &self.scripts.reached.functions;

        told::goes_from(&Read::of(&self.scripting, text, &lexed, functions), offset)
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

const WALKS: &str = "use \"steps.rhai\";

fn sways(by) { by }

fn begins() {
    strides(1, 2);
    sways(3);
    sways(3, 4);
    st
}
";
const STEPS: &str = "use \"walks.rhai\"; use \"deeper.rhai\";
fn strides(from, to) { to - from }
fn sways(by) { 0 }
fn sways(by, over) { over }
fn begins() { strides(0, 1); }
";

#[test]
fn a_function_of_a_file_used_is_offered_hinted_told_and_gone_to_through_a_ring_of_files() {
    let mut beside = Beside::with(
        "used",
        &[
            ("walks.rhai", WALKS),
            ("steps.rhai", STEPS),
            (
                "deeper.rhai",
                "use \"steps.rhai\"; fn stops() {} fn strides(a, b) { 9 }",
            ),
        ],
    );

    beside.opens("walks.rhai");
    beside.waits_until(|beside| beside.reaches("stops"));

    let caret = after(WALKS, "    st");
    let reached = beside.scripts.reached.clone();

    let offers = offered_with(&beside.scripting, beside.front(), &reached, caret);
    let offers: Vec<_> = offers
        .iter()
        .filter(|offer| offer.sort == Sort::Name)
        .map(|offer| (offer.insert.as_str(), offer.detail.as_str()))
        .collect();

    assert_eq!(
        offers,
        [
            ("stops()", "a function of deeper.rhai, taking 0"),
            ("strides()", "a function of steps.rhai, taking 2"),
        ]
    );
    assert!(!beside.reaches("begins"));
    assert_eq!(beside.lacks(), []);

    let lexed = Lexed::of(&beside.scripting, WALKS);
    let read = Read::of(&beside.scripting, WALKS, &lexed, &reached.functions);
    let hint = offered::hint_at(&read, after(WALKS, "strides(1, ")).expect("a hint");
    let (_, told) = told::told_at(&read, after(WALKS, "    stri")).expect("strides");

    assert_eq!(hint.takes, ["from", "to"]);
    assert_eq!((hint.argument, hint.gives), (1, None));
    assert_eq!(told.written, ["fn strides(from, to)"]);
    assert_eq!(told.says, "A function of steps.rhai.");

    let goes = beside.goes_from(after(WALKS, "    stri"));
    let Some(Goes::Into { path, name, takes }) = goes else {
        panic!("{goes:?}");
    };

    beside.scripts.goes_into(&path, &name, takes).expect("open");

    let gone_to = beside.front().selects.clone().expect("a function");

    assert_eq!(beside.front().path, beside.folder.join("steps.rhai"));
    assert_eq!(gone_to.start, after(STEPS, "fn strides") - "strides".len());
    assert_eq!(&STEPS[gone_to], "strides");
}

#[test]
fn a_function_called_by_a_dot_is_offered_hinted_told_and_gone_to_as_one_called_without() {
    const CALLS: &str = "use \"places.rhai\";

fn steps(by) { this.place.at.x += by; }
fn adds(one, other) { one + other }

fn begins() {
    let lamp = find(\"lamp\");

    me.goes_to(1, 2);
    lamp.steps(3);
    me.lamp.lumens = 4;
    me.
}
";
    const PLACES: &str = "fn goes_to(x, y) { this.place.at = vec(x, y, 0); }
fn half(of) { of / 2 }
fn distance_to(one, other, by) { this.place.at.x = by; }
";

    let mut beside = Beside::with("dotted", &[("calls.rhai", CALLS), ("places.rhai", PLACES)]);

    beside.opens("calls.rhai");
    beside.waits_until(|beside| beside.reaches("goes_to"));

    let reached = beside.scripts.reached.clone();
    let offers = offered_with(
        &beside.scripting,
        beside.front(),
        &reached,
        after(CALLS, "4;\n    me."),
    );
    let of_scripts: Vec<_> = offers
        .iter()
        .filter(|offer| offer.sort == Sort::Name)
        .map(|offer| offer.insert.as_str())
        .collect();

    assert_eq!(of_scripts, ["distance_to()", "goes_to()", "steps()"]);
    assert!(offers.iter().any(|offer| offer.label == "place"));

    let (of_a_part, caret) = written_into(CALLS, after(CALLS, "lumens = 4;"), " me.lamp.");

    beside.types(&of_a_part);

    let offers = offered_with(&beside.scripting, beside.front(), &reached, caret);

    assert!(offers.iter().all(|offer| offer.sort != Sort::Name));

    beside.types(CALLS);

    let lexed = Lexed::of(&beside.scripting, CALLS);
    let read = Read::of(&beside.scripting, CALLS, &lexed, &reached.functions);
    let hint = offered::hint_at(&read, after(CALLS, "me.goes_to(1, ")).expect("a hint");
    let (_, told) = told::told_at(&read, after(CALLS, "me.go")).expect("goes_to");

    assert_eq!(
        (hint.takes, hint.argument),
        (vec!["x".into(), "y".into()], 1)
    );
    assert_eq!(told.written, ["fn goes_to(x, y)"]);

    let own = after(CALLS, "fn ")..after(CALLS, "fn steps");
    let of_another = beside.goes_from(after(CALLS, "me.go"));

    assert_eq!(
        beside.goes_from(after(CALLS, "lamp.st")),
        Some(Goes::Within(own))
    );
    assert!(
        matches!(&of_another, Some(Goes::Into { takes: 2, path, .. }) if path.ends_with("places.rhai")),
        "{of_another:?}"
    );
    assert_eq!(
        beside.goes_from(after(CALLS, "me.la")),
        Some(Goes::To(Entry::Part("lamp")))
    );
}

#[test]
fn a_function_of_the_same_name_in_both_is_the_scripts_own_where_it_takes_as_many() {
    let mut beside = Beside::with(
        "both",
        &[
            ("walks.rhai", WALKS),
            ("steps.rhai", STEPS),
            ("deeper.rhai", ""),
        ],
    );

    beside.opens("walks.rhai");
    beside.waits_until(|beside| beside.reaches("sways"));

    let own = after(WALKS, "fn ")..after(WALKS, "fn sways");
    let of_one = beside.goes_from(after(WALKS, "    sw"));
    let of_two = beside.goes_from(after(WALKS, "sways(3);\n    sw"));

    assert_eq!(of_one, Some(Goes::Within(own)));
    assert!(
        matches!(&of_two, Some(Goes::Into { takes: 2, path, .. }) if path.ends_with("steps.rhai")),
        "{of_two:?}"
    );

    let (typed, caret) = written_into(WALKS, after(WALKS, "    st"), "; swa");

    beside.types(&typed);

    let reached = beside.scripts.reached.clone();
    let offers = offered_with(&beside.scripting, beside.front(), &reached, caret);
    let details: Vec<_> = offers.iter().map(|offer| offer.detail.as_str()).collect();

    assert_eq!(
        details,
        [
            "a function of this file, taking 1",
            "a function of steps.rhai, taking 2",
        ]
    );
}

#[test]
fn a_file_used_is_followed_as_it_is_written_goes_and_comes_and_as_it_is_typed_in_a_tab() {
    let mut beside = Beside::with(
        "followed",
        &[
            ("walks.rhai", "use \"steps.rhai\";\n"),
            ("steps.rhai", "use \"deeper.rhai\"; fn one() {}"),
        ],
    );

    beside.opens("walks.rhai");
    beside.waits_until(|beside| beside.reaches("one") && !beside.lacks().is_empty());

    assert_eq!(
        beside.lacks(),
        [(
            "\"steps.rhai\"".to_owned(),
            "steps.rhai uses deeper.rhai, which is not there".to_owned()
        )]
    );

    beside.writes("steps.rhai", "fn two() {} fn begins() {}");
    beside.waits_until(|beside| beside.reaches("two"));

    assert!(!beside.reaches("one"));
    assert_eq!(beside.lacks(), []);

    fs::remove_file(beside.folder.join("steps.rhai")).expect("gone");
    beside.waits_until(|beside| !beside.reaches("two"));

    let flaws = beside.front().flaws(&beside.scripts.reached.lacking);

    assert_eq!(flaws.len(), 1);
    assert_eq!((flaws[0].at.line, flaws[0].at.column), (1, 5));
    assert_eq!(flaws[0].says, "there is no script steps.rhai to use");

    beside.writes("steps.rhai", "fn three() {}");
    beside.waits_until(|beside| beside.reaches("three"));
    beside.opens("steps.rhai");
    beside.types("fn typed() {} fn broken( {");
    beside.opens("walks.rhai");
    beside.waits_until(|beside| beside.reaches("typed"));

    assert!(!beside.reaches("three"));
}

#[test]
fn a_script_open_follows_its_file_until_it_is_edited_and_is_unsaved_once_that_is_gone() {
    let mut beside = Beside::with("open", &[("walks.rhai", "fn one() {}")]);

    beside.opens("walks.rhai");
    beside.waits_until(|_| true);
    beside.writes("walks.rhai", "fn written_elsewhere() {}");
    beside.waits_until(|beside| beside.front().text.contains("elsewhere"));

    assert!(!beside.front().is_unsaved());
    assert!(beside.front().can_undo());

    beside.types("fn typed() {}");
    beside.writes("walks.rhai", "fn written_again() {}");

    beside.waits_until(|beside| beside.front().is_written_as("fn written_again() {}"));

    assert_eq!(beside.front().text, "fn typed() {}");
    assert!(beside.front().is_unsaved());

    let path = beside.front().path.clone();

    beside.scripts.saves(&path).expect("saved");

    assert!(!beside.front().is_unsaved());

    fs::remove_file(&path).expect("gone");
    beside.waits_until(|beside| beside.front().is_unsaved());

    assert_eq!(beside.front().text, "fn typed() {}");

    beside.scripts.saves(&path).expect("saved");

    assert!(!beside.front().is_unsaved());
    assert_eq!(fs::read_to_string(&path).expect("back"), "fn typed() {}");
}

#[test]
fn what_was_read_before_a_script_was_last_saved_does_not_undo_it() {
    let beside = Beside::with("stale", &[("walks.rhai", "fn one() {}")]);
    let mut tab = Tab::read(&beside.folder.join("walks.rhai"), 1).expect("a tab");

    let before = std::mem::replace(&mut tab.text, "fn two() {}".to_owned());

    tab.changed_from(before.clone(), 0, 0.0, true);

    let looked_at = Instant::now();

    tab.writes().expect("saved");

    assert!(!tab.hears_of_its_file(Some(&before), looked_at, 1.0));
    assert!(!tab.hears_of_its_file(None, looked_at, 1.0));
    assert_eq!(tab.text, "fn two() {}");
    assert!(!tab.is_unsaved());
}

#[test]
fn what_the_game_found_in_the_text_saved_is_shown_where_that_stands_in_the_text_typed_since() {
    let saved = "fn begins() {\n    let a = 1 / 0;\n}\nfn told(what, with_it) { loop {} }\n";
    let beside = Beside::with("heard", &[("walks.rhai", saved)]);
    let path = beside.folder.join("walks.rhai");
    let mut tab = Tab::read(&path, 1).expect("a tab");
    let heard = |line, column, hook, whose: &[&str]| Heard {
        path: path.clone(),
        at: Where { line, column },
        hook: Some(hook),
        words: "wrong".to_owned(),
        whose: whose.iter().map(|&one| one.to_owned()).collect(),
    };

    let elsewhere = Heard {
        path: beside.folder.join("steps.rhai"),
        ..heard(1, 1, Hook::Begins, &["a"])
    };

    let before = tab.text.clone();

    tab.text = before.replacen("fn begins", "// first\nfn begins", 1);
    tab.changed_from(before, 0, 0.0, true);
    tab.hears_the_game(&[
        heard(0, 0, Hook::Told, &["a"]),
        heard(2, 15, Hook::Begins, &["a", "b", "c"]),
        elsewhere,
    ]);

    let shown: Vec<_> = tab
        .flaws(&[])
        .into_iter()
        .map(|flaw| (tab.text[flaw.span].to_owned(), flaw.at.line, flaw.says))
        .collect();

    assert_eq!(
        shown,
        [
            (
                "/".to_owned(),
                3,
                "wrong, in begins of a and 2 more".to_owned()
            ),
            ("told".to_owned(), 5, "wrong, in told of a".to_owned()),
        ]
    );
}

#[test]
fn more_files_than_a_script_may_take_are_said_where_it_uses_them() {
    let names: Vec<_> = (0..=MOST_TAKEN).map(|at| format!("f{at}.rhai")).collect();
    let texts: Vec<_> = (0..=MOST_TAKEN)
        .map(|at| format!("use \"f{}.rhai\"; fn f{at}() {{}}", at + 1))
        .collect();

    let mut files: Vec<_> = names
        .iter()
        .zip(&texts)
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();

    files.push(("walks.rhai", "use \"f0.rhai\";"));

    let mut beside = Beside::with("many", &files);

    beside.opens("walks.rhai");
    beside.waits_until(|beside| !beside.lacks().is_empty());

    assert_eq!(beside.scripts.reached.functions.len(), MOST_TAKEN);
    assert_eq!(
        beside.lacks()[0].1,
        "more than 32 files are used, one through another"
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
    assert!(!fault[0].is_of_the_game);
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

#[test]
fn a_verb_of_the_engine_called_by_a_dot_is_offered_hinted_told_and_gone_to() {
    const CALLS: &str = "fn begins() {
    me.tell(\"open\", 2);
    me.stands_at().length();
    me.
}
";

    let scripting = scripting();
    let offers = offered(&scripting, CALLS, after(CALLS, "length();\n    me.")).offers;
    let tells = offers
        .iter()
        .find(|offer| offer.label == "tell")
        .expect("told by a dot");

    assert_eq!(tells.sort, Sort::Verb);
    assert_eq!(tells.insert, "tell()");
    assert!(tells.detail.starts_with("(what: "), "{}", tells.detail);
    assert!(
        offers
            .iter()
            .all(|offer| !["find", "random", "vec"].contains(&offer.label.as_str()))
    );

    let hint = hint_at(&scripting, CALLS, after(CALLS, "me.tell(\"open\", ")).expect("a hint");
    let (_, told) = told_at(&scripting, CALLS, after(CALLS, "me.te")).expect("tell");

    assert_eq!(hint.name, "tell");
    assert_eq!(hint.argument, 1);
    assert_eq!(hint.takes.len(), 2);
    assert!(hint.takes[0].starts_with("what: "), "{:?}", hint.takes);
    assert_eq!(told.written.len(), 2);
    assert_eq!(
        goes_from(&scripting, CALLS, after(CALLS, "me.te")),
        Some(Goes::To(Entry::Verb("tell")))
    );

    let (_, told) = told_at(&scripting, CALLS, after(CALLS, "().len")).expect("length");

    assert!(told.written[0].contains("length"), "{:?}", told.written);

    let of_unknown = "fn shuts(door) {\n    door.te\n}\n";
    let offers = offered(&scripting, of_unknown, after(of_unknown, "door.te")).offers;

    assert!(offers.iter().any(|offer| offer.label == "tell"));
}

#[test]
fn a_verb_is_offered_by_a_dot_only_where_its_first_argument_is_what_stands_before_it() {
    const CALLS: &str = "fn tell(what, more) { this.name = what; }

fn begins() {
    let up = vec(0, 1, 0);
    me.tell(\"open\", 2);
    up.
}
";

    let scripting = scripting();
    let of_a_vector = offered(&scripting, CALLS, after(CALLS, "    up.")).offers;

    assert!(of_a_vector.iter().any(|offer| offer.label == "length"));
    assert!(of_a_vector.iter().all(|offer| offer.label != "tell"));
    assert_eq!(
        of_a_vector
            .iter()
            .filter(|offer| offer.label == "distance_to")
            .count(),
        1
    );

    let (_, told) = told_at(&scripting, CALLS, after(CALLS, "me.te")).expect("tell");
    let hint = hint_at(&scripting, CALLS, after(CALLS, "me.tell(\"open\", ")).expect("a hint");

    assert_eq!(told.written, ["fn tell(what, more)"]);
    assert_eq!(hint.takes, ["what", "more"]);

    let (of_an_entity, caret) = written_into(CALLS, after(CALLS, "2);"), "\n    me.tel");

    let offers = offered(&scripting, &of_an_entity, caret).offers;

    assert_eq!(
        offers
            .iter()
            .map(|offer| (offer.sort, offer.insert.as_str()))
            .collect::<Vec<_>>(),
        [(Sort::Name, "tell()"), (Sort::Verb, "tell()")]
    );
}
