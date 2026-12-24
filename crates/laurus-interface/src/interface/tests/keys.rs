use std::sync::Arc;

use bevy_ecs::{entity::Entity, world::World};
use laurus_core::Is;

use super::{SIZE, ink};
use crate::{
    faces::{Faces, Line},
    interface::{Interface, read_as},
    parts::{Button, Field, Panel, Words},
    signs::{Sign, Toward},
    speech::{
        Lack, Speech, Tongue, Vocabulary,
        given::{Given, Values},
        keys::{Around, Keys, Shows, named_within},
    },
};

const IN_ENGLISH: &str = r#"
laurus = "words"
version = 1
door = "Press {open} or {knock}, {who}"
hint = "{open} goes on"
"#;
const IN_ARABIC: &str = r#"
laurus = "words"
version = 1
door = "اضغط {open} أو {knock}، {who}"
"#;

fn shows(_: &World, action: &str) -> Option<Vec<Shows>> {
    match action {
        "open" => Some(vec![Shows {
            letters: "Left Shift".to_owned(),
            around: Around::Cap,
            called: "Left Shift".to_owned(),
        }]),
        "knock" => Some(vec![Shows {
            letters: Sign::Place(Toward::Down).letter().to_string(),
            around: Around::Nothing,
            called: "Pad South".to_owned(),
        }]),

        _ => None,
    }
}

fn speech() -> Speech {
    let tongue = |language, text| Tongue {
        language,
        of_the_game: vec![Arc::new(Vocabulary::read(text).expect("words"))],
        of_the_engine: None,
    };

    Speech::of(
        vec![tongue("en", IN_ENGLISH), tongue("ar", IN_ARABIC)],
        None,
        [].into(),
    )
}

fn world() -> World {
    let mut world = World::new();

    world.insert_resource(speech());
    world.insert_resource(Keys(shows));

    world
}

fn read_after_it_is_laid(world: &mut World, of: Entity) -> laurus_core::Read {
    let mut interface = Interface::default();

    interface.lays_out(world, SIZE, &|_| None);
    interface.draws(&ink);

    interface
        .reads(world, "A game".to_owned())
        .parts
        .into_iter()
        .find(|read| read.id == read_as(of))
        .expect("it is read")
}

#[test]
fn a_table_names_the_key_of_an_action_and_what_it_is_given_stands_before_it() {
    let world = World::new();
    let keys = |action: &str| shows(&world, action);
    let given: Values = [("who".to_owned(), Given::Text("Anna".to_owned()))].into();

    let answer = speech().says_naming("door", &given, &keys);

    assert_eq!(answer.lacks, []);
    assert_eq!(
        answer.named.aloud.as_deref(),
        Some("Press Left Shift or Pad South, Anna")
    );

    let taken: Values = [
        ("who".to_owned(), Given::Text("Anna".to_owned())),
        ("open".to_owned(), Given::Text("nothing".to_owned())),
    ]
    .into();

    let answer = speech().says_naming("door", &taken, &keys);

    assert!(
        answer
            .says
            .is_some_and(|says| says.starts_with("Press nothing or "))
    );

    let answer = speech().says("door", &given);

    assert_eq!(answer.named.aloud, None);
    assert_eq!(
        answer.lacks,
        ["open", "knock"].map(|name| Lack::Ungiven {
            name: name.to_owned()
        })
    );
}

#[test]
fn a_screen_reader_is_told_a_key_by_its_name_and_never_by_its_sign() {
    let mut world = world();

    let plain = world
        .spawn(Words {
            says: "{knock} knocks".to_owned(),
            ..Words::default()
        })
        .id();
    let hinted = world
        .spawn((
            Panel {
                rank: 1,
                ..Panel::default()
            },
            Words::default(),
            Button::default(),
            Field {
                hint_key: "hint".to_owned(),
                ..Field::default()
            },
        ))
        .id();
    let called = world
        .spawn(Panel {
            rank: 2,
            called: "Opened by {open}".to_owned(),
            wide: Some(10.0),
            high: Some(10.0),
            ..Panel::default()
        })
        .id();

    assert_eq!(
        read_after_it_is_laid(&mut world, plain).name,
        "Pad South knocks"
    );
    assert_eq!(
        read_after_it_is_laid(&mut world, called).name,
        "Opened by Left Shift"
    );

    let Is::Field(typed) = read_after_it_is_laid(&mut world, hinted).is else {
        panic!("no field");
    };

    assert_eq!(typed.hint, "Left Shift goes on");
}

#[test]
fn a_cap_stands_around_its_letters_and_is_never_broken_from_them() {
    const LETTERS: &str = "Left\u{a0}Shift";

    let world = World::new();
    let keys = |action: &str| shows(&world, action);
    let says = "Hold {open} to run far away";

    let (shown, named) = named_within(says, &keys).expect("a key is named");

    let line = Line {
        says: &shown,
        font: "",
        size: 40.0,
        within: None,
        across: 0.0,
        emphasised: &named.emphasised,
    };

    let one = Faces::default().shaped(&line);
    let [cap] = one.caps.as_slice() else {
        panic!("{:?}", one.caps);
    };
    let at = shown.find(LETTERS).expect("the letters");

    let letters = one.spans(&shown, at..at + LETTERS.len());

    assert_eq!(letters.len(), 1);
    assert!(cap.rect.at[0] < letters[0].ends[0]);
    assert!(cap.rect.at[0] + cap.rect.size[0] > letters[0].ends[1]);
    assert!(cap.rect.at[1] >= 0.0 && cap.rect.at[1] + cap.rect.size[1] <= one.size[1]);

    for within in [240.0, 300.0, 400.0] {
        let broken = Faces::default().shaped(&Line {
            within: Some(within),
            ..line
        });

        assert!(broken.size[1] > one.size[1], "{within}");
        assert_eq!(broken.caps.len(), 1, "{within}");
        assert_eq!(broken.caps[0].rect.size, cap.rect.size, "{within}");
    }
}

#[test]
fn a_sign_is_written_by_the_font_of_signs_and_the_same_from_right_to_left() {
    let mut faces = Faces::default();
    let world = World::new();
    let keys = |action: &str| shows(&world, action);

    let answer = speech()
        .speaking(Some("ar"))
        .says_naming("door", &Values::new(), &keys);
    let says = answer.says.expect("words");

    let shaped = faces.shaped(&Line {
        says: &says,
        font: "",
        size: 40.0,
        within: None,
        across: 0.0,
        emphasised: &answer.named.emphasised,
    });
    let sign = Sign::Place(Toward::Down).letter();
    let at = says.find(sign).expect("a sign");

    let [from, to] = shaped.spans(&says, at..at + sign.len_utf8())[0].ends;

    assert!(shaped.runs_left);
    assert_eq!(shaped.caps.len(), 1);
    assert!((to - from - 40.0).abs() < 1.0, "{from} {to}");
    assert!(to < shaped.caps[0].rect.at[0]);
    assert!(
        faces
            .take_what_no_font_writes()
            .iter()
            .all(|unwritten| unwritten.letter != sign)
    );
}
