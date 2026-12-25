use std::{fmt::Write as _, fs, path::Path, thread, time::Duration};

use glam::{Vec2, Vec3};
use laurus_runtime::{
    Capture, Filming, Game, Gpu, MaterialDrafts, Opened, Portraits, Roots, SharedValues, Size,
    Stage, Workshop, captured, cooked_ahead, exported,
};
use laurus_scene::{
    Id, Material, MaterialFile, SharedFile, Value,
    nodes::{As, Carries, Lent, Making, Met, Node, Nodes, Seen, Sort, Wire, Written, seen_by_hand},
};

#[path = "../../laurus-scene/src/nodes/untold/tests/halfway.rs"]
mod halfway;

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, gpu_checking_every_shader_it_uses, shown},
};

pub const HEAD: &str = "laurus = \"material\"\nversion = 1\n";
const ACROSS: u32 = 257;
const APART: f32 = 1.2;
const EYE_STANDS_AT: f32 = 14.0;
const FIELD: f32 = 45.0;
const SQUARES_A_ROW: usize = 9;
const SPOT_IN_THE_MIDDLE: Vec2 = Vec2::new(0.3, 0.2);
const TINT: [f32; 4] = [0.2, 0.4, 0.6, 0.5];
pub const RED: [bool; 3] = [true, false, false];
pub const GREEN: [bool; 3] = [false, true, false];
pub const BLUE: [bool; 3] = [false, false, true];
const LONG_ENOUGH: usize = 400;
const COLOUR_PICTURE: [u8; 4] = [188, 99, 40, 255];
const RELIEF_PICTURE: [u8; 4] = [160, 144, 250, 255];
const FINISH_PICTURE: [u8; 4] = [255, 179, 77, 255];
const DATA_PICTURE: [u8; 4] = [51, 102, 204, 255];

const A_PROJECT: &str =
    "laurus = \"project\"\nversion = 1\nname = \"Squares\"\nvalues = \"values.toml\"\n";
pub const SHARED: &str = r#"laurus = "values"
version = 1

[values.bright]
is = "number"
usual = 100.0
least = 0.0
most = 1000.0

[values.glows]
is = "colour"
usual = [0.0, 1.0, 0.0]

[values.isNight]
is = "switch"
usual = true

[values.rain]
is = "number"
usual = 0.375
"#;

const SQUARE: &str = r#"{
    "asset": { "version": "2.0" },
    "buffers": [{ "uri": "tile.bin", "byteLength": 156 }],
    "bufferViews": [
        { "buffer": 0, "byteLength": 48 },
        { "buffer": 0, "byteOffset": 48, "byteLength": 32 },
        { "buffer": 0, "byteOffset": 80, "byteLength": 64 },
        { "buffer": 0, "byteOffset": 144, "byteLength": 12 }
    ],
    "accessors": [
        {
            "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
            "min": [0, 0, 0], "max": [1, 1, 0]
        },
        { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2" },
        { "bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC4" },
        { "bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR" }
    ],
    "materials": [{ "pbrMetallicRoughness": { "baseColorFactor": [0, 0, 0, 1] }, "alphaMode": "BLEND" }],
    "meshes": [{
        "primitives": [{
            "attributes": { "POSITION": 0, "TEXCOORD_0": 1, "COLOR_0": 2 }, "indices": 3, "material": 0
        }]
    }],
    "nodes": [{ "mesh": 0 }],
    "scenes": [{ "nodes": [0] }],
    "scene": 0
}"#;

const EVERY_KIND_OF_NODE: &str = r#"
[nodes.half]
is = "number"
usual = 0.5

[nodes.third]
is = "number"
usual = 0.3333
offered = false

[nodes.tone]
is = "colour"
usual = [0.8, 0.4, 0.1]

[nodes.other]
is = "colour"
usual = [0.1, 0.3, 0.9]

[nodes.on]
is = "switch"

[nodes.at]
is = "together"
x = 0.37
y = 1.21
z = -2.6

[nodes.rain]
is = "shared"
reads = "rain"

[nodes.glows]
is = "shared"
reads = "glows"
of = "colour"

[nodes.night]
is = "shared"
reads = "isNight"
of = "switch"

[nodes.where]
is = "place"

[nodes.parts]
is = "apart"
value = "where.own"

[nodes.varied]
is = "apart"
value = "where.varied"

[nodes.laid]
is = "tiled"
across = 3.0
down = 0.5
turned = 30.0
moved = [0.2, 0.4]

[nodes.plain]
is = "spot"

[nodes.elsewhere]
is = "sides"
repeats = 2.0

[nodes.over-the-world]
is = "sides"
of = "world"

[nodes.painted]
is = "picture"
file = "pictures/colour.png"

[nodes.painted-on-sides]
is = "picture"
file = "pictures/colour.png"
where = "elsewhere"

[nodes.leaning]
is = "picture"
file = "pictures/relief.png"
holds = "relief"
strength = 1.5

[nodes.leaning-on-sides]
is = "picture"
file = "pictures/relief.png"
holds = "relief"
where = "over-the-world"

[nodes.finished]
is = "picture"
file = "pictures/finish.png"
holds = "finish"

[nodes.told]
is = "picture"
file = "pictures/data.png"
holds = "data"
where = "laid"

[nodes.again]
is = "picture"
from = "told.picture"
holds = "data"

[nodes.unlaid]
is = "picture"

[nodes.unlaid-relief]
is = "picture"
holds = "relief"

[nodes.facing]
is = "facing"

[nodes.facing-as-it-leans]
is = "facing"
normal = "bumps"
sharpness = 1.5

[nodes.corner]
is = "tint"

[nodes.fast]
is = "seconds"
rate = 2.0

[nodes.slow]
is = "seconds"

[nodes.slow-twice]
is = "reckon"
way = "multiply"
a = "slow"
b = 2.0

[nodes.added]
is = "reckon"
of = "colour"
a = "tone"
b = "half"

[nodes.taken-away]
is = "reckon"
way = "subtract"
a = "fast"
b = "slow-twice"

[nodes.of-its-own]
is = "reckon"
way = "subtract"
a = "varied.x"
b = "varied.y"

[nodes.times]
is = "reckon"
way = "multiply"
of = "two"
a = [0.5, 0.25]
b = "third"

[nodes.divided]
is = "reckon"
way = "divide"
of = "three"
a = [1.0, 2.0, 3.0]
b = [4.0, 0.0, -2.0]

[nodes.to-the-power]
is = "reckon"
way = "power"
of = "three"
a = [0.25, 0.0, -2.0]
b = 0.5

[nodes.least]
is = "reckon"
way = "least"
of = "colour"
a = "tone"
b = "other"

[nodes.greatest]
is = "reckon"
way = "greatest"
of = "colour"
a = "tone"
b = "other"

[nodes.left-over]
is = "reckon"
way = "remainder"
of = "three"
a = [5.5, -5.5, 1.0]
b = [2.0, 2.0, 0.0]

[nodes.over]
is = "shaped"
a = 0.3

[nodes.held]
is = "shaped"
way = "held"
of = "three"
a = [-0.4, 0.4, 1.4]

[nodes.eased]
is = "shaped"
way = "eased"
a = 0.3

[nodes.size]
is = "shaped"
way = "size"
a = -0.7

[nodes.opposite]
is = "shaped"
way = "opposite"
a = -0.7

[nodes.whole]
is = "shaped"
way = "whole"
a = -1.3

[nodes.fraction]
is = "shaped"
way = "fraction"
a = -1.3

[nodes.sine]
is = "shaped"
way = "sine"
a = 1.1

[nodes.cosine]
is = "shaped"
way = "cosine"
a = 1.1

[nodes.root]
is = "shaped"
way = "root"
of = "three"
a = [0.49, -1.0, 2.0]

[nodes.mixed]
is = "mix"
a = "tone"
b = "other"
share = 0.25

[nodes.mixed-by-the-switch]
is = "mix"
of = "number"
a = 0.2
b = 0.9
share = "on"

[nodes.stretched]
is = "remap"
value = 0.3
from_least = 0.2
from_most = 0.6
to_least = 1.0
to_most = 0.0

[nodes.stretched-past-its-end]
is = "remap"
held = false
value = 0.8
from_least = 0.2
from_most = 0.6

[nodes.ramped]
is = "ramp"
value = "third"
stops = [[0.1, 1.0, 0.0, 0.0], [0.3, 0.0, 1.0, 0.0], [0.7, 0.2, 0.4, 0.9]]

[nodes.ramped-softly]
is = "ramp"
value = "third"
eased = true
stops = [[0.1, 1.0, 0.0, 0.0], [0.3, 0.0, 1.0, 0.0], [0.7, 0.2, 0.4, 0.9]]

[nodes.bent]
is = "curve"
value = "third"
stops = [[0.0, 0.2], [0.5, 0.8], [0.5, 0.1], [1.0, 0.0]]

[nodes.bent-past-a-step]
is = "curve"
value = 0.6
stops = [[0.0, 0.2], [0.5, 0.8], [0.5, 0.1], [1.0, 0.0]]

[nodes.taken-apart]
is = "apart"
value = "tone"

[nodes.grain]
is = "noise"
where = "at"
scale = 3.0

[nodes.coarse]
is = "noise"
where = "at"
detail = 1

[nodes.crazed]
is = "cells"
where = "at"
scale = 5.0

[nodes.slope]
is = "relief"
height = "parts.x"
deep = 0.6

[nodes.slope-down]
is = "relief"
height = "parts.y"
deep = 0.3

[nodes.bumps]
is = "relief"
height = "parts.x"
deep = 1.0

[nodes.painted-slope]
is = "relief"
height = "unwound.x"
deep = 0.4

[nodes.unwound]
is = "apart"
value = "plain"

[nodes.paint]
is = "surface"
colour = "tone"
metal = 0.3
roughness = 0.4
reflectance = 0.05
occlusion = 0.7
normal = "slope"
glow = "other"
nits = 2.0
opacity = 0.7
lets_through = 0.2

[nodes.primer]
is = "surface"

[nodes.coat]
is = "layer"
under = "paint"
over = "primer"
share = 0.3

[nodes.gather]
is = "group"
first = "tone"
second = 0.4

[nodes.gather.nodes.first]
is = "takes"
of = "colour"

[nodes.gather.nodes.second]
is = "takes"

[nodes.gather.nodes.both]
is = "reckon"
way = "multiply"
of = "colour"
a = "first"
b = "second"

[nodes.gather.nodes.out]
is = "gives"
of = "colour"
value = "both"
"#;

const TOLD_WITHIN: &[(&str, f32)] = &[
    ("half", 1e-4),
    ("third", 1e-4),
    ("tone", 1e-4),
    ("on", 1e-4),
    ("at", 1e-4),
    ("rain", 1e-4),
    ("glows", 1e-4),
    ("night", 1e-4),
    ("where.own", 0.04),
    ("where.world", 0.04),
    ("where.normal", 1e-3),
    ("where.own_normal", 1e-3),
    ("parts.x", 0.04),
    ("plain", 0.03),
    ("laid", 0.06),
    ("painted.colour", 0.02),
    ("painted.alpha", 0.02),
    ("painted-on-sides.colour", 0.02),
    ("leaning", 0.02),
    ("leaning-on-sides", 0.02),
    ("finished.roughness", 0.02),
    ("finished.metal", 0.02),
    ("told", 0.02),
    ("again", 0.02),
    ("unlaid.colour", 1e-4),
    ("unlaid-relief.normal", 1e-2),
    ("facing.facing", 5e-3),
    ("facing.edge", 5e-3),
    ("facing-as-it-leans.edge", 0.02),
    ("corner.colour", 0.01),
    ("corner.alpha", 0.01),
    ("added", 1e-4),
    ("taken-away", 1e-3),
    ("of-its-own", 0.06),
    ("times", 1e-4),
    ("divided", 1e-4),
    ("to-the-power", 1e-4),
    ("least", 1e-4),
    ("greatest", 1e-4),
    ("left-over", 1e-4),
    ("over", 1e-4),
    ("held", 1e-4),
    ("eased", 1e-4),
    ("size", 1e-4),
    ("opposite", 1e-4),
    ("whole", 1e-4),
    ("fraction", 1e-4),
    ("sine", 1e-3),
    ("cosine", 1e-3),
    ("root", 1e-3),
    ("mixed", 1e-4),
    ("mixed-by-the-switch", 1e-4),
    ("stretched", 1e-4),
    ("stretched-past-its-end", 1e-4),
    ("ramped", 1e-4),
    ("ramped-softly", 1e-4),
    ("bent", 1e-4),
    ("bent-past-a-step", 1e-4),
    ("taken-apart.x", 1e-4),
    ("taken-apart.z", 1e-4),
    ("taken-apart.light", 1e-3),
    ("grain", 1e-3),
    ("coarse", 1e-3),
    ("crazed.edge", 2e-3),
    ("crazed.middle", 2e-3),
    ("crazed.chance", 1e-4),
    ("slope", 0.01),
    ("slope-down", 0.01),
    ("painted-slope", 0.01),
    ("paint", 0.01),
    ("primer", 0.01),
    ("coat", 0.01),
    ("gather", 1e-4),
];

const SORTS_SEEN_BY_WHAT_THEY_LEAD_TO: [Sort; 6] = [
    Sort::Seconds,
    Sort::End,
    Sort::Code,
    Sort::Takes,
    Sort::Gives,
    Sort::Sides,
];

struct Pictures;

impl Lent for Pictures {
    fn read(&self, picture: &Node, _: Vec2) -> Option<Seen> {
        let whole = match picture.text("file").as_str() {
            "pictures/colour.png" => COLOUR_PICTURE,
            "pictures/relief.png" => RELIEF_PICTURE,
            "pictures/finish.png" => FINISH_PICTURE,
            "pictures/data.png" => DATA_PICTURE,
            _ => return None,
        }
        .map(|part| f32::from(part) / 255.0);

        Some(if picture.text("holds") == "colour" {
            [
                whole[0].powf(2.2),
                whole[1].powf(2.2),
                whole[2].powf(2.2),
                whole[3],
            ]
        } else {
            whole
        })
    }

    fn shared(&self, name: &str) -> Option<Value> {
        let shared = SharedFile::read(SHARED).expect("values");

        shared.get(name).map(|shared| shared.is.usual())
    }
}

fn wire(text: &str) -> Wire {
    let (from, gives) = text
        .split_once('.')
        .map_or((text, None), |(from, gives)| (from, Some(gives)));

    Wire {
        from: Id::new(from).expect("an id"),
        gives: gives.map(str::to_owned),
    }
}

fn nodes_of(text: &str) -> Nodes {
    MaterialFile::read(text)
        .expect("a material")
        .nodes()
        .expect("nodes")
        .clone()
}

fn stands_at(nth: usize) -> Vec3 {
    let middle = (SQUARES_A_ROW - 1) as f32 / 2.0;
    let [across, down] = [nth % SQUARES_A_ROW, nth / SQUARES_A_ROW];

    Vec3::new(
        (across as f32 - middle) * APART,
        (middle - down as f32) * APART,
        0.0,
    )
}

fn met_in_the_middle(nth: usize) -> Met {
    let world = stands_at(nth);
    let step = 0.05;

    Met {
        spot: SPOT_IN_THE_MIDDLE,
        own: Vec3::ZERO,
        world,
        normal: Vec3::Z,
        from_the_eye: world - Vec3::Z * EYE_STANDS_AT,
        tangent: Vec3::X,
        bitangent: Vec3::Y,
        tint: TINT,
        seconds: 5.0,
        thing: 7,
        across: 0.05,
        steps: [
            (Vec3::X * step, Vec2::X * step * 0.6),
            (Vec3::NEG_Y * step, Vec2::Y * step * 0.2),
        ],
    }
}

fn tells_whether_it_is(gives: Carries, wired: &str, seen: Seen, within: f32) -> String {
    let [x, y, z, _] = seen;
    let as_three = match gives {
        Carries::Number => "float3(seen, 0.0, 0.0)",
        Carries::Switch => "float3(seen ? 1.0 : 0.0, 0.0, 0.0)",
        Carries::Two => "float3(seen, 0.0)",
        Carries::Spot => "float3(seen.at, 0.0)",

        Carries::Surface => {
            "(seen.colour * seen.occlusion * lerp(0.25, 1.0, saturate(dot(seen.normal, -normalize(place.fromTheEye)))) \
             + seen.glow / (1.0 + seen.glow)) * seen.alpha"
        }

        _ => "seen",
    };

    format!(
        r#"
[nodes.end]
is = "end"
surface = "tells"

[nodes.tells]
is = "code"
takes = ["seen: {}"]
gives = "surface"
seen = "{wired}"
text = """
Surface told = Surface(place);
bool holds = all(abs({as_three} - float3({x:?}, {y:?}, {z:?})) <= {within:?});
told.colour = 0.0;
told.reflectance = 0.0;
told.glow = holds ? float3(0.0, 100.0, 0.0) : float3(100.0, 0.0, 0.0);
return told;"""
"#,
        gives.name()
    )
}

fn picture_into(path: &Path, colour: [u8; 4]) {
    const SIDE: u32 = 16;

    let file = fs::File::create(path).expect("a file");
    let mut encoder = png::Encoder::new(file, SIDE, SIDE);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&colour.repeat((SIDE * SIDE) as usize)))
        .expect("a picture");
}

fn a_tile() -> Vec<u8> {
    let places = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0_f32],
    ];
    let spots = [[0.0, 0.3], [0.6, 0.3], [0.6, 0.1], [0.0, 0.1_f32]];
    let corners: [u16; 6] = [0, 1, 2, 0, 2, 3];

    places
        .as_flattened()
        .iter()
        .chain(spots.as_flattened())
        .chain([TINT; 4].as_flattened())
        .flat_map(|part| part.to_le_bytes())
        .chain(corners.iter().flat_map(|corner| corner.to_le_bytes()))
        .collect()
}

pub fn set_up(materials: &[String]) -> Scratch {
    let scratch = Scratch::with_a_scene();
    let mut scene = format!(
        "laurus = \"scene\"\nversion = 1\n\n[sky]\nlux = 0.0\n\n[entities.eyes]\nplace = {{ at = [0.0, 0.0, {EYE_STANDS_AT}] }}\nview = {{ field = {FIELD}, stops = 10.0 }}\n"
    );

    fs::create_dir_all(scratch.path("pictures")).expect("a folder");
    fs::write(scratch.path("models/tile.bin"), a_tile()).expect("a buffer");
    fs::write(scratch.path("models/tile.gltf"), SQUARE).expect("a model");

    for (file, colour) in [
        ("colour", COLOUR_PICTURE),
        ("relief", RELIEF_PICTURE),
        ("finish", FINISH_PICTURE),
        ("data", DATA_PICTURE),
    ] {
        picture_into(&scratch.path(&format!("pictures/{file}.png")), colour);
    }

    for (nth, material) in materials.iter().enumerate() {
        let Vec3 { x, y, z } = stands_at(nth) - Vec3::new(0.5, 0.5, 0.0);

        fs::write(scratch.path(&format!("made-{nth}.toml")), material).expect("a material");
        writeln!(
            scene,
            "\n[entities.square-{nth}]\nplace = {{ at = [{x:?}, {y:?}, {z:?}] }}\nmodel = {{ file = \"models/tile.gltf\", wears = \"made-{nth}.toml\" }}"
        )
        .expect("a scene");
    }

    fs::write(scratch.path("scene.toml"), scene).expect("a scene");
    fs::write(scratch.path("project.toml"), A_PROJECT).expect("a project");
    fs::write(scratch.path("values.toml"), SHARED).expect("values");

    scratch
}

pub fn opened(scratch: &Scratch, gpu: &Gpu) -> Stage {
    Stage::open(
        gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene")
}

pub fn pixels_in_the_middle(
    stage: &mut Stage,
    gpu: &Gpu,
    scratch: &Scratch,
    squares: usize,
) -> Vec<[u8; 3]> {
    let into = &scratch.path("shown.png");
    let capture = Capture {
        view: Some("eyes"),
        size: Size {
            width: ACROSS,
            height: ACROSS,
        },
        frames: 1,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    let (info, pixels) = shown(into);
    let half = ACROSS as f32 / 2.0;
    let a_metre = half / (EYE_STANDS_AT * (FIELD / 2.0).to_radians().tan());

    (0..squares)
        .map(|nth| {
            let Vec3 { x, y, .. } = stands_at(nth);

            let [across, down] = [half + x * a_metre, half - y * a_metre].map(|at| at as usize);

            let at = down * info.line_size + across * 3;

            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
        .collect()
}

pub fn strongest([red, green, blue]: [u8; 3]) -> [bool; 3] {
    let most = red.max(green).max(blue);

    [red, green, blue].map(|part| part == most && most > 100)
}

pub fn goes_on_until(stage: &mut Stage, holds: impl Fn(&Stage) -> bool) -> bool {
    (0..LONG_ENOUGH).any(|_| {
        thread::sleep(Duration::from_millis(20));
        stage.advance(Duration::ZERO);

        holds(stage)
    })
}

pub fn surfaces_kept(scratch: &Scratch) -> usize {
    fs::read_dir(scratch.path("library/surfaces")).map_or(0, Iterator::count)
}

#[test]
fn every_node_draws_what_its_arithmetic_says_by_hand() {
    if gpu_is_skipped() {
        return;
    }

    let nodes = nodes_of(&format!("{HEAD}{EVERY_KIND_OF_NODE}"));

    for about in Sort::all_of(Making::Material)
        .filter(|about| !SORTS_SEEN_BY_WHAT_THEY_LEAD_TO.contains(&about.sort))
    {
        assert!(
            TOLD_WITHIN
                .iter()
                .any(|(wired, _)| nodes.each[&wire(wired).from].is == about.sort),
            "no {} is drawn",
            about.name
        );
    }

    let mut materials: Vec<String> = TOLD_WITHIN
        .iter()
        .enumerate()
        .map(|(nth, (wired, within))| {
            let (seen, gives) = seen_by_hand(
                &nodes,
                (&[], &wire(wired)),
                vec![met_in_the_middle(nth)],
                &Pictures,
            )
            .unwrap_or_else(|why| panic!("{wired}: {why:?}"));
            let gives = if *wired == "plain" || *wired == "laid" {
                Carries::Spot
            } else {
                gives
            };

            format!(
                "{HEAD}{EVERY_KIND_OF_NODE}{}",
                tells_whether_it_is(gives, wired, seen[0], *within)
            )
        })
        .collect();

    materials.push(format!(
        "{HEAD}{EVERY_KIND_OF_NODE}{}",
        tells_whether_it_is(Carries::Number, "half", [0.6, 0.0, 0.0, 0.0], 0.01)
    ));

    let scratch = set_up(&materials);
    let gpu = gpu_checking_every_shader_it_uses();

    let mut stage = opened(&scratch, &gpu);

    let seen: Vec<[bool; 3]> = pixels_in_the_middle(&mut stage, &gpu, &scratch, materials.len())
        .into_iter()
        .map(strongest)
        .collect();

    let wrong: Vec<&str> = TOLD_WITHIN
        .iter()
        .zip(&seen)
        .filter(|(_, seen)| **seen != GREEN)
        .map(|((wired, _), _)| *wired)
        .collect();

    assert_eq!(wrong, Vec::<&str>::new());
    assert_eq!(seen.last(), Some(&RED));
    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const LIT: &str = r#"
[nodes.end]
is = "end"
surface = "lit"

[nodes.lit]
is = "surface"
colour = [0.0, 0.0, 0.0]
reflectance = 0.0
glow = "light"
nits = "bright"

[nodes.bright]
is = "number"
usual = 100.0
most = 1000.0
offered = false

[nodes.light]
is = "colour"
usual = [0.0, 1.0, 0.0]

[nodes.other]
is = "colour"
usual = [0.0, 0.0, 1.0]
offered = false
"#;

fn sets(file: &MaterialFile, node: &str, field: &str, said: Value) -> MaterialFile {
    let mut changed = file.clone();
    let mut nodes = file.nodes().expect("nodes").clone();

    let node = nodes
        .each
        .get_mut(&Id::new(node).expect("an id"))
        .expect("a node");

    node.says.insert(field.to_owned(), said.into());
    changed.is_made_of(Some(nodes));

    changed
}

fn wires(file: &MaterialFile, node: &str, socket: &str, from: &str) -> MaterialFile {
    let mut changed = file.clone();
    let mut nodes = file.nodes().expect("nodes").clone();

    let node = nodes
        .each
        .get_mut(&Id::new(node).expect("an id"))
        .expect("a node");

    node.says.insert(socket.to_owned(), wire(from).into());
    changed.is_made_of(Some(nodes));

    changed
}

#[test]
fn a_number_of_a_node_changes_the_picture_at_once_and_a_wire_once_it_is_compiled() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up(&[format!("{HEAD}{LIT}")]);
    let gpu = gpu();
    let file = MaterialFile::read(&format!("{HEAD}{LIT}")).expect("a material");

    let mut stage = opened(&scratch, &gpu);
    let seen = |stage: &mut Stage| strongest(pixels_in_the_middle(stage, &gpu, &scratch, 1)[0]);
    let drafts = |stage: &mut Stage, file: &MaterialFile| {
        stage.drafts_a_material("made-0.toml", Some(file.clone()));
        stage.advance(Duration::ZERO);

        stage.is_bringing().is_some()
    };

    let as_written = seen(&mut stage);

    let of_another_light = sets(&file, "light", "usual", Value::Three([1.0, 0.0, 0.0]));
    let brings_for_a_light = drafts(&mut stage, &of_another_light);
    let relit = seen(&mut stage);

    let out = sets(&of_another_light, "bright", "usual", Value::Number(0.0));
    let brings_for_a_number = drafts(&mut stage, &out);
    let unlit = seen(&mut stage);
    let kept_before_a_wire = surfaces_kept(&scratch);

    let rewired = wires(&of_another_light, "lit", "glow", "other");
    let brings_for_a_wire = drafts(&mut stage, &rewired);
    let is_brought = goes_on_until(&mut stage, |stage| stage.is_bringing().is_none());
    let through_another_wire = seen(&mut stage);

    let broken = wires(&rewired, "lit", "glow", "gone");
    let brings_for_a_fault = drafts(&mut stage, &broken);
    let is_told = goes_on_until(&mut stage, |stage| stage.missing().contains("made-0.toml"));
    let while_it_is_broken = seen(&mut stage);

    drafts(&mut stage, &rewired);

    let is_mended = goes_on_until(&mut stage, |stage| stage.missing().is_empty());

    assert_eq!(as_written, GREEN);
    assert!(!brings_for_a_light);
    assert_eq!(relit, RED);
    assert!(!brings_for_a_number);
    assert_eq!(unlit, [false; 3]);
    assert_eq!(kept_before_a_wire, 1);
    assert!(brings_for_a_wire && is_brought);
    assert_eq!(through_another_wire, BLUE);
    assert_eq!(surfaces_kept(&scratch), 2);
    assert!(brings_for_a_fault && is_told);
    assert_eq!(while_it_is_broken, BLUE);
    assert!(is_mended);
    assert!(
        Workshop::of_this_process()
            .said_of("made-0.toml")
            .is_empty()
    );
}

#[test]
fn a_material_made_after_one_of_nodes_sets_what_it_offers_and_nothing_else_of_it() {
    if gpu_is_skipped() {
        return;
    }

    let after = |values: &str| format!("{HEAD}after = \"made-0.toml\"\n\n[values]\n{values}");
    let scratch = set_up(&[
        format!("{HEAD}{LIT}"),
        after("light = [1.0, 0.0, 0.0]\n"),
        after("other = [1.0, 0.0, 0.0]\n"),
    ]);
    let gpu = gpu();

    let mut stage = opened(&scratch, &gpu);

    let seen: Vec<[bool; 3]> = pixels_in_the_middle(&mut stage, &gpu, &scratch, 3)
        .into_iter()
        .map(strongest)
        .collect();

    assert_eq!(seen, [GREEN, RED, GREEN]);
    assert_eq!(surfaces_kept(&scratch), 1);
}

#[test]
fn a_graph_of_more_numbers_than_can_be_held_is_worn_all_the_same() {
    const TURNS: usize = 90;

    if gpu_is_skipped() {
        return;
    }

    let mut text = LIT.replace("\"light\"", &format!("\"turn-{}\"", TURNS - 1));

    for nth in 0..TURNS {
        let from = nth.checked_sub(1).map_or_else(
            || "[0.0, 0.0, 1.0]".to_owned(),
            |before| format!("\"turn-{before}\""),
        );
        let into = if nth == TURNS - 1 {
            "[1.0, 0.0, 0.0]"
        } else {
            "[0.0, 0.0, 1.0]"
        };

        write!(
            text,
            "\n[nodes.turn-{nth}]\nis = \"mix\"\na = {from}\nb = {into}\nshare = 1.0\n"
        )
        .expect("a node");
    }

    let scratch = set_up(&[format!("{HEAD}{text}")]);
    let gpu = gpu();

    let mut stage = opened(&scratch, &gpu);

    assert_eq!(
        strongest(pixels_in_the_middle(&mut stage, &gpu, &scratch, 1)[0]),
        RED
    );
}

#[test]
fn nodes_that_never_worked_are_seen_as_code_that_does_not_and_say_where_they_are_wrong() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let ring = "\n[nodes.round]\nis = \"shaped\"\na = \"round\"\n";

    for (text, says) in [
        (LIT.replace("\"light\"", "\"gone\""), "lit"),
        (LIT.replace("\"light\"", "\"lit\""), "lit"),
        (
            format!("{}{ring}", LIT.replace("\"bright\"", "\"round\"")),
            "round",
        ),
        (LIT.replace("is = \"end\"", "is = \"noise\""), "surface"),
    ] {
        let scratch = set_up(&[format!("{HEAD}{text}")]);
        let mut stage = opened(&scratch, &gpu);

        let is_of_the_look_of_that =
            strongest(pixels_in_the_middle(&mut stage, &gpu, &scratch, 1)[0]);
        let missing: Vec<String> = stage.missing().into_iter().collect();
        let said = Workshop::of_this_process().said_of("made-0.toml");

        assert_ne!(is_of_the_look_of_that, GREEN);
        assert_eq!(missing, ["made-0.toml"], "{says}");
        assert!(said.is_empty(), "{said:?}");
    }
}

fn as_slang(file: &MaterialFile) -> (String, String) {
    let told = file.nodes().expect("nodes").told(As::Read).expect("a text");

    let mut taken = MaterialFile::saying(Material {
        code: "taken.slang".to_owned(),
        ..Material::default()
    });

    for (name, value) in told.values {
        taken.sets_a_value(&name, value).expect("a value");
    }

    (told.text, taken.written())
}

const MANY_COLOURS: &str = r#"
[nodes.end]
is = "end"
surface = "lit"

[nodes.lit]
is = "surface"
colour = [0.0, 0.0, 0.0]
reflectance = 0.0
glow = "painted.colour"
nits = "spread"

[nodes.painted]
is = "picture"
file = "pictures/colour.png"

[nodes.spread]
is = "remap"
value = "grain"
to_least = 200.0
to_most = 400.0

[nodes.grain]
is = "noise"
scale = 9.0
"#;

#[test]
fn a_graph_told_as_slang_to_be_read_is_the_same_picture() {
    if gpu_is_skipped() {
        return;
    }

    let of_nodes = format!("{HEAD}{MANY_COLOURS}");
    let file = MaterialFile::read(&of_nodes).expect("a material");
    let (text, taken) = as_slang(&file);

    let scratch = set_up(&[of_nodes, taken]);
    let gpu = gpu();

    fs::write(scratch.path("taken.slang"), &text).expect("a text");

    let mut stage = opened(&scratch, &gpu);

    let seen = pixels_in_the_middle(&mut stage, &gpu, &scratch, 2);

    assert!(stage.missing().is_empty(), "{:?}\n{text}", stage.missing());
    assert!(seen[0][0] > 90, "{seen:?}");
    assert!(
        seen[0]
            .iter()
            .zip(seen[1])
            .all(|(one, other)| one.abs_diff(other) <= 2),
        "{seen:?}"
    );
}

#[test]
fn a_node_may_be_called_by_any_word_that_means_something_to_the_compiler() {
    let words = [
        "surface",
        "place",
        "my",
        "float",
        "float3",
        "int2",
        "struct",
        "return",
        "noise",
        "grained",
        "layered",
        "colour",
        "import",
        "laurus",
        "properties",
        "surface-at",
        "half",
        "matrix",
        "in",
        "out",
        "if",
        "true",
        "this",
        "extension",
        "where",
        "func",
        "let",
        "var",
        "picture",
        "sides",
        "spot",
        "number",
        "switch",
        "hint",
        "main",
        "lerp",
        "abs",
        "sampler",
        "each",
        "expand",
    ];
    let scratch = Scratch::with_a_scene();
    let roots = Roots::of(&scratch.path("scene.toml"), None, &scratch.path("nowhere"));
    let library = laurus_asset::Library::in_folder(scratch.path("library"));

    let mut text = format!(
        "{HEAD}\n[nodes.end-of-it]\nis = \"end\"\nsurface = \"worn\"\n\n[nodes.worn]\nis = \"surface\"\nmetal = \"after-{}\"\n",
        words.len() - 1
    );

    for (nth, word) in words.iter().enumerate() {
        let before = nth.checked_sub(1).map_or_else(
            || "b = 0.5".to_owned(),
            |before| format!("b = \"after-{before}\""),
        );

        write!(
            text,
            "\n[nodes.{word}]\nis = \"number\"\n\n[nodes.after-{nth}]\nis = \"reckon\"\na = \"{word}\"\n{before}\n"
        )
        .expect("a text");
    }

    let nodes = nodes_of(&text);

    for told_as in [As::Read, As::Worn] {
        let told = nodes.told(told_as).expect("a text");
        let drafts = laurus_runtime::CodeDrafts::from([("words.toml".to_owned(), told.text)]);
        let looked = Workshop::of_this_process().works_out(
            "words.toml",
            laurus_runtime::Texts {
                roots: &roots,
                drafts: &drafts,
                shared: &SharedValues::default(),
            },
            &library,
        );

        assert!(looked.found.is_ok(), "{:?}", looked.messages);
        assert_eq!(looked.messages, []);
    }
}

#[test]
fn nodes_are_cooked_ahead_and_played_out_of_an_export_and_seen_on_a_ball() {
    if gpu_is_skipped() {
        return;
    }

    let after = format!("{HEAD}after = \"made-0.toml\"\n\n[values]\nlight = [1.0, 0.0, 0.0]\n");
    let scratch = set_up(&[format!("{HEAD}{LIT}"), after]);
    let elsewhere = Scratch::with_a_scene();
    let into = elsewhere.path("export");
    let program = elsewhere.path("program");
    let gpu = gpu();

    fs::write(
        scratch.path("project.toml"),
        "laurus = \"project\"\nversion = 1\nname = \"yard\"\nopens = \"scene.toml\"\n",
    )
    .expect("a file");
    fs::write(&program, "a program").expect("a file");

    let project = scratch.path("");
    let cooked = cooked_ahead(&project, &elsewhere.folders(), |_| {}).expect("it is cooked");

    exported(&project, &into, &elsewhere.folders(), &program).expect("an export");

    let pack = into.join("game.laurus");
    let mut stage = Stage::open(
        &gpu,
        &pack.join("scene.toml"),
        &elsewhere.folders(),
        Game::default(),
    )
    .expect("a scene");

    let seen: Vec<[bool; 3]> = pixels_in_the_middle(&mut stage, &gpu, &elsewhere, 2)
        .into_iter()
        .map(strongest)
        .collect();

    let roots = Roots::of(&scratch.path("scene.toml"), None, &scratch.path("nowhere"));
    let ball = Portraits::new(
        &gpu,
        &scratch.path("library"),
        laurus_asset::Wanted::default(),
    )
    .of_a_material(
        "made-0.toml",
        (&MaterialDrafts::new(), &roots, &SharedValues::of(&roots)),
        None,
    )
    .expect("a ball");
    let middle = ball.picture.pixels[(ball.picture.width * (ball.picture.height + 1) / 2) as usize];

    assert_eq!(cooked.failed, 0);
    assert_eq!(seen, [GREEN, RED]);
    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert!(middle[1] > 100 && middle[0] < middle[1], "{middle:?}");
    assert_eq!(ball.made_of, [scratch.path("made-0.toml")]);
}

#[test]
fn every_surface_of_the_scenes_written_as_nodes_compiles() {
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let grain = fs::read_to_string(scenes.join("shaders/grain.slang")).expect("grain");
    let surfaces = [
        ("", "shaders/crust.slang"),
        ("", "shaders/flagstones.slang"),
        ("", "shaders/lacquered.slang"),
        ("", "shaders/mossy.slang"),
        ("", "shaders/patina.slang"),
        ("", "shaders/turned.slang"),
        ("puddles", "materials/paint.slang"),
        ("puddles", "materials/plaster.slang"),
    ];
    let scratch = Scratch::with_a_scene();
    let library = laurus_asset::Library::in_folder(scratch.path("library"));

    for (project, file) in surfaces {
        let folder = scenes.join(project);
        let says = fs::read_to_string(folder.join(file)).expect("a surface");
        let project = (!project.is_empty()).then(|| Opened::at(&folder).expect("a project"));

        let roots = Roots::of(
            &folder.join("scene.toml"),
            project.as_ref(),
            &scratch.path("nowhere"),
        );
        let written = [
            Written {
                name: file,
                says: &says,
            },
            Written {
                name: "grain.slang",
                says: &grain,
            },
        ];
        let many = 1 + usize::from(says.contains("import grain;"));

        let read = Nodes::untold(&written[..many], &Default::default()).expect("nodes");
        let told = read.nodes.told(As::Worn).expect("a text");
        let drafts = laurus_runtime::CodeDrafts::from([("made.toml".to_owned(), told.text)]);
        let looked = Workshop::of_this_process().works_out(
            "made.toml",
            laurus_runtime::Texts {
                roots: &roots,
                drafts: &drafts,
                shared: &SharedValues::of(&roots),
            },
            &library,
        );

        assert!(looked.found.is_ok(), "{file}: {:?}", looked.messages);
        assert_eq!(looked.messages, [], "{file}");
    }
}

const AWKWARD: [&str; 8] = [
    "float sum = 0.0;\n    for (int i = 0; i < 4; i++)\n    {\n        sum += noise(place.own() * float(i + 1));\n    }\n    surface.roughness = sum * my.share;",
    "if (at.x > 0.0)\n    {\n        return surface;\n    }\n    surface.metal = my.share;",
    "surface.metal = 1.0;\n    for (int i = 0; i < 2; i++)\n    {\n        surface.roughness *= 0.5;\n    }",
    "Pair pair;\n    pair.near = at.x;\n    pair.far = toned(at.y, my);\n    for (int i = 0; i < 2; i++)\n    {\n        pair.near += pair.far;\n    }\n    surface.roughness = pair.near;",
    "bool is_wet = at.x > at.y;\n    float level = 0.0;\n    while (level < 0.5)\n    {\n        level += is_wet ? 0.2 : 0.1;\n    }\n    surface.roughness = level;",
    "float2 moved = at * 2.0 + float2(my.share, 1.0);\n    float2 cell = floor(moved);\n    surface.roughness = frac(cell.x * 0.37 + cell.y);",
    "int count = int(at.x * 5.0);\n    float3 colour = float3(0.1);\n    switch (count)\n    {\n        case 1:\n            colour = float3(1.0, 0.0, 0.0);\n            break;\n        default:\n            break;\n    }\n    surface.colour = colour;",
    "surface.roughness = toned(STEP, my) % 0.3 + dot(place.normal, float3(0.0, 1.0, 0.0)) / max(at.x, STEP);",
];

#[test]
fn what_is_kept_as_code_among_nodes_compiles() {
    let awkward = AWKWARD.iter().map(|body| {
        format!(
            "import laurus;\n\nstatic const float STEP = 0.25;\n\nstruct Pair\n{{\n    float near;\n    float far;\n}};\n\n\
             struct Properties\n{{\n    [Number(0.3, 0.0, 1.0)]\n    float share;\n}};\n\n\
             float toned(float by, Properties my)\n{{\n    return by * my.share + STEP;\n}}\n\n\
             Surface surfaceAt(Place place, Properties my)\n{{\n    float2 at = place.spot.at;\n    \
             Surface surface = Surface(place);\n\n    {body}\n\n    return surface;\n}}\n"
        )
    });
    let halfway = halfway::HALFWAY
        .iter()
        .chain(halfway::LEFT_OUT)
        .chain(halfway::CANNOT_RUN.iter().map(|(body, _)| body))
        .map(|body| halfway::surface_with_helpers(body));

    what_is_read_from_each_compiles(awkward.chain(halfway));
}

fn what_is_read_from_each_compiles(texts: impl Iterator<Item = String>) {
    let scratch = Scratch::with_a_scene();
    let roots = Roots::of(&scratch.path("scene.toml"), None, &scratch.path("nowhere"));
    let library = laurus_asset::Library::in_folder(scratch.path("library"));
    let mut failed = Vec::new();

    for says in texts {
        let read = Nodes::untold(
            &[Written {
                name: "surface.slang",
                says: &says,
            }],
            &Default::default(),
        )
        .expect("nodes");
        let told = read.nodes.told(As::Worn).expect("a text");
        let drafts =
            laurus_runtime::CodeDrafts::from([("made.toml".to_owned(), told.text.clone())]);
        let looked = Workshop::of_this_process().works_out(
            "made.toml",
            laurus_runtime::Texts {
                roots: &roots,
                drafts: &drafts,
                shared: &SharedValues::default(),
            },
            &library,
        );

        if looked.found.is_err() {
            failed.push(format!("{says}\n{:?}\n{}", looked.messages, told.text));
        }
    }

    assert!(
        failed.is_empty(),
        "{}: {}",
        failed.len(),
        failed.join("\n\n")
    );
}
