use std::sync::Arc;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};

use super::{SIZE, ink, menus};
use crate::{
    drawn::Corner,
    emphasis::UNEMPHASISED,
    faces::{Faces, Line},
    interface::Interface,
    laid::Rect,
    parts::{Field, Panel, Scrolls, Words},
    signs::{Sign, Toward},
    speech::{
        Speech, Tongue, Vocabulary,
        keys::{Around, Keys, Shows},
    },
};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const ARABIC: &str = "arabic.ttf";
const HEBREW: &str = "hebrew.ttf";
const FEW_ARABIC: &[u8] = include_bytes!("../../speech/fonts/few-arabic.ttf");
const FEW_HEBREW: &[u8] = include_bytes!("../../speech/fonts/few-hebrew.ttf");

fn a_box() -> Panel {
    Panel {
        wide: Some(300.0),
        high: Some(100.0),
        stands: "middle".to_owned(),
        ..Panel::default()
    }
}

fn corners(world: &mut World, interface: &mut Interface) -> Vec<Corner> {
    interface.lays_out(world, SIZE, &|_| None);
    interface.draws(&ink);

    interface.drawn().corners.clone()
}

fn of_colour(corners: &[Corner], colour: [f32; 4]) -> Vec<&Corner> {
    corners
        .iter()
        .filter(|corner| corner.colour == colour)
        .collect()
}

fn bounds(corners: &[&Corner]) -> Rect {
    let along = |axis: usize| {
        corners
            .iter()
            .fold([f32::MAX, f32::MIN], |[least, most], corner| {
                [least.min(corner.at[axis]), most.max(corner.at[axis])]
            })
    };
    let [[left, right], [top, bottom]] = [along(0), along(1)];

    Rect {
        at: [left, top],
        size: [right - left, bottom - top],
    }
}

fn read_aloud(world: &mut World, interface: &mut Interface) -> Vec<String> {
    interface.lays_out(world, SIZE, &|_| None);

    interface
        .reads(world, "A game".to_owned())
        .parts
        .into_iter()
        .map(|part| part.name)
        .collect()
}

fn marked(says: &str) -> Words {
    Words {
        says: says.to_owned(),
        marked: true,
        colours: "warn = [1, 0, 0]".to_owned(),
        ..Words::default()
    }
}

fn says_of(words: Words) -> (World, Interface, Entity) {
    let mut world = World::new();

    let of = world.spawn((Panel::default(), words)).id();

    (world, Interface::default(), of)
}

fn speaking(table: &str, language: Option<&'static str>) -> Speech {
    let words = Vocabulary::read(&format!("laurus = \"words\"\nversion = 1\n{table}"));
    let tongue = Tongue {
        language: "en",
        of_the_game: vec![Arc::new(words.expect("words"))],
        of_the_engine: None,
    };

    Speech::of(vec![tongue], None, [].into()).speaking(language)
}

#[test]
fn words_that_are_marked_are_coloured_and_read_without_their_marks() {
    let (mut world, mut interface, _) = says_of(marked("keep <c warn>out</c> << here"));

    let drawn = corners(&mut world, &mut interface);
    let told = read_aloud(&mut world, &mut interface);

    assert!(!of_colour(&drawn, RED).is_empty());
    assert_eq!(told, ["keep out < here"]);
}

#[test]
fn words_that_are_not_marked_are_shown_with_every_sign_they_hold() {
    let words = Words {
        marked: false,
        ..marked("keep <c warn>out</c>")
    };
    let (mut world, mut interface, _) = says_of(words);

    let drawn = corners(&mut world, &mut interface);
    let told = read_aloud(&mut world, &mut interface);

    assert!(of_colour(&drawn, RED).is_empty());
    assert_eq!(told, ["keep <c warn>out</c>"]);
}

#[test]
fn an_underline_is_drawn_under_what_is_marked_and_in_its_colour() {
    let plain = says_of(marked("<c warn>out</c>"));
    let underlined = says_of(marked("<c warn><u>out</u></c>"));

    let [plain, underlined] = [plain, underlined].map(|(mut world, mut interface, _)| {
        of_colour(&corners(&mut world, &mut interface), RED).len()
    });

    assert_eq!(underlined, plain + 4);
}

#[test]
fn what_is_put_into_words_is_never_read_as_marks() {
    let words = Words {
        key: "hello".to_owned(),
        given: "who = \"<c warn>Ada</c>\"".to_owned(),
        ..marked("")
    };
    let (mut world, mut interface, _) = says_of(words);

    world.insert_resource(speaking("hello = \"<b>Hi</b> {who}\"", None));

    let drawn = corners(&mut world, &mut interface);
    let told = read_aloud(&mut world, &mut interface);

    assert!(of_colour(&drawn, RED).is_empty());
    assert_eq!(told, ["Hi <c warn>Ada</c>"]);
}

#[test]
fn a_line_of_a_table_is_marked_as_well_and_the_made_up_language_keeps_its_marks() {
    for language in [None, Some("en-XA")] {
        let words = Words {
            key: "stop".to_owned(),
            ..marked("")
        };
        let (mut world, mut interface, _) = says_of(words);

        world.insert_resource(speaking("stop = \"<c warn>Stop</c> here\"", language));

        let drawn = corners(&mut world, &mut interface);
        let told = read_aloud(&mut world, &mut interface);

        assert!(!of_colour(&drawn, RED).is_empty(), "{language:?}");
        assert!(!told[0].contains('<'), "{told:?}");
    }
}

#[test]
fn what_one_types_is_never_read_as_marks() {
    let mut world = World::new();
    let mut interface = Interface::default();

    world.spawn((a_box(), marked("<c warn>Ada</c>"), Field::default()));

    let drawn = corners(&mut world, &mut interface);

    assert!(of_colour(&drawn, RED).is_empty());
}

#[test]
fn an_edge_lies_within_its_box_on_whole_pixels_and_is_never_thinner_than_one() {
    for edge in [0.01, 8.0] {
        let mut world = World::new();
        let mut interface = Interface::default();

        let of = world
            .spawn(Panel {
                edge,
                edge_colour: [1.0, 0.0, 0.0],
                round: 12.0,
                ..a_box()
            })
            .id();

        let drawn = corners(&mut world, &mut interface);
        let edged = of_colour(&drawn, RED);
        let meant = interface.is_laid_in(of).expect("a panel");

        assert_eq!(bounds(&edged), meant);
        assert!(
            edged
                .iter()
                .all(|corner| corner.at.map(f32::fract) == [0.0; 2])
        );
    }
}

#[test]
fn a_panel_with_no_edge_and_no_shadow_is_drawn_as_one_that_never_heard_of_them() {
    let filled = Panel {
        opacity: 0.8,
        round: 6.0,
        ..a_box()
    };
    let said_and_not_shown = Panel {
        edge_colour: [1.0, 0.0, 0.0],
        shadow_colour: [0.0, 1.0, 0.0],
        shadow_across: 10.0,
        ..filled.clone()
    };

    let [plain, other] = [filled, said_and_not_shown].map(|panel| {
        let mut world = World::new();

        world.spawn(panel);

        corners(&mut world, &mut Interface::default())
    });

    assert_eq!(plain, other);
}

fn casting(across: f32) -> Panel {
    Panel {
        opacity: 1.0,
        colour: [0.0, 1.0, 0.0],
        shadow: 10.0,
        shadow_across: across,
        shadow_colour: [1.0, 0.0, 0.0],
        shadow_opacity: 1.0,
        ..a_box()
    }
}

#[test]
fn a_shadow_is_drawn_under_its_panel_reaching_past_it_and_nothing_of_it_is_pressed() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let of = world.spawn(casting(40.0)).id();

    let drawn = corners(&mut world, &mut interface);
    let [shadow, fill] = [RED, GREEN].map(|colour| {
        drawn
            .iter()
            .position(|corner| corner.colour == colour)
            .expect("drawn")
    });
    let cast = bounds(&of_colour(&drawn, RED));
    let lies = interface.is_laid_in(of).expect("a panel");
    let beside = [lies.at[0] + lies.size[0] + 20.0, lies.at[1] + 50.0];

    assert!(shadow < fill);
    assert!(cast.at[0] + cast.size[0] > lies.at[0] + lies.size[0] + 40.0);
    assert_eq!(interface.lies_at(beside).len(), 0);
}

#[test]
fn the_shadow_of_what_stands_in_a_list_is_cut_where_the_list_is() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let list = world
        .spawn((
            Panel {
                wide: Some(320.0),
                high: Some(110.0),
                ..Panel::default()
            },
            Scrolls::default(),
        ))
        .id();

    world.spawn((
        Panel {
            shadow: 60.0,
            ..casting(0.0)
        },
        ChildOf(list),
    ));

    let drawn = corners(&mut world, &mut interface);
    let cast = bounds(&of_colour(&drawn, RED));
    let cut = interface.is_laid_in(list).expect("a panel");

    assert!(cast.at[1] >= cut.at[1].floor());
    assert!(cast.at[1] + cast.size[1] <= (cut.at[1] + cut.size[1]).ceil());
}

#[test]
fn a_shadow_falls_the_same_way_in_a_language_written_from_right_to_left() {
    let [left_to_right, right_to_left] = [None, Some("ar-XB")].map(|language| {
        let mut world = World::new();
        let mut interface = Interface::default();

        let of = world.spawn(casting(30.0)).id();

        world.insert_resource(speaking("a = \"a\"", language));

        let drawn = corners(&mut world, &mut interface);
        let lies = interface.is_laid_in(of).expect("a panel");

        bounds(&of_colour(&drawn, RED)).at[0] - lies.at[0]
    });

    assert_eq!(left_to_right, right_to_left);
}

#[test]
fn a_style_says_edges_and_shadows_as_it_says_colours() {
    let (mut world, mut interface) = menus::shown(
        r#"laurus = "scene"
version = 1

[entities.framed]
style = {}
panel = { edge = 4.0, edge_colour = [1.0, 0.0, 0.0], shadow = 8.0, shadow_colour = [0.0, 1.0, 0.0], shadow_opacity = 1.0 }

[entities.sheet]
panel = { wide = 300.0, high = 100.0 }
wears.style = "framed"
"#,
    );

    let drawn = corners(&mut world, &mut interface);

    assert!(!of_colour(&drawn, RED).is_empty());
    assert!(!of_colour(&drawn, GREEN).is_empty());
}

fn with_right_to_left_fonts() -> Interface {
    let mut interface = Interface::default();

    assert!(interface.give_font(ARABIC, FEW_ARABIC.to_vec()));
    assert!(interface.give_font(HEBREW, FEW_HEBREW.to_vec()));

    interface
}

fn right_to_left_speech() -> Speech {
    let words = Vocabulary::read("laurus = \"words\"\nversion = 1\na = \"a\"").expect("words");
    let tongue = Tongue {
        language: "en",
        of_the_game: vec![Arc::new(words)],
        of_the_engine: None,
    };

    Speech::of(
        vec![tongue],
        None,
        [
            ("arabic".to_owned(), ARABIC.to_owned()),
            ("hebrew".to_owned(), HEBREW.to_owned()),
        ]
        .into(),
    )
}

fn span_of(plain: &str, word: &str) -> [f32; 2] {
    let mut faces = Faces::default();

    faces.give(ARABIC, FEW_ARABIC.to_vec());
    faces.give(HEBREW, FEW_HEBREW.to_vec());
    faces.follow_the_fonts_of(right_to_left_speech().fonts());

    let shaped = faces.shaped(&Line {
        says: plain,
        font: "",
        size: 24.0,
        within: None,
        across: 0.0,
        emphasised: &UNEMPHASISED,
    });
    let at = plain.find(word).expect("word in line");

    match shaped.spans(plain, at..at + word.len())[..] {
        [span] => span.ends,
        ref spans => panic!("{word} lies in {spans:?}"),
    }
}

#[test]
fn marked_words_written_from_right_to_left_and_mixed_with_latin_keep_their_place_and_underline() {
    let cases = [
        ("لديك <c warn><u>عملة</u></c> لعب", "لديك عملة لعب", "عملة"),
        (
            "הדלת <c warn><u>Exit</u></c> 7 פתוחה",
            "הדלת Exit 7 פתוחה",
            "Exit",
        ),
        (
            "הדלת Exit 7 <c warn><u>פתוחה</u></c>",
            "הדלת Exit 7 פתוחה",
            "פתוחה",
        ),
    ];

    for (says, plain, word) in cases {
        let mut world = World::new();
        let mut interface = with_right_to_left_fonts();

        world.insert_resource(right_to_left_speech());

        let of = world
            .spawn((
                Panel::default(),
                Words {
                    wraps: false,
                    ..marked(says)
                },
            ))
            .id();

        let drawn = corners(&mut world, &mut interface);
        let lies = interface.is_laid_in(of).expect("a panel");
        let red = of_colour(&drawn, RED);
        let [expected_left, expected_right] = span_of(plain, word).map(|at| lies.at[0] + at);

        assert!(red.len() > 4, "{says}");

        let underline = bounds(&red[..4]);
        let letters = bounds(&red[4..]);

        assert!(
            (underline.at[0] - expected_left).abs() <= 2.0,
            "{says}: {underline:?} vs {expected_left}..{expected_right}"
        );
        assert!(
            (underline.at[0] + underline.size[0] - expected_right).abs() <= 2.0,
            "{says}: {underline:?} vs {expected_left}..{expected_right}"
        );
        assert!(
            underline.size[0] <= expected_right - expected_left + 2.0,
            "{says}: {underline:?}"
        );
        assert!(
            underline.at[1] > letters.at[1],
            "{says}: {underline:?} {letters:?}"
        );
        assert!(
            (letters.at[0] - expected_left).abs() <= 4.0,
            "{says}: {letters:?} vs {expected_left}..{expected_right}"
        );
        assert_eq!(read_aloud(&mut world, &mut interface), [plain]);
    }
}

fn key_pictures(_: &World, action: &str) -> Option<Vec<Shows>> {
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

fn drawn_with_keys(says: &str) -> (Vec<Corner>, Vec<String>) {
    let mut world = World::new();
    let mut interface = Interface::default();

    world.insert_resource(Keys(key_pictures));
    world.spawn((
        Panel::default(),
        Words {
            wraps: false,
            ..marked(says)
        },
    ));

    let drawn = corners(&mut world, &mut interface);
    let told = read_aloud(&mut world, &mut interface);

    (drawn, told)
}

#[test]
fn a_keys_picture_within_or_beside_marks_keeps_its_place_and_is_not_cut_by_an_underline() {
    let (plain_cap, _) = drawn_with_keys("Press {open} now");
    let (marked_cap, told_cap) = drawn_with_keys("<c warn><u>Press {open} now</u></c>");
    let (beside_cap, told_beside) =
        drawn_with_keys("<c warn><u>Press</u></c> {open} <c warn><u>now</u></c>");

    let cap_of = |drawn: &[Corner]| {
        let cap: Vec<&Corner> = drawn
            .iter()
            .filter(|corner| corner.colour[3] > 0.0 && corner.colour[3] < 0.5)
            .collect();

        assert!(!cap.is_empty());

        bounds(&cap)
    };
    let expected_cap = cap_of(&plain_cap);

    assert_eq!(cap_of(&marked_cap), expected_cap);
    assert_eq!(cap_of(&beside_cap), expected_cap);
    assert_eq!(told_cap, ["Press Left Shift now"]);
    assert_eq!(told_beside, ["Press Left Shift now"]);

    for (says, drawn) in [("within", &marked_cap), ("beside", &beside_cap)] {
        let red = of_colour(drawn, RED);

        assert!(red.len() > 8, "{says}");

        let [first, second] = [bounds(&red[..4]), bounds(&red[4..8])];

        assert!(
            first.at[0] + first.size[0] <= expected_cap.at[0] + 1.0,
            "{says}: {first:?} vs {expected_cap:?}"
        );
        assert!(
            second.at[0] >= expected_cap.at[0] + expected_cap.size[0] - 1.0,
            "{says}: {second:?} vs {expected_cap:?}"
        );
    }

    let (marked_sign, told_sign) = drawn_with_keys("<c warn><u>Press {knock} now</u></c>");
    let (beside_sign, _) =
        drawn_with_keys("<c warn><u>Press</u></c> {knock} <c warn><u>now</u></c>");

    assert_eq!(told_sign, ["Press Pad South now"]);
    assert!(!of_colour(&marked_sign, RED).is_empty());
    assert!(!of_colour(&beside_sign, RED).is_empty());
}

#[test]
fn marked_words_cut_short_by_a_panel_leave_no_colour_or_underline_past_the_end() {
    for says in [
        "<c warn><u>Keep</u></c> long middle words <c other><u>gone</u></c>",
        "<c warn><u>Keep straddling past the edge</u></c> <c other><u>gone</u></c>",
    ] {
        let mut world = World::new();
        let mut interface = Interface::default();

        let list = world
            .spawn((
                Panel {
                    wide: Some(120.0),
                    high: Some(60.0),
                    ..Panel::default()
                },
                Scrolls::default(),
            ))
            .id();

        world.spawn((
            Panel::default(),
            Words {
                wraps: false,
                colours: "warn = [1, 0, 0]\nother = [0, 1, 0]".to_owned(),
                ..marked(says)
            },
            ChildOf(list),
        ));

        let drawn = corners(&mut world, &mut interface);
        let cut = interface.is_laid_in(list).expect("a panel");
        let red = of_colour(&drawn, RED);

        assert!(red.len() > 4, "{says}");
        assert!(of_colour(&drawn, GREEN).is_empty(), "{says}");

        let red_bounds = bounds(&red);

        assert!(
            red_bounds.at[0] >= cut.at[0] - 1.0,
            "{says}: {red_bounds:?}"
        );
        assert!(
            red_bounds.at[0] + red_bounds.size[0] <= cut.at[0] + cut.size[0] + 1.0,
            "{says}: {red_bounds:?} vs {cut:?}"
        );
    }
}
