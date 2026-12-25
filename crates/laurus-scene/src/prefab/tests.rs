use bevy_ecs::{hierarchy::ChildOf, world::World};

use super::{Amiss, Prefabs};
use crate::{
    error::Error,
    id::{Id, Known},
    parts::{KnownAs, Lamp, Place},
    registry::Registry,
    scene::Scene,
    value::{LONGEST_A_NAME, MOST_NAMES},
};

mod differing;

const MOST: usize = 1000;

const LANTERN: &str = r#"
    [sky]
    lux = 5.0

    [entities.hook]
    lamp.lumens = 3.0

    [entities.flame]
    name = "A flame"
    parent = "hook"
    place.at = [0, -1, 0]
    lamp = { lumens = 900, kelvin = 2000 }

    [entities.soot]
    parent = "flame"
    lamp = { lumens = 20, radius = 0.25 }
"#;

const GATE: &str = r#"
    [entities.left]
    from = "lantern"
    place.at = [-2, 0, 0]

    [entities.right]
    from = "lantern"
    place.at = [2, 0, 0]

    [entities."right/flame"]
    lamp.lumens = 500
"#;

const TOWN: &str = r#"
    [entities.north]
    from = "gate"
    place = { at = [0, 0, -9], bearing = 90 }

    [entities.south]
    from = "gate"

    [entities."south/right/flame"]
    name = "The one by the well"
    without = ["lamp.kelvin"]
    lamp.lumens = 70
    place.roll = 5

    [entities."south/left/flame"]
    gone = true

    [entities.sign]
    parent = "south/right/hook"
"#;

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn read(text: &str) -> Result<Scene, Error> {
    Scene::read(
        &format!("laurus = \"scene\"\nversion = 1\n{text}"),
        &Registry::default(),
    )
}

fn prefabs(files: &[(&str, &str)]) -> Prefabs {
    let mut prefabs = Prefabs::default();

    for (file, text) in files {
        prefabs.keep((*file).to_owned(), read(text).expect("a scene"));
    }

    prefabs
}

fn town() -> Prefabs {
    prefabs(&[("lantern", LANTERN), ("gate", GATE)])
}

fn unfolded(prefabs: &Prefabs, text: &str) -> Scene {
    let unfolded = prefabs
        .unfolded(&read(text).expect("a scene"), MOST)
        .expect("it unfolds");

    assert_eq!(unfolded.amiss, []);

    unfolded.scene
}

fn lived(scene: &Scene) -> Scene {
    let registry = Registry::default();
    let mut world = World::new();

    scene.spawned(&mut world, &registry).expect("it spawns");

    Scene::of(&mut world, &registry)
}

fn lamp(scene: &Scene, of: &str) -> Lamp {
    scene.entities[&id(of)].part().expect("a lamp")
}

#[test]
fn what_is_placed_has_what_it_was_made_from_inside_it_with_what_changes() {
    let scene = unfolded(&town(), TOWN);

    let ids: Vec<_> = scene.entities.keys().map(Id::as_str).collect();
    let changed = &scene.entities[&id("south/right/flame")];
    let place: Place = changed.part().expect("a place");
    let of_the_changed = lamp(&scene, "south/right/flame");

    assert_eq!(
        ids,
        [
            "north",
            "north/left",
            "north/left/flame",
            "north/left/hook",
            "north/left/soot",
            "north/right",
            "north/right/flame",
            "north/right/hook",
            "north/right/soot",
            "sign",
            "south",
            "south/left",
            "south/left/hook",
            "south/right",
            "south/right/flame",
            "south/right/hook",
            "south/right/soot",
        ]
    );
    assert!(scene.whole.is_empty());
    assert_eq!(scene.entities[&id("north/left")].parent, Some(id("north")));
    assert_eq!(
        scene.entities[&id("north/left/hook")].parent,
        Some(id("north/left"))
    );
    assert_eq!(changed.parent, Some(id("south/right/hook")));
    assert_eq!(changed.name.as_deref(), Some("The one by the well"));
    assert_eq!(lamp(&scene, "north/left/flame").lumens, 900.0);
    assert_eq!(lamp(&scene, "north/right/flame").lumens, 500.0);
    assert_eq!(of_the_changed.lumens, 70.0);
    assert_eq!(of_the_changed.kelvin, Lamp::default().kelvin);
    assert_eq!((place.at, place.roll), ([0.0, -1.0, 0.0], 5.0));
}

#[test]
fn a_world_made_from_prefabs_is_written_as_what_changes_in_them_alone() {
    let prefabs = town();
    let registry = Registry::default();
    let written = read(TOWN).expect("a scene");

    let world = lived(&unfolded(&prefabs, TOWN));
    let folded = prefabs.folded(&world, &registry).expect("it folds");
    let text = folded.written(&registry);
    let again = prefabs
        .unfolded(&Scene::read(&text, &registry).expect("a scene"), MOST)
        .expect("it unfolds");

    assert_eq!(
        folded.entities.keys().collect::<Vec<_>>(),
        written.entities.keys().collect::<Vec<_>>()
    );
    assert_eq!(lived(&again.scene), world);
    assert!(text.contains("without = [\"lamp.kelvin\"]"), "{text}");
}

#[test]
fn what_is_done_to_a_world_is_found_again_in_what_it_is_written_as() {
    let prefabs = town();
    let registry = Registry::default();
    let mut world = World::new();

    world.init_resource::<Known>();
    unfolded(&prefabs, TOWN)
        .spawned(&mut world, &registry)
        .expect("it spawns");

    let found = |world: &World, of: &str| {
        world
            .resource::<Known>()
            .entity(&id(of))
            .expect("an entity")
    };

    let north = found(&world, "north");
    let flame = found(&world, "north/left/flame");
    let hook = found(&world, "north/right/hook");
    let soot = found(&world, "north/right/soot");

    world.entity_mut(flame).remove::<Lamp>();
    world.entity_mut(soot).insert(ChildOf(north));
    world.despawn(hook);

    let changed = Scene::of(&mut world, &registry);
    let folded = prefabs.folded(&changed, &registry).expect("it folds");
    let changes: Vec<_> = folded
        .entities
        .keys()
        .map(Id::as_str)
        .filter(|id| id.starts_with("north/"))
        .collect();
    let again = prefabs
        .unfolded(
            &Scene::read(&folded.written(&registry), &registry).expect("a scene"),
            MOST,
        )
        .expect("it unfolds");

    assert_eq!(
        changes,
        ["north/left/flame", "north/right/hook", "north/right/soot"]
    );
    assert!(folded.entities[&id("north/right/hook")].is_gone);
    assert_eq!(lived(&again.scene), changed);
}

#[test]
fn changes_outlive_a_change_to_what_they_are_changes_of() {
    let registry = Registry::default();
    let later = prefabs(&[
        (
            "lantern",
            "[entities.hook]\n[entities.bulb]\nlamp.lumens = 1",
        ),
        ("gate", GATE),
    ]);
    let written = read(&TOWN.replace("south/right/hook", "south/right/soot")).expect("a scene");

    let unfolded = later.unfolded(&written, MOST).expect("it unfolds");
    let folded = later
        .folded(&unfolded.scene, &registry)
        .expect("it folds back");

    assert_eq!(
        unfolded.scene.entities[&id("sign")].parent,
        Some(id("south/right"))
    );
    assert!(unfolded.amiss.contains(&Amiss::NoLongerThere {
        id: id("south/right/flame")
    }));
    assert!(unfolded.amiss.contains(&Amiss::HangsElsewhere {
        id: id("sign"),
        from: id("south/right/soot"),
        instead: id("south/right"),
    }));

    for kept in ["south/right/flame", "south/left/flame"] {
        assert_eq!(folded.entities[&id(kept)], written.entities[&id(kept)]);
    }
}

#[test]
fn another_prefab_can_stand_where_one_did() {
    let prefabs = prefabs(&[
        ("lantern", LANTERN),
        ("gate", GATE),
        ("torch", "[entities.fire]\nlamp.lumens = 7"),
    ]);
    let registry = Registry::default();
    let town = "[entities.gate]\nfrom = \"gate\"\n[entities.\"gate/left\"]\nfrom = \"torch\"";

    let scene = unfolded(&prefabs, town);
    let folded = prefabs.folded(&scene, &registry).expect("it folds");

    assert_eq!(lamp(&scene, "gate/left/fire").lumens, 7.0);
    assert!(!scene.entities.contains_key(&id("gate/left/flame")));
    assert_eq!(folded, read(town).expect("a scene"));
}

#[test]
fn what_is_no_longer_a_prefab_has_ids_of_its_own() {
    let prefabs = town();
    let registry = Registry::default();
    let mut scene = unfolded(&prefabs, TOWN);

    scene
        .entities
        .get_mut(&id("south"))
        .expect("an entity")
        .from = None;

    let folded = prefabs.folded(&scene, &registry).expect("it folds");
    let text = folded.written(&registry);
    let again = prefabs
        .unfolded(&Scene::read(&text, &registry).expect("a scene"), MOST)
        .expect("it unfolds")
        .scene;

    assert_eq!(again.entities.len(), scene.entities.len());
    assert_eq!(
        again.entities[&id("south-right")].from.as_deref(),
        Some("lantern")
    );
    assert_eq!(lamp(&again, "south-right/flame").lumens, 70.0);
    assert_eq!(
        again.entities[&id("sign")].parent,
        Some(id("south-right/hook"))
    );
}

fn children(scene: &Scene, of: &str) -> Vec<String> {
    scene
        .siblings(Some(&id(of)))
        .iter()
        .map(Id::to_string)
        .collect()
}

#[test]
fn an_order_in_a_prefab_holds_wherever_it_is_placed_and_the_scene_may_say_another() {
    let registry = Registry::default();
    let prefabs = prefabs(&[
        (
            "shelf",
            "[entities.book]\n[entities.cup]\norder = \"a\"\n[entities.vase]",
        ),
        ("room", "[entities.left]\nfrom = \"shelf\""),
    ]);
    let text = "[entities.den]\nfrom = \"room\"\n[entities.hall]\nfrom = \"room\"\n\
                [entities.\"hall/left/vase\"]\norder = \"hall/left/a0\"\n\
                [entities.\"hall/left/cup\"]\nwithout = [\"order\"]\n\
                [entities.key]\nparent = \"den/left\"\norder = \"den/left/az\"";

    let scene = unfolded(&prefabs, text);
    let folded = prefabs.folded(&lived(&scene), &registry).expect("it folds");

    assert_eq!(
        children(&scene, "den/left"),
        ["den/left/cup", "key", "den/left/book", "den/left/vase"]
    );
    assert_eq!(
        children(&scene, "hall/left"),
        ["hall/left/vase", "hall/left/book", "hall/left/cup"]
    );
    assert_eq!(folded, read(text).expect("a scene"));

    let mut unmade = scene;

    unmade.entities.get_mut(&id("den")).expect("the den").from = None;
    unmade
        .entities
        .get_mut(&id("den/left"))
        .expect("the shelf")
        .from = None;

    let unmade = prefabs.folded(&unmade, &registry).expect("it folds");

    assert_eq!(
        children(&unmade, "den-left"),
        ["den-left-cup", "key", "den-left-book", "den-left-vase"]
    );
}

#[test]
fn what_cannot_be_placed_is_refused() {
    let placing = |files: &[(&str, &str)], from: &str| {
        prefabs(files)
            .unfolded(
                &read(&format!("[entities.a]\nfrom = \"{from}\"")).expect("a scene"),
                MOST,
            )
            .err()
    };
    let itself = [
        ("one", "[entities.b]\nfrom = \"two\""),
        ("two", "[entities.c]\nfrom = \"one\""),
    ];
    let ten_of = |file: &str| -> String {
        (0..10)
            .map(|index| format!("[entities.e{index}]\nfrom = \"{file}\"\n"))
            .collect()
    };
    let files: Vec<(String, String)> = (0..4)
        .map(|index| (format!("f{index}"), ten_of(&format!("f{}", index + 1))))
        .chain([("f4".to_owned(), String::new())])
        .collect();
    let many: Vec<(&str, &str)> = files
        .iter()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();

    assert!(matches!(
        placing(&itself, "one"),
        Some(Error::InsideItself { .. })
    ));
    assert!(matches!(
        placing(&itself, "three"),
        Some(Error::NotRead { .. })
    ));
    assert!(matches!(placing(&many, "f0"), Some(Error::TooMany { .. })));
    assert!(matches!(
        read("[entities.\"a/b\"]"),
        Err(Error::InsideNothing { .. })
    ));
    assert!(matches!(
        read("[entities.a]\ngone = true"),
        Err(Error::TakesAway { .. })
    ));
    assert!(matches!(
        read("[entities.a]\nfrom = \"b\"\n[entities.\"a/b\"]\nwithout = \"lamp\""),
        Err(Error::NotAnEntity { .. })
    ));
}

#[test]
fn what_is_still_to_be_read_is_asked_for() {
    let mut prefabs = prefabs(&[("gate", GATE)]);
    let scene = read(TOWN).expect("a scene");

    assert_eq!(prefabs.missing(&scene), ["lantern".to_owned()].into());

    prefabs.keep("lantern".to_owned(), read(LANTERN).expect("a scene"));

    assert!(prefabs.missing(&scene).is_empty());
}

const LAND: &str = r#"
    [entities.village]
    from = "town"
    place.at = [900, 0, 0]
    region.reach = 300

    [entities."village/south/right/flame"]
    lamp.kelvin = 1800

    [entities.mill]
    place.at = [5, 0, 0]
"#;

const COUNTRY: &str = r#"
    [entities.west]
    from = "land"

    [entities."west/village"]
    place.at = [700, 0, 0]

    [entities."west/village/south/right/flame"]
    without = ["place"]
    lamp.lumens = 71

    [entities."west/mill"]
    gone = true
"#;

#[test]
fn a_region_is_left_folded_and_is_the_same_once_it_is_unfolded_on_its_own() {
    let registry = Registry::default();
    let keeping = |mut prefabs: Prefabs| {
        for (file, text) in [
            ("lantern", LANTERN),
            ("gate", GATE),
            ("town", TOWN),
            ("land", LAND),
        ] {
            prefabs.keep(file.to_owned(), read(text).expect("a scene"));
        }

        prefabs
    };

    let country = read(COUNTRY).expect("a scene");
    let whole = keeping(Prefabs::default())
        .unfolded(&country, MOST)
        .expect("it unfolds")
        .scene;

    let leaving = keeping(Prefabs::default().leaving_regions_folded());
    let outside = leaving.unfolded(&country, MOST).expect("it unfolds");
    let village = id("west/village");

    let region = &outside.regions[&village];
    let inside = leaving
        .unfolded_around(region, Some(&village), MOST)
        .expect("it unfolds");

    let mut together = inside.scene.clone();

    together.entities.extend(outside.scene.entities.clone());

    assert_eq!(
        outside.scene.entities.keys().collect::<Vec<_>>(),
        [&id("west"), &village]
    );
    assert_eq!(outside.regions.len(), 1);
    assert!(outside.amiss.is_empty() && inside.amiss.is_empty());
    assert!(inside.regions.is_empty());
    assert_eq!(
        together.plainly(&registry).entities,
        whole.plainly(&registry).entities
    );
    assert_eq!(
        Prefabs::default()
            .leaving_regions_folded()
            .missing(&read(LAND).expect("a scene")),
        [].into()
    );
    assert_eq!(
        Prefabs::default()
            .leaving_regions_folded()
            .missing_around(region, Some(&village)),
        ["town".to_owned()].into()
    );
}

#[test]
fn an_order_named_from_inside_what_is_not_there_is_folded_back_as_it_was_said() {
    let registry = Registry::default();
    let text = "[entities.sign]\norder = \"south/a\"";

    let scene = unfolded(&town(), text);
    let folded = town().folded(&scene, &registry).expect("it folds");

    assert_eq!(folded, read(text).expect("a scene"));
}

#[test]
fn the_names_of_what_is_placed_are_changed_as_a_whole_and_written_as_the_change() {
    let flock = prefabs(&[(
        "hen",
        "[entities.hen]\nknown_as = { names = [\"bird\", \"prey\"] }\n",
    )]);
    let text = "[entities.one]\nfrom = \"hen\"\n\n[entities.\"one/hen\"]\nknown_as = { names = [\"bird\", \"boss\"] }\n";

    let names = |scene: &Scene| {
        scene.entities[&id("one/hen")]
            .part::<KnownAs>()
            .expect("named")
            .names
    };

    let changed = unfolded(&flock, text);
    let registry = Registry::default();

    let written = flock
        .folded(&changed, &registry)
        .expect("it folds")
        .written(&registry);

    assert_eq!(names(&changed), ["bird", "boss"]);

    let again = Scene::read(&written, &registry).expect("it is read");
    let again = flock.unfolded(&again, MOST).expect("it unfolds").scene;

    assert_eq!(names(&again), ["bird", "boss"]);
}

#[test]
fn a_name_that_is_none_and_more_names_than_may_be_are_refused_and_so_is_what_is_no_list() {
    let many: Vec<String> = (0..=MOST_NAMES).map(|at| format!("\"n{at}\"")).collect();
    let many = many.join(", ");
    let long = format!("\"{}\"", "a".repeat(LONGEST_A_NAME + 1));

    for names in [
        "\"bird\"",
        "[1, 2, 3]",
        "[\"Bird\"]",
        "[\"two words\"]",
        "[\"a/b\"]",
        "[\"\"]",
        many.as_str(),
        long.as_str(),
    ] {
        let names = if names.starts_with('[') || names == "\"bird\"" {
            names.to_owned()
        } else {
            format!("[{names}]")
        };
        let text = format!("[entities.one]\nknown_as = {{ names = {names} }}\n");

        assert!(read(&text).is_err(), "{names}");
    }
}
