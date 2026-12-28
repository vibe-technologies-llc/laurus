use bevy_ecs::world::World;
use toml::Table;

use super::{Scene, Written};
use crate::{
    clips::Clips,
    error::Error,
    id::{Id, Known},
    part::{Part, Wrong},
    parts::{
        FACES_NOTHING, Flat, Flipbook, Fog, Grain, Lamp, Model, Place, Shines, Sky, Spot, Sprite,
        Static, Terrain, Tilemap, View,
    },
    registry::Registry,
    tiles::Tiles,
    value::{Kind, Refused, Value},
};

const WHOLE: &str = r#"
    laurus = "scene"
    version = 1

    [sky]
    sun_height = 30
    lux = 100000

    [fog]
    visibility = 300
    thins_over = 20

    [entities.street]
    model = { file = "a/b.gltf", nits = 200 }

    [entities.lantern]
    name = "The lantern"
    parent = "street"
    place = { at = [1, 2, 3], pitch = -90 }
    lamp = { lumens = 900 }
    spot = { inner = 10, outer = 30 }
    swing = { by = "the wind", times = [1, 2] }

    [entities.front]
    place = { at = [0, 1.7, 5] }
    view = { stops = 12 }
"#;

crate::part! {
    "door" => Door says "A door, for the tests of what a part is." {
        width: f32 = 0.9, Kind::number(0.1, 10.0, "m"), "How wide it is, in metres.";
        hung: String = "left".to_owned(), Kind::OneOf(&["left", "right"]), "Which side its hinges are on.";
        open: bool = false, Kind::Flag, "Whether it is open.";
    },
    steps: &[
        |mut table| {
            if let Some(wide) = table.remove("wide") {
                table.insert("width".to_owned(), wide);
            }

            table
        },
        |mut table| {
            if table.remove("flipped").and_then(|flipped| flipped.as_bool()) == Some(true) {
                table.insert("hung".to_owned(), "right".into());
            }

            table
        },
    ]
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn with_doors() -> Registry {
    let mut registry = Registry::default();

    registry.register::<Door>().expect("a part of its own");

    registry
}

#[test]
fn a_scene_is_read_and_what_it_leaves_out_is_filled_in() {
    let scene = Scene::read(WHOLE, &Registry::default()).expect("a scene");

    let street = &scene.entities[&id("street")];
    let lantern = &scene.entities[&id("lantern")];
    let model: Model = street.part().expect("a model");
    let lamp: Lamp = lantern.part().expect("a lamp");
    let fog: Fog = scene.part().expect("fog");

    assert_eq!(model.file, "a/b.gltf");
    assert_eq!(model.lamps.to_bits(), 1.0_f32.to_bits());
    assert_eq!(lamp.kelvin.to_bits(), 2700.0_f32.to_bits());
    assert_eq!(lantern.name.as_deref(), Some("The lantern"));
    assert_eq!(lantern.parent, Some(id("street")));
    assert_eq!(lantern.part::<View>(), None);
    assert_eq!(
        fog,
        Fog {
            visibility: 300.0,
            thins_over: 20.0,
            ..Fog::default()
        }
    );
}

#[test]
fn what_is_wrong_with_a_scene_is_said() {
    let wrong = |from: &str, to: &str| {
        assert!(WHOLE.contains(from), "{from}");

        Scene::read(&WHOLE.replace(from, to), &Registry::default()).err()
    };

    assert!(matches!(
        wrong("[sky]", "[sky"),
        Some(Error::NotText { .. })
    ));
    assert!(matches!(
        wrong("\"scene\"", "\"project\""),
        Some(Error::NotOfItsKind { kind: "scene" })
    ));
    assert!(matches!(
        wrong("version = 1", "version = 0"),
        Some(Error::NotOfItsKind { kind: "scene" })
    ));
    assert!(matches!(
        wrong("version = 1", "version = 2"),
        Some(Error::FromTheFuture {
            kind: "scene",
            held: 2,
            known: 1,
        })
    ));
    assert!(matches!(
        wrong("entities.front", "entities.Front"),
        Some(Error::NotAnId { .. })
    ));
    assert!(matches!(
        wrong("\"The lantern\"", "3"),
        Some(Error::NotAnEntity { .. })
    ));
    assert!(matches!(
        wrong("{ stops = 12 }", "12"),
        Some(Error::NotAPart { .. })
    ));
    assert!(matches!(
        wrong("parent = \"street\"", "parent = \"road\""),
        Some(Error::NoSuchParent { .. })
    ));
    assert!(matches!(
        wrong("parent = \"street\"", "parent = \"lantern\""),
        Some(Error::TooDeep { .. })
    ));
    assert!(matches!(
        wrong("lumens", "lumans"),
        Some(Error::Wrong {
            source: Wrong::NoSuchField { .. },
            ..
        })
    ));

    for (from, to, refusal) in [
        ("stops = 12", "stops = nan", Refused::OutOfRange),
        ("lux = 100000", "lux = -1", Refused::OutOfRange),
        ("at = [1, 2, 3]", "at = [inf, 2, 3]", Refused::OutOfRange),
        ("at = [1, 2, 3]", "at = [1, 2]", Refused::OfAnotherKind),
        ("visibility = 300", "visibility = 0", Refused::OutOfRange),
        ("thins_over = 20", "forward = 1", Refused::OutOfRange),
        ("inner = 10", "inner = \"10\"", Refused::OfAnotherKind),
    ] {
        assert!(
            matches!(
                wrong(from, to),
                Some(Error::Wrong {
                    source: Wrong::Field { refused, .. },
                    ..
                }) if refused == refusal
            ),
            "{to}"
        );
    }
}

#[test]
fn a_scene_goes_through_a_world_and_back_to_the_same_text() {
    let registry = Registry::default();
    let scene = Scene::read(WHOLE, &registry).expect("a scene");
    let mut world = World::new();

    world.init_resource::<Known>();
    scene.spawned(&mut world, &registry).expect("entities");

    let back = Scene::of(&mut world, &registry);
    let written = back.written(&registry);
    let again = Scene::read(&written, &registry).expect("a scene");

    assert_eq!(again.written(&registry), written);
    assert_eq!(again, back);
    assert_eq!(back.entities[&id("lantern")].parent, Some(id("street")));
    assert_eq!(
        back.entities[&id("front")].part::<View>(),
        scene.entities[&id("front")].part::<View>()
    );
    assert!(!written.contains("kelvin"), "{written}");
}

#[test]
fn grain_goes_through_a_world_and_back_and_a_scene_without_it_is_written_as_it_was() {
    let registry = Registry::default();
    let plain = "laurus = \"scene\"\nversion = 1\n\n[entities.lamp]\n";
    let grained = plain.replace("\n\n[entities", "\n\n[grain]\nstrength = 1.0\n\n[entities");

    for text in [plain, &grained] {
        let scene = Scene::read(text, &registry).expect("a scene");
        let mut world = World::new();

        world.init_resource::<Known>();
        scene.spawned(&mut world, &registry).expect("a world");

        assert_eq!(scene.written(&registry), text);
        assert_eq!(Scene::of(&mut world, &registry), scene);
    }

    let grain: Option<Grain> = Scene::read(&grained, &registry).expect("a scene").part();

    assert_eq!(grain, Some(Grain { strength: 1.0 }));
}

#[test]
fn a_lamp_from_before_it_threw_anything_is_written_as_it_was_and_one_that_does_goes_through() {
    let registry = Registry::default();
    let plain = "laurus = \"scene\"\nversion = 1\n\n[entities.lantern]\nlamp = { kelvin = 3200.0, lumens = 900.0 }\nspot = { inner = 12.0, outer = 30.0 }\n";
    let throwing = "laurus = \"scene\"\nversion = 1\n\n[entities.lantern]\nlamp = { lumens = 900.0, profile = \"downlight.ies\" }\nspot = { outer = 30.0, picture = \"leaves.png\" }\n";
    let thrown_in = |scene: &Scene| {
        let lantern = &scene.entities[&id("lantern")];

        [
            lantern.part::<Lamp>().expect("a lamp").profile,
            lantern.part::<Spot>().expect("a spot").picture,
        ]
    };

    for (text, throws) in [
        (plain, ["", ""]),
        (throwing, ["downlight.ies", "leaves.png"]),
    ] {
        let scene = Scene::read(text, &registry).expect("a scene");
        let mut world = World::new();

        world.init_resource::<Known>();
        scene.spawned(&mut world, &registry).expect("a world");

        assert_eq!(scene.written(&registry), text);
        assert_eq!(Scene::of(&mut world, &registry), scene);
        assert_eq!(thrown_in(&scene), throws);
    }
}

#[test]
fn a_view_from_before_it_could_be_graded_is_written_as_it_was_and_one_that_is_goes_through() {
    let registry = Registry::default();
    let plain = "laurus = \"scene\"\nversion = 1\n\n[entities.front]\nview = { field = 40.0, stops = 9.5 }\n";
    let graded = "laurus = \"scene\"\nversion = 1\n\n[entities.front]\nview = { contrast = 1.2, gain = [1.1, 1.0, 0.9], lift = [0.02, 0.0, -0.02], table = \"dusk.cube\", table_expects = \"acescct\", vignette = 0.3, warmth = -0.25 }\n";

    for text in [plain, graded] {
        let scene = Scene::read(text, &registry).expect("a scene");
        let mut world = World::new();

        world.init_resource::<Known>();
        scene.spawned(&mut world, &registry).expect("a world");

        assert_eq!(scene.written(&registry), text);
        assert_eq!(Scene::of(&mut world, &registry), scene);
    }

    for word in [
        "acescct", "logc3", "slog3", "vlog", "logc4", "log3g10", "davinci",
    ] {
        let text = graded.replace("acescct", word);
        let scene = Scene::read(&text, &registry).expect(word);

        assert_eq!(scene.written(&registry), text);
    }

    assert!(
        Scene::read(
            &plain.replace("field = 40.0", "table_expects = \"srgb\""),
            &registry
        )
        .is_ok()
    );

    for refused in [
        "lift = [0.6, 0, 0]",
        "gamma = [1, 0.1, 1]",
        "gain = 2",
        "contrast = 0",
        "table_expects = \"rec709\"",
        "vignette_reaches = 0",
    ] {
        let text = plain.replace("field = 40.0", refused);

        assert!(Scene::read(&text, &registry).is_err(), "{refused}");
    }
}

#[test]
fn a_view_from_before_it_had_a_lens_and_a_shutter_is_written_as_it_was_and_one_that_has_goes_through()
 {
    let registry = Registry::default();
    let plain = "laurus = \"scene\"\nversion = 1\n\n[entities.front]\nview = { field = 40.0, saturation = 1.2 }\n";
    let lensed = "laurus = \"scene\"\nversion = 1\n\n[entities.front]\nview = { aperture = 2.0, blades = 7, focus = 3.5, focuses_on = \"face\", sensor = 18.7, shutter = 0.02 }\n";

    for (text, [aperture, shutter]) in [(plain, [None; 2]), (lensed, [Some(2.0), Some(0.02)])] {
        let scene = Scene::read(text, &registry).expect("a scene");
        let mut world = World::new();

        world.init_resource::<Known>();
        scene.spawned(&mut world, &registry).expect("a world");

        let view = world
            .query::<&View>()
            .single(&world)
            .expect("the only view")
            .clone();
        let written = Scene::of(&mut world, &registry).written(&registry);

        assert_eq!([view.aperture, view.shutter], [aperture, shutter]);
        assert_eq!(view.focuses_on.is_empty(), aperture.is_none());
        assert_eq!(scene.written(&registry), text);
        assert_eq!(written, text.replace("blades = 7", "blades = 7.0"));
    }

    for refused in [
        "aperture = 0",
        "focus = 0",
        "focuses_on = 3",
        "sensor = 0",
        "blades = -1",
        "shutter = 0",
        "shutter = 2",
    ] {
        let text = plain.replace("field = 40.0", refused);

        assert!(Scene::read(&text, &registry).is_err(), "{refused}");
    }
}

#[test]
fn a_sky_from_before_it_could_be_a_picture_is_written_as_it_was_and_one_that_is_goes_through() {
    let registry = Registry::default();
    let before = "[sky]\nlux = 100000.0\nsun_height = 30.0\n";
    let pictured =
        "[sky]\nnits = 8000.0\npicture = \"skies/noon.exr\"\nshines = \"neither\"\nturned = 90.0\n";

    for (sky, shines) in [(before, Shines::OfTheScene), (pictured, Shines::OfNeither)] {
        let text = format!("laurus = \"scene\"\nversion = 1\n\n{sky}");
        let scene = Scene::read(&text, &registry).expect("a scene");
        let mut world = World::new();

        world.init_resource::<Known>();
        scene.spawned(&mut world, &registry).expect("entities");

        let written = Scene::of(&mut world, &registry).written(&registry);
        let again = Scene::read(&written, &registry).expect("a scene");

        assert_eq!(again.part::<Sky>(), scene.part::<Sky>());
        assert_eq!(written.contains("picture"), sky == pictured, "{written}");
        assert_eq!(written.contains("shines"), sky == pictured, "{written}");
        assert_eq!(
            scene.part::<Sky>().expect("a sky").sun_that_shines(),
            shines
        );
    }
}

#[test]
fn a_terrain_without_holes_is_written_as_it_was_and_the_holes_of_one_go_through() {
    let registry = Registry::default();

    for holes in ["", "land/holes.png"] {
        let named = if holes.is_empty() {
            String::new()
        } else {
            format!(", holes = \"{holes}\"")
        };
        let text = format!(
            "laurus = \"scene\"\nversion = 1\n\n[entities.hill]\nterrain = {{ across = 64.0, heights = \"land/hill.png\"{named} }}\n"
        );
        let scene = Scene::read(&text, &registry).expect("a scene");
        let mut world = World::new();

        world.init_resource::<Known>();
        scene.spawned(&mut world, &registry).expect("entities");

        let written = Scene::of(&mut world, &registry).written(&registry);
        let again = Scene::read(&written, &registry).expect("a scene");
        let terrain = again.entities[&Id::new("hill").expect("an id")].part::<Terrain>();

        assert_eq!(terrain.expect("a terrain").holes, holes);
        assert_eq!(written.contains("holes"), !holes.is_empty(), "{written}");
        assert_eq!(scene.written(&registry), text);
    }
}

#[test]
fn an_order_goes_through_a_world_and_back_and_a_scene_from_before_it_is_written_as_it_was() {
    let registry = Registry::default();
    let older = "laurus = \"scene\"\nversion = 1\n\n[entities.lamp]\nname = \"A lamp\"\n\
                 parent = \"post\"\n\n[entities.post]\n";
    let ordered = older.replace(
        "parent = \"post\"\n",
        "parent = \"post\"\norder = \"b-7\"\n",
    );

    for text in [older, &ordered] {
        let scene = Scene::read(text, &registry).expect("a scene");
        let mut world = World::new();

        world.init_resource::<Known>();
        scene.spawned(&mut world, &registry).expect("a world");

        assert_eq!(scene.written(&registry), text);
        assert_eq!(Scene::of(&mut world, &registry), scene);
    }

    for wrong in ["order = \"B\"", "order = \"\"", "order = \"a//b\""] {
        let read = Scene::read(&ordered.replace("order = \"b-7\"", wrong), &registry);

        assert!(matches!(read, Err(Error::NotAnId { .. })), "{read:?}");
    }

    let read = Scene::read(&ordered.replace("\"b-7\"", "7"), &registry);

    assert!(matches!(read, Err(Error::NotAnEntity { .. })), "{read:?}");
}

#[test]
fn what_stands_still_says_so_and_what_says_nothing_moves() {
    let registry = Registry::default();
    let text = format!(
        "{WHOLE}\n[entities.wall]\nstatic = {{}}\n\n[entities.hut]\nstatic = {{ bakes = false }}\n"
    );

    let scene = Scene::read(&text, &registry).expect("a scene");

    let wall = scene.entities[&id("wall")].part::<Static>();
    let hut = scene.entities[&id("hut")].part::<Static>();
    let street = scene.entities[&id("street")].part::<Static>();
    let written = scene.written(&registry);

    assert_eq!(wall, Some(Static { bakes: true }));
    assert_eq!(hut, Some(Static { bakes: false }));
    assert_eq!(street, None);
    assert_eq!(Scene::read(&written, &registry).expect("a scene"), scene);
    assert!(written.contains("static = {}"), "{written}");
}

#[test]
fn a_part_nothing_here_knows_is_kept_and_written_back() {
    let registry = Registry::default();
    let scene = Scene::read(WHOLE, &registry).expect("a scene");
    let mut world = World::new();

    world.init_resource::<Known>();
    scene.spawned(&mut world, &registry).expect("entities");

    let back = Scene::of(&mut world, &registry);
    let swing = &back.entities[&id("lantern")].parts["swing"];

    assert_eq!(scene.unknown_to(&registry).collect::<Vec<_>>(), ["swing"]);
    assert_eq!(swing, &scene.entities[&id("lantern")].parts["swing"]);
    assert_eq!(swing["by"].as_str(), Some("the wind"));
}

#[test]
fn a_part_written_by_an_older_game_goes_through_every_step_since() {
    let registry = with_doors();
    let written = |versions: &str, door: &str| {
        Scene::read(
            &format!(
                "laurus = \"scene\"\nversion = 1\n{versions}\n[entities.way-in]\ndoor = {door}"
            ),
            &registry,
        )
    };
    let door = |scene: Scene| scene.entities[&id("way-in")].part::<Door>();
    let wide = Door {
        width: 1.5,
        hung: "right".to_owned(),
        open: false,
    };

    let oldest = written("", "{ wide = 1.5, flipped = true }").expect("a scene");
    let middle = written("[versions]\ndoor = 2", "{ width = 1.5, flipped = true }");
    let newest = written("[versions]\ndoor = 3", "{ width = 1.5, hung = \"right\" }");
    let unstepped = written("[versions]\ndoor = 3", "{ wide = 1.5 }");
    let future = written("[versions]\ndoor = 4", "{}");

    assert!(oldest.written(&registry).contains("[versions]\ndoor = 3"));
    assert_eq!(door(oldest), Some(wide.clone()));
    assert_eq!(door(middle.expect("a scene")), Some(wide.clone()));
    assert_eq!(door(newest.expect("a scene")), Some(wide));
    assert!(matches!(unstepped, Err(Error::Wrong { .. })));
    assert!(matches!(
        future,
        Err(Error::PartFromTheFuture {
            part: "door",
            held: 4,
            known: 3
        })
    ));
}

#[test]
fn two_parts_of_one_name_are_refused() {
    let mut registry = with_doors();

    assert!(matches!(
        registry.register::<Door>(),
        Err(Error::RegisteredTwice { part: "door" })
    ));
}

#[test]
#[should_panic(expected = "two parts are called door")]
fn two_parts_of_one_name_never_make_a_registry() {
    let registry = with_doors().with::<Door>();

    assert!(registry.part("door").is_some());
}

#[test]
fn what_only_another_part_can_say_is_refused_with_the_name_of_that_one() {
    let said = |of: &str| {
        let text = format!("laurus = \"scene\"\nversion = 1\n\n[entities.lift]\n{of}");

        Scene::read(&text, &with_doors()).err()
    };

    assert!(matches!(
        said("lamp = { width = 1.5, hung = \"right\" }"),
        Some(Error::SaidOfAnother {
            part: "lamp",
            meant: "door",
            source: Wrong::NoSuchField { .. },
            ..
        })
    ));
    assert!(matches!(
        said("lamp = { width = 1.5, lumens = 900 }"),
        Some(Error::Wrong { part: "lamp", .. })
    ));
    assert!(matches!(
        said("lamp = { width = 1.5 }"),
        Some(Error::Wrong { part: "lamp", .. })
    ));
    assert!(matches!(
        said("door = { width = 100.0 }"),
        Some(Error::Wrong { part: "door", .. })
    ));
}

#[test]
fn a_field_is_read_and_set_by_its_name_within_what_it_may_be() {
    let registry = with_doors();
    let mut world = World::new();

    let entity = world.spawn((Door::default(), Place::default())).id();
    let door = registry.part("door").expect("a part");

    let mut set =
        |field: &str, value: Value| door.set(&mut world.entity_mut(entity), field, &value);

    assert_eq!(set("width", Value::Number(1.2)), Some(Ok(())));
    assert_eq!(set("hung", Value::Text("right".to_owned())), Some(Ok(())));
    assert!(matches!(
        set("hung", Value::Text("above".to_owned())),
        Some(Err(Wrong::Field { field: "hung", .. }))
    ));
    assert!(matches!(
        set("open", Value::Number(1.0)),
        Some(Err(Wrong::Field { field: "open", .. }))
    ));
    assert!(matches!(
        set("height", Value::Number(1.0)),
        Some(Err(Wrong::NoSuchField { .. }))
    ));

    let spot = registry.part("spot").expect("a part");

    assert_eq!(
        door.get(world.entity(entity), "width"),
        Some(Value::Number(1.2))
    );
    assert_eq!(spot.get(world.entity(entity), "inner"), None);
    assert_eq!(
        spot.set(&mut world.entity_mut(entity), "inner", &Value::Number(1.0)),
        None
    );
}

#[test]
fn a_number_is_written_as_a_person_would_write_it() {
    let written = Written::default()
        .with(&Place {
            at: [0.1, 2.0, -3.5],
            bearing: 12.3,
            ..Place::default()
        })
        .with(&Spot {
            inner: 10.0,
            outer: 33.3,
            ..Spot::default()
        });
    let scene = Scene {
        entities: [(id("here"), written)].into(),
        ..Scene::default()
    };

    let text = scene.written(&Registry::default());

    assert!(
        text.contains("place = { at = [0.1, 2.0, -3.5], bearing = 12.3 }"),
        "{text}"
    );
    assert!(
        text.contains("spot = { inner = 10.0, outer = 33.3 }"),
        "{text}"
    );
    assert_eq!(Place::read(&Table::new()), Ok(Place::default()));
}

#[test]
fn what_nothing_here_knows_is_written_back_whatever_it_is_called() {
    let registry = Registry::default();
    let scene = Scene::read(
        &WHOLE
            .replace("swing = {", "\"a swing \\\"of\\\" 3.5\\n\" = {")
            .replace(
                "[entities.street]",
                "[\"\"]\n\"how high\" = 2\n\n[entities.street]",
            ),
        &registry,
    )
    .expect("a scene");

    let again = Scene::read(&scene.written(&registry), &registry).expect("a scene");

    assert!(scene.whole[""].contains_key("how high"));
    assert_eq!(again, scene);
}

const FLAT: &str = r#"
    laurus = "scene"
    version = 1

    [flat]
    high = 12

    [entities.ground]
    place = { at = [-8, 4, -0.5] }
    tilemap = { tileset = "tiles.png", normals = "tiles-normals.png", pixels = 32, metres = 0.5, layer = -1, nearest = true, tiles = """
0 1 1 2
. 4 . 5
"""}

    [entities.lantern]
    place = { at = [1, 2, 0], roll = 15 }
    sprite = { picture = "lantern.png", glow = "lantern-glow.png", nits = 40, wide = 0.5, high = 1.5, pivot_up = 0, flips_across = true, tint = [0.9, 0.8, 0.7], layer = 2, nearest = true }
"#;

#[test]
fn a_flat_scene_its_sprites_and_tilemaps_go_through_a_world_and_back_to_the_same_text() {
    let registry = Registry::default();
    let scene = Scene::read(FLAT, &registry).expect("a scene");
    let mut world = World::new();

    world.init_resource::<Known>();
    scene.spawned(&mut world, &registry).expect("entities");

    let back = Scene::of(&mut world, &registry);
    let written = back.written(&registry);
    let again = Scene::read(&written, &registry).expect("a scene");

    let flat: Flat = again.part().expect("flat");
    let sprite: Sprite = again.entities[&id("lantern")].part().expect("a sprite");
    let tilemap: Tilemap = again.entities[&id("ground")].part().expect("a tilemap");
    let tiles = Tiles::of(&tilemap).expect("a grid");

    assert_eq!(again.written(&registry), written);
    assert_eq!(again, back);
    assert_eq!(flat.high.to_bits(), 12.0_f32.to_bits());
    assert_eq!(
        sprite,
        Sprite {
            picture: "lantern.png".to_owned(),
            glow: "lantern-glow.png".to_owned(),
            nits: 40.0,
            wide: Some(0.5),
            high: Some(1.5),
            pivot_up: 0.0,
            flips_across: true,
            tint: [0.9, 0.8, 0.7],
            layer: 2,
            nearest: true,
            ..Sprite::default()
        }
    );
    assert_eq!((tilemap.pixels, tilemap.layer), (32, -1));
    assert!(tilemap.nearest);
    assert_eq!((tiles.wide(), tiles.high()), (4, 2));
    assert_eq!(
        [tiles.number_at(3, 0), tiles.number_at(2, 1)],
        [Some(2), None]
    );
    assert!(written.contains("0 1 1 2\n. 4 . 5\n"), "{written}");
}

#[test]
fn a_sprite_faces_nothing_unless_it_is_said_and_only_a_known_way_is_taken() {
    let registry = Registry::default();
    let scene = Scene::read(FLAT, &registry).expect("a scene");
    let sprite: Sprite = scene.entities[&id("lantern")].part().expect("a sprite");

    let upright = FLAT.replace(
        "flips_across = true",
        "flips_across = true, faces = \"upright\"",
    );
    let unknown = FLAT.replace(
        "flips_across = true",
        "flips_across = true, faces = \"sideways\"",
    );

    assert_ne!(upright, FLAT);
    assert_eq!(sprite.faces, FACES_NOTHING);
    assert!(!scene.written(&registry).contains("faces"));
    assert!(
        Scene::read(&upright, &registry)
            .expect("a scene")
            .written(&registry)
            .contains("faces = \"upright\"")
    );
    assert!(Scene::read(&unknown, &registry).is_err());
}

const SHEET: &str = r#"
    laurus = "scene"
    version = 1

    [flat]

    [entities.keeper]
    sprite = { picture = "keeper.png", nearest = true, columns = 4, rows = 2, frame = 5 }
    flipbook = { clips = """
waves 0-3 6
stands 7-4 3 once
""", clip = "stands", plays = false, seconds = 0.5, next = "waves" }
"#;

#[test]
fn a_sheet_and_its_flipbook_go_through_a_world_and_back_to_the_same_text() {
    let registry = Registry::default();
    let scene = Scene::read(SHEET, &registry).expect("a scene");
    let mut world = World::new();

    world.init_resource::<Known>();
    scene.spawned(&mut world, &registry).expect("entities");

    let back = Scene::of(&mut world, &registry);
    let written = back.written(&registry);
    let again = Scene::read(&written, &registry).expect("a scene");

    let keeper = &again.entities[&id("keeper")];
    let sprite: Sprite = keeper.part().expect("a sprite");
    let flipbook: Flipbook = keeper.part().expect("a flipbook");
    let clips = Clips::of(&flipbook).expect("clips");

    assert_eq!(again, back);
    assert_eq!((sprite.columns, sprite.rows, sprite.frame), (4, 2, 5));
    assert_eq!(
        (
            flipbook.clip.as_str(),
            flipbook.plays,
            flipbook.next.as_str()
        ),
        ("stands", false, "waves")
    );
    assert_eq!(
        clips.named("stands").map(|clip| clip.frame_at(0.5)),
        Some(6)
    );
    assert!(matches!(
        Scene::read(&SHEET.replace("columns = 4", "columns = 33"), &registry),
        Err(Error::Wrong { part: "sprite", .. })
    ));
    assert!(matches!(
        Scene::read(&SHEET.replace("frame = 5", "frame = 1024"), &registry),
        Err(Error::Wrong { part: "sprite", .. })
    ));
}

#[test]
fn a_sprite_written_before_loose_sheets_and_slices_loads_as_an_even_one_on_its_shares() {
    let scene = Scene::read(FLAT, &Registry::default()).expect("a scene");

    let sprite: Sprite = scene.entities[&id("lantern")].part().expect("a sprite");

    assert!(!sprite.loose);
    assert_eq!(sprite.pivot_of, "");
}

#[test]
fn a_sprite_or_a_tilemap_that_says_what_it_cannot_is_refused() {
    let wrong = |from: &str, to: &str| {
        assert!(FLAT.contains(from), "{from}");

        Scene::read(&FLAT.replace(from, to), &Registry::default()).err()
    };

    assert!(matches!(
        wrong("pivot_up = 0", "pivot_up = 2"),
        Some(Error::Wrong { part: "sprite", .. })
    ));
    assert!(matches!(
        wrong("pixels = 32", "pixels = 0"),
        Some(Error::Wrong {
            part: "tilemap",
            ..
        })
    ));
    assert!(matches!(
        wrong("layer = 2", "layer = 2.5"),
        Some(Error::Wrong { part: "sprite", .. })
    ));
    assert!(matches!(
        wrong("high = 12", "high = 0"),
        Some(Error::Wrong { part: "flat", .. })
    ));
}
