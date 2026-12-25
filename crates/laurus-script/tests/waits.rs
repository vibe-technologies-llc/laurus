use laurus_script::{Later, Said, script_keeps_the};

use crate::stood::Stood;

const HEARS: &str = r#"
let heard = [];
let gave = #{};

fn told(what, with_it) {
    heard.push(#{ what: what, with_it: with_it });
}
"#;

fn heard_names(stood: &Stood, of: bevy_ecs::entity::Entity) -> Vec<String> {
    let Some(Said::List(heard)) = script_keeps_the(&stood.world, of, "heard") else {
        panic!("it keeps what it heard");
    };

    heard
        .into_iter()
        .map(|told| {
            let Said::Table(table) = told else {
                panic!("each is a table");
            };
            let Some(Said::Text(what)) = table.get("what").cloned() else {
                panic!("each has its words");
            };

            what
        })
        .collect()
}

fn with_it_of(stood: &Stood, of: bevy_ecs::entity::Entity, index: usize) -> Said {
    let Some(Said::List(heard)) = script_keeps_the(&stood.world, of, "heard") else {
        panic!("it keeps what it heard");
    };
    let Some(Said::Table(table)) = heard.get(index) else {
        panic!("that many were heard");
    };

    table.get("with_it").cloned().expect("something beside")
}

#[test]
fn what_waits_can_be_called_off_once_before_it_is_told() {
    let text = format!(
        "{HEARS}
        fn begins() {{
            let soon = after(0.35, \"soon\");
            let later = after(0.35, \"later\");

            gave.first = call_off(soon);
            gave.again = call_off(soon);
            gave.never = call_off(0);
            gave.handles = [soon, later];
        }}
        "
    );
    let (mut stood, one) = Stood::with(&text);

    stood.frames(8);
    stood.nothing_went_wrong();

    let Some(Said::Table(gave)) = script_keeps_the(&stood.world, one, "gave") else {
        panic!("it keeps what it was given");
    };

    assert_eq!(gave["first"], Said::Flag(true));
    assert_eq!(gave["again"], Said::Flag(false));
    assert_eq!(gave["never"], Said::Flag(false));
    assert_eq!(
        gave["handles"],
        Said::List(vec![Said::Count(1), Said::Count(2)])
    );
    assert_eq!(heard_names(&stood, one), ["later"]);
}

#[test]
fn a_script_cannot_call_off_what_waits_for_another() {
    let mut stood = Stood::default();

    stood.write(
        "waits.rhai",
        &format!("{HEARS}\nfn begins() {{ after(0.35, \"mine\"); }}"),
    );
    stood.write(
        "meddles.rhai",
        "let called = ();\nfn each_step(seconds) { called = call_off(1); }",
    );

    let waits = stood.put("waits", "waits.rhai", &[]);
    let meddles = stood.put("meddles", "meddles.rhai", &[]);

    stood.frames(8);
    stood.nothing_went_wrong();

    assert_eq!(
        script_keeps_the(&stood.world, meddles, "called"),
        Some(Said::Flag(false))
    );
    assert_eq!(heard_names(&stood, waits), ["mine"]);
}

#[test]
fn what_is_given_beside_comes_with_what_is_told_later() {
    let (mut stood, one) = Stood::with(&format!(
        "{HEARS}\nfn begins() {{ after(0.2, \"close\", [1, \"two\"]); }}"
    ));

    stood.frames(5);
    stood.nothing_went_wrong();

    assert_eq!(
        with_it_of(&stood, one, 0),
        Said::List(vec![Said::Count(1), Said::Text("two".to_owned())])
    );
}

#[test]
fn every_keeps_its_beat_over_many_steps_and_stops_when_called_off() {
    let (mut stood, one) = Stood::with(&format!(
        "{HEARS}
        let ticking = ();
        fn begins() {{ ticking = every(0.25, \"tick\", 7); }}
        fn each_frame(seconds) {{ if seconds_since_the_start() > 10.05 {{ call_off(ticking); }} }}
        "
    ));

    stood.frames(200);
    stood.nothing_went_wrong();

    assert_eq!(heard_names(&stood, one).len(), 40);
    assert_eq!(with_it_of(&stood, one, 39), Said::Count(7));
    assert_eq!(stood.world.resource::<Later>().waiting.len(), 0);
}

#[test]
fn every_never_tells_more_than_once_a_step() {
    let (mut stood, one) = Stood::with(&format!("{HEARS}\nfn begins() {{ every(0, \"tick\"); }}"));

    stood.frames(20);
    stood.nothing_went_wrong();

    assert_eq!(heard_names(&stood, one).len(), 19);
}

#[test]
fn every_can_be_called_off_from_inside_told() {
    let (mut stood, one) = Stood::with(
        "
        let ticking = ();
        let count = 0;
        fn begins() { ticking = every(0.1, \"tick\"); }
        fn told(what, with_it) {
            count += 1;

            if count == 3 {
                call_off(ticking);
            }
        }
        ",
    );

    stood.frames(20);
    stood.nothing_went_wrong();

    assert_eq!(
        script_keeps_the(&stood.world, one, "count"),
        Some(Said::Count(3))
    );
    assert!(stood.world.resource::<Later>().waiting.is_empty());
}

#[test]
fn what_waits_for_an_entity_that_is_gone_is_let_go() {
    let (mut stood, one) = Stood::with("fn begins() { every(0.1, \"tick\"); }");

    stood.frames(3);
    stood.world.despawn(one);
    stood.frames(3);

    assert!(stood.world.resource::<Later>().waiting.is_empty());
}
