use std::{f32::consts::PI, time::Duration};

use laurus_platform::{Event, Key, Motion, PadButton, PadId, Press};

use super::{down, key};
use crate::{
    Acts, Context, Controls, HELD, Player, Reads, TurnsBy, binding::Binding, source::Source,
};

const PAD: PadId = PadId(1);
const OTHER_PAD: PadId = PadId(2);
const EVERY: Duration = Duration::from_millis(4);

fn aims(acts: Acts) -> Context {
    Context::default()
        .with("look", Reads::Push { times: 1.0 })
        .with(
            "aim",
            Reads::Turn {
                times: 1.0,
                acts,
                held: vec![PadButton::LeftShoulder.into()],
            },
        )
        .with("jump", Reads::button([PadButton::LeftShoulder]))
}

fn aiming(acts: Acts) -> Controls {
    let mut controls = Controls::default();

    controls
        .declare("on-foot", aims(acts))
        .declare(
            "menu",
            Context::default().with("look", Reads::Push { times: 1.0 }),
        )
        .declare("empty", Context::default());
    controls.enter("on-foot");
    controls
}

fn turned_at(degrees_a_second: f32) -> Motion {
    Motion {
        radians_a_second: [0.0, -degrees_a_second * PI / 180.0, 0.0],
        gravity: [0.0, -1.0, 0.0],
        lasts: EVERY,
    }
}

fn turn(controls: &mut Controls, pad: PadId, degrees_a_second: f32, seconds: f32) {
    for _ in 0..(seconds / EVERY.as_secs_f32()).round() as usize {
        controls.hear(&Event::PadMoved {
            pad,
            motion: turned_at(degrees_a_second),
        });
    }
}

fn settle(controls: &mut Controls, pad: PadId) {
    controls.hear(&Event::PadCame { pad });
    turn(controls, pad, 0.0, 1.2);
    controls.since_the_last_frame();
    controls.since_the_last_step();
}

fn press(controls: &mut Controls, pad: PadId, button: PadButton, press: Press) {
    controls.hear(&Event::PadButton { pad, button, press });
}

fn aimed(controls: &mut Controls) -> f32 {
    let [right, down] = controls.since_the_last_frame().toward("aim");

    assert!(down.abs() < 1e-3, "{down}");

    right
}

fn is_a_quarter(degrees: f32) -> bool {
    (degrees - 90.0).abs() < 0.2
}

#[test]
fn a_pad_turned_by_an_angle_turns_the_view_by_the_share_asked_at_any_frame_rate() {
    for frames_a_second in [30, 60, 144] {
        let mut controls = aiming(Acts::Always);

        settle(&mut controls, PAD);
        controls.turns_by(
            "aim",
            TurnsBy {
                times: [0.5, 1.0],
                acts: None,
            },
        );

        let frame = Duration::from_secs(1) / frames_a_second;
        let samples = Duration::from_secs(2).as_millis() / EVERY.as_millis();
        let mut until = frame;
        let mut all = 0.0;

        for sample in 0..samples as u32 {
            while EVERY * sample >= until {
                all += aimed(&mut controls);
                until += frame;
            }

            controls.hear(&Event::PadMoved {
                pad: PAD,
                motion: turned_at(90.0),
            });
        }

        all += aimed(&mut controls);

        let [stepped, _] = controls.since_the_last_step().toward("aim");

        assert!(is_a_quarter(all), "{all} at {frames_a_second}");
        assert!(is_a_quarter(stepped), "{stepped} at {frames_a_second}");
    }
}

#[test]
fn a_turn_acts_never_always_while_a_button_is_held_or_while_it_is_not() {
    for (acts, let_go, held) in [
        (Acts::Never, false, false),
        (Acts::Always, true, true),
        (Acts::WhileHeld, false, true),
        (Acts::WhileNotHeld, true, false),
    ] {
        let mut as_made = aiming(acts);
        let mut as_a_person_says = aiming(Acts::Never);

        as_a_person_says.turns_by(
            "aim",
            TurnsBy {
                acts: Some(acts),
                ..TurnsBy::AS_MADE
            },
        );

        for controls in [&mut as_made, &mut as_a_person_says] {
            settle(controls, PAD);
            turn(controls, PAD, 90.0, 1.0);

            let by_none = aimed(controls);

            press(controls, PAD, PadButton::LeftShoulder, Press::Pressed);
            turn(controls, PAD, 90.0, 1.0);

            let input = controls.since_the_last_frame();
            let [by_it, _] = input.toward("aim");

            assert_eq!(controls.wants_motion(), acts != Acts::Never);
            assert_eq!(is_a_quarter(by_none), let_go, "{acts:?}");
            assert_eq!(is_a_quarter(by_it), held, "{acts:?}");
            assert_eq!(by_none == 0.0, !let_go);
            assert_eq!(by_it == 0.0, !held);
            assert!(input.pressed("jump"));
        }
    }
}

#[test]
fn what_holds_a_turn_may_be_pressed_once_and_bound_anew() {
    let mut controls = aiming(Acts::WhileHeld);

    settle(&mut controls, PAD);

    let binding = |controls: &Controls| -> Binding {
        controls
            .bindings()
            .into_iter()
            .find(|binding| binding.action == "aim")
            .expect("what holds it")
    };
    let made = binding(&controls);

    assert_eq!(made.side, HELD);
    assert!(made.conflicts.is_empty());
    assert!(controls.rebind(&made, Some(&[Source::from(Key::KeyR)])));

    controls.is_pressed_once(&made, true);

    controls.hear(&key(Key::KeyR, Press::Pressed));
    controls.hear(&key(Key::KeyR, Press::Released));
    turn(&mut controls, PAD, 90.0, 1.0);

    let stands = aimed(&mut controls);

    controls.hear(&key(Key::KeyR, Press::Pressed));
    controls.hear(&key(Key::KeyR, Press::Released));
    turn(&mut controls, PAD, 90.0, 1.0);

    let after = aimed(&mut controls);

    assert!(is_a_quarter(stands), "{stands}");
    assert_eq!(after, 0.0);

    let mut again = aiming(Acts::Never);

    again
        .bind_as_written(&controls.changes())
        .expect("bindings");

    assert_eq!(binding(&again), binding(&controls));
    assert!(controls.rebind(&binding(&controls), None));
    assert_eq!(binding(&controls).sources, made.sources);
}

#[test]
fn a_menu_takes_the_turning_from_what_is_below_it_and_its_rest_is_learnt_all_the_same() {
    let mut controls = aiming(Acts::Always);

    controls.hear(&Event::PadCame { pad: PAD });
    controls.enter_above_all("menu");
    turn(&mut controls, PAD, 3.0, 1.2);

    let under_a_menu = controls.since_the_last_frame().toward("aim");

    controls.leave("menu");
    turn(&mut controls, PAD, 3.0, 1.0);

    let after = aimed(&mut controls);

    controls.enter("empty");
    turn(&mut controls, PAD, 93.0, 1.0);

    let under_nothing = aimed(&mut controls);

    assert_eq!(under_a_menu, [0.0; 2]);
    assert!(after.abs() < 0.01, "{after}");
    assert!(is_a_quarter(under_nothing), "{under_nothing}");
}

#[test]
fn each_player_turns_by_the_pad_they_hold_and_a_scene_later_it_drifts_no_more() {
    let second = Player::numbered(2).expect("a second");
    let mut controls = aiming(Acts::Always);

    controls.ask_for_players(second);

    for pad in [PAD, OTHER_PAD] {
        settle(&mut controls, pad);
        press(&mut controls, pad, PadButton::South, Press::Pressed);
        press(&mut controls, pad, PadButton::South, Press::Released);
    }

    turn(&mut controls, OTHER_PAD, 90.0, 1.0);

    let input = controls.since_the_last_frame();
    let of_the_first = input.of(Player::FIRST).toward("aim");
    let [of_the_second, _] = input.of(second).toward("aim");

    assert_eq!(of_the_first, [0.0; 2]);
    assert!(is_a_quarter(of_the_second), "{of_the_second}");
    assert!(is_a_quarter(input.toward("aim")[0]));

    turn(&mut controls, PAD, 1.0, 11.0);

    let mut next = aiming(Acts::Always);

    next.ask_for_players(second);
    next.keep_the_players_of(&controls);
    turn(&mut next, PAD, 1.0, 1.0);

    let after = next.since_the_last_frame().of(Player::FIRST).toward("aim");

    assert!(after[0].abs() < 0.01, "{after:?}");
}

#[test]
fn a_turn_asked_for_by_its_name_needs_no_pad_and_nothing_held() {
    let mut controls = aiming(Acts::Never);

    controls.pushes_by_name("aim", [3.0, -1.0]);

    let pushed = controls.since_the_last_step();

    controls.enter("menu");
    controls.pushes_by_name("aim", [3.0, -1.0]);

    let under_a_menu = controls.since_the_last_step();

    assert_eq!(pushed.toward("aim"), [3.0, -1.0]);
    assert_eq!(under_a_menu.toward("aim"), [0.0; 2]);
}

#[test]
fn how_a_turn_is_bound_is_read_part_by_part_and_said_again() {
    let text = "laurus = \"bindings\"\nversion = 1\n[on-foot]\n";
    let bound = |said: &str| -> Option<Reads> {
        let mut controls = aiming(Acts::Never);

        controls.bind_as_written(&format!("{text}{said}")).ok()?;

        let mut again = aiming(Acts::Never);

        again
            .bind_as_written(&controls.written())
            .expect("bindings");

        assert_eq!(
            again.context("on-foot").and_then(|made| made.reads("aim")),
            controls.context("on-foot")?.reads("aim")
        );

        controls.context("on-foot")?.reads("aim").cloned()
    };
    let made = vec![Source::from(PadButton::LeftShoulder)];

    assert_eq!(
        bound("aim = { acts = \"while-not-held\" }"),
        Some(Reads::Turn {
            times: 1.0,
            acts: Acts::WhileNotHeld,
            held: made.clone()
        })
    );
    assert_eq!(
        bound("aim = { motion = 2.5, held = [\"KeyR\"] }"),
        Some(Reads::Turn {
            times: 2.5,
            acts: Acts::Never,
            held: vec![Key::KeyR.into()]
        })
    );

    for wrong in [
        "aim = {}",
        "aim = [\"KeyR\"]",
        "aim = { acts = \"sometimes\" }",
        "aim = { motion = nan }",
        "aim = { pointer = 1.0 }",
    ] {
        assert_eq!(bound(wrong), None, "{wrong}");
    }
}

#[test]
fn a_window_that_is_heard_again_has_not_turned_meanwhile() {
    let mut controls = aiming(Acts::Always);

    settle(&mut controls, PAD);
    down(&mut controls, Key::KeyR);
    turn(&mut controls, PAD, 90.0, 1.0);
    controls.let_go();

    assert_eq!(aimed(&mut controls), 0.0);
}
