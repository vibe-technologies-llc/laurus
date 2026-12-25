use std::{collections::VecDeque, mem, sync::Arc, thread, time::Duration};

use laurus_script::{
    Attended, Dice, Halt, Halts, Hook, Onward, Said, Script, Scripts, Settable, Shown, Simple,
    Standstill, Told, Unfit, script_keeps_the, what_is_wrong_with_a_condition, where_it_halts,
};
use parking_lot::Mutex;

use crate::stood::Stood;

const FILE: &str = "a.rhai";
const HELPS: &str = "helps.rhai";
const NEXT: Onward = Onward::ToTheNextLine;
const INTO: Onward = Onward::IntoACall;
const OUT: Onward = Onward::OutOfTheCall;

struct Attending {
    attended: Attended,
    stood: Arc<Mutex<Vec<Standstill>>>,
}

impl Attending {
    fn who_says(onward: &[Onward]) -> Self {
        let stood: Arc<Mutex<Vec<Standstill>>> = Arc::default();
        let says = Mutex::new(VecDeque::from(onward.to_vec()));
        let seen = Arc::clone(&stood);

        Self {
            attended: Attended {
                by: Arc::new(move |_, standstill| {
                    seen.lock().push(standstill);
                    says.lock().pop_front().unwrap_or(Onward::RunsOn)
                }),
                only_ask: &[],
            },
            stood,
        }
    }

    fn marks(&self, stood: &mut Stood, halts: &[(&str, usize, Option<&str>)]) {
        let halts = halts
            .iter()
            .map(|(file, line, only_if)| Halt {
                file: (*file).to_owned(),
                line: *line,
                only_if: only_if.map(str::to_owned),
            })
            .collect();

        stood
            .world
            .resource_mut::<Scripts>()
            .halt_at(halts, &self.attended);
    }

    fn take(&self) -> Vec<Standstill> {
        mem::take(&mut self.stood.lock())
    }

    fn places(&self) -> Vec<Vec<(String, String, usize)>> {
        self.take()
            .into_iter()
            .map(|standstill| {
                standstill
                    .levels
                    .into_iter()
                    .map(|level| (level.function, level.file, level.line))
                    .collect()
            })
            .collect()
    }

    fn lines(&self) -> Vec<(String, usize)> {
        self.places()
            .into_iter()
            .filter_map(|levels| levels.into_iter().next())
            .map(|(function, _, line)| (function, line))
            .collect()
    }
}

fn at(function: &str, line: usize) -> (String, usize) {
    (function.to_owned(), line)
}

fn shown<'a>(held: &'a [Shown], name: &str) -> &'a Shown {
    held.iter()
        .find(|shown| shown.name == name)
        .unwrap_or_else(|| panic!("no {name} in {held:?}"))
}

const NESTED: &str = "use \"helps.rhai\";
let kept = 1;

fn adds(a, b) {
    let sum = a + b;

    sum
}

fn each_frame(seconds) {
    let one = adds(1, 2);
    let two = twice(adds(one, 1));
    kept += two;
}
";
const TWICE: &str = "// what helps

fn twice(of) {
    let more = of;
    more * 2
}
";

fn nested(halts: &[(&str, usize, Option<&str>)], onward: &[Onward]) -> (Stood, Attending) {
    let attending = Attending::who_says(onward);
    let mut stood = Stood::default();

    stood.write(HELPS, TWICE);
    stood.write(FILE, NESTED);
    stood.put("one", FILE, &[]);
    attending.marks(&mut stood, halts);
    stood.frames(1);
    stood.nothing_went_wrong();

    (stood, attending)
}

#[test]
fn a_mark_stops_at_its_line_once_each_time_it_is_come_to_and_the_script_goes_on_as_it_would() {
    let (mut stood, attending) = nested(&[(FILE, 5, None)], &[]);
    let one = stood
        .world
        .query_filtered::<bevy_ecs::entity::Entity, bevy_ecs::query::With<Script>>()
        .single(&stood.world)
        .expect("the one there is");

    assert_eq!(attending.lines(), [at("adds", 5), at("adds", 5)]);
    assert_eq!(
        script_keeps_the(&stood.world, one, "kept"),
        Some(Said::Count(9))
    );

    attending.marks(&mut stood, &[]);
    stood.frames(3);

    assert_eq!(attending.lines(), []);
    assert_eq!(
        script_keeps_the(&stood.world, one, "kept"),
        Some(Said::Count(33))
    );
}

#[test]
fn a_mark_in_a_file_that_is_used_stops_there_and_the_calls_name_their_file_and_line() {
    let (_, attending) = nested(&[(HELPS, 5, None)], &[]);

    assert_eq!(
        attending.places(),
        [[
            ("twice".to_owned(), HELPS.to_owned(), 5),
            ("each_frame".to_owned(), FILE.to_owned(), 12),
        ]]
    );
}

#[test]
fn next_goes_over_calls_into_goes_within_and_out_comes_back_to_who_called() {
    let (_, over) = nested(&[(FILE, 11, None)], &[NEXT, NEXT, NEXT]);

    assert_eq!(
        over.lines(),
        [
            at("each_frame", 11),
            at("each_frame", 12),
            at("each_frame", 13)
        ]
    );

    let (_, within) = nested(
        &[(FILE, 11, None)],
        &[INTO, NEXT, NEXT, INTO, INTO, OUT, INTO, OUT],
    );

    assert_eq!(
        within.lines(),
        [
            at("each_frame", 11),
            at("adds", 5),
            at("adds", 7),
            at("each_frame", 11),
            at("each_frame", 12),
            at("adds", 5),
            at("each_frame", 12),
            at("twice", 4),
            at("each_frame", 12),
        ]
    );
}

#[test]
fn stepping_goes_through_a_function_handed_to_another_and_round_a_loop() {
    let text = "fn each_frame(seconds) {
    let sum = 0;
    let twice = [1, 2].map(|of| {
        let more = of * 2;
        more
    });

    for one in twice {
        sum += one;
    }
}
";
    let attending = Attending::who_says(&[
        Onward::IntoACall,
        Onward::ToTheNextLine,
        Onward::OutOfTheCall,
        Onward::ToTheNextLine,
        Onward::ToTheNextLine,
        Onward::ToTheNextLine,
        Onward::ToTheNextLine,
    ]);
    let (mut stood, _) = Stood::with(text);

    attending.marks(&mut stood, &[(FILE, 3, None)]);
    stood.frames(1);
    stood.nothing_went_wrong();

    let nameless = "a function of no name";

    assert_eq!(
        attending.lines(),
        [
            at("each_frame", 3),
            at(nameless, 4),
            at(nameless, 5),
            at("each_frame", 3),
            at("each_frame", 8),
            at("each_frame", 9),
            at("each_frame", 9),
        ]
    );
}

#[test]
fn a_condition_holds_a_mark_to_one_entity_and_to_when_it_is_so() {
    let text = "let count = 0;
fn counts(by) {
    this.place.at.x = by;
}
fn each_frame(seconds) {
    count += 1;
    me.counts(count);
}
";

    for (line, only_if, wanted) in [
        (6, "me.id == \"two\"", vec!["two"; 3]),
        (7, "me.id == \"two\" && count == 2", vec!["two"]),
        (3, "me.id == \"one\" && by > 1", vec!["one"; 2]),
        (3, "this.id == \"three\" && by == 3", vec!["three"]),
        (7, "find(\"one\") == me && count == 1", vec!["one"]),
    ] {
        let attending = Attending::who_says(&[]);
        let mut stood = Stood::default();

        stood.write(FILE, text);
        stood.put("one", FILE, &[]);
        stood.put("two", FILE, &[]);
        stood.put("three", FILE, &[]);
        attending.marks(&mut stood, &[(FILE, line, Some(only_if))]);
        stood.frames(3);
        stood.nothing_went_wrong();

        let whose: Vec<String> = attending
            .take()
            .into_iter()
            .map(|standstill| standstill.me.says)
            .collect();

        assert_eq!(
            stood.world.resource::<Scripts>().halts_in_vain(),
            [],
            "{only_if}"
        );
        assert_eq!(whose, wanted, "{only_if}");
    }
}

#[test]
fn a_condition_that_fails_or_would_change_the_world_says_so_and_changes_nothing() {
    let text = "let count = 0;
fn each_frame(seconds) {
    count += 1;
}
fn moves(who) { who.place.at.x = 4.0; true }
fn calls(who) { who.name = \"other\"; true }
fn forever() { loop { } }
";

    for (only_if, why) in [
        ("count ==", ""),
        ("count = 3", ""),
        ("nothing_like_it > 2", "nothing_like_it"),
        ("me.lamp.lumens > 3", "lumens"),
        ("count", "not true or false"),
        ("remove(me)", "remove may change the world"),
        ("tell(me, \"a\") == ()", "tell may change the world"),
        ("random() > 2.0", "random may change the world"),
        ("{ me.place.at.x = 4.0; true }", "at may change the world"),
        ("moves(me)", "at may change the world"),
        ("calls(me)", "name may change the world"),
        ("forever()", "operations"),
    ] {
        let attending = Attending::who_says(&[]);
        let (mut stood, one) = Stood::with(text);

        attending.marks(&mut stood, &[(FILE, 3, Some(only_if))]);

        let dice = stood.world.resource::<Dice>().0;

        stood.frames(2);
        stood.nothing_went_wrong();

        let in_vain = stood.world.resource::<Scripts>().halts_in_vain();

        assert_eq!(attending.lines(), [], "{only_if}");
        assert!(
            matches!(in_vain.as_slice(), [(_, said)] if said.contains(why)),
            "{only_if}: {in_vain:?}"
        );
        assert_eq!(stood.at(one).x, 0.0);
        assert_eq!(stood.world.resource::<Dice>().0, dice);
        assert!(stood.world.resource::<Told>().0.is_empty());
        assert_eq!(
            script_keeps_the(&stood.world, one, "count"),
            Some(Said::Count(2)),
            "{only_if}"
        );
    }

    assert!(what_is_wrong_with_a_condition("a >").is_some());
    assert!(what_is_wrong_with_a_condition("a > 2 // more than two").is_none());
}

#[test]
fn what_each_call_and_the_entity_hold_is_shown_with_what_is_nested_and_cut_where_it_is_long() {
    let text = "let kept = 7;

fn deeper(list, table) {
    let inside = 0.5;
    let inside = 1.5;
    this.place.at.x = inside;
}
fn each_frame(seconds) {
    let list = [];
    for i in 0..300 { list.push(i); }
    let table = #{ it: [1, #{ deep: \"yes\" }], text: \"a\" };
    table.text.pad(1000, \"b\");
    let place = me.place;
    let whole = scene();
    me.deeper(list, table);
}
";
    let attending = Attending::who_says(&[]);
    let (mut stood, _) = Stood::with(text);

    attending.marks(&mut stood, &[(FILE, 6, None)]);
    stood.frames(1);
    stood.nothing_went_wrong();

    let standstill = attending.take().pop().expect("it stood");
    let [within, hook] = standstill.levels.as_slice() else {
        panic!("{:?}", standstill.levels);
    };

    assert_eq!(standstill.hook, Hook::EachFrame);
    assert_eq!((hook.line, within.line), (15, 6));
    assert_eq!(shown(&within.holds, "inside").says, "1.5");
    assert_eq!(shown(&within.holds, "this").says, "one");

    let names: Vec<&str> = hook.holds.iter().map(|shown| shown.name.as_str()).collect();

    assert_eq!(
        names,
        ["kept", "seconds", "list", "table", "place", "whole"]
    );
    assert_eq!(shown(&hook.holds, "kept").says, "7");
    assert_eq!(shown(&hook.holds, "whole").says, "()");

    for held in [&hook.holds, &within.holds] {
        let list = shown(held, "list");
        let table = shown(held, "table");
        let deep = &shown(&table.within, "it").within[1].within[0];

        assert_eq!(list.says, "300 items");
        assert_eq!((list.within.len(), list.left_out), (50, 250));
        assert_eq!(list.within[49].says, "49");
        assert_eq!(
            (deep.name.as_str(), deep.says.as_str()),
            ("deep", "\"yes\"")
        );
        assert!(shown(&table.within, "text").says.chars().count() < 210);
    }

    let place = shown(&hook.holds, "place");

    assert_eq!(place.says, "the place of one");
    assert_eq!(shown(&place.within, "at").says, "vec(0.0, 0.0, 0.0)");

    let me = &standstill.me;

    assert_eq!(me.says, "one");
    assert_eq!(
        shown(&shown(&me.within, "place").within, "bearing").says,
        "0.0"
    );
    assert_eq!(
        shown(&shown(&me.within, "script").within, "file").says,
        "\"a.rhai\""
    );
}

#[test]
fn a_script_that_stands_for_longer_than_it_may_run_is_no_fault() {
    let text = "let gone = 0;\nfn each_frame(seconds) {\n    for i in 0..20000 { gone += 1; }\n    gone += 1;\n}\n";
    let (mut stood, one) = Stood::with(text);

    let attended = Attended {
        by: Arc::new(|_, _| {
            thread::sleep(Duration::from_millis(400));
            Onward::ToTheNextLine
        }),
        only_ask: &[],
    };

    stood.world.resource_mut::<Scripts>().halt_at(
        vec![Halt {
            file: FILE.to_owned(),
            line: 3,
            only_if: Some("(0..20000).contains(gone)".to_owned()),
        }],
        &attended,
    );
    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(
        script_keeps_the(&stood.world, one, "gone"),
        Some(Said::Count(20_001))
    );
}

#[test]
fn a_script_in_a_loop_without_end_is_given_up_where_it_stands_and_is_no_fault() {
    let text = "let gone = 0;
fn begins() {
    try {
        loop {
            gone += 1;
        }
    } catch {
        gone = -1;
    }
}
";
    let attending = Attending::who_says(&[NEXT, NEXT, Onward::RunsOn, Onward::GivenUp]);
    let (mut stood, one) = Stood::with(text);

    attending.marks(&mut stood, &[(FILE, 5, None)]);
    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(attending.lines(), vec![at("begins", 5); 4]);
    assert_eq!(
        script_keeps_the(&stood.world, one, "gone"),
        Some(Said::Count(3))
    );
}

#[test]
fn the_world_is_whole_in_the_hands_of_who_attends_and_marks_may_be_changed_there() {
    let text = "fn each_frame(seconds) {\n    me.place.at.x = 1.0;\n    me.place.at.y = 2.0;\n    me.place.at.z = 3.0;\n}\n";
    let (mut stood, one) = Stood::with(text);
    let seen: Arc<Mutex<Vec<[f64; 3]>>> = Arc::default();
    let sees = Arc::clone(&seen);
    let itself: Arc<Mutex<Option<Attended>>> = Arc::default();
    let again = Arc::clone(&itself);

    let attended = Attended {
        by: Arc::new(move |world, standstill| {
            let place = world.get::<laurus_scene::Place>(standstill.of);

            sees.lock()
                .push(place.map(|place| place.at).unwrap_or_default());

            if let Some(attended) = &*again.lock() {
                world.resource_mut::<Scripts>().halt_at(
                    vec![Halt {
                        file: FILE.to_owned(),
                        line: 4,
                        only_if: None,
                    }],
                    attended,
                );
            }

            Onward::RunsOn
        }),
        only_ask: &[],
    };

    *itself.lock() = Some(attended.clone());
    stood.world.resource_mut::<Scripts>().halt_at(
        vec![Halt {
            file: FILE.to_owned(),
            line: 3,
            only_if: None,
        }],
        &attended,
    );
    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(*seen.lock(), [[1.0, 0.0, 0.0], [1.0, 2.0, 0.0]]);
    assert_eq!(stood.at(one).to_array(), [1.0, 2.0, 3.0]);

    itself.lock().take();
}

#[test]
fn a_mark_goes_to_the_first_line_from_there_that_runs_and_to_none_outside_of_a_function() {
    let text = "let kept = 1;

fn each_frame(seconds) {
    // nothing

    kept
        .max(3);
    if kept > 1 { return; } else {
        kept += 1;
    }
}
";
    let halts: Vec<Halts> = (1..=11).map(|line| where_it_halts(text, line)).collect();

    assert_eq!(
        halts,
        [
            Halts::Nowhere,
            Halts::Nowhere,
            Halts::At(6),
            Halts::At(6),
            Halts::At(6),
            Halts::At(6),
            Halts::At(8),
            Halts::At(8),
            Halts::At(9),
            Halts::Nowhere,
            Halts::Nowhere,
        ]
    );
    assert_eq!(where_it_halts("fn a( {", 1), Halts::NotRead);
}

fn sets(name: &'static str, to: Simple) -> Onward {
    Onward::Sets {
        name: name.into(),
        to,
    }
}

fn kept_of(stood: &mut Stood, name: &str) -> Option<Said> {
    let one = stood
        .world
        .query_filtered::<bevy_ecs::entity::Entity, bevy_ecs::query::With<Script>>()
        .single(&stood.world)
        .expect("the one there is");

    script_keeps_the(&stood.world, one, name)
}

#[test]
fn a_variable_set_where_the_game_stands_is_what_the_script_goes_on_with_and_is_read_back() {
    let (mut stood, attending) = nested(&[(FILE, 5, None)], &[sets("a", Simple::Whole(100))]);

    let seen = attending.take();

    assert_eq!(seen.len(), 3);
    assert_eq!(
        shown(&seen[0].levels[0].holds, "a").takes,
        Some(Settable::Whole)
    );
    assert_eq!(shown(&seen[0].levels[0].holds, "a").says, "1");
    assert_eq!(shown(&seen[1].levels[0].holds, "a").says, "100");
    assert_eq!(seen[1].levels[0].line, seen[0].levels[0].line);
    assert_eq!(kept_of(&mut stood, "kept"), Some(Said::Count(207)));
}

#[test]
fn a_variable_of_another_kind_a_constant_and_one_of_a_level_above_are_left_as_they_were() {
    let attending = Attending::who_says(&[
        sets("a", Simple::Number(100.0)),
        sets("a", Simple::Text("100".to_owned())),
        sets("kept", Simple::Whole(100)),
        sets("one", Simple::Whole(100)),
        sets("fixed", Simple::Whole(100)),
        sets("large", Simple::Number(f64::INFINITY)),
    ]);
    let mut stood = Stood::default();

    stood.write(
        FILE,
        "let kept = 1;

fn adds(a) {
    const fixed = 1;
    let large = 1.5;

    a + fixed + large.to_int()
}

fn each_frame(seconds) {
    let one = 1;
    kept += adds(one);
}
",
    );
    stood.put("one", FILE, &[]);
    attending.marks(&mut stood, &[(FILE, 7, None)]);
    stood.frames(1);
    stood.nothing_went_wrong();

    let seen = attending.take();
    let last = &seen.last().expect("it stood").levels[0].holds;

    assert_eq!(seen.len(), 7);
    assert_eq!(shown(last, "a").says, "1");
    assert_eq!(shown(last, "large").says, "1.5");
    assert_eq!(shown(last, "fixed").takes, None);
    assert!(
        seen[0].levels[1]
            .holds
            .iter()
            .all(|shown| shown.takes.is_none())
    );
    assert_eq!(kept_of(&mut stood, "kept"), Some(Said::Count(4)));
}

#[test]
fn a_flag_and_a_line_of_text_can_be_set_and_what_cannot_be_read_as_its_kind_is_refused() {
    let attending = Attending::who_says(&[
        sets("on", Simple::Flag(true)),
        sets("word", Simple::Text("late".to_owned())),
    ]);
    let mut stood = Stood::default();

    stood.write(
        FILE,
        "let said = \"\";

fn each_frame(seconds) {
    let on = false;
    let word = \"early\";
    let many = [1];

    if on { said += word; }
}
",
    );
    stood.put("one", FILE, &[]);
    attending.marks(&mut stood, &[(FILE, 8, None)]);
    stood.frames(1);
    stood.nothing_went_wrong();

    let seen = attending.take();
    let first = &seen[0].levels[0].holds;

    assert_eq!(shown(first, "on").takes, Some(Settable::Flag));
    assert_eq!(
        shown(first, "word").takes,
        Some(Settable::Text("early".to_owned()))
    );
    assert_eq!(shown(first, "many").takes, None);
    assert_eq!(
        kept_of(&mut stood, "said"),
        Some(Said::Text("late".to_owned()))
    );

    assert_eq!(Settable::Whole.reads(" 12 "), Ok(Simple::Whole(12)));
    assert_eq!(Settable::Whole.reads("1.5"), Err(Unfit::NotAWholeNumber));
    assert_eq!(Settable::Number.reads("2"), Ok(Simple::Number(2.0)));
    assert_eq!(Settable::Number.reads("inf"), Err(Unfit::NotFinite));
    assert_eq!(Settable::Number.reads("two"), Err(Unfit::NotANumber));
    assert_eq!(Settable::Flag.reads("yes"), Err(Unfit::NotAFlag));
    assert!(matches!(
        Settable::Text(String::new()).reads(&"a".repeat(1 << 20)),
        Err(Unfit::TooLong { .. })
    ));
}

#[test]
fn a_mark_written_another_way_stops_in_the_same_file_and_one_that_goes_up_does_not() {
    for written in ["./a.rhai", ".//a.rhai"] {
        let (_, attending) = nested(&[(written, 5, None)], &[]);

        assert_eq!(attending.lines().len(), 2, "{written}");
    }

    let (_, attending) = nested(&[("b/../a.rhai", 5, None)], &[]);

    assert_eq!(attending.lines(), []);
}
