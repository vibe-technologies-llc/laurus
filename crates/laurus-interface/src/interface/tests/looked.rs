use std::sync::Arc;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};

use super::{SIZE, ink, menus};
use crate::{
    drawn::Corner,
    interface::Interface,
    laid::Rect,
    parts::{Field, Panel, Scrolls, Words},
    speech::{Speech, Tongue, Vocabulary},
};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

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
