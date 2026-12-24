use laurus_fuzz::{Fuzzer, Verdict};
use laurus_platform::{Button, Key, PadButton, Side};
use toml::{Table, Value};

use crate::{
    controls::{Acts, Context, Controls, Reads},
    made::Making,
    named::NamedPads,
    source::Source,
    written::undated,
};

const PADS: &str = r#"laurus = "pads"
version = 1

["0810:e501:0110"]
name = "USB \"Gamepad\""
PadSouth = "button 290"
PadLeftStickUp = "axis 1 less"
PadRightTrigger = "axis 5 more"

["ffff:0000:0001"]
name = ""
"#;
const BINDINGS: &str = r#"laurus = "bindings"
version = 1
dead_zone = 0.25

[on-foot]
jump = ["KeyJ", "Mouse9", "MouseLeft", "WheelUp", "PadSouth"]
rise = { less = ["KeyQ"], more = "as-it-is-made" }
walk = { left = [], right = ["ArrowRight"], forward = ["PadLeftStickUp"] }
look = { pointer = 1.5 }
aim = { motion = 0.5, acts = "while-held", held = ["PadLeftTrigger"] }
pace = { wheel = -2, more = ["KeyZ", "WheelUp"] }
hop = ["Mouse7"]

[menu]
close = "as-it-is-made"
"#;
const PRESSED_ONCE: &str = "[press-once]
on-foot = [\"jump\", \"walk forward\"]
";
const WORDS: [&str; 41] = [
    "laurus",
    "version",
    "bindings",
    "pads",
    "dead_zone",
    "on-foot",
    "menu",
    "jump",
    "walk",
    "look",
    "left",
    "less",
    "more",
    "pointer",
    "wheel",
    "aim",
    "motion",
    "acts",
    "\"while-not-held\"",
    "{ motion = -3e38, held = [] }",
    "\"as-it-is-made\"",
    "\"Mouse4294967295\"",
    "\"PadLeftStickUp\"",
    "\"PadLeftTrigger\"",
    "\"WheelDown\"",
    "\"Unplaced183\"",
    "\"ControlLeft+KeyS\"",
    "\"+\"",
    "\"button 4294967295\"",
    "\"axis 65535 more\"",
    "\"+810:+501:+110\"",
    "\"0810:e501:0110\"",
    "\"KeyA\"",
    "[\"KeyA\"]",
    "{ left = [\"KeyA\"] }",
    "{ wheel = 3e38 }",
    "[menu]",
    "press-once",
    "[\"walk left\", \"jump\"]",
    "[\"\", \" \", \"walk  left \"]",
    "{}",
];

fn controls() -> Controls {
    let mut controls = Controls::default();

    controls
        .declare(
            "on-foot",
            Context::default()
                .with(
                    "jump",
                    Reads::button([Source::from(Key::Space), PadButton::South.into()]),
                )
                .with("rise", Reads::between([Key::KeyQ], [Key::KeyE]))
                .with(
                    "walk",
                    Reads::way([Key::KeyA], [Key::KeyD], [Key::KeyS], [Key::KeyW]),
                )
                .with("look", Reads::Push { times: 0.5 })
                .with("pace", Reads::wheel(1.0))
                .with(
                    "aim",
                    Reads::Turn {
                        times: 1.0,
                        acts: Acts::Never,
                        held: vec![PadButton::LeftShoulder.into()],
                    },
                )
                .with("lean", {
                    let [left, right, back, forward] = Source::four_ways_of(Side::Left);

                    Reads::way([left], [right], [back], [forward])
                }),
        )
        .declare(
            "menu",
            Context::default()
                .with("close", Reads::button([Key::Escape]))
                .with("choose", Reads::button([Button::Left])),
        );
    controls
}

fn are_finite(controls: &Controls) -> bool {
    controls
        .contexts
        .values()
        .flat_map(|context| context.actions.values())
        .all(|reads| match reads {
            Reads::Push { times } | Reads::Wheel { times, .. } | Reads::Turn { times, .. } => {
                times.is_finite()
            }

            _ => true,
        })
}

#[test]
fn pads_of_any_text_are_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text([PADS], WORDS).texts(|text| {
        let read = NamedPads::read(text);

        if let Ok(pads) = &read {
            assert_eq!(&NamedPads::read(&pads.written()).expect("named pads"), pads);
            assert_eq!(pads.wirings().len(), pads.0.len());
        }

        Verdict::of(&read)
    });
}

#[test]
fn bindings_of_any_text_are_read_and_written_as_the_same_or_leave_all_as_it_was() {
    let before = controls().written();

    Fuzzer::of_text([format!("{BINDINGS}{PRESSED_ONCE}")], WORDS).texts(|text| {
        let mut beneath = controls();
        let mut controls = controls();

        let read = controls.bind_as_written(text);

        if read.is_ok() {
            let mut whole = self::controls();
            let mut changed = self::controls();

            whole
                .bind_as_written(&controls.written())
                .expect("bindings");
            changed
                .bind_as_written(&controls.changes())
                .expect("changes");

            assert_eq!(whole.contexts, controls.contexts);
            assert_eq!(changed.contexts, controls.contexts);
            assert_eq!(whole.stays, controls.stays);
            assert_eq!(changed.stays, controls.stays);
            assert!(are_finite(&controls));
        } else {
            assert_eq!(controls.written(), before);
        }

        if beneath.bind_beneath_as_written(text).is_ok() {
            assert!(are_finite(&beneath));
        } else {
            assert_eq!(beneath.written(), before);
        }

        Verdict::of(&read)
    });
}

#[test]
fn what_a_project_says_of_its_bindings_is_bound_and_said_as_the_same_or_refused() {
    Fuzzer::of_text([BINDINGS.replace("dead_zone = 0.25\n", "")], WORDS).texts(|text| {
        let Ok(said) = undated(text, "bindings", &[]) else {
            return Verdict::REFUSED;
        };
        let mut controls = controls();

        let making = Making::of(&controls, "on-foot");
        let made = making.made_of(&said);
        let read = controls.bind_as_the_game_is_made(&said, "on-foot");

        if read.is_ok() {
            let mut again = Table::new();

            for made in &made.actions {
                making.says(&mut again, made.context, &made.action, &made.reads);
            }

            let text = Value::Table(again).to_string();
            let again = format!("a = {text}")
                .parse::<Table>()
                .expect("the text of a table")
                .remove("a")
                .and_then(|again| again.as_table().cloned())
                .expect("a table");

            assert_eq!(making.made_of(&again).actions, made.actions);
            assert!(made.bound_to_nothing.is_empty() && are_finite(&controls));
        }

        Verdict::of(&read)
    });
}
