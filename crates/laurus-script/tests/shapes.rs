use bevy_ecs::entity::Entity;
use laurus_scene::Registry;
use laurus_script::{
    Error, Hook, Said, Scripting, Scripts, VERBS, any_script_hears_all_of, faults_of,
    script_hears_all_of, script_keeps_the, scripts_answer,
};

use crate::stood::Stood;

const WHO: &str = "let heard = 0;\nfn touches(other) { heard = 1; }\n";
const BLOW: &str = "let heard = 0;\nfn touches(other, blow) { heard = blow.len(); }\n";
const BOTH: &str =
    "let heard = 0;\nfn touches(other, blow) { heard = 2; }\nfn touches(other) { heard = 1; }\n";
const NEITHER: &str = "let heard = 0;\nfn touches() { heard = 1; }\n";

fn touched(text: &str) -> (Stood, Entity) {
    let (mut stood, me) = Stood::with(text);

    stood.frames(1);

    let blow = Said::Table([("speed".to_owned(), Said::Number(3.0))].into());

    scripts_answer(&mut stood.world, Hook::Touches, &[Said::Entity(me), blow]);
    (stood, me)
}

#[test]
fn touches_is_called_with_as_many_as_it_was_written_to_take_and_the_fuller_of_two() {
    for (text, heard) in [(WHO, 1), (BLOW, 1), (BOTH, 2)] {
        let (stood, me) = touched(text);

        assert_eq!(
            script_keeps_the(&stood.world, me, "heard"),
            Some(Said::Count(heard)),
            "{text}"
        );
    }
}

#[test]
fn only_a_script_that_takes_the_blow_asks_for_what_it_was_like() {
    for (text, asks) in [(WHO, false), (BLOW, true), (BOTH, true)] {
        let (mut stood, me) = touched(text);

        assert_eq!(script_hears_all_of(&stood.world, me, Hook::Touches), asks);
        assert_eq!(
            any_script_hears_all_of(&mut stood.world, Hook::Touches),
            asks
        );
    }
}

#[test]
fn touches_that_takes_neither_is_refused_and_both_ways_to_write_it_are_said() {
    let refused = Scripts::default().read("a.rhai", NEITHER);

    let Err(error @ Error::AnotherShape { .. }) = refused else {
        panic!("{refused:?}");
    };
    let said = error.to_string();

    assert!(said.contains("other, or other and blow"), "{said}");
    assert_eq!(faults_of(NEITHER).len(), 1);
    assert!(faults_of(BLOW).is_empty() && faults_of(WHO).is_empty());
}

#[test]
fn the_definitions_of_the_language_know_both_ways_to_write_touches() {
    let definitions = Scripting::of(&Registry::default(), VERBS).definitions();

    for written in ["touches(other: ", "touches(other: entity, blow: Map)"] {
        assert!(definitions.contains(written), "{written}");
    }
}
