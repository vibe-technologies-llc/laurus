use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_scene::{Id, Known, MadeFrom, Registry, Scene, Value};

use super::{LacksAStyle, MOST_STYLES_RESTED_ON, Sees, colour_as_seen};
use crate::{
    interface::Interface,
    laid::Rect,
    parts::{Bar, Button, Panel, Picture, Style, Wears, Words},
};

const SIZE: [u32; 2] = [1920, 1080];
const TWO_THAT_WEAR: &str = r#"laurus = "scene"
version = 1

[entities.plain]
style = {}
panel = { within = 20.0, opacity = 1.0, colour = [0.5, 0.0, 0.0] }
words = { size = 40.0, colour = [0.0, 1.0, 0.0], says = "never shown" }

[entities.box]
style = { rests_on = "plain" }
panel = { stands = "top-left", wide = 300.0, high = 100.0, colour = [0.0, 0.0, 0.5] }

[entities.first]
wears = { style = "box" }
panel = {}

[entities.second]
wears = { style = "box" }
panel = { stands = "bottom-right", wide = 200.0 }
"#;

fn registry() -> Registry {
    Registry::default()
        .with::<Panel>()
        .with::<Words>()
        .with::<Bar>()
        .with::<Picture>()
        .with::<Button>()
        .with::<Style>()
        .with::<Wears>()
}

fn world_of(scene: &str) -> World {
    let registry = registry();
    let mut world = World::new();

    world.init_resource::<Known>();
    Scene::read(scene, &registry)
        .and_then(|scene| scene.spawned(&mut world, &registry))
        .expect("a scene");

    world
}

fn entity(world: &World, id: &str) -> Entity {
    world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn ink(colour: [f32; 3], opacity: f32) -> [f32; 4] {
    let [red, green, blue] = colour;

    [red, green, blue, opacity]
}

fn laid(interface: &mut Interface, world: &mut World, id: &str) -> Option<Rect> {
    interface.lays_out(world, SIZE, &|_| None);
    interface.is_laid_in(entity(world, id))
}

fn colours(interface: &mut Interface) -> Vec<[f32; 4]> {
    interface.draws(&ink);

    let mut colours: Vec<[f32; 4]> = Vec::new();

    for corner in &interface.drawn().corners {
        if !colours.contains(&corner.colour) {
            colours.push(corner.colour);
        }
    }

    colours
}

fn sets(world: &mut World, id: &str, [part, field]: [&str; 2], value: &Value) {
    let part = *registry().part(part).expect("a part");
    let of = entity(world, id);

    part.set(&mut world.entity_mut(of), field, value)
        .expect("it has the part")
        .expect("it is taken");
}

#[test]
fn a_wearer_is_laid_by_its_style_where_it_says_nothing_itself_and_a_style_is_shown_nowhere() {
    let mut world = world_of(TWO_THAT_WEAR);
    let mut interface = Interface::default();

    assert_eq!(
        laid(&mut interface, &mut world, "first"),
        Some(Rect {
            at: [0.0, 0.0],
            size: [300.0, 100.0]
        })
    );
    assert_eq!(
        laid(&mut interface, &mut world, "second"),
        Some(Rect {
            at: [1720.0, 980.0],
            size: [200.0, 100.0]
        })
    );
    assert_eq!(laid(&mut interface, &mut world, "plain"), None);
    assert_eq!(laid(&mut interface, &mut world, "box"), None);
    assert_eq!(colours(&mut interface), [[0.0, 0.0, 0.5, 1.0]]);
    assert!(interface.take_what_is_newly_unworn().is_empty());
}

#[test]
fn a_style_changed_in_one_place_changes_every_wearer_at_once_and_none_of_them_as_written() {
    let mut world = world_of(TWO_THAT_WEAR);
    let mut interface = Interface::default();
    let registry = registry();

    let before = Scene::of(&mut world, &registry);

    laid(&mut interface, &mut world, "first");
    sets(&mut world, "box", ["panel", "high"], &Value::Number(250.0));
    sets(
        &mut world,
        "plain",
        ["panel", "opacity"],
        &Value::Number(0.5),
    );

    for (wearer, size) in [("first", [300.0, 250.0]), ("second", [200.0, 250.0])] {
        let rect = laid(&mut interface, &mut world, wearer).expect("it is laid");
        let id = Id::new(wearer).expect("an id");

        assert_eq!(rect.size, size, "{wearer}");
        assert_eq!(
            Scene::of(&mut world, &registry).entities[&id],
            before.entities[&id]
        );
    }

    assert_eq!(colours(&mut interface), [[0.0, 0.0, 0.5, 0.5]]);
}

#[test]
fn a_wearer_that_says_what_the_engine_has_unsaid_keeps_it_over_its_style() {
    let mut world = world_of(
        r#"laurus = "scene"
version = 1

[entities.loud]
style = {}
panel = { opacity = 1.0, stands = "top-left", colour = [1.0, 0.0, 0.0] }

[entities.quiet]
style = { rests_on = "loud" }
panel = { opacity = 0.0, stands = "middle" }

[entities.first]
wears = { style = "loud" }
panel = { wide = 100.0, high = 100.0, stands = "middle" }

[entities.second]
wears = { style = "quiet" }
panel = { wide = 100.0, high = 100.0 }
"#,
    );
    let mut interface = Interface::default();
    let middle = [910.0, 490.0];

    let first = laid(&mut interface, &mut world, "first").expect("it is laid");
    let second = laid(&mut interface, &mut world, "second").expect("it is laid");

    assert_eq!(first.at, middle);
    assert_eq!(second.at, middle);
    assert_eq!(
        colours(&mut interface),
        [[1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0]]
    );

    sets(
        &mut world,
        "second",
        ["panel", "stands"],
        &Value::Text("top-left".to_owned()),
    );

    assert_eq!(
        laid(&mut interface, &mut world, "second").map(|rect| rect.at),
        Some([0.0; 2])
    );

    sets(
        &mut world,
        "quiet",
        ["panel", "stands"],
        &Value::Text("bottom".to_owned()),
    );
    sets(
        &mut world,
        "second",
        ["panel", "stands"],
        &Value::Text("middle".to_owned()),
    );

    assert_eq!(
        laid(&mut interface, &mut world, "second").map(|rect| rect.at),
        Some(middle)
    );
}

#[test]
fn what_a_wearer_is_and_not_how_it_looks_is_never_taken_from_a_style() {
    let mut world = world_of(
        r#"laurus = "scene"
version = 1

[entities.look]
style = {}
panel = { shown = false, rank = 9 }
words = { says = "from the style", size = 50.0 }
button = { tells = "from the style" }
bar = { share = 0.25, thick = 30.0 }

[entities.wearer]
wears = { style = "look" }
words = {}
"#,
    );
    let mut interface = Interface::default();

    let rect = laid(&mut interface, &mut world, "wearer").expect("it is laid");

    assert_eq!(rect.size, [0.0; 2]);
    assert!(!interface.takes_the_keys());
}

#[test]
fn a_style_that_is_missing_or_none_or_rests_on_itself_is_said_once_and_its_wearer_shown_as_written()
{
    let mut world = world_of(
        r#"laurus = "scene"
version = 1

[entities.one]
style = { rests_on = "other" }
panel = { wide = 70.0 }

[entities.other]
style = { rests_on = "one" }
panel = { high = 80.0 }

[entities.panel]
panel = { wide = 10.0, high = 10.0 }

[entities.lost]
wears = { style = "nowhere" }
panel = { wide = 30.0, high = 30.0 }

[entities.wrong]
wears = { style = "panel" }
panel = { high = 40.0 }

[entities.round]
wears = { style = "one" }
panel = {}

[entities.unsaid]
wears = {}
panel = { wide = 5.0, high = 5.0 }
"#,
    );
    let mut interface = Interface::default();

    for (wearer, size) in [
        ("lost", [30.0, 30.0]),
        ("wrong", [0.0, 40.0]),
        ("round", [70.0, 80.0]),
        ("unsaid", [5.0, 5.0]),
    ] {
        let rect = laid(&mut interface, &mut world, wearer).expect("it is laid");

        assert_eq!(rect.size, size, "{wearer}");
    }

    let mut said: Vec<_> = interface
        .take_what_is_newly_unworn()
        .into_iter()
        .map(|unworn| (unworn.wearer.to_string(), unworn.lacks))
        .collect();

    said.sort_by(|(one, _), (other, _)| one.cmp(other));

    assert_eq!(
        said,
        [
            ("lost".to_owned(), LacksAStyle::NothingThere),
            ("round".to_owned(), LacksAStyle::RestsOnItself),
            ("wrong".to_owned(), LacksAStyle::NoStyle),
        ]
    );

    laid(&mut interface, &mut world, "lost");

    assert!(interface.take_what_is_newly_unworn().is_empty());
}

fn copied(world: &mut World, number: usize) -> Entity {
    let named = |id: String| Id::new(&id).expect("an id");
    let wears = |style: &str| Wears {
        style: style.to_owned(),
    };

    let top = world
        .spawn((
            named(format!("brought-{number}")),
            MadeFrom("struck.toml".to_owned()),
            Panel::default(),
            wears("nowhere"),
        ))
        .id();

    world.spawn((
        named(format!("brought-{number}/number")),
        ChildOf(top),
        Panel::default(),
        wears("nowhere"),
    ));

    top
}

#[test]
fn a_style_every_copy_of_a_prefab_lacks_is_said_once_until_one_has_it_and_lacks_it_again() {
    let mut world = world_of("laurus = \"scene\"\nversion = 1\n");
    let mut interface = Interface::default();

    let mut said = |world: &mut World| -> Vec<String> {
        interface.lays_out(world, SIZE, &|_| None);
        interface
            .take_what_is_newly_unworn()
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    let both = [
        "every copy of `struck.toml` wears `nowhere`, which is not there",
        "number in every copy of `struck.toml` wears `nowhere`, which is not there",
    ];

    let first = copied(&mut world, 1);
    let at_first = said(&mut world);

    copied(&mut world, 2);

    let of_another = said(&mut world);

    assert_eq!(at_first, both);
    assert_eq!(of_another, [""; 0]);

    world.despawn(first);

    for number in 3..9 {
        let top = copied(&mut world, number);
        let of_one_more = said(&mut world);

        world.despawn(top);

        let of_none = said(&mut world);

        assert_eq!([of_one_more, of_none], [const { Vec::<String>::new() }; 2]);
    }

    let style = world
        .spawn((Id::new("nowhere").expect("an id"), Style::default()))
        .id();
    let once_there = said(&mut world);

    world.despawn(style);

    let once_gone = said(&mut world);

    assert_eq!(once_there, [""; 0]);
    assert_eq!(once_gone, both);
}

#[test]
fn a_wearer_that_says_nothing_is_not_as_wide_as_its_style_says() {
    let mut world = world_of(
        r#"laurus = "scene"
version = 1

[entities.wide]
style = {}
panel = { wide = 300.0, high = 100.0 }

[entities.only-high]
style = { rests_on = "wide" }
panel = { wide = { nothing = true } }

[entities.as-wide]
wears = { style = "wide" }
panel = {}

[entities.as-it-holds]
wears = { style = "wide" }
panel = { wide = { nothing = true } }

[entities.by-another]
wears = { style = "only-high" }
panel = {}
"#,
    );
    let mut interface = Interface::default();

    for (wearer, size) in [
        ("as-wide", [300.0, 100.0]),
        ("as-it-holds", [0.0, 100.0]),
        ("by-another", [0.0, 100.0]),
    ] {
        let rect = laid(&mut interface, &mut world, wearer).expect("it is laid");

        assert_eq!(rect.size, size, "{wearer}");
    }

    sets(&mut world, "as-wide", ["panel", "wide"], &Value::Nothing);

    let rect = laid(&mut interface, &mut world, "as-wide").expect("it is laid");
    let written = Scene::of(&mut world, &registry()).written(&registry());

    assert_eq!(rect.size, [0.0, 100.0]);
    assert_eq!(
        written
            .matches("panel = { wide = { nothing = true } }")
            .count(),
        3
    );
}

#[test]
fn styles_rest_on_so_many_others_and_no_more() {
    let deep = MOST_STYLES_RESTED_ON + 3;

    let styles: String = (0..deep)
        .map(|at| {
            format!(
                "[entities.style-{at}]\nstyle.rests_on = \"style-{}\"\n",
                at + 1
            )
        })
        .collect();
    let mut world = world_of(&format!(
        "laurus = \"scene\"\nversion = 1\n{styles}\n[entities.wearer]\nwears.style = \"style-0\"\npanel = {{ wide = 5.0 }}\n"
    ));
    let mut interface = Interface::default();

    let rect = laid(&mut interface, &mut world, "wearer").expect("it is laid");
    let said = interface.take_what_is_newly_unworn();

    assert_eq!(rect.size, [5.0, 0.0]);
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].lacks, LacksAStyle::RestsOnTooMany);
}

#[test]
fn a_style_is_looked_for_beside_its_wearer_first_and_then_outward() {
    let mut world = world_of(TWO_THAT_WEAR);
    let mut interface = Interface::default();

    let spawned = |world: &mut World, id: &str, wide: f32| {
        world
            .spawn((
                Id::new(id).expect("an id"),
                Panel {
                    wide: Some(wide),
                    ..Panel::default()
                },
            ))
            .id()
    };

    let nearer = spawned(&mut world, "hut/box", 77.0);
    let wearer = world
        .spawn((
            Id::new("hut/sign").expect("an id"),
            Panel::default(),
            Wears {
                style: "box".to_owned(),
            },
        ))
        .id();

    world.entity_mut(nearer).insert(Style::default());

    assert_eq!(
        laid(&mut interface, &mut world, "hut/sign").map(|rect| rect.size[0]),
        Some(77.0)
    );

    world.despawn(nearer);

    assert_eq!(
        laid(&mut interface, &mut world, "hut/sign").map(|rect| rect.size[0]),
        Some(300.0)
    );
    assert!(
        world
            .get::<Panel>(wearer)
            .is_some_and(|panel| panel.wide.is_none())
    );
}

#[test]
fn a_style_says_by_another_what_it_means_to_whoever_sees_colours_otherwise() {
    let mut world = world_of(
        r#"laurus = "scene"
version = 1

[entities.danger]
style = { otherwise = "danger-otherwise" }
panel = { wide = 40.0, high = 20.0, opacity = 1.0, colour = [1.0, 0.0, 0.0] }

[entities.danger-otherwise]
style = {}
panel = { wide = 90.0, colour = [0.0, 0.0, 1.0] }

[entities.great-danger]
style = { rests_on = "danger", otherwise = "nowhere" }
panel = { high = 60.0 }

[entities.sign]
wears.style = "danger"
panel = {}

[entities.great-sign]
wears.style = "great-danger"
panel = { stands = "bottom" }
"#,
    );
    let mut interface = Interface::default();
    let red = ink([1.0, 0.0, 0.0], 1.0);
    let blue = ink([0.0, 0.0, 1.0], 1.0);

    let sizes = |interface: &mut Interface, world: &mut World| {
        ["sign", "great-sign"].map(|id| laid(interface, world, id).expect("it is laid").size)
    };

    assert_eq!(
        sizes(&mut interface, &mut world),
        [[40.0, 20.0], [40.0, 60.0]]
    );
    assert_eq!(colours(&mut interface), [red]);
    assert!(interface.take_what_is_newly_unworn().is_empty());

    interface.is_seen(Sees::Otherwise);

    assert_eq!(
        sizes(&mut interface, &mut world),
        [[90.0, 20.0], [90.0, 60.0]]
    );
    assert_eq!(colours(&mut interface), [blue]);
    assert_eq!(interface.take_what_is_newly_unworn().len(), 1);

    let seen = |id: &str, part, sees| colour_as_seen(&world, entity(&world, id), part, sees);

    for id in ["danger", "sign", "great-danger", "great-sign"] {
        assert_eq!(
            seen(id, "panel", Sees::AsItIsMade),
            Some([1.0, 0.0, 0.0]),
            "{id}"
        );
        assert_eq!(
            seen(id, "panel", Sees::Otherwise),
            Some([0.0, 0.0, 1.0]),
            "{id}"
        );
    }

    assert_eq!(seen("danger", "words", Sees::Otherwise), None);
}

#[test]
fn a_style_fills_the_room_across_the_columns_and_the_sheet_a_wearer_leaves_unsaid() {
    let world = world_of(
        r#"laurus = "scene"
version = 1

[entities.look]
style = {}
panel = { holds = "grid", columns = 3, within_across = 30.0 }
picture = { columns = 4, rows = 2, turned = 90.0 }

[entities.shelf]
wears = { style = "look" }
panel = {}
picture = { file = "sheet.png", frame = 3 }
"#,
    );

    let shelf = entity(&world, "shelf");
    let (worn, _) = super::Worn::by(&world, shelf, Sees::default());

    let panel = worn.over(world.get::<Panel>(shelf).expect("a panel"));
    let picture = worn.over(world.get::<Picture>(shelf).expect("a picture"));

    assert_eq!(
        (panel.holds.as_str(), panel.columns, panel.within_across),
        ("grid", 3, Some(30.0))
    );
    assert_eq!(
        (picture.columns, picture.rows, picture.turned, picture.frame),
        (4, 2, 90.0, 3)
    );
}
