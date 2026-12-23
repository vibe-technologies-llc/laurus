use std::time::{Duration, Instant};

use bevy_ecs::entity::Entity;
use laurus_scene::Registry;
use laurus_script::{
    Answered, CONSOLE, Error, Said, Scripting, Scripts, Slate, Where, script_keeps_the,
};

use crate::stood::Stood;

const KEEPS: &str = "
let opened = 1;
const MOST = 9;

fn each_frame(seconds) { opened += 1; }

fn doubled(number) { number * 2 }

fn fails() {
    nobody_wrote_this();
}
";

fn says(stood: &mut Stood, slate: &mut Slate, (line, me): (&str, Entity)) -> String {
    slate
        .runs(&mut stood.world, line, me)
        .gives
        .expect("it runs")
        .map(|shown| shown.says)
        .unwrap_or_default()
}

fn refused(stood: &mut Stood, slate: &mut Slate, (line, me): (&str, Entity)) -> Error {
    slate
        .runs(&mut stood.world, line, me)
        .gives
        .expect_err("it is refused")
}

#[test]
fn a_line_reads_and_changes_the_world_as_the_entity_it_is_said_to() {
    let mut stood = Stood::default();
    let mut slate = Slate::default();

    let me = stood.put("one", "", &[]);

    assert_eq!(says(&mut stood, &mut slate, ("1 + 2", me)), "3");
    assert_eq!(says(&mut stood, &mut slate, ("me", me)), "one");
    assert_eq!(says(&mut stood, &mut slate, ("me.place.at.x = 4;", me)), "");
    assert_eq!(
        says(&mut stood, &mut slate, ("me.place.at", me)),
        "vec(4.0, 0.0, 0.0)"
    );

    assert!((stood.at(me).x - 4.0).abs() < 1e-9);
}

#[test]
fn a_line_stands_in_the_script_of_who_it_is_said_to() {
    let (mut stood, me) = Stood::with(KEEPS);
    let mut slate = Slate::default();

    stood.frames(2);

    assert_eq!(
        says(&mut stood, &mut slate, ("doubled(opened) + MOST", me)),
        "15"
    );
    assert_eq!(says(&mut stood, &mut slate, ("opened = 40;", me)), "");
    assert_eq!(
        script_keeps_the(&stood.world, me, "opened"),
        Some(Said::Count(40))
    );

    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(
        script_keeps_the(&stood.world, me, "opened"),
        Some(Said::Count(41))
    );
}

#[test]
fn what_a_line_names_is_there_for_the_next_and_is_no_variable_of_a_script() {
    let (mut stood, me) = Stood::with(KEEPS);
    let mut slate = Slate::default();

    stood.frames(1);

    let another = stood.put("two", "", &[]);

    says(
        &mut stood,
        &mut slate,
        ("let far = 3; let far = far + 1;", me),
    );

    assert_eq!(slate.names(), ["far"]);
    assert_eq!(
        says(&mut stood, &mut slate, ("far += 1; far", another)),
        "5"
    );
    assert_eq!(script_keeps_the(&stood.world, me, "far"), None);
}

#[test]
fn a_wrong_line_is_told_with_its_place_and_nobodys_script_is_switched_off() {
    let (mut stood, me) = Stood::with(KEEPS);
    let mut slate = Slate::default();

    stood.frames(1);

    let unread = refused(&mut stood, &mut slate, ("let = 4", me));
    let wrong = refused(&mut stood, &mut slate, ("1 + nothing_of_the_kind", me));
    let within = refused(&mut stood, &mut slate, ("fails()", me));

    assert!(matches!(&unread, Error::NotAScript { file, .. } if file == CONSOLE));
    assert_eq!(unread.at(), Where { line: 1, column: 5 });
    assert_eq!(wrong.file(), CONSOLE);
    assert_eq!(wrong.at(), Where { line: 1, column: 5 });
    assert_eq!(within.file(), "a.rhai");
    assert_eq!(
        within.at(),
        Where {
            line: 10,
            column: 5
        }
    );

    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(
        script_keeps_the(&stood.world, me, "opened"),
        Some(Said::Count(3))
    );
}

#[test]
fn a_line_that_never_ends_is_stopped_and_one_that_keeps_too_much_keeps_nothing() {
    let (mut stood, me) = Stood::with(KEEPS);
    let mut slate = Slate::default();

    stood.frames(1);
    says(&mut stood, &mut slate, ("let small = 1;", me));

    let started = Instant::now();
    let endless = refused(&mut stood, &mut slate, ("loop {}", me));
    let took = started.elapsed();

    assert!(matches!(endless, Error::WentWrong { .. }));
    assert!(took < Duration::from_secs(5), "{took:?}");

    let greedy: String = (0..20)
        .map(|at| format!("let much_{at} = \"\"; much_{at}.pad(16000, \"a\"); "))
        .collect();
    let line = format!("small = 2; opened = 50; {greedy}");

    assert!(matches!(
        refused(&mut stood, &mut slate, (&line, me)),
        Error::KeepsTooMuch { .. }
    ));
    assert_eq!(slate.names(), ["small"]);
    assert_eq!(says(&mut stood, &mut slate, ("small", me)), "1");
    assert_eq!(
        script_keeps_the(&stood.world, me, "opened"),
        Some(Said::Count(2))
    );
}

#[test]
fn what_a_line_prints_comes_back_with_its_answer_and_no_more_than_a_hook_may_say() {
    let mut stood = Stood::default();
    let mut slate = Slate::default();

    let me = stood.put("one", "", &[]);
    let Answered { printed, gives } =
        slate.runs(&mut stood.world, "print(\"here\"); print(2); 3", me);
    let much = slate.runs(&mut stood.world, "for i in 0..1000 { print(i); }", me);

    assert_eq!(printed, ["here", "2"]);
    assert_eq!(gives.expect("it runs").expect("a value").says, "3");
    assert_eq!(much.printed.len(), 100);
}

#[test]
fn a_line_takes_no_file_in() {
    let mut stood = Stood::default();
    let mut slate = Slate::default();

    let me = stood.put("one", "", &[]);
    let refused = refused(&mut stood, &mut slate, ("use \"helps.rhai\"; 4", me));

    assert!(matches!(refused, Error::TakesAFileOnALine { taken, .. } if taken == "helps.rhai"));
}

fn offered_after(slate: &Slate, stood: &Stood, (line, me): (&str, Entity)) -> Vec<String> {
    let scripting = Scripting::of(
        stood.world.resource::<Registry>(),
        stood.world.resource::<Scripts>().verbs(),
    );

    slate
        .helps((&stood.world, &scripting), (line, line.len()), me)
        .offers
        .offers
        .into_iter()
        .map(|offer| offer.label)
        .collect()
}

#[test]
fn what_may_be_written_on_a_line_is_offered_with_what_its_script_and_the_lines_before_it_name() {
    let (mut stood, me) = Stood::with(KEEPS);
    let mut slate = Slate::default();

    stood.frames(1);
    says(
        &mut stood,
        &mut slate,
        ("let opposite = me; let over = vec(0, 1, 0);", me),
    );

    assert_eq!(
        offered_after(&slate, &stood, ("print(op", me)),
        ["opened", "opposite"]
    );
    assert_eq!(offered_after(&slate, &stood, ("dou", me)), ["doubled"]);
    assert_eq!(
        offered_after(&slate, &stood, ("opposite.chil", me)),
        ["children"]
    );
    assert_eq!(
        offered_after(&slate, &stood, ("over.norm", me)),
        ["normalized"]
    );
    assert_eq!(offered_after(&slate, &stood, ("me.pare", me)), ["parent"]);
    assert_eq!(
        offered_after(&slate, &stood, ("each_f", me)),
        Vec::<String>::new()
    );
    assert_eq!(
        offered_after(&slate, &stood, ("print(\"op", me)),
        Vec::<String>::new()
    );
}

#[test]
fn what_a_call_on_a_line_takes_is_hinted_at_and_what_is_offered_begins_where_its_word_does() {
    let (mut stood, me) = Stood::with(KEEPS);
    let slate = Slate::default();

    stood.frames(1);

    let scripting = Scripting::of(
        stood.world.resource::<Registry>(),
        stood.world.resource::<Scripts>().verbs(),
    );
    let line = "print(doubled(ope";

    let helped = slate.helps((&stood.world, &scripting), (line, line.len()), me);

    assert_eq!(helped.offers.from, line.len() - 3);
    assert_eq!(helped.hint.expect("a hint").takes, ["number"]);
}

#[test]
fn a_line_calls_what_the_script_wrote_as_the_script_does() {
    let (mut stood, me) = Stood::with(
        "
let speed = 2.0;

fn walks(by) { this.place.at.x += by; }
fn hurries() { me.place.at.x += speed; speed += 1.0; }
",
    );
    let mut slate = Slate::default();

    stood.frames(1);

    says(&mut stood, &mut slate, ("me.walks(3)", me));
    says(&mut stood, &mut slate, ("hurries!()", me));
    says(&mut stood, &mut slate, ("hurries!()", me));

    assert_eq!(says(&mut stood, &mut slate, ("speed", me)), "4.0");
    assert!((stood.at(me).x - 8.0).abs() < 1e-9);
}
