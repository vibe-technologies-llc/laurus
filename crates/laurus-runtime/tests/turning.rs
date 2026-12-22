use std::{fs, path::Path, time::Duration};

use laurus_runtime::{Capture, Filming, Game, Gpu, Size, Stage, captured};
use serde_json::{Value, json};

use crate::{
    gpu_is_skipped,
    staging::{GLOWING_SQUARE, Scratch, gpu, shown},
};

const A_SECOND_RED_TO_BLUE_AND_NOTHING_TO_ONE: &str =
    "data:;base64,AAAAAAAAgD8AAIA/AAAAAAAAAAAAAAAAAAAAAAAAgD8AAAAAAACAPw==";
const SKY: &str = "laurus = \"scene\"\nversion = 1\n\n[sky]\nlux = 0.0\n";
const PICTURE: Size = Size {
    width: 33,
    height: 33,
};

fn moved_by(pointers: &[(&str, usize)], change: impl FnOnce(&mut Value)) -> String {
    let mut document: Value = serde_json::from_str(GLOWING_SQUARE).expect("a document");

    let samplers: Vec<Value> = pointers
        .iter()
        .map(|(_, keys)| json!({ "input": 2, "output": keys }))
        .collect();
    let channels: Vec<Value> = pointers
        .iter()
        .enumerate()
        .map(|(sampler, (pointer, _))| {
            json!({ "sampler": sampler, "target": {
                "path": "pointer",
                "extensions": { "KHR_animation_pointer": { "pointer": pointer } }
            } })
        })
        .collect();
    let mut adds = |to: &str, more: Vec<Value>| {
        document[to].as_array_mut().expect("a list").extend(more);
    };

    adds(
        "buffers",
        vec![json!({ "uri": A_SECOND_RED_TO_BLUE_AND_NOTHING_TO_ONE, "byteLength": 40 })],
    );
    adds(
        "bufferViews",
        vec![
            json!({ "buffer": 1, "byteLength": 8 }),
            json!({ "buffer": 1, "byteOffset": 8, "byteLength": 24 }),
            json!({ "buffer": 1, "byteOffset": 32, "byteLength": 8 }),
        ],
    );
    adds(
        "accessors",
        vec![
            json!({ "bufferView": 2, "componentType": 5126, "count": 2, "type": "SCALAR" }),
            json!({ "bufferView": 3, "componentType": 5126, "count": 2, "type": "VEC3" }),
            json!({ "bufferView": 4, "componentType": 5126, "count": 2, "type": "SCALAR" }),
        ],
    );

    document["animations"] =
        json!([{ "name": "turns", "samplers": samplers, "channels": channels }]);
    change(&mut document);

    document.to_string()
}

const TURNED_BY_COLOUR: usize = 3;
const TURNED_BY_STRENGTH: usize = 4;

fn middle_of(stage: &mut Stage, gpu: &Gpu, view: &str, into: &Path) -> [u8; 3] {
    let capture = Capture {
        view: Some(view),
        size: PICTURE,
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

    let middle = &pixels[16 * info.line_size + 16 * 3..];

    [middle[0], middle[1], middle[2]]
}

fn strongest_of(colour: [u8; 3]) -> Option<usize> {
    let most = colour.into_iter().max().filter(|part| *part > 60)?;

    colour.iter().position(|part| *part == most)
}

fn staged(scratch: &Scratch, gpu: &Gpu, model: &str, entities: &str) -> Stage {
    let path = scratch.path("scene.toml");

    fs::write(scratch.path("models/square.gltf"), model).expect("a model");
    fs::write(&path, format!("{SKY}\n{entities}")).expect("a scene");

    Stage::open(gpu, &path, &scratch.folders(), Game::default()).expect("a stage")
}

fn seen_square(name: &str, along: f32, motion: &str) -> String {
    format!(
        "[entities.{name}]\n\
         place = {{ at = [10.0, 0.0, {along:?}], bearing = 90.0, scale = 2.0 }}\n\
         model = {{ file = \"models/square.gltf\", nits = 100.0 }}\n\
         {motion}\n\n\
         [entities.at-{name}]\n\
         place = {{ at = [5.0, 1.0, {:?}], bearing = 90.0 }}\n\
         view = {{ field = 45.0, stops = 10.0 }}\n\n",
        along + 1.0,
    )
}

#[test]
fn each_that_plays_a_clip_wears_the_colours_of_its_own_moment() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let model = moved_by(
        &[("/materials/0/emissiveFactor", TURNED_BY_COLOUR)],
        |document| document["materials"][0]["emissiveFactor"] = json!([0, 1, 0]),
    );
    let held_at = |seconds: f32| {
        format!("motion = {{ clip = \"turns\", pace = 0.0, loops = false, seconds = {seconds:?} }}")
    };
    let entities = [
        seen_square("still", 0.0, ""),
        seen_square("early", -10.0, &held_at(0.0)),
        seen_square("late", -20.0, &held_at(1.0)),
    ]
    .concat();

    let mut stage = staged(&scratch, &gpu, &model, &entities);

    stage.advance(Duration::from_millis(16));

    let strongest = ["at-still", "at-early", "at-late"]
        .map(|view| strongest_of(middle_of(&mut stage, &gpu, view, &into)));

    assert_eq!(strongest, [Some(1), Some(0), Some(2)]);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_material_goes_on_changing_as_its_clip_plays() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let model = moved_by(
        &[("/materials/0/emissiveFactor", TURNED_BY_COLOUR)],
        |document| document["materials"][0]["emissiveFactor"] = json!([0, 1, 0]),
    );
    let entities = seen_square("sign", 0.0, "motion = { clip = \"turns\", loops = false }");

    let mut stage = staged(&scratch, &gpu, &model, &entities);
    let strongest = |stage: &mut Stage| strongest_of(middle_of(stage, &gpu, "at-sign", &into));

    stage.advance(Duration::from_millis(16));

    let as_it_begins = strongest(&mut stage);

    for _ in 0..80 {
        stage.advance(Duration::from_millis(16));
    }

    let as_it_ends = strongest(&mut stage);

    assert_eq!([as_it_begins, as_it_ends], [Some(0), Some(2)]);
}

#[test]
fn a_lamp_a_clip_lights_shines_in_the_colour_the_clip_gives_it() {
    const LIGHTS: &str = "KHR_lights_punctual";

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let model = moved_by(
        &[
            (
                "/extensions/KHR_lights_punctual/lights/0/color",
                TURNED_BY_COLOUR,
            ),
            (
                "/extensions/KHR_lights_punctual/lights/0/intensity",
                TURNED_BY_STRENGTH,
            ),
        ],
        |document| {
            document["materials"][0] = json!({ "pbrMetallicRoughness": { "metallicFactor": 0.0 } });
            document["extensions"][LIGHTS] =
                json!({ "lights": [{ "type": "point", "intensity": 0.0 }] });
            document["nodes"]
                .as_array_mut()
                .expect("nodes")
                .push(json!({
                    "translation": [0.5, 0.5, 1.0],
                    "extensions": { LIGHTS: { "light": 0 } }
                }));
            document["scenes"][0]["nodes"] = json!([0, 1, 2]);
        },
    );
    let lit = "motion = { clip = \"turns\", pace = 0.0, loops = false, seconds = 1.0 }";
    let entities = [seen_square("out", 0.0, ""), seen_square("lit", -20.0, lit)]
        .concat()
        .replace("nits = 100.0", "lamps = 4000.0");

    let mut stage = staged(&scratch, &gpu, &model, &entities);

    stage.advance(Duration::from_millis(16));

    let [out, lit] = ["at-out", "at-lit"].map(|view| middle_of(&mut stage, &gpu, view, &into));

    assert_eq!(strongest_of(out), None, "{out:?}");
    assert_eq!(strongest_of(lit), Some(2), "{lit:?}");
}
