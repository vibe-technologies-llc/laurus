use std::{
    collections::BTreeSet,
    path::{Component, Path},
};

use bevy_ecs::world::World;
use glam::{Vec2, Vec3};
use laurus_core::{MOST_PIECES_OF_A_FIGURE, steps::MOST_STEPS};
use laurus_fuzz::{Fuzzer, Verdict};
use toml::{Table, Value};

use crate::{
    altered::{Altered, Alters},
    any_of::AnyOf,
    changes::Changes,
    clips::{
        Clips, LEAST_FRAMES_A_SECOND, MOST_CLIPS, MOST_FRAMES, MOST_FRAMES_A_SECOND,
        MOST_WORDS_A_CLIP,
    },
    copied::CopiedPart,
    cycles::{Cycles, MOST_CYCLES, MOST_FRAMES_OF_A_CYCLE},
    effect::{EffectFile, GIVEN_AT_ITS_BIRTH, Given, Gives, Others, tests::SPARKLER},
    error::Result,
    feels::{Feel, Feels},
    id::{Id, Known},
    keys::{Keyed, Keys, LONGEST_CUTSCENE, MOST_KEYS},
    kinds::{Kinds, MOST_KINDS, Painted},
    lattice::{Lattice, Weave},
    made_clip::{
        Channel, MOST_JOINTS_KEYED, MOST_MARKS_OF_A_CLIP, MadeClip, Swapped, is_a_weight,
        tests::CHANGED,
    },
    manifest::{Manifest, is_a_name_within},
    material::{MOST_MADE_AFTER, Material, MaterialFile, Values, resolved},
    merge::{Became, Merge, SceneDifference, Whose},
    nodes::{
        As, Carries, Copied, Lent, MOST_NODES, Met, Node, Nodes, Seen as SeenByHand, Sort,
        Wire as NodeWire, Written as WrittenText, seen_by_hand,
        tests::{GROUPED, MOSSY},
    },
    part::Part,
    parts::{FlatShape, Place, Tilemap},
    prefab::Prefabs,
    project::{Project, Windowed},
    registry::Registry,
    scene::{Parts, Scene, Written},
    shapes::{MOST_CORNERS, MOST_POINTS, corners_of, corners_written},
    shared::{SharedFile, tests::WEATHERED},
    story::{
        self, CastFile, StoryFile,
        tests::{BY_CHANCE, PEOPLE, PROMISE},
    },
    tiles::{MOST_TILES, Tiles},
    value,
    wears::Wears,
    wire::{Seen, Telling, Wire},
};

const A_LAMP_COPIED: &str = r#"laurus = "part"
version = 1

[versions]
lamp = 1

[lamp]
lumens = 900.0
kelvin = 2100
tint = [1.0, 0.5, 0.25]
"#;
const A_PART_OF_ANOTHER_GAME_COPIED: &str = r#"laurus = "part"
version = 1

["a door"]
"is open" = true
says = "one\ntwo"
within = { at = [1, 2, 3], when = 1979-05-27T07:32:00Z }
"#;
const VALLEY: &str = include_str!("../../../scenes/valley.toml");
const LANTERN: &str = include_str!("../../../scenes/lantern.toml");
const EVERY_KEY: &str = r#"laurus = "scene"
version = 1
called_anew = [["road", "street"], ["street", "lane"], ["lane", "street"]]

[versions]
lamp = 1
swing = 2

[sky]
sun_height = 30
kelvin = 5772.5

[day]
hour = 23.5
date = 366
latitude = -60
north = 90
minutes_a_day = 24
moon_age = 29

[entities.street]
name = "The street"
order = "b"
from = "town"
place = { at = [1, 2.5, 3], scale = 1e-3 }
known_as = { names = ["street", "lit-2"] }

[entities."street/lamp"]
parent = "street"
order = "street/a"
without = ["name", "lamp.kelvin", "spot", "order"]
lamp = { lumens = 900 }

[entities."street/door"]
gone = true

[entities.decal]
decal = { picture = "sign.png", size = [1, 2, 0.5], falls_on = "parent", leans = 60 }

[entities.murk]
murk = { shape = "ball", size = [1, 2, 3], colour = [0.5, 0, 1] }
particles = { from = "box", size = [1, 2, 3], ripe_colour = [1, 0.5, 0.1], let_go = 4294967295, strikes = "bounces", keeps_against = 0.5, most_strikes = 3, splashes = "drops" }
swing = { by = "the wind", times = [1, nan, inf], since = 2026-01-02T03:04:05Z, of = { a = true } }
"#;
const GLAZE: &str = r#"laurus = "material"
version = 1

after = "clay.toml"
colour = [0.2, 0.5, 1]
opacity = 0.5
colour_picture = "glaze.png"
metal = 0
roughness = 1.0
nits = 1e3
alpha = "blended"
filled = true
left_after = 1e-4
across = 4
moved_down = -0.5
code = "looks/glaze.slang"

[values]
crackled = 0.5
isWet = true
tint = [0.1, 0.2, 0.3]
grain = "grain.png"
"#;
const ITSELF: &str = "\0";
const DRESSED: &str = "paint.toml\nGlass: panes/dark.toml\n Trim : chrome: x.toml \nSeats:\n";
const SAVED: &str = r#"gone = ["well", "street/door"]

[versions]
place = 1

[whole]
wind = { speed = 3 }

[entities.box]
name = "A box"
parent = "street"
order = "street/c"
place = { at = [1, 2, 3] }

[entities."street/lamp"]
without = ["lamp.kelvin"]
lamp = { lumens = 4 }
known_as = { names = [] }

[entities."street/stone"]
gone = true
"#;
const PROJECT: &str = r#"laurus = "project"
version = 1

name = "Walk"
opens = "scenes/start.toml"
icon = "pictures/walk.png"
flight = false
frames_a_second = 120
language = "ar"

[fonts]
arabic = "fonts/arabic.ttf"

[window]
size = [1600, 900]
fills_the_screen = true
corner = "left"

[bindings.on-foot]
leap = ["KeyJ"]

[made]
by = "hand"
"#;
const MANIFEST: &str = r#"laurus = "pack"
version = 1

name = "Forest floor"
release = "1.2.0"
picture = "picture.png"
from = "https://example.org/forest"
licence = "CC0-1.0"

[files."models/tree.glb"]
is = "model"
by = "Someone"
licence = "(MIT OR Apache-2.0) AND CC-BY-4.0"
text = "licences/tree.txt"

[files."licences/tree.txt"]
is = "other"
"#;
const MOD: &str = r#"laurus = "pack"
version = 1

name = "More lamps"
release = "1.0"

[mod]
game = "Night walk"
from_release = "1.2"
to_release = "2.0.1"
needs = ["Lamp kit"]
cannot_be_with = ["No lamps", "Darkness"]
"#;
const PLACED: &str = r#"laurus = "scene"
version = 1

[entities.hook]
from = "lantern"
place = { at = [0, 1, 0] }

[entities.flame]
name = "A flame"
parent = "hook"
lamp = { lumens = 900, kelvin = 2000 }
"#;
const ALTERS: &str = r#"laurus = "changes"
version = 1
of_version = 1
without = ["fog.thick", "sky"]
called_anew = [["lantern", "lamp"]]

[versions]
lamp = 1

[sky]
haze = 2.0

[added.fire]
name = "A fire"
parent = "hook"
place = { at = [0, 1, 0] }

[entities.flame]
without = ["lamp.kelvin", "parent"]
lamp = { lumens = 40 }

[entities."hook/inside"]
gone = true

[entities.hook]
gone = true
"#;
const PREFABS: &str = r#"laurus = "scene"
version = 1

[entities.hook]
place = { at = [0, 1, 0] }

[entities.flame]
name = "A flame"
parent = "hook"
order = "b-"
lamp = { lumens = 900, kelvin = 2000 }
=====
laurus = "scene"
version = 1

[entities.left]
from = "lantern"
place = { at = [-2, 0, 0] }

[entities.right]
from = "lantern"

[entities."right/flame"]
lamp = { lumens = 500 }
=====
laurus = "scene"
version = 1

[entities.north]
from = "gate"
place = { bearing = 90 }

[entities.south]
from = "gate"

[entities."south/right/flame"]
name = "The one by the well"
without = ["lamp.kelvin", "order"]
lamp = { lumens = 70 }

[entities."south/left/flame"]
gone = true

[entities.sign]
parent = "south/right/hook"
order = "south/right/a"
region = { reach = 10 }
"#;
const SIDES: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 30

[entities.gate]
from = "gate"
order = "m"

[entities."gate/flame"]
lamp = { lumens = 500 }

[entities.post]

[entities.lamp]
parent = "post"
lamp = { lumens = 900 }
=====
laurus = "scene"
version = 1

[sky]
sun_height = 20

[entities.gate]
from = "gate"
parent = "lamp"
order = "k"

[entities."gate/flame"]
gone = true

[entities.lamp]
order = "z"
lamp = { lumens = 700 }
=====
laurus = "scene"
version = 1

[sky]
sun_height = 10

[entities.gate]
from = "gate"

[entities."gate/flame"]
without = ["lamp.kelvin"]
lamp = { lumens = 400 }

[entities.post]
parent = "gate/hook"

[entities.lamp]
parent = "post"
lamp = { lumens = 800, kelvin = 2000 }

[entities.new]
parent = "lamp"
swing = { by = "the wind", times = [1, nan] }
"#;
const MOST_TURNS_ANSWERED: usize = 16;
const CORNERS: &str = "0 0, 4 0, 4 2.5, 2 1, -1e1 3, 0 0";
const CLIPS: &str =
    "\nwalk 0-7 12\nidle 8 2.5\n\njump 11-9 10 once hits@10 lands@9\nstep 0-3 4 foot@1\n";
const KEYS: &str = "\n0 0.5\n1.5 90 in-out\n\n4 -3e2 hold\n=====\n0 1 0 0.5\n2 0 1 0.5 out\n=====\n1 true\n2.5 false\n=====\n0 \"a b.png\" hold\n2 \"\\\"\\\\\"\n=====\n0 1 bend 0.4 -2 0.2 3\n2 5 bend 0 0 1 1\n3 0\n";
const A_GRID: &str = "\n0 1 1r 2mr . 3\n. 4m . 5l\n\n12rr 7ml 536870910\n";
const BETWEEN_FILES: &str = "=====\n";
const FILES: [&str; 2] = ["lantern", "gate"];
const MOST_UNFOLDED: usize = 1000;

fn words() -> Vec<String> {
    let of_the_parts = Registry::default()
        .parts()
        .fold(Vec::new(), |mut words, part| {
            words.push(part.name);
            words.extend(part.fields.iter().map(|field| field.name));
            words
        });
    let of_the_files = [
        "laurus",
        "version",
        "versions",
        "scene",
        "project",
        "pack",
        "release",
        "picture",
        "licence",
        "files",
        "is",
        "by",
        "text",
        "\"model\"",
        "\"material\"",
        "\"CC0-1.0\"",
        "\" AND \"",
        "\"(MIT OR Apache-2.0)\"",
        "\"a/../b\"",
        "\"a//b\"",
        "save",
        "entities",
        "whole",
        "name",
        "parent",
        "order",
        "from",
        "without",
        "gone",
        "true",
        "false",
        "\"street\"",
        "\"a b\"",
        "\"\"",
        "\"lantern\"",
        "\"gate\"",
        "\"../up.toml\"",
        "\"/etc/passwd\"",
        "\"lamp.kelvin\"",
        "\"x/y\"",
        "[1, 2, 3]",
        "[[entities]]",
        "[entities.box]",
        "[entities.\"street/box\"]",
        "{}",
        "[]",
        "1979-05-27",
        BETWEEN_FILES,
    ];

    of_the_parts
        .into_iter()
        .chain(of_the_files)
        .map(str::to_owned)
        .collect()
}

fn said(of: &impl std::fmt::Debug) -> String {
    format!("{of:?}")
}

fn is_finite(value: &Value) -> bool {
    match value {
        Value::Float(number) => number.is_finite(),
        Value::Array(values) => values.iter().all(is_finite),
        Value::Table(table) => table.values().all(is_finite),
        _ => true,
    }
}

fn are_sound(parts: &Parts, registry: &Registry) -> bool {
    parts
        .iter()
        .filter(|(name, _)| registry.part(name).is_some())
        .flat_map(|(_, table)| table.values())
        .all(is_finite)
}

fn is_sound(scene: &Scene, registry: &Registry) -> bool {
    scene
        .entities
        .values()
        .map(|written| &written.parts)
        .chain([&scene.whole])
        .all(|parts| are_sound(parts, registry))
}

fn lived(scene: &Scene, registry: &Registry) -> Scene {
    let mut world = World::new();

    world.init_resource::<Known>();
    scene
        .spawned(&mut world, registry)
        .expect("what was read is spawned");

    Scene::of(&mut world, registry)
}

#[test]
fn a_scene_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let registry = Registry::default();

    Fuzzer::of_text([VALLEY, LANTERN, EVERY_KEY], words()).texts(|text| {
        let read = Scene::read(text, &registry);

        if let Ok(scene) = &read {
            let again = Scene::read(&scene.written(&registry), &registry).expect("a scene");
            let lived = lived(scene, &registry);
            let of_the_lived = Scene::read(&lived.written(&registry), &registry).expect("a scene");

            assert!(is_sound(scene, &registry) && is_sound(&lived, &registry));
            assert_eq!(said(&again), said(scene));
            assert_eq!(said(&of_the_lived), said(&lived));
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_grid_of_tiles_of_any_text_is_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text(
        [A_GRID],
        [
            ".",
            " ",
            "\n",
            "\r\n",
            "0",
            "-1",
            "99999999999",
            "m",
            "r",
            "l",
            "rr",
            "536870911",
        ]
        .map(str::to_owned),
    )
    .texts(|text| {
        let read = Tiles::read(text);

        if let Ok(tiles) = &read {
            let again = Tiles::read(&tiles.written()).expect("a grid");

            assert_eq!(&again, tiles);
            assert!(tiles.wide() * tiles.high() <= MOST_TILES);
        }

        Verdict::of(&read)
    });
}

#[test]
fn clips_of_any_text_are_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text(
        [CLIPS],
        [
            " ",
            "\n",
            "\r\n",
            "-",
            "0",
            "1023",
            "1024",
            "0.5",
            "1e3",
            "NaN",
            "inf",
            "once",
            "walk",
            "@",
            "hits@0",
            "hits@6",
            "a@b@3",
            "@1",
            "hits@1024",
        ]
        .map(str::to_owned),
    )
    .texts(|text| {
        let read = Clips::read(text);

        if let Ok(clips) = &read {
            let again = Clips::read(&clips.written()).expect("clips");

            assert_eq!(&again, clips);
            assert!(clips.iter().count() <= MOST_CLIPS);
            assert!(clips.iter().all(|clip| {
                (LEAST_FRAMES_A_SECOND..=MOST_FRAMES_A_SECOND).contains(&clip.rate)
                    && clip.from.max(clip.to) < MOST_FRAMES
                    && clip.frame_at(1e6) < MOST_FRAMES
                    && clip.seconds() < 1e6
                    && clip.words.len() <= MOST_WORDS_A_CLIP
                    && clip.words.iter().all(|word| {
                        (clip.from.min(clip.to)..=clip.from.max(clip.to)).contains(&word.frame)
                    })
                    && clip.words_come_by(0..32).count() <= 32 * MOST_WORDS_A_CLIP
            }));
        }

        Verdict::of(&read)
    });
}

#[test]
fn kinds_of_tiles_of_any_text_are_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text(
        [
            "grass edges 0 4 +dirt 16:alone\ndirt 20:all 21:n+e 22\nstone counted-blob 32\nmoss blob 100 12\n",
            "grass counted-sides 0 +dirt 70:alone\ndirt 72:all 73:ne+w 74\n",
        ],
        [
            " ", "\n", "\r\n", ":", "+", "n", "ne", "e", "nw", "all", "alone", "edges", "blob",
            "counted-edges", "counted-blob", "counted-sides", "+grass", "+dirt", "0", "4", "4294967295", "4294967296",
        ]
        .map(str::to_owned),
    )
    .texts(|text| {
        let [read, others @ ..] = Weave::ALL.map(|weave| Kinds::read_on(weave, text));

        for kinds in others.iter().chain([&read]).flatten() {
            let again = Kinds::read_on(kinds.weave(), &kinds.written()).expect("kinds");
            let mut tiles = Tiles::read("0 1 .\n2 20 21\n. 32 16\n").expect("a grid");

            assert_eq!(&again, kinds);
            assert!(kinds.iter().count() <= MOST_KINDS);

            for (at, _) in kinds.iter().enumerate() {
                kinds.paints(&mut tiles, &[([1, 1], Painted::Kind(at))]);
            }

            kinds.paints(&mut tiles, &[([2, 2], Painted::Tile(None))]);
        }

        Verdict::of(others.iter().find(|read| read.is_ok()).unwrap_or(&read))
    });
}

#[test]
fn how_tiles_feel_in_any_text_is_read_and_written_as_the_same_or_refused() {
    let kinds = Kinds::read("grass edges 0 4").expect("kinds");
    let tiles = Tiles::read("0 1 20 .\n2 20 21 30\n. 32 16 31\n").expect("a grid");

    Fuzzer::of_text(
        ["platform grass 30-28\nopen 5\nslope 0 0.5 20\nceiling 1 0 21\nladder 31\nwhole 32\n"],
        [
            " ",
            "\n",
            "\r\n",
            "-",
            "open",
            "whole",
            "platform",
            "ladder",
            "slope",
            "ceiling",
            "grass",
            "turf",
            "0",
            "1",
            "0.3",
            "NaN",
            "-0",
            "1e-300",
            "31",
            "4294967295",
        ]
        .map(str::to_owned),
    )
    .texts(|text| {
        let read = Feels::read(text, &kinds);

        for weave in Weave::ALL {
            let on_it = Kinds::read_on(weave, "grass 0 1 2").expect("kinds");

            if let Ok(feels) = Feels::read(text, &on_it) {
                let lattice = Lattice::plain(weave);
                let felt = tiles.felt(lattice, &feels);
                let edges = tiles.edges_within(weave, &feels, [0, 0], [4, 3]);

                assert!(
                    felt.sides
                        .iter()
                        .flatten()
                        .all(|corner| corner.is_finite() && corner.abs().max_element() <= 8.0)
                );
                assert!(weave.is_square() || edges.platforms.is_empty());
                assert!(weave.is_square() || felt.ladders.is_empty());
            }
        }

        if let Ok(feels) = &read {
            let again = Feels::read(&feels.written(), &kinds).expect("how tiles feel");
            let felt = tiles.felt(Lattice::default(), feels);
            let renamed = kinds.renamed(0, "turf").expect("another name");
            let waits_for_turf = feels.passed_over().iter().any(|gone| gone.word == "turf");

            let becomes = [
                (Ok(again.clone()), &kinds),
                (
                    feels.with_a_kind_renamed(["grass", "turf"], &renamed),
                    &renamed,
                ),
                (feels.without_a_kind(&kinds, 0), &kinds.without(0)),
            ];

            assert_eq!(again.written(), feels.written());

            for (becomes, kinds) in becomes {
                let Ok(becomes) = becomes else {
                    continue;
                };

                assert!(Feels::read(&becomes.written(), kinds).is_ok());
                assert!(
                    waits_for_turf
                        || (0..64).all(|tile| becomes.of_tile(tile) == feels.of_tile(tile))
                );
            }

            for (tile, feel) in [(21, Feel::Ladder), (31, Feel::Whole)] {
                if let Ok(said) = feels.felt_as(&kinds, tile, feel) {
                    assert_eq!(said.of_tile(tile), feel);
                    assert!(
                        (0..64)
                            .filter(|other| *other != tile)
                            .all(|other| said.of_tile(other) == feels.of_tile(other))
                    );
                }
            }

            assert!(
                felt.sides
                    .iter()
                    .chain(&felt.platforms)
                    .chain(&felt.ladders)
                    .flatten()
                    .all(|corner| corner.is_finite() && corner.abs().max_element() <= 4.0)
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn cycles_of_any_text_are_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text(
        ["12-15 4\n20 21 20 23 2.5\n"],
        [
            " ",
            "\n",
            "\r\n",
            "-",
            "0",
            "63",
            "64",
            "0.5",
            "1e3",
            "NaN",
            "inf",
            "4294967295",
        ]
        .map(str::to_owned),
    )
    .texts(|text| {
        let read = Cycles::read(text);

        if let Ok(cycles) = &read {
            let again = Cycles::read(&cycles.written()).expect("cycles");

            assert_eq!(&again, cycles);
            assert!(cycles.iter().count() <= MOST_CYCLES);
            assert!(
                cycles
                    .iter()
                    .all(|cycle| cycle.frames() <= MOST_FRAMES_OF_A_CYCLE
                        && cycle.turned_by(1e6) < cycle.frames())
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_flat_shape_of_any_corners_is_cut_into_no_more_than_it_may_have_or_refused() {
    Fuzzer::of_text(
        [CORNERS],
        [
            " ", ",", "-", "0", "0 0,", "1e-6", "1e6", "1e7", "NaN", "inf", "-1 1,", "0 0, 1 0",
        ]
        .map(str::to_owned),
    )
    .texts(|text| {
        let read = corners_of(text);

        if let Ok(corners) = &read {
            let again = corners_of(&corners_written(corners)).expect("corners");

            assert_eq!(&again, corners);
            assert!(corners.len() <= MOST_CORNERS);

            for (form, round) in [
                ("polygon", 0.0),
                ("polygon", 0.3),
                ("line", 0.0),
                ("line", 0.3),
            ] {
                let cut = FlatShape {
                    form: form.to_owned(),
                    points: text.to_owned(),
                    round,
                    ..FlatShape::default()
                }
                .cut()
                .expect("it is cut");

                assert!(cut.points.len() <= MOST_POINTS + 2 * MOST_CORNERS);
                assert!(cut.points.iter().all(|point| point.is_finite()), "{cut:?}");
                assert!(
                    cut.triangles
                        .iter()
                        .flatten()
                        .chain(cut.around.iter().flatten())
                        .all(|corner| (*corner as usize) < cut.points.len())
                );
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_part_copied_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let registry = Registry::default();

    Fuzzer::of_text([A_LAMP_COPIED, A_PART_OF_ANOTHER_GAME_COPIED], words()).texts(|text| {
        let read = CopiedPart::read(text, &registry);

        if let Ok(copied) = &read {
            let written = copied.written(&registry);
            let again = CopiedPart::read(&written, &registry).expect("a part");

            assert_eq!(again.written(&registry), written);
        }

        Verdict::of(&read)
    });
}

#[test]
fn keys_of_any_text_are_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text(
        KEYS.split(BETWEEN_FILES),
        [
            " ",
            "\n",
            "\r\n",
            "-",
            "0",
            "3600",
            "3601",
            "1e7",
            "1e8",
            "NaN",
            "inf",
            "true",
            "false",
            "linear",
            "in",
            "out",
            "in-out",
            "hold",
            "bend",
            "0.4",
            "0 0 bend 0.4 -2 0.2 3\n1 1",
            "\"",
            "\\",
            "\"a.png\"",
        ]
        .map(str::to_owned),
    )
    .texts(|text| {
        let read = Keys::read(text);

        if let Ok(keys) = &read {
            let again = Keys::read(&keys.written()).expect("keys");
            let shown = keys
                .iter()
                .flat_map(|key| [key.at, key.at + 0.3])
                .filter_map(|at| keys.at(at));

            assert_eq!(&again, keys);
            assert!(keys.count() <= MOST_KEYS);
            assert!(
                keys.iter()
                    .all(|key| (0.0..=LONGEST_CUTSCENE).contains(&key.at))
            );
            assert!(shown.into_iter().all(|shown| match shown {
                Keyed::Flag(_) => true,
                Keyed::Text(text) => !text.contains(char::is_control),
                Keyed::Number(number) => number.is_finite(),
                Keyed::Three(three) => three.iter().all(|part| part.is_finite()),
            }));
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_made_clip_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let of_a_clip = [
        "from",
        "clip",
        "file",
        "begins",
        "ends",
        "pace",
        "mirrored",
        "pairs",
        "lasts",
        "joins_over",
        "travels",
        "joints",
        "pieces",
        "order",
        "shows",
        "shapes",
        "adds",
        "turn",
        "place",
        "size",
        "marks",
        "seconds",
        "tells",
        "entered",
        "in-out",
    ]
    .map(str::to_owned);

    Fuzzer::of_text([CHANGED], words().into_iter().chain(of_a_clip)).texts(|text| {
        let read = MadeClip::read(text);

        if let Ok(made) = &read {
            let again = MadeClip::read(&made.written()).expect("a made clip");
            let keyed = made.joints.values().flat_map(|joint| {
                Channel::ALL.map(|channel| (channel, joint.keys(channel).iter()))
            });

            assert_eq!(said(&again), said(made));
            assert!(made.joints.len() <= MOST_JOINTS_KEYED);
            assert!(made.marks.len() <= MOST_MARKS_OF_A_CLIP);
            assert!(made.pieces.len() <= MOST_PIECES_OF_A_FIGURE);
            assert!(made.shapes.len() <= MOST_JOINTS_KEYED);
            assert!(
                made.shapes
                    .values()
                    .flat_map(Keys::iter)
                    .all(|key| is_a_weight(&key.is))
            );
            assert!(made.pieces.values().all(|piece| {
                Swapped::ALL.into_iter().all(|swapped| {
                    piece
                        .keys(swapped)
                        .iter()
                        .all(|key| swapped.may_be(&key.is))
                })
            }));
            assert!(
                keyed
                    .into_iter()
                    .flat_map(|(channel, keys)| keys.map(move |key| (channel, key.is.clone())))
                    .all(|(channel, is)| match is {
                        Keyed::Three(three) => channel.may_be(three),
                        Keyed::Flag(_) | Keyed::Number(_) | Keyed::Text(_) => false,
                    })
            );
            assert!(
                made.taken()
                    .is_none_or(|taken| taken.file.is_empty() || is_a_name_within(&taken.file))
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_project_of_any_text_is_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text([PROJECT], words()).texts(|text| {
        let read = Project::read(text);

        if let Ok(project) = &read {
            let again = Project::read(&project.written()).expect("a project");
            let files = [&project.opens, &project.icon]
                .into_iter()
                .flatten()
                .chain(project.fonts.values());

            assert_eq!(said(&again), said(project));
            assert!(
                files
                    .flat_map(|file| Path::new(file).components())
                    .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
            );
            assert!(
                project
                    .frames_a_second
                    .is_none_or(|frames| Project::FRAMES_A_SECOND.contains(&frames))
            );
            assert!(
                project
                    .window
                    .size
                    .is_none_or(|size| size.iter().all(|side| Windowed::SIDES.contains(side)))
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_material_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let words = words().into_iter().chain(
        Material::FIELDS
            .iter()
            .map(|field| field.name.to_owned())
            .chain(["\"cut\"", "\"blended\"", "\"clay.toml\""].map(str::to_owned)),
    );

    Fuzzer::of_text([GLAZE], words).texts(|text| {
        let read = MaterialFile::read(text);

        MaterialFile::is_one(text);

        if let Ok(file) = &read {
            let again = MaterialFile::read(&file.written()).expect("a material");
            let ends = resolved(ITSELF, |_| MaterialFile::read(text));
            let over_nothing = resolved(ITSELF, |name| {
                if name == ITSELF {
                    MaterialFile::read(text)
                } else {
                    Ok(MaterialFile::default())
                }
            });

            assert_eq!(said(&again), said(file));
            assert!(MaterialFile::is_one(&file.written()));
            assert_eq!(ends.is_ok(), file.says().after.is_empty());
            assert!(over_nothing.expect("a material").made_after.len() <= MOST_MADE_AFTER);
            assert!(is_finite(&Value::Table(file.says().written())));
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_file_of_shared_values_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let words = words().into_iter().chain(
        [
            "[values.wide]",
            "is",
            "usual",
            "least",
            "most",
            "hint",
            "lights",
            "\"number\"",
            "\"colour\"",
            "\"switch\"",
            "[1.0, 0.5, 0.0]",
        ]
        .map(str::to_owned),
    );

    Fuzzer::of_text([WEATHERED], words).texts(|text| {
        let read = SharedFile::read(text);

        if let Ok(file) = &read {
            assert_eq!(
                SharedFile::read(&file.written()).expect("values"),
                file.clone()
            );
            assert!(SharedFile::is_one(&file.written()));

            for (_, value) in file.values() {
                assert_eq!(value.is.held(&value.is.usual()), Some(value.is.usual()));
            }
        }

        Verdict::of(&read)
    });
}

struct NoPictures;

impl Lent for NoPictures {
    fn read(&self, _picture: &Node, _at: Vec2) -> Option<SeenByHand> {
        None
    }

    fn shared(&self, name: &str) -> Option<value::Value> {
        (name == "rain").then_some(value::Value::Number(0.75))
    }
}

fn met_somewhere() -> Met {
    Met {
        spot: Vec2::new(0.25, 0.75),
        own: Vec3::new(0.3, 0.1, -0.2),
        world: Vec3::new(1.3, 0.1, -0.2),
        normal: Vec3::Z,
        from_the_eye: Vec3::NEG_Z,
        tangent: Vec3::X,
        bitangent: Vec3::Y,
        tint: [1.0; 4],
        seconds: 2.0,
        thing: 3,
        across: 0.001,
        steps: [(Vec3::X * 0.001, Vec2::X), (Vec3::NEG_Y * 0.001, Vec2::Y)],
    }
}

fn words_of_nodes() -> impl Iterator<Item = String> {
    let of_the_sorts = Sort::all().flat_map(|about| {
        let node = Node::new(about.sort);
        let sockets = node
            .sockets()
            .into_iter()
            .map(|socket| socket.name.into_owned());
        let outputs = node
            .outputs()
            .into_iter()
            .map(|output| format!("\"one.{}\"", output.name));

        [format!("\"{}\"", about.name)]
            .into_iter()
            .chain(about.settings.iter().map(|setting| setting.name.to_owned()))
            .chain(sockets.collect::<Vec<_>>())
            .chain(outputs.collect::<Vec<_>>())
    });

    let carried = Carries::ALL
        .iter()
        .map(|carries| format!("\"{}\"", carries.name()));

    of_the_sorts.chain(carried).chain(
        [
            "[nodes.one]",
            "[nodes.one.nodes.two]",
            "\"rain\"",
            "\"one\"",
            "\"two\"",
            "\"end\"",
        ]
        .map(str::to_owned),
    )
}

#[test]
fn a_material_of_any_nodes_is_read_and_written_as_the_same_and_told_whole_or_refused() {
    let words = words().into_iter().chain(words_of_nodes());

    Fuzzer::of_text([MOSSY, GROUPED], words).texts(|text| {
        let read = MaterialFile::read(text);

        if let Ok(file) = &read {
            let again = MaterialFile::read(&file.written()).expect("a material");

            assert_eq!(said(&again), said(file));

            if let Some(nodes) = file.nodes() {
                let told = nodes.told(As::Worn);
                let faults = nodes.faults();

                assert!(nodes.count() <= MOST_NODES);
                assert_eq!(said(&told), said(&nodes.told(As::Worn)));
                assert!(told.is_err() || nodes.end().is_some());

                if let Ok(told) = &told {
                    assert!(is_finite(&Value::Table(
                        told.values
                            .iter()
                            .map(|(name, value)| (name.clone(), value.said()))
                            .collect()
                    )));
                }

                for id in nodes.each.keys() {
                    seen_by_hand(
                        nodes,
                        (&[], &NodeWire::first_of(id.clone())),
                        vec![met_somewhere()],
                        &NoPictures,
                    )
                    .ok();
                }

                let all = nodes.each.keys().cloned().collect();
                let copied = nodes.copies(&all);

                assert_eq!(
                    said(&Copied::read(&copied.written()).expect("nodes")),
                    said(&copied)
                );

                let mut grouped = nodes.clone();

                if let Ok(group) = grouped.groups(&all) {
                    assert!(!faults.is_empty() || grouped.faults().is_empty());

                    grouped.ungroups(&group).expect("they are out again");

                    assert!(!faults.is_empty() || grouped.faults().is_empty());
                    assert_eq!(grouped.count(), nodes.count());
                }

                grouped.cuts_what_is_wrong();

                assert_eq!(grouped.laid().len(), grouped.each.len());
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn an_effect_of_any_nodes_is_read_and_written_as_the_same_and_made_whole_or_refused() {
    let words = words().into_iter().chain(words_of_nodes());

    Fuzzer::of_text([SPARKLER], words).texts(|text| {
        let read = EffectFile::read(text);

        if let Ok(file) = &read {
            let again = EffectFile::read(&file.written()).expect("an effect");

            assert_eq!(said(&again), said(file));

            let flows = file.nodes().flows("", &Given::new(), &Others::new());

            for flow in flows.iter().flatten() {
                let seen = flow.steps.run(
                    (&flow.gives, GIVEN_AT_ITS_BIRTH),
                    &|_| Vec3::ZERO,
                    &|lane| (lane % 7) as f32 / 7.0,
                );

                assert!(flow.steps.each.len() <= MOST_STEPS);
                assert!(flow.steps.at_its_birth <= flow.steps.each.len());
                assert!(
                    flow.let_go_by()
                        .is_none_or(|of| of < flows.iter().flatten().count())
                );
                assert!(
                    flow.steps
                        .held
                        .iter()
                        .flatten()
                        .all(|held| held.is_finite())
                );
                assert!(seen.iter().all(|three| three.is_finite()));
                assert!(flow.reach(Gives::Life).least.x > 0.0);
                assert!(flow.reach(Gives::Size).most.is_finite());
                assert!(flow.fastest.is_finite());
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn the_files_one_is_taken_of_are_read_of_any_text_and_written_as_the_same() {
    Fuzzer::of_text(
        ["steps/a.ogg\nsteps/b.ogg\nc.ogg"],
        ["\n", " ", "\r", "steps/a.ogg", "c.ogg"].map(str::to_owned),
    )
    .texts(|text| {
        let any = AnyOf::read(text);
        let named: BTreeSet<&str> = any.each().collect();

        assert_eq!(AnyOf::read(&any.written()), any);
        assert_eq!(named.len(), any.len());
        assert!(!named.contains(""));

        Verdict::Taken
    });
}

#[test]
fn what_is_worn_by_any_text_is_read_and_written_as_the_same() {
    Fuzzer::of_text(
        [DRESSED],
        [":", "\n", " ", "Glass", "paint.toml"].map(str::to_owned),
    )
    .texts(|text| {
        let wears = Wears::read(text);

        assert_eq!(Wears::read(&wears.written()), wears);
        assert!(wears.files().all(|file| !file.is_empty()));

        Verdict::Taken
    });
}

#[test]
fn a_manifest_of_any_text_is_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text([MANIFEST, MOD], words()).texts(|text| {
        let read = Manifest::read(text);

        if let Ok(manifest) = &read {
            let again = Manifest::read(&manifest.written()).expect("a manifest");
            let named = manifest
                .files
                .keys()
                .map(String::as_str)
                .chain(manifest.picture.as_deref())
                .chain(manifest.licence_texts());

            assert_eq!(said(&again), said(manifest));
            assert!(named.into_iter().all(is_a_name_within));
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_file_of_changes_of_any_text_alters_a_scene_and_a_table_or_is_refused() {
    let registry = Registry::default();
    let scene = Altered::read(PLACED, &registry).expect("a scene");
    let table = Altered::read(
        MANIFEST.trim_start_matches("laurus = \"pack\"\nversion = 1"),
        &registry,
    )
    .expect("a table");

    Fuzzer::of_text([ALTERS], words()).texts(|text| {
        let read = Alters::read(text);

        if let Ok(alters) = &read {
            let again = Alters::read(&alters.written()).expect("changes");

            assert_eq!(said(&again), said(alters));

            for mut altered in [scene.clone(), table.clone()] {
                altered.is_altered_by(alters, "One", &registry);
                altered.is_altered_by(&again, "Another", &registry);

                let written = altered.written();

                assert!(written.parse::<Table>().is_ok(), "{written}");
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn the_changes_between_any_two_files_lead_from_one_to_the_other_or_are_not_said() {
    let registry = Registry::default();
    let earlier = Alters::read(ALTERS).expect("changes");

    Fuzzer::of_text([SIDES], words()).texts(|text| {
        let sides: Vec<&str> = text.splitn(3, BETWEEN_FILES).collect();
        let [base, wanted, ..] = sides.as_slice() else {
            return Verdict::REFUSED;
        };

        let read = Alters::leading(base, wanted, None, &registry);

        if let Ok(Some(alters)) = &read {
            let again = Alters::read(&alters.written()).expect("changes");
            let mut altered = Altered::read(base, &registry).expect("a file");

            let met = altered.is_altered_by(&again, "", &registry);
            let more = Alters::leading(&altered.written(), wanted, None, &registry)
                .expect("both are read");

            assert_eq!(met, [], "{}", alters.written());
            assert!(more.is_some_and(|more| more.says_nothing()), "{text}");
        }

        Alters::leading(base, wanted, Some(&earlier), &registry).ok();

        Verdict::of(&read)
    });
}

#[test]
fn a_file_of_any_text_is_altered_or_refused() {
    let registry = Registry::default();
    let alters = Alters::read(ALTERS).expect("changes");

    Fuzzer::of_text([EVERY_KEY, PLACED], words()).texts(|text| {
        let read = Altered::read(text, &registry);

        if let Ok(altered) = &read {
            let mut altered = altered.clone();

            altered.is_altered_by(&alters, "One", &registry);

            assert!(altered.written().parse::<Table>().is_ok());
        }

        Verdict::of(&read)
    });
}

#[test]
fn changes_of_any_text_are_read_and_written_as_the_same_or_refused() {
    let registry = Registry::default();
    let scene = Scene::read(EVERY_KEY, &registry).expect("a scene");

    Fuzzer::of_text([SAVED], words()).texts(|text| {
        let Ok(table) = text.parse::<Table>() else {
            return Verdict::REFUSED;
        };
        let read = Changes::read(table, &registry);

        if let Ok(changes) = &read {
            let written = changes.written(&registry).to_string();
            let written = written.parse().expect("the text of a table");
            let again = Changes::read(written, &registry).expect("changes");

            assert_eq!(said(&again), said(changes));

            if let Ok(changed) = again.made_to(scene.clone()) {
                assert!(is_sound(&changed, &registry));

                lived(&changed, &registry);
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn what_is_told_in_any_bytes_is_followed_and_told_again_as_the_same_or_refused() {
    let registry = Registry::default();
    let wire = Wire::of(&registry);
    let scenes =
        [VALLEY, LANTERN, EVERY_KEY].map(|text| Scene::read(text, &registry).expect("a scene"));
    let before = Seen::default();

    let wall = |(grid, high, text): (&str, Option<u32>, &str)| {
        let mut written = Written::default().with(&Tilemap {
            grid: grid.to_owned(),
            pixels_high: high,
            metres_high: high.map(|high| high as f32 / 32.0),
            ..Tilemap::default()
        });

        written.lay(
            Tilemap::NAME,
            "tiles",
            Tiles::read(text).expect("a grid").into(),
        );
        written
    };
    let named = Id::new("wall").expect("an id");
    let mut maps = Vec::new();
    let [first, painted, grown] = [
        ("square", None, "1 1r 1 1 .\n2m . 3 4 5"),
        ("isometric", Some(48), "1 1 . 1mr .\n7rr 7rr 7rr 7rr 7rr"),
        (
            "hexagons",
            Some(20),
            "1 1 . 1 . 9l\n7ml 7 7mrr 7 7m .\n. . . . . 300",
        ),
    ]
    .map(wall);

    wire.packed(
        Telling::Comes {
            number: 1,
            id: &named,
            written: &first,
        },
        &mut maps,
    );

    for (before, after) in [(&first, &painted), (&painted, &grown)] {
        wire.packed(
            Telling::Changes {
                number: 1,
                before,
                after,
            },
            &mut maps,
        );
    }

    let told = |whole: [&Parts; 2], comes: &[(u32, &Id, &Written)]| {
        let mut bytes = Vec::new();
        let whole = Telling::Whole {
            before: whole[0],
            after: whole[1],
        };

        wire.packed(whole, &mut bytes);

        for (number, id, written) in comes {
            wire.packed(
                Telling::Comes {
                    number: *number,
                    id,
                    written,
                },
                &mut bytes,
            );
        }

        bytes
    };
    let seeds: Vec<Vec<u8>> = scenes
        .iter()
        .map(|scene| {
            let mut comes: Vec<_> = scene.entities.iter().collect();

            comes.truncate(12);

            let numbered: Vec<_> = (1..)
                .zip(comes)
                .map(|(number, (id, written))| (number, id, written))
                .collect();
            let mut bytes = told([&Parts::new(), &scene.whole], &numbered);

            for (number, _, written) in &numbered {
                wire.packed(
                    Telling::Changes {
                        number: *number,
                        before: written,
                        after: &Written::default().with(&Place::default()),
                    },
                    &mut bytes,
                );
            }

            wire.packed(Telling::Goes { number: 1 }, &mut bytes);
            bytes
        })
        .chain([maps])
        .collect();

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let mut seen = before.clone();

        let read = wire.unpacked(bytes, &mut seen);

        match &read {
            Err(_) => assert_eq!(seen, before),

            Ok(_) => {
                let comes: Vec<_> = (1..)
                    .zip(seen.ids())
                    .filter_map(|(number, id)| Some((number, id, seen.written(id)?)))
                    .collect();
                let mut again = Seen::default();

                assert!(are_sound(seen.whole(), &registry));
                assert!(
                    comes
                        .iter()
                        .all(|(.., written)| are_sound(&written.parts, &registry))
                );

                wire.unpacked(&told([&Parts::new(), seen.whole()], &comes), &mut again)
                    .expect("what was seen is told again");

                assert_eq!(said(&again.whole()), said(&seen.whole()));
                assert!(
                    seen.ids()
                        .all(|id| said(&again.written(id)) == said(&seen.written(id)))
                );
                assert!(
                    seen.ids()
                        .filter_map(|id| again.written(id).zip(seen.written(id)))
                        .all(|(again, seen)| again.grids == seen.grids)
                );
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn prefabs_of_any_text_unfold_into_what_folds_back_or_are_refused() {
    let registry = Registry::default();

    Fuzzer::of_text([PREFABS], words()).texts(|text| {
        let mut prefabs = Prefabs::default();
        let mut texts = text.splitn(FILES.len() + 1, BETWEEN_FILES);

        for (file, text) in FILES.into_iter().zip(&mut texts) {
            match Scene::read(text, &registry) {
                Ok(scene) => prefabs.keep(file.to_owned(), scene),
                Err(error) => return Verdict::refused_for(&error),
            }
        }

        let read = Scene::read(texts.next().unwrap_or_default(), &registry)
            .and_then(|scene| prefabs.unfolded(&scene, MOST_UNFOLDED));

        if let Ok(unfolded) = &read {
            let world = lived(&unfolded.scene, &registry);

            let folded = prefabs.folded(&world, &registry).expect("it folds back");
            let folded = Scene::read(&folded.written(&registry), &registry).expect("a scene");
            let again = prefabs
                .unfolded(&folded, MOST_UNFOLDED)
                .expect("it unfolds again");

            assert!(unfolded.scene.entities.len() <= MOST_UNFOLDED);
            assert_eq!(said(&lived(&again.scene, &registry)), said(&world));
        }

        Verdict::of(&read)
    });
}

fn are_told_apart_both_ways(before: &Scene, after: &Scene, registry: &Registry) {
    let written = Scene::read(&before.written(registry), registry).expect("a scene");
    let one = SceneDifference::between(before, after, registry);
    let other = SceneDifference::between(after, before, registry);
    let each = |difference: &SceneDifference, became| {
        difference
            .entities
            .iter()
            .filter(|entity| entity.became == became)
            .map(|entity| entity.id.clone())
            .collect::<Vec<_>>()
    };

    assert!(SceneDifference::between(before, before, registry).is_empty());
    assert!(SceneDifference::between(before, &written, registry).is_empty());
    assert_eq!(each(&one, Became::Added), each(&other, Became::Removed));
    assert_eq!(each(&one, Became::Removed), each(&other, Became::Added));
    assert_eq!(each(&one, Became::Changed), each(&other, Became::Changed));
    assert_eq!(one.whole.len(), other.whole.len());
}

#[test]
fn a_scene_merged_with_any_two_others_is_one_that_reads_again_whatever_is_answered() {
    let registry = Registry::default();

    Fuzzer::of_text([SIDES], words()).texts(|text| {
        let read = text
            .splitn(3, BETWEEN_FILES)
            .map(|text| Scene::read(text, &registry))
            .collect::<Result<Vec<_>>>();
        let sides = match read {
            Ok(sides) => sides,
            Err(error) => return Verdict::refused_for(&error),
        };
        let [base, ours, theirs] = sides.as_slice() else {
            return Verdict::REFUSED;
        };

        let with_itself = Merge::of(base, ours, ours, &registry).expect("a merge with itself");
        let merged = Merge::of(base, ours, theirs, &registry);

        are_told_apart_both_ways(ours, theirs, &registry);

        assert_eq!(with_itself.conflicts, []);

        if let Ok(merge) = &merged {
            let asked = merge.conflicts.len();
            let turns = (1_usize << asked.min(usize::BITS as usize - 1)).min(MOST_TURNS_ANSWERED);

            for turn in 0..turns {
                let answers: Vec<Whose> = (0..asked)
                    .map(|at| Whose::BOTH[turn >> (at % usize::BITS as usize) & 1])
                    .collect();
                let settled = merge.settled(&answers, &registry).expect("a scene").scene;
                let again = Scene::read(&settled.written(&registry), &registry).expect("a scene");

                assert!(is_sound(&settled, &registry));
                assert_eq!(said(&again), said(&settled));
            }
        }

        Verdict::of(&merged)
    });
}

fn words_of_stories() -> impl Iterator<Item = String> {
    [
        "story",
        "cast",
        "talk",
        "question",
        "if",
        "set",
        "told",
        "staged",
        "jump",
        "lines",
        "answers",
        "begins",
        "to",
        "otherwise",
        "when",
        "value",
        "by",
        "goes_on",
        "people",
        "moods",
        "chance",
        "ways",
        "weight",
        "once",
        "locked",
        "key",
        "says",
    ]
    .into_iter()
    .map(str::to_owned)
}

#[test]
fn a_story_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let words = words().into_iter().chain(words_of_stories());

    Fuzzer::of_text([PROMISE, BY_CHANCE], words).texts(|text| {
        let read = StoryFile::read(text);

        if let Ok(story) = &read {
            let again = StoryFile::read(&story.written()).expect("a story");

            assert_eq!(&again, story);
            assert!(story.nodes.len() <= story::MOST_NODES);
            assert!(
                story
                    .nodes
                    .values()
                    .all(|node| node.x.is_finite() && node.y.is_finite())
            );

            for fault in story.faults() {
                assert!(
                    fault
                        .node()
                        .is_none_or(|node| story.nodes.contains_key(node))
                );
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_cast_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let words = words().into_iter().chain(words_of_stories());

    Fuzzer::of_text([PEOPLE], words).texts(|text| {
        let read = CastFile::read(text);

        if let Ok(cast) = &read {
            assert_eq!(&CastFile::read(&cast.written()).expect("a cast"), cast);
            assert!(cast.people.len() <= story::MOST_PEOPLE);
        }

        Verdict::of(&read)
    });
}

fn sides_of(before: &str, changed: [[&str; 2]; 2]) -> String {
    let [mine, theirs] = changed.map(|[was, is]| before.replace(was, is));

    [before, &mine, &theirs].join(BETWEEN_FILES)
}

fn three_read<File>(text: &str, reads: impl Fn(&str) -> Result<File>) -> Result<Option<[File; 3]>> {
    let sides = text
        .splitn(3, BETWEEN_FILES)
        .map(reads)
        .collect::<Result<Vec<_>>>()?;

    Ok(sides.try_into().ok())
}

#[test]
fn a_story_changed_in_two_places_is_one_that_reads_again() {
    let words = words().into_iter().chain(words_of_stories());
    let seeds = [
        sides_of(
            PROMISE,
            [["You came.", "At last."], ["x = 200.0", "x = 320.0"]],
        ),
        sides_of(
            PROMISE,
            [
                ["by = -3.0", "by = -2.0"],
                ["name = \"gold\"", "name = \"silver\""],
            ],
        ),
    ];

    Fuzzer::of_text(seeds, words).texts(|text| {
        let read = three_read(text, StoryFile::read);
        let [before, mine, theirs] = match &read {
            Ok(Some(sides)) => sides,
            Ok(None) => return Verdict::REFUSED,
            Err(error) => return Verdict::refused_for(error),
        };

        let together = mine.taking_what_changed(before, theirs);
        let again = StoryFile::read(&together.written()).expect("a story");

        assert_eq!(&mine.taking_what_changed(before, before), mine);
        assert_eq!(&before.taking_what_changed(before, theirs), theirs);
        assert_eq!(again, together);

        Verdict::of(&read)
    });
}

#[test]
fn a_cast_changed_in_two_places_is_one_that_reads_again() {
    let words = words().into_iter().chain(words_of_stories());
    let seeds = [sides_of(
        PEOPLE,
        [
            ["\"Mira\"", "\"Mira of the gate\""],
            ["mira-glad", "mira-smiles"],
        ],
    )];

    Fuzzer::of_text(seeds, words).texts(|text| {
        let read = three_read(text, CastFile::read);
        let [before, mine, theirs] = match &read {
            Ok(Some(sides)) => sides,
            Ok(None) => return Verdict::REFUSED,
            Err(error) => return Verdict::refused_for(error),
        };

        let together = mine.taking_what_changed(before, theirs);
        let again = CastFile::read(&together.written()).expect("a cast");

        assert_eq!(&mine.taking_what_changed(before, before), mine);
        assert_eq!(&before.taking_what_changed(before, theirs), theirs);
        assert_eq!(again, together);

        Verdict::of(&read)
    });
}

#[test]
fn a_surface_of_any_slang_is_read_into_whole_nodes_or_refused() {
    let seeds = [
        include_str!("../../../scenes/shaders/mossy.slang"),
        include_str!("../../../scenes/shaders/flagstones.slang"),
        include_str!("../../../scenes/puddles/materials/plaster.slang"),
    ];
    let words = [
        "for",
        "while",
        "if",
        "else",
        "return",
        "(",
        ")",
        "{",
        "}",
        "[",
        "]",
        ";",
        "?",
        ":",
        "+=",
        "float3",
        "struct Properties",
        "surfaceAt",
        "place",
        "my.",
        "Surface",
        "#define",
        "#include",
        "import",
        "/*",
        "//",
        "\"",
        "static const",
        "inout",
        "0x",
        "1e999",
    ];

    Fuzzer::of_text(seeds, words.into_iter().map(str::to_owned)).texts(|text| {
        let read = Nodes::untold(
            &[WrittenText {
                name: "surface.slang",
                says: text,
            }],
            &Values::default(),
        );

        if let Ok(read) = &read {
            assert!(read.nodes.count() <= MOST_NODES);
            assert_eq!(
                &Nodes::read(read.nodes.table()).expect("nodes"),
                &read.nodes
            );
            assert!(read.nodes.faults().is_empty());
            assert!(read.nodes.told(As::Read).is_ok());
            assert!(read.nodes.told(As::Worn).is_ok());
        }

        Verdict::of(&read)
    });
}
