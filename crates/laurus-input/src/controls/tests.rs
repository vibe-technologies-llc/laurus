use std::collections::BTreeSet;

use laurus_platform::{
    Button, Event, Key, Lean, PadButton, PadId, Pen, PenButton, PenEnd, Position, Press, Scroll,
    Side,
};

use super::{Context, Controls, Reads};
use crate::{
    error::Error,
    input::Now,
    picking::Picking,
    players::Player,
    source::{PenPart, Source},
};

const PAD: PadId = PadId(1);

fn on_foot() -> Context {
    Context::default()
        .with("jump", Reads::button([Key::Space]))
        .with("rise", Reads::between([Key::KeyQ], [Key::KeyE]))
        .with(
            "walk",
            Reads::way(
                vec![Key::KeyA],
                vec![Key::KeyD],
                vec![Key::KeyS],
                vec![Key::KeyW, Key::ArrowUp],
            ),
        )
        .with("look", Reads::Push { times: 0.5 })
        .with("pace", Reads::wheel(1.0))
}

fn controls() -> Controls {
    let mut controls = Controls::default();

    controls.declare("on-foot", on_foot()).declare(
        "menu",
        Context::default()
            .with("choose", Reads::button([Key::Space]))
            .with("close", Reads::button([Key::Escape])),
    );
    controls.enter("on-foot");

    controls
}

fn key(key: Key, press: Press) -> Event {
    Event::Key { key, press }
}

fn down(controls: &mut Controls, which: Key) {
    controls.hear(&key(which, Press::Pressed));
}

fn up(controls: &mut Controls, which: Key) {
    controls.hear(&key(which, Press::Released));
}

fn near(found: [f32; 2], wanted: [f32; 2]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < 1e-5)
}

#[test]
fn a_button_is_pressed_once_held_while_it_is_and_released_once() {
    let mut controls = controls();

    down(&mut controls, Key::Space);

    let first = controls.since_the_last_frame().now("jump");
    let second = controls.since_the_last_frame().now("jump");

    up(&mut controls, Key::Space);

    let third = controls.since_the_last_frame().now("jump");
    let fourth = controls.since_the_last_frame().now("jump");

    assert!(first.pressed && first.held && !first.released);
    assert!(!second.pressed && second.held && !second.released);
    assert!(!third.pressed && !third.held && third.released);
    assert_eq!(fourth, Now::default());
}

#[test]
fn a_tap_between_two_frames_is_seen_by_the_next_and_by_one_step_alone() {
    let mut controls = controls();

    down(&mut controls, Key::Space);
    up(&mut controls, Key::Space);

    let frame = controls.since_the_last_frame();
    let next_frame = controls.since_the_last_frame();
    let step = controls.since_the_last_step();
    let next_step = controls.since_the_last_step();

    assert!(frame.pressed("jump") && frame.released("jump") && !frame.held("jump"));
    assert!(step.pressed("jump"));
    assert!(!next_frame.pressed("jump") && !next_step.pressed("jump"));
}

#[test]
fn a_way_is_no_longer_on_the_slant_and_two_opposites_are_nothing() {
    let mut controls = controls();

    down(&mut controls, Key::KeyW);
    down(&mut controls, Key::KeyD);

    let slanted = controls.since_the_last_frame().toward("walk");

    down(&mut controls, Key::KeyA);

    let straight = controls.since_the_last_frame().toward("walk");

    down(&mut controls, Key::KeyQ);

    let sinking = controls.since_the_last_frame().along("rise");

    assert!(
        near(slanted, [0.5_f32.sqrt(), 0.5_f32.sqrt()]),
        "{slanted:?}"
    );
    assert!(near(straight, [0.0, 1.0]), "{straight:?}");
    assert!((sinking + 1.0).abs() < 1e-6);
}

#[test]
fn pushes_and_notches_add_up_until_they_are_read() {
    let mut controls = controls();
    let moved = |x, y| Event::PointerMoved {
        to: Position { x, y },
    };

    controls.hear(&Event::PointerEntered {
        at: Position { x: 10.0, y: 10.0 },
    });
    controls.hear(&moved(14.0, 10.0));
    controls.hear(&moved(20.0, 6.0));
    controls.hear(&Event::PointerPushed {
        by: Position { x: 10.0, y: 0.0 },
    });
    controls.hear(&Event::Scrolled(Scroll {
        notches_down: -2.0,
        ..Scroll::default()
    }));

    let input = controls.since_the_last_frame();
    let next = controls.since_the_last_frame();

    assert!(near(input.toward("look"), [10.0, -2.0]), "{input:?}");
    assert!((input.along("pace") - 2.0).abs() < 1e-6);
    assert!(near(next.toward("look"), [0.0; 2]));
    assert!(near(
        controls.since_the_last_step().toward("look"),
        [10.0, -2.0]
    ));
}

#[test]
fn the_context_entered_last_takes_what_it_is_bound_to_and_leaves_the_rest() {
    let mut controls = controls();

    controls.enter("menu");
    down(&mut controls, Key::Space);
    down(&mut controls, Key::KeyW);

    let input = controls.since_the_last_frame();

    assert!(input.pressed("choose") && !input.pressed("jump"));
    assert!(near(input.toward("walk"), [0.0, 1.0]));
}

#[test]
fn a_key_held_as_a_context_comes_or_goes_is_not_heard_by_the_other() {
    let mut controls = controls();

    down(&mut controls, Key::Space);

    assert!(controls.since_the_last_frame().pressed("jump"));

    controls.enter("menu");

    let opened = controls.since_the_last_frame();

    up(&mut controls, Key::Space);
    down(&mut controls, Key::Space);

    let chosen = controls.since_the_last_frame();

    controls.leave("menu");

    let closed = controls.since_the_last_frame();

    up(&mut controls, Key::Space);
    down(&mut controls, Key::Space);

    let jumped = controls.since_the_last_frame();

    assert!(!opened.pressed("choose") && opened.released("jump"));
    assert!(chosen.pressed("choose"));
    assert!(!closed.held("jump") && closed.released("choose"));
    assert!(jumped.pressed("jump"));
}

#[test]
fn a_window_that_loses_the_keyboard_holds_nothing() {
    let mut controls = controls();

    down(&mut controls, Key::KeyW);
    controls.hear(&Event::PointerButton {
        button: Button::Left,
        press: Press::Pressed,
    });
    controls.since_the_last_frame();
    controls.hear(&Event::Focused(false));

    let input = controls.since_the_last_frame();

    assert!(input.released("walk") && near(input.toward("walk"), [0.0; 2]));
}

#[test]
fn bindings_are_read_back_as_they_were_written() {
    let mut controls = controls();

    assert!(controls.bind(
        "on-foot",
        "jump",
        Reads::Button(vec![Source::WheelUp, Button::Right.into()])
    ));
    assert!(!controls.bind("on-foot", "jump", Reads::Push { times: 1.0 }));
    assert!(!controls.bind("on-foot", "fly", Reads::button([Key::KeyF])));

    let written = controls.written();
    let mut again = self::controls();

    again.bind_as_written(&written).expect("bindings");

    assert!(
        written.contains("jump = [\"WheelUp\", \"MouseRight\"]"),
        "{written}"
    );
    assert_eq!(again.contexts, controls.contexts);
    assert_eq!(again.written(), written);
}

#[test]
fn bindings_for_what_a_game_no_longer_has_are_passed_over() {
    let mut controls = controls();

    controls
        .bind_as_written(
            "laurus = \"bindings\"\nversion = 1\n\
             [on-foot]\nfly = [\"KeyF\"]\nwalk = { forward = [\"KeyZ\"] }\n\
             [swimming]\ndive = [\"KeyC\"]",
        )
        .expect("bindings");

    let walk = controls
        .context("on-foot")
        .and_then(|context| context.reads("walk"));

    assert_eq!(
        walk,
        Some(&Reads::way(
            [Key::KeyA],
            [Key::KeyD],
            [Key::KeyS],
            [Key::KeyZ]
        ))
    );
}

#[test]
fn what_is_wrong_with_bindings_is_said_and_none_of_them_is_taken() {
    let mut controls = controls();

    let before = controls.written();
    let mut read = |text: &str| controls.bind_as_written(text).err();

    assert!(matches!(read("laurus ="), Some(Error::NotText { .. })));
    assert!(matches!(
        read("laurus = \"scene\"\nversion = 1"),
        Some(Error::NotOfItsKind { kind: "bindings" })
    ));
    assert!(matches!(
        read("laurus = \"bindings\"\nversion = 2"),
        Some(Error::FromTheFuture {
            held: 2,
            known: 1,
            ..
        })
    ));
    assert!(matches!(
        read(
            "laurus = \"bindings\"\nversion = 1\n[on-foot]\njump = [\"Enter\"]\nwalk = [\"KeyW\"]"
        ),
        Some(Error::BoundAsAnotherKind { .. })
    ));
    assert!(matches!(
        read("laurus = \"bindings\"\nversion = 1\n[on-foot]\njump = [\"Spoce\"]"),
        Some(Error::NoSuchSource { name }) if name == "Spoce"
    ));
    assert_eq!(controls.written(), before);
}

fn with_a_pad() -> Controls {
    let [left, right, down, up] = Source::four_ways_of(Side::Left);
    let mut controls = Controls::default();

    controls.declare(
        "on-foot",
        Context::default()
            .with("walk", Reads::way([left], [right], [down], [up]))
            .with(
                "jump",
                Reads::button([Source::from(PadButton::South), Source::Trigger(Side::Right)]),
            ),
    );
    controls.enter("on-foot");

    controls
}

fn leaned(controls: &mut Controls, right: f32, up: f32) -> [f32; 2] {
    controls.hear(&Event::PadStick {
        pad: PAD,
        side: Side::Left,
        to: Lean { right, up },
    });

    controls.since_the_last_frame().toward("walk")
}

#[test]
fn a_stick_walks_by_how_far_it_leans_and_rests_within_its_dead_zone() {
    let mut controls = with_a_pad();

    let at_rest = leaned(&mut controls, 0.1, -0.1);
    let half = leaned(&mut controls, -0.55, 0.0);
    let corner = leaned(&mut controls, 0.9, 0.9);

    assert_eq!(at_rest, [0.0; 2]);
    assert!(near(half, [-0.5, 0.0]), "{half:?}");
    assert!(near(corner, [0.5_f32.sqrt(); 2]), "{corner:?}");

    controls
        .bind_as_written("laurus = \"bindings\"\nversion = 1\ndead_zone = 0.6\n")
        .expect("bindings");

    assert_eq!(leaned(&mut controls, -0.55, 0.0), [0.0; 2]);
    assert!(matches!(
        controls.bind_as_written("laurus = \"bindings\"\nversion = 1\ndead_zone = 1\n"),
        Err(Error::NoSuchDeadZone)
    ));
}

#[test]
fn a_lean_that_is_squared_turns_by_its_own_share_up_and_down_however_it_leans() {
    let squared = |[right, up]: [f32; 2]| {
        let far = right.hypot(up);

        [right * far, up * far]
    };
    let mut as_made = with_a_pad();
    let mut as_asked = with_a_pad();

    as_asked.leans_once_squared_by("walk", [2.0, -0.5]);
    as_asked.leans_once_squared_by("walk", [f32::NAN, 1.0]);

    for (right, up) in [(1.0, 0.0), (0.0, 1.0), (0.6, 0.6), (-0.4, 0.7)] {
        let [across, along] = squared(leaned(&mut as_made, right, up));
        let found = squared(leaned(&mut as_asked, right, up));

        assert!(near(found, [across * 2.0, along * -0.5]), "{found:?}");
    }

    assert_eq!(leaned(&mut as_asked, 0.0, 0.0), [0.0; 2]);
}

#[test]
fn a_trigger_that_trembles_where_it_is_pressed_is_pressed_once() {
    let mut controls = with_a_pad();

    let presses = [0.55, 0.48, 0.55, 0.48, 0.55]
        .into_iter()
        .filter(|to| {
            controls.hear(&Event::PadTrigger {
                pad: PAD,
                side: Side::Right,
                to: *to,
            });
            controls.since_the_last_frame().pressed("jump")
        })
        .count();

    assert_eq!(presses, 1);

    controls.hear(&Event::PadTrigger {
        pad: PAD,
        side: Side::Right,
        to: 0.1,
    });

    assert!(controls.since_the_last_frame().released("jump"));

    controls.hear(&Event::PadButton {
        pad: PAD,
        button: PadButton::South,
        press: Press::Pressed,
    });

    assert!(controls.since_the_last_frame().pressed("jump"));
}

#[test]
fn a_stick_is_let_go_when_the_window_is_no_longer_heard() {
    let mut controls = with_a_pad();

    assert!(leaned(&mut controls, 0.0, 1.0)[1] > 0.9);

    controls.hear(&Event::Focused(false));

    assert_eq!(controls.since_the_last_frame().toward("walk"), [0.0; 2]);
}

#[test]
fn a_person_can_change_one_direction_and_put_it_back_without_losing_the_rest() {
    let mut first = controls();

    first.bind_as_written("laurus = \"bindings\"\nversion = 1\n[on-foot.walk]\nleft = [\"MouseLeft\"]\n[away]\nunknown = [\"KeyQ\"]").expect("bindings");

    let right = first
        .bindings()
        .into_iter()
        .find(|binding| binding.side == "right")
        .expect("right");

    assert!(first.rebind(
        &right,
        Some(&[Button::Left.into(), PadButton::South.into()])
    ));
    assert_eq!(
        first
            .bindings()
            .iter()
            .filter(|binding| !binding.conflicts.is_empty())
            .count(),
        2
    );

    let mut second = controls();

    second.bind_as_written(&first.changes()).expect("changes");

    assert_eq!(first.bindings(), second.bindings());
    assert!(second.rebind(&right, None));

    let written = second.changes();

    assert!(
        written.contains("unknown") && written.contains("MouseLeft") && !written.contains("right")
    );
    assert!(
        second
            .bindings()
            .iter()
            .all(|binding| binding.conflicts.is_empty())
    );
}

#[test]
fn mouse_settings_act_on_both_steps_and_frames_and_leave_pad_sources_alone() {
    let mut controls = controls();

    controls.moves_the_pointer_by([2.0, 3.0], true);
    controls.hear(&Event::PointerPushed {
        by: Position { x: 2.0, y: 3.0 },
    });

    for input in [
        controls.since_the_last_frame(),
        controls.since_the_last_step(),
    ] {
        assert_eq!(input.toward("look"), [2.0, -4.5]);
    }

    assert_eq!(
        Source::struck(&Event::PadTrigger {
            pad: PAD,
            side: Side::Right,
            to: 0.9
        }),
        Some(Source::Trigger(Side::Right))
    );
    assert_eq!(
        Source::struck(&Event::PadTrigger {
            pad: PAD,
            side: Side::Right,
            to: 0.2
        }),
        None
    );
    assert_eq!(Source::struck(&key(Key::KeyW, Press::Released)), None);
    assert_eq!(
        Source::struck(&Event::PenMoved {
            to: pen(PenEnd::Tip, true, 1.0),
        }),
        None
    );
}

#[test]
fn opening_a_menu_lets_go_of_held_keys_and_discards_presses_waiting_for_a_step() {
    let mut controls = controls();

    down(&mut controls, Key::Space);

    assert!(controls.since_the_last_frame().held("jump"));

    controls.let_go();

    assert!(controls.since_the_last_frame().released("jump"));
    assert!(!controls.since_the_last_step().pressed("jump"));
}

fn hearing(context: &Controls, action: &str) -> Reads {
    context
        .context("on-foot")
        .and_then(|context| context.reads(action))
        .expect("it is read")
        .clone()
}

#[test]
fn what_is_bound_for_every_game_counts_beneath_what_is_bound_for_this_one() {
    let mut one = controls();
    let mut other = controls();

    for controls in [&mut one, &mut other] {
        controls
            .bind_beneath_as_written(
                "laurus = \"bindings\"\nversion = 1\ndead_zone = 0.3\n\
                 [on-foot]\njump = [\"KeyJ\"]\nrise = [\"KeyQ\"]\nwalk = { left = [\"KeyL\"], right = [\"KeyR\"] }",
            )
            .expect("bindings");
    }

    one.bind_as_written(
        "laurus = \"bindings\"\nversion = 1\n[on-foot]\njump = [\"KeyK\"]\nwalk = { right = [\"KeyT\"] }",
    )
    .expect("bindings");

    assert_eq!(hearing(&one, "jump"), Reads::button([Key::KeyK]));
    assert_eq!(hearing(&other, "jump"), Reads::button([Key::KeyJ]));
    assert_eq!(
        hearing(&other, "rise"),
        Reads::between([Key::KeyQ], [Key::KeyE])
    );
    assert_eq!(
        hearing(&one, "walk"),
        Reads::way(
            vec![Key::KeyL],
            vec![Key::KeyT],
            vec![Key::KeyS],
            vec![Key::KeyW, Key::ArrowUp]
        )
    );
    assert!(one.written().contains("dead_zone = 0.3"));
    assert!(!one.changes().contains("dead_zone"));

    let mut again = controls();

    again.wishes_are(one.wishes().clone()).expect("wishes");

    assert_eq!(again.contexts, one.contexts);
}

#[test]
fn what_is_put_back_is_as_the_game_is_made_whatever_is_bound_for_every_game() {
    let every = "laurus = \"bindings\"\nversion = 1\n\
                 [on-foot]\njump = [\"KeyJ\"]\nwalk = { left = [\"KeyL\"] }";
    let mut first = controls();

    first.bind_beneath_as_written(every).expect("bindings");

    for binding in first.bindings() {
        assert!(first.rebind(&binding, None));
    }

    assert_eq!(first.contexts, controls().contexts);

    let mut again = controls();

    again.bind_beneath_as_written(every).expect("bindings");
    again.bind_as_written(&first.changes()).expect("changes");

    assert_eq!(again.contexts, controls().contexts);

    let left = again
        .bindings()
        .into_iter()
        .find(|binding| binding.side == "left")
        .expect("left");

    assert!(again.rebind(&left, Some(&[Key::KeyU.into()])));
    assert_eq!(
        hearing(&again, "walk"),
        Reads::way(
            vec![Key::KeyU],
            vec![Key::KeyD],
            vec![Key::KeyS],
            vec![Key::KeyW, Key::ArrowUp]
        )
    );
}

#[test]
fn every_kind_of_asking_is_read_back_as_it_is_said() {
    for reads in [
        Reads::button([Key::KeyE]),
        Reads::between([Source::from(Key::KeyA)], [Source::Trigger(Side::Right)]),
        Reads::way([Key::KeyA], [Key::KeyD], [Key::KeyS], [Key::KeyW]),
        Reads::Push { times: 0.5 },
        Reads::wheel(2.0),
    ] {
        assert_eq!(Reads::said_by(&reads.as_said()), Some(reads));
    }

    assert_eq!(Reads::said_by(&toml::Value::from(4)), None);
}

#[test]
fn of_two_contexts_that_ask_by_one_name_the_one_above_is_answered() {
    let mut controls = controls();

    controls.declare(
        "driving",
        Context::default().with("look", Reads::Push { times: 1.0 }),
    );
    controls.enter("driving");
    controls.hear(&Event::PointerPushed {
        by: Position { x: 2.0, y: 4.0 },
    });

    let above = controls.since_the_last_frame();

    controls.leave("driving");
    controls.hear(&Event::PointerPushed {
        by: Position { x: 2.0, y: 4.0 },
    });

    let below = controls.since_the_last_frame();

    assert_eq!(above.toward("look"), [2.0, 4.0]);
    assert_eq!(below.toward("look"), [1.0, 2.0]);
}

fn hurried(controls: &mut Controls) -> [Now; 2] {
    let input = controls.since_the_last_frame();

    ["save", "walk"].map(|action| input.now(action))
}

fn with_two_together() -> Controls {
    let mut controls = controls();

    controls.also_asks(
        "on-foot",
        "save",
        Reads::button([Source::named("ControlLeft+KeyS").expect("two together")]),
    );
    controls.also_asks("on-foot", "crouch", Reads::button([Key::ControlLeft]));
    controls
}

#[test]
fn a_key_held_with_another_does_its_own_and_not_what_the_other_does_alone() {
    let mut controls = with_two_together();

    down(&mut controls, Key::KeyS);

    let [save, walk] = hurried(&mut controls);

    assert!(!save.held && walk.held);

    down(&mut controls, Key::ControlLeft);

    let [save, walk] = hurried(&mut controls);

    assert!(!save.held && walk.held);

    up(&mut controls, Key::KeyS);
    down(&mut controls, Key::KeyS);

    let [save, walk] = hurried(&mut controls);

    assert!(save.pressed && save.held && !walk.held);
    assert!(controls.since_the_last_step().held("crouch"));

    up(&mut controls, Key::ControlLeft);

    let [save, walk] = hurried(&mut controls);

    assert!(save.released && !walk.held && !walk.pressed);

    up(&mut controls, Key::KeyS);
    down(&mut controls, Key::KeyS);

    let [save, walk] = hurried(&mut controls);

    assert!(!save.held && walk.held);
}

#[test]
fn two_together_tapped_between_two_frames_are_heard_once_by_each() {
    let mut controls = with_two_together();

    down(&mut controls, Key::ControlLeft);
    down(&mut controls, Key::KeyS);
    up(&mut controls, Key::KeyS);
    up(&mut controls, Key::ControlLeft);

    assert!(controls.since_the_last_step().pressed("save"));

    let [save, walk] = hurried(&mut controls);

    assert!(save.pressed && save.released && !walk.held);
    assert!(!controls.since_the_last_frame().pressed("save"));
}

#[test]
fn the_wheel_turned_with_a_key_held_is_not_the_wheel_alone() {
    let mut controls = controls();
    let turned = |controls: &mut Controls| {
        controls.hear(&Event::Scrolled(Scroll {
            notches_down: -2.0,
            ..Scroll::default()
        }));

        let input = controls.since_the_last_frame();

        ["pace", "zoom"].map(|action| input.along(action))
    };

    controls.also_asks(
        "on-foot",
        "zoom",
        Reads::Wheel {
            times: 1.0,
            less: vec![Source::named("AltLeft+WheelDown").expect("two together")],
            more: vec![Source::named("AltLeft+WheelUp").expect("two together")],
        },
    );

    assert_eq!(turned(&mut controls), [2.0, 0.0]);

    down(&mut controls, Key::AltLeft);

    assert_eq!(turned(&mut controls), [0.0, 2.0]);
}

#[test]
fn two_together_that_close_a_menu_do_nothing_to_what_is_below_it() {
    let mut controls = controls();

    controls.also_asks(
        "menu",
        "leave",
        Reads::button([Source::named("ShiftLeft+KeyW").expect("two together")]),
    );
    controls.enter("menu");

    down(&mut controls, Key::ShiftLeft);
    down(&mut controls, Key::KeyW);

    let input = controls.since_the_last_frame();

    assert!(input.pressed("leave") && !input.held("walk"));

    controls.leave("menu");
    up(&mut controls, Key::ShiftLeft);

    assert!(!controls.since_the_last_frame().held("walk"));

    up(&mut controls, Key::KeyW);
    down(&mut controls, Key::KeyW);

    assert!(controls.since_the_last_frame().held("walk"));
}

#[test]
fn what_a_person_picks_is_one_key_let_go_or_two_together_as_the_second_is_struck() {
    let picked = |events: &[(&str, Press)]| {
        let mut picking = Picking::default();

        events
            .iter()
            .map(|(named, press)| {
                let event = match Source::named(named) {
                    Some(Source::Key(which)) => key(which, *press),
                    Some(Source::Pad(button)) => Event::PadButton {
                        pad: PAD,
                        button,
                        press: *press,
                    },
                    Some(Source::WheelUp) => Event::Scrolled(Scroll {
                        notches_down: -1.0,
                        ..Scroll::default()
                    }),
                    Some(Source::Trigger(side)) => Event::PadTrigger {
                        pad: PAD,
                        side,
                        to: f32::from(u8::from(*press == Press::Pressed)),
                    },
                    other => panic!("{other:?}"),
                };

                picking.hears(&event)
            })
            .map(|source| source.map(|source| source.to_string()).unwrap_or_default())
            .collect::<Vec<_>>()
    };
    let (down, up) = (Press::Pressed, Press::Released);

    assert_eq!(
        picked(&[("Enter", up), ("KeyW", down), ("KeyW", up)]),
        ["", "", "KeyW"]
    );
    assert_eq!(
        picked(&[("ControlLeft", down), ("KeyS", down)]),
        ["", "ControlLeft+KeyS"]
    );
    assert_eq!(
        picked(&[("AltLeft", down), ("WheelUp", down)]),
        ["", "AltLeft+WheelUp"]
    );
    assert_eq!(picked(&[("WheelUp", down)]), ["WheelUp"]);
    assert_eq!(
        picked(&[
            ("PadLeftTrigger", down),
            ("PadLeftTrigger", down),
            ("PadLeftTrigger", up)
        ]),
        ["", "", "PadLeftTrigger"]
    );
}

fn draws() -> Controls {
    let mut controls = Controls::default();

    controls.declare(
        "drawing",
        Context::default()
            .with("ink", Reads::button([Source::from(PenPart::Pressure)]))
            .with(
                "touch",
                Reads::button([Source::from(PenPart::End(PenEnd::Tip)), Key::Space.into()]),
            )
            .with(
                "rub",
                Reads::button([Source::from(PenPart::End(PenEnd::Eraser))]),
            )
            .with(
                "pick",
                Reads::button([
                    Source::from(PenPart::Button(PenButton::Lower)),
                    Source::TabletButton { number: 1 },
                ]),
            )
            .with("lean", {
                let [left, right, down, up] = Source::four_ways_a_pen_tilts();

                Reads::way([left], [right], [down], [up])
            }),
    );
    controls.enter("drawing");

    controls
}

const fn pen(end: PenEnd, touches: bool, pressure: f32) -> Pen {
    Pen {
        end,
        at: Position { x: 1.0, y: 2.0 },
        touches,
        pressure,
        tilt: Lean {
            right: 0.25,
            up: -0.5,
        },
    }
}

#[test]
fn a_pen_gives_how_hard_and_how_it_leans_and_touches_as_a_button_does() {
    let mut controls = draws();

    let mut heard = |event: Event| {
        controls.hear(&event);
        controls.since_the_last_frame()
    };

    let hovers = heard(Event::PenMoved {
        to: pen(PenEnd::Tip, false, 0.0),
    });
    let lightly = heard(Event::PenMoved {
        to: pen(PenEnd::Tip, true, 0.125),
    });
    let harder = heard(Event::PenMoved {
        to: pen(PenEnd::Tip, true, 0.75),
    });
    let turned_round = heard(Event::PenMoved {
        to: pen(PenEnd::Eraser, true, 0.5),
    });
    let gone = heard(Event::PenLeft);

    assert!(!hovers.held("touch"));
    assert_eq!(hovers.toward("lean"), [0.25, -0.5]);
    assert!(lightly.pressed("touch") && lightly.held("touch") && !lightly.held("rub"));
    assert_eq!([lightly.along("ink"), harder.along("ink")], [0.125, 0.75]);
    assert!(!harder.pressed("touch") && harder.held("ink"));
    assert!(turned_round.released("touch") && turned_round.pressed("rub"));
    assert!(gone.released("rub"));
    assert_eq!((gone.along("ink"), gone.toward("lean")), (0.0, [0.0; 2]));
}

#[test]
fn the_buttons_of_a_pen_and_of_its_tablet_are_bound_as_any_other() {
    let mut controls = draws();
    let lower = |press| Event::PenButton {
        button: PenButton::Lower,
        press,
    };
    let first_of_the_tablet = |press| Event::TabletButton { number: 1, press };

    for button in [
        &lower as &dyn Fn(Press) -> Event,
        &first_of_the_tablet as &dyn Fn(Press) -> Event,
    ] {
        controls.hear(&button(Press::Pressed));

        let pressed = controls.since_the_last_frame();

        controls.hear(&button(Press::Released));

        assert!(pressed.pressed("pick") && pressed.along("pick") == 1.0);
        assert!(controls.since_the_last_frame().released("pick"));
    }
}

#[test]
fn a_button_bound_to_what_gives_by_how_much_says_how_far_it_is_pressed() {
    let mut controls = Controls::default();
    let trigger = |to| Event::PadTrigger {
        pad: PAD,
        side: Side::Right,
        to,
    };

    controls.declare(
        "driving",
        Context::default().with(
            "gas",
            Reads::button([Source::Trigger(Side::Right), Key::KeyW.into()]),
        ),
    );
    controls.enter("driving");
    controls.hear(&trigger(0.62));

    let half = controls.since_the_last_frame();

    down(&mut controls, Key::KeyW);

    let whole = controls.since_the_last_frame();

    assert!((half.along("gas") - 0.6).abs() < 1e-3, "{half:?}");
    assert_eq!(whole.along("gas"), 1.0);
}

#[test]
fn an_action_asked_for_by_its_name_is_heard_as_the_key_it_is_bound_to() {
    let mut by_name = controls();
    let mut by_key = controls();

    by_name.holds_by_name("jump", [1.0, 0.0]);
    by_name.holds_by_name("walk", [0.0, 1.0]);
    down(&mut by_key, Key::Space);
    down(&mut by_key, Key::KeyW);

    assert_eq!(by_name.since_the_last_step(), by_key.since_the_last_step());
    assert_eq!(by_name.since_the_last_step(), by_key.since_the_last_step());

    by_name.holds_by_name("jump", [0.0; 2]);
    by_name.holds_by_name("walk", [0.0; 2]);
    up(&mut by_key, Key::Space);
    up(&mut by_key, Key::KeyW);

    assert_eq!(by_name.since_the_last_step(), by_key.since_the_last_step());
    assert_eq!(
        by_name.since_the_last_frame(),
        by_key.since_the_last_frame()
    );
}

#[test]
fn a_push_by_name_is_heard_once_and_by_what_it_says() {
    let mut controls = controls();

    controls.pushes_by_name("look", [3.0, 0.0]);
    controls.pushes_by_name("look", [1.0, -2.0]);
    controls.pushes_by_name("pace", [2.0, 0.0]);

    let pushed = controls.since_the_last_step();
    let after = controls.since_the_last_step();

    assert_eq!(pushed.toward("look"), [4.0, -2.0]);
    assert_eq!(pushed.along("pace"), 2.0);
    assert_eq!(after.toward("look"), [0.0; 2]);
    assert!(after.released("look"));
}

#[test]
fn an_action_asked_for_by_its_name_is_not_heard_under_a_menu_that_has_its_key_nor_after_it() {
    let mut controls = controls();

    controls.holds_by_name("jump", [1.0, 0.0]);
    controls.holds_by_name("walk", [0.0, 1.0]);

    let before = controls.since_the_last_step();

    controls.enter("menu");

    let under_a_menu = controls.since_the_last_step();

    controls.leave("menu");

    let after = controls.since_the_last_step();

    assert!(before.held("jump") && before.held("walk"));
    assert!(!under_a_menu.held("jump") && under_a_menu.held("walk"));
    assert!(!after.held("jump") && after.held("walk"));
    assert!(controls.asks_by_name("jump").is_some());
    assert!(controls.asks_by_name("fly").is_none());
}

mod turned;

fn beside_a_car() -> Controls {
    let gets = || Reads::button([Source::from(Key::KeyE), PadButton::West.into()]);
    let mut controls = Controls::default();

    controls
        .declare("scripted", Context::default().with("open", gets()))
        .declare(
            "walking",
            Context::default()
                .with("get-in", gets())
                .with("jump", Reads::button([Key::Space])),
        );
    controls.enter("scripted");
    controls.enter("walking");

    controls
}

fn passes_over_getting_in(controls: &mut Controls, players: &[Player]) {
    let players: BTreeSet<Player> = players.iter().copied().collect();

    controls.pass_over_for("walking", "get-in", &players);
}

#[test]
fn an_action_passed_over_reads_nothing_and_leaves_its_keys_to_the_contexts_below() {
    let mut controls = beside_a_car();

    down(&mut controls, Key::KeyE);

    let taken = controls.since_the_last_frame();

    up(&mut controls, Key::KeyE);
    controls.since_the_last_frame();
    passes_over_getting_in(&mut controls, &[Player::FIRST]);
    down(&mut controls, Key::KeyE);
    down(&mut controls, Key::Space);

    let passed = controls.since_the_last_frame();

    up(&mut controls, Key::KeyE);
    controls.since_the_last_frame();
    passes_over_getting_in(&mut controls, &[]);
    down(&mut controls, Key::KeyE);

    let taken_again = controls.since_the_last_frame();

    assert!(taken.pressed("get-in") && !taken.held("open"));
    assert!(passed.pressed("open") && !passed.held("get-in"));
    assert!(passed.pressed("jump"));
    assert!(taken_again.pressed("get-in") && !taken_again.held("open"));
}

#[test]
fn a_key_held_as_an_action_is_passed_over_or_taken_again_does_one_thing() {
    let mut controls = beside_a_car();

    down(&mut controls, Key::KeyE);
    controls.since_the_last_frame();
    passes_over_getting_in(&mut controls, &[Player::FIRST]);

    let passed = controls.since_the_last_frame();

    up(&mut controls, Key::KeyE);
    controls.since_the_last_frame();
    down(&mut controls, Key::KeyE);

    let heard_below = controls.since_the_last_frame();

    passes_over_getting_in(&mut controls, &[]);

    let taken_again = controls.since_the_last_frame();

    up(&mut controls, Key::KeyE);
    controls.since_the_last_frame();
    down(&mut controls, Key::KeyE);

    let pressed_anew = controls.since_the_last_frame();

    assert!(passed.released("get-in") && !passed.held("open") && !passed.pressed("open"));
    assert!(heard_below.pressed("open"));
    assert!(taken_again.released("open") && !taken_again.held("get-in"));
    assert!(!taken_again.pressed("get-in"));
    assert!(pressed_anew.pressed("get-in") && !pressed_anew.held("open"));
}

#[test]
fn an_action_is_passed_over_for_one_of_two_players_alone() {
    let [first_pad, second_pad] = [PadId(1), PadId(2)];
    let second = Player::numbered(2).expect("a player");
    let mut controls = beside_a_car();

    controls.ask_for_players(second);

    let west = |pad, press| Event::PadButton {
        pad,
        button: PadButton::West,
        press,
    };

    for pad in [first_pad, second_pad] {
        controls.hear(&west(pad, Press::Pressed));
        controls.hear(&west(pad, Press::Released));
    }

    controls.since_the_last_frame();
    passes_over_getting_in(&mut controls, &[second]);

    for pad in [first_pad, second_pad] {
        controls.hear(&west(pad, Press::Pressed));
    }

    let input = controls.since_the_last_frame();

    assert!(input.of(Player::FIRST).pressed("get-in"));
    assert!(!input.of(Player::FIRST).held("open"));
    assert!(input.of(second).pressed("open"));
    assert!(!input.of(second).held("get-in"));
}
