use std::{
    fs::File,
    io::Write as _,
    os::fd::OwnedFd,
    time::{Duration, Instant},
};

use kbvm::xkb::Context;
use laurus_platform::{Event, Key, Modifiers, Press, Wait};

use super::{Composer, MOST_REPEATS_AT_ONCE, Typing, layout_in};

const FRENCH_AND_ENGLISH: &str = r#"
    xkb_keymap {
        xkb_keycodes {
            <q> = 24;
            <two> = 11;
            <dead> = 34;
            <shift> = 50;
        };
        xkb_types { };
        xkb_compat { };
        xkb_symbols {
            key.repeat = true;
            key <q> { [ a, A ], [ q, Q ] };
            key <two> { [ eacute, 2 ], [ 2, at ] };
            key <dead> { [ dead_circumflex, dead_diaeresis ], [ bracketleft, braceleft ] };
            key <shift> { repeat = false, [ Shift_L ] };
        };
    };
"#;

const COMPOSES: &str = "<dead_circumflex> <a> : \"\u{e2}\" acircumflex\n";
const Q: u32 = 16;
const TWO: u32 = 3;
const DEAD: u32 = 26;
const SHIFT: u32 = 42;
const SHIFTED: [u32; 3] = [1, 0, 0];
const WITH_CONTROL: [u32; 3] = [4, 0, 0];
const FRENCH: u32 = 0;
const ENGLISH: u32 = 1;

fn typing() -> Typing {
    let mut typing = Typing::default();

    let context = Context::default();
    let mut composes = context.compose_table_builder();

    composes.buffer(COMPOSES);

    let table = composes.build(&mut Vec::new()).expect("a table");

    typing.speak(
        layout_in(FRENCH_AND_ENGLISH.as_bytes()).expect("a layout"),
        Some(Composer {
            composing: table.create_state(),
            table,
        }),
    );
    typing
}

fn typed(typing: &mut Typing, codes: &[u32]) -> String {
    let mut events = Vec::new();

    for code in codes {
        typing.press(*code, Press::Pressed, &mut events);
        typing.press(*code, Press::Released, &mut events);
    }

    written_in(&events)
}

fn written_in(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Typed { what } => Some(*what),
            _ => None,
        })
        .collect()
}

#[test]
fn a_key_types_what_the_layout_and_what_is_held_say() {
    let mut typing = typing();
    let mut events = Vec::new();

    assert_eq!(typed(&mut typing, &[Q, TWO]), "aé");
    assert_eq!(typing.typed_by(Q), Some('a'));

    typing.modify(SHIFTED, FRENCH, &mut events);

    assert_eq!(typed(&mut typing, &[Q, TWO]), "A2");
    assert_eq!(typing.typed_by(Q), Some('a'));

    typing.modify([0; 3], ENGLISH, &mut events);

    assert_eq!(typed(&mut typing, &[Q, TWO, DEAD]), "q2[");
    assert_eq!(typing.typed_by(Q), Some('q'));
    assert_eq!(
        events,
        [
            Event::Modified(Modifiers {
                shift: true,
                ..Modifiers::default()
            }),
            Event::Modified(Modifiers::default()),
        ]
    );
}

#[test]
fn a_dead_key_is_composed_with_the_next() {
    let mut typing = typing();

    assert_eq!(typed(&mut typing, &[DEAD, Q, Q]), "âa");
    assert_eq!(typed(&mut typing, &[DEAD]), "");

    typing.let_go(&mut Vec::new());

    assert_eq!(typed(&mut typing, &[Q]), "a");
}

#[test]
fn a_key_held_with_control_types_nothing() {
    let mut typing = typing();

    typing.modify(WITH_CONTROL, FRENCH, &mut Vec::new());

    assert_eq!(typed(&mut typing, &[Q]), "");
}

#[test]
fn a_held_key_repeats_at_its_pace_until_it_is_let_go() {
    let mut typing = typing();
    let mut events = Vec::new();

    typing.repeats(20, 300);
    typing.press(SHIFT, Press::Pressed, &mut events);

    assert_eq!(
        typing.waits_no_longer_than(Wait::UntilSomethingHappens),
        Wait::UntilSomethingHappens
    );

    typing.press(Q, Press::Pressed, &mut events);

    let began = Instant::now();

    typing.repeat(began + Duration::from_millis(250), &mut events);

    assert_eq!(written_in(&events), "a");
    assert!(matches!(
        typing.waits_no_longer_than(Wait::UntilSomethingHappens),
        Wait::UpTo(longest) if longest <= Duration::from_millis(300)
    ));

    typing.repeat(began + Duration::from_millis(410), &mut events);

    let repeated = events
        .iter()
        .filter(|event| **event == Event::KeyRepeated { key: Key::KeyQ })
        .count();

    assert_eq!(written_in(&events), "aaaa");
    assert_eq!(repeated, 3);

    events.clear();
    typing.repeat(began + Duration::from_secs(60), &mut events);

    assert_eq!(written_in(&events).len(), MOST_REPEATS_AT_ONCE);

    events.clear();
    typing.press(Q, Press::Released, &mut events);
    typing.repeat(began + Duration::from_secs(90), &mut events);

    assert_eq!(events, []);
}

#[test]
fn a_keymap_is_read_as_it_is_sent_and_one_that_makes_no_sense_is_left() {
    let mut typing = Typing::default();
    let path = std::env::temp_dir().join(format!("laurus-keymap-{}", std::process::id()));
    let sent = |text: &[u8]| -> OwnedFd {
        File::create(&path)
            .and_then(|mut file| file.write_all(text))
            .expect("a file");

        File::open(&path).expect("a file").into()
    };
    let text = format!("{FRENCH_AND_ENGLISH}\0");

    typing.lay_out(sent(text.as_bytes()), text.len() as u32);

    assert_eq!(typing.typed_by(Q), Some('a'));

    for (text, bytes) in [("xkb_keymap {", 12), ("", 40), ("", u32::MAX)] {
        typing.lay_out(sent(text.as_bytes()), bytes);
    }

    assert_eq!(typing.typed_by(Q), Some('a'));

    std::fs::remove_file(&path).ok();
}
