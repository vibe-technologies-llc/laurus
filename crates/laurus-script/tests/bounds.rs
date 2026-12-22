use std::time::{Duration, Instant};

use bevy_ecs::entity::Entity;
use laurus_scene::Place;
use laurus_script::{Error, Faults, Hook, bytes_scripts_keep};

use crate::stood::Stood;

const WALKS: &str = "fn each_frame(seconds) { me.place.at.x += 1; }";

fn the_only_fault(stood: &Stood) -> &Error {
    let faults = &stood.world.resource::<Faults>().0;

    assert_eq!(faults.len(), 1, "{:?}", stood.faults());

    &faults[0].1
}

#[test]
fn a_script_that_never_ends_is_switched_off_and_the_rest_go_on() {
    let (mut stood, stuck) =
        Stood::with("fn each_frame(seconds) {\n  let a = 0;\n  loop { a += 1; }\n}");

    stood.write("b.rhai", WALKS);

    let walks = stood.put("two", "b.rhai", &[]);
    let started = Instant::now();

    stood.frames(5);

    let took = started.elapsed();

    assert!(took < Duration::from_secs(5), "{took:?}");
    assert!((stood.at(walks).x - 5.0).abs() < 1e-9);
    assert!(matches!(
        the_only_fault(&stood),
        Error::WentWrong {
            hook: Some(Hook::EachFrame),
            ..
        }
    ));

    stood.write("a.rhai", WALKS);
    stood.frames(5);
    stood.nothing_went_wrong();

    assert!((stood.at(stuck).x - 5.0).abs() < 1e-9);
}

#[test]
fn a_script_is_stopped_from_taking_all_there_is() {
    let greedy = [
        "fn begins() { let text = \"a\"; loop { text += text; } }",
        "fn begins() { let list = [1]; loop { list += list; } }",
        "fn begins() { let list = []; loop { list = [list]; } }",
        "fn begins() { let table = #{}; loop { table = #{ it: table }; } }",
        "fn begins() { let it = []; loop { it = [#{ it: it }]; } }",
        "fn deeper() { deeper(); } fn begins() { deeper(); }",
        "fn begins() { loop { make(); } }",
        "fn begins() { loop { tell(me, \"again\"); } }",
        "fn begins() { loop { after(1e9, \"again\"); } }",
        "let kept = []; fn each_frame(seconds) { let text = \"a\"; text.pad(10000, \"b\"); kept.push(text); }",
        "let kept = []; fn begins() { let a = []; for i in 0..40 { a = [a]; } kept = a; }",
        "fn told(what, with_it) { tell(me, what); tell(me, what); } fn begins() { tell(me, \"all\"); }",
    ];

    for text in greedy {
        let (mut stood, _) = Stood::with(text);
        let started = Instant::now();

        stood.frames(60);

        let took = started.elapsed();

        the_only_fault(&stood);

        assert!(took < Duration::from_secs(20), "{text} {took:?}");
    }
}

#[test]
fn one_that_removes_itself_or_another_is_heard_of_no_more() {
    let mut stood = Stood::default();

    stood.write("a.rhai", "fn each_frame(seconds) { remove(me); }");
    stood.write("b.rhai", "fn each_frame(seconds) { for it in all_with(\"script\") { if it != me { remove(it); } } me.place.at.x += 1; }");

    let one = stood.put("one", "a.rhai", &[]);
    let two = stood.put("two", "b.rhai", &[]);
    let three = stood.put("three", "b.rhai", &[]);

    stood.frames(3);
    stood.nothing_went_wrong();

    let is_there = |entity: Entity| stood.world.get::<Place>(entity).is_some();

    assert!(!is_there(one) && is_there(two) && !is_there(three));
    assert!((stood.at(two).x - 3.0).abs() < 1e-9);
}

#[test]
fn a_handle_to_what_is_gone_says_so() {
    let (mut stood, _) = Stood::with(
        "let lamp = (); fn begins() { lamp = make(); remove(lamp); lamp.name = \"gone\"; }",
    );

    stood.frames(1);

    assert!(
        stood.faults()[0].contains("it is gone"),
        "{:?}",
        stood.faults()
    );
}

#[test]
fn what_scripts_keep_is_weighed_as_it_grows() {
    let (mut stood, _) = Stood::with(
        "let kept = []; fn each_frame(seconds) { let text = \"\"; text.pad(1000, \"b\"); kept.push(text); }",
    );

    stood.frames(1);

    let after_one = bytes_scripts_keep(&stood.world);

    stood.frames(2);

    let grew = bytes_scripts_keep(&stood.world) - after_one;

    assert!(after_one >= 1000, "{after_one}");
    assert!((2000..2200).contains(&grew), "{grew}");
}
