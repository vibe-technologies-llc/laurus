use laurus_platform::{Event, Key, Press, Scroll};

use crate::{Binding, Context, Controls, Error, Reads, Source, input::Now};

fn controls() -> Controls {
    let mut controls = Controls::default();

    controls
        .declare(
            "on-foot",
            Context::default()
                .with("hurry", Reads::button([Key::ShiftLeft]))
                .with("leap", Reads::button([Key::Space]))
                .with("pace", Reads::wheel(2.0))
                .with(
                    "walk",
                    Reads::way([Key::KeyA], [Key::KeyD], [Key::KeyS], [Key::KeyW]),
                ),
        )
        .declare(
            "at-the-wheel",
            Context::default().with("horn", Reads::button([Key::KeyH, Key::KeyW])),
        )
        .declare(
            "scripted",
            Context::default().with("open", Reads::button([Key::Space])),
        );
    controls.enter("on-foot");

    controls
}

fn binding(controls: &Controls, action: &str, side: &str) -> Binding {
    controls
        .bindings()
        .into_iter()
        .find(|binding| binding.action == action && binding.side == side)
        .expect("a binding")
}

fn is_pressed_once(controls: &mut Controls, action: &str, side: &str) {
    let binding = binding(controls, action, side);

    controls.is_pressed_once(&binding, true);
}

fn taps(controls: &mut Controls, key: Key) {
    for press in [Press::Pressed, Press::Released] {
        controls.hear(&Event::Key { key, press });
    }
}

fn frame(controls: &mut Controls, action: &str) -> Now {
    controls.since_the_last_frame().now(action)
}

#[test]
fn what_is_pressed_once_is_held_until_it_is_pressed_again() {
    let mut controls = controls();

    is_pressed_once(&mut controls, "hurry", "");
    taps(&mut controls, Key::ShiftLeft);

    let begun = frame(&mut controls, "hurry");
    let goes_on = frame(&mut controls, "hurry");

    taps(&mut controls, Key::ShiftLeft);

    let ended = frame(&mut controls, "hurry");
    let over = frame(&mut controls, "hurry");
    let by_the_steps = controls.since_the_last_step().now("hurry");

    assert!(begun.held && begun.pressed && !begun.released);
    assert!(goes_on.held && !goes_on.pressed && !goes_on.released);
    assert!(!ended.held && ended.released);
    assert_eq!(over, Now::default());
    assert!(by_the_steps.held);
}

#[test]
fn an_action_that_only_hears_a_press_hears_every_one_though_it_is_pressed_once() {
    let mut controls = controls();

    is_pressed_once(&mut controls, "leap", "");

    for _ in 0..3 {
        taps(&mut controls, Key::Space);

        assert!(frame(&mut controls, "leap").pressed);
    }
}

#[test]
fn a_way_that_is_pressed_once_goes_on_and_ends_as_the_other_way_is_pressed() {
    let mut controls = controls();

    is_pressed_once(&mut controls, "walk", "forward");
    is_pressed_once(&mut controls, "walk", "back");
    taps(&mut controls, Key::KeyW);

    assert_eq!(frame(&mut controls, "walk").by, [0.0, 1.0]);
    assert_eq!(frame(&mut controls, "walk").by, [0.0, 1.0]);

    taps(&mut controls, Key::KeyS);

    assert_eq!(frame(&mut controls, "walk").by, [0.0, -1.0]);

    taps(&mut controls, Key::KeyS);

    assert_eq!(frame(&mut controls, "walk").by, [0.0; 2]);
}

#[test]
fn what_is_pressed_once_is_let_go_as_its_context_is_left_or_the_window_loses_the_keys() {
    let mut controls = controls();

    is_pressed_once(&mut controls, "hurry", "");
    taps(&mut controls, Key::ShiftLeft);

    assert!(frame(&mut controls, "hurry").held);

    controls.leave("on-foot");
    controls.enter("on-foot");

    assert!(!frame(&mut controls, "hurry").held);

    taps(&mut controls, Key::ShiftLeft);

    assert!(frame(&mut controls, "hurry").held);

    controls.hear(&Event::Focused(false));

    assert!(!frame(&mut controls, "hurry").held);
}

#[test]
fn what_is_pressed_once_is_kept_and_read_back_and_the_game_says_otherwise_than_every_game() {
    let mut controls = controls();

    controls
        .bind_beneath_as_written(
            "laurus = \"bindings\"\nversion = 1\n[press-once]\non-foot = [\"hurry\", \"swim\"]",
        )
        .expect("bindings of every game");

    assert!(binding(&controls, "hurry", "").stays);
    assert!(!controls.changes().contains("press-once"));

    let hurry = binding(&controls, "hurry", "");

    controls.is_pressed_once(&hurry, false);
    is_pressed_once(&mut controls, "walk", "forward");

    let changes = controls.changes();
    let mut again = self::controls();

    again.bind_as_written(&changes).expect("changes");

    assert!(!binding(&controls, "hurry", "").stays);
    assert!(binding(&again, "walk", "forward").stays);
    assert!(!binding(&again, "walk", "back").stays);
    assert!(!binding(&again, "hurry", "").stays);

    let forward = binding(&controls, "walk", "forward");

    controls.is_pressed_once_as_every_game_says(&hurry);
    controls.is_pressed_once_as_every_game_says(&forward);

    assert!(binding(&controls, "hurry", "").stays);
    assert!(!controls.changes().contains("press-once"));
}

#[test]
fn a_list_of_what_is_pressed_once_that_makes_no_sense_leaves_the_bindings_as_they_were() {
    for written in ["press-once = 3", "[press-once]\non-foot = [\"hurry\", 2]"] {
        let mut controls = controls();

        let read =
            controls.bind_as_written(&format!("laurus = \"bindings\"\nversion = 1\n{written}"));

        assert!(
            matches!(read, Err(Error::NoListOfActions { .. })),
            "{written}"
        );
        assert!(!binding(&controls, "hurry", "").stays);
    }
}

#[test]
fn a_wheel_gives_its_notches_and_what_is_bound_in_its_place_gives_one_a_press() {
    let mut controls = controls();

    let more = binding(&controls, "pace", "more");
    let turned = |notches_down| {
        Event::Scrolled(Scroll {
            notches_down,
            ..Scroll::default()
        })
    };

    controls.hear(&turned(-3.0));

    assert_eq!(more.sources, [Source::WheelUp]);
    assert_eq!(frame(&mut controls, "pace").by[0], 6.0);

    assert!(controls.rebind(&more, Some(&[Key::KeyZ.into()])));

    controls.hear(&turned(-3.0));

    assert_eq!(frame(&mut controls, "pace").by[0], 0.0);

    controls.hear(&turned(1.0));

    assert_eq!(frame(&mut controls, "pace").by[0], -2.0);

    controls.hear(&Event::Key {
        key: Key::KeyZ,
        press: Press::Pressed,
    });

    assert_eq!(frame(&mut controls, "pace").by[0], 2.0);
    assert_eq!(frame(&mut controls, "pace").by[0], 0.0);

    let mut again = self::controls();

    again.bind_as_written(&controls.changes()).expect("changes");

    assert_eq!(again.contexts, controls.contexts);
}

#[test]
fn who_else_is_bound_to_a_source_is_told_of_the_same_context_and_of_those_that_stand_with_it() {
    let controls = controls();

    let hurry = binding(&controls, "hurry", "");
    let all = controls.bindings();

    let named = |source: Key, together: bool| -> Vec<String> {
        hurry
            .is_shared_with(source.into(), &all, |other, _| {
                together && other == "scripted"
            })
            .map(Binding::label)
            .collect()
    };

    assert_eq!(named(Key::KeyW, false), ["walk forward"]);
    assert_eq!(named(Key::Space, false), ["leap"]);
    assert_eq!(named(Key::Space, true), ["leap", "open"]);
    assert!(named(Key::ShiftLeft, true).is_empty());
    assert!(named(Key::KeyH, true).is_empty());
}

#[test]
fn a_dead_zone_a_person_chooses_is_kept_and_put_back() {
    let mut controls = controls();

    let as_made = controls.dead_zone();

    controls.has_the_dead_zone(Some(0.3));

    let mut again = self::controls();

    again.bind_as_written(&controls.changes()).expect("changes");

    assert_eq!(again.dead_zone(), 0.3);

    controls.has_the_dead_zone(None);

    assert_eq!(controls.dead_zone(), as_made);
    assert!(!controls.changes().contains("dead_zone"));
}
