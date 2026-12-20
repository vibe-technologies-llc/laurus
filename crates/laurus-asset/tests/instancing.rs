use std::f32::consts::FRAC_1_SQRT_2;

use glam::{Affine3A, Quat, Vec3};
use laurus_asset::{Error, Follows, Model, Part, Playing, rows_of};
use serde_json::{Value, json};

use crate::importing::{Bench, buffer, square};

const FLOAT: u32 = 5126;
const BYTE: u32 = 5120;
const BYTES_OF_THE_SQUARE: usize = 72;
const PARENT: Vec3 = Vec3::new(10.0, 0.0, 0.0);
const TWICE: f32 = 2.0;

const PLACES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 3.0]];
const SIZES: [[f32; 3]; 3] = [[1.0, 1.0, 1.0], [2.0, 1.0, 1.0], [1.0, 1.0, 0.5]];
const TURNS: [[i8; 4]; 3] = [[0, 0, 0, 127], [0, 90, 0, 90], [127, 0, 0, 0]];

fn turned() -> [Quat; 3] {
    [
        Quat::IDENTITY,
        Quat::from_xyzw(0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2),
        Quat::from_xyzw(1.0, 0.0, 0.0, 0.0),
    ]
}

fn instances() -> [Affine3A; 3] {
    let turned = turned();

    [0, 1, 2].map(|at| {
        Affine3A::from_scale_rotation_translation(SIZES[at].into(), turned[at], PLACES[at].into())
    })
}

fn with_instances(bench: &Bench, attributes: Value) -> Value {
    let mut bytes = buffer([0, 1, 2, 3]);

    bytes.extend(
        PLACES
            .as_flattened()
            .iter()
            .chain(SIZES.as_flattened())
            .flat_map(|part| part.to_le_bytes()),
    );
    bytes.extend(
        TURNS
            .as_flattened()
            .iter()
            .flat_map(|part| part.to_le_bytes()),
    );
    bytes.extend(
        [0.0_f32, 2.0, 0.0, 1.0, 0.0, 0.0, 5.0, 0.0]
            .map(f32::to_le_bytes)
            .as_flattened(),
    );
    bench.scratch.write("square.bin", &bytes);

    let text = square(|document| {
        let views = document["bufferViews"].as_array_mut().expect("views");
        let mut at = BYTES_OF_THE_SQUARE;

        for length in [36, 36, 12, 8, 24] {
            views.push(json!({ "buffer": 0, "byteOffset": at, "byteLength": length }));
            at += length;
        }

        let accessors = document["accessors"].as_array_mut().expect("accessors");

        for (view, component, count, shape) in [
            (3, FLOAT, 3, "VEC3"),
            (4, FLOAT, 3, "VEC3"),
            (5, BYTE, 3, "VEC4"),
            (6, FLOAT, 2, "SCALAR"),
            (7, FLOAT, 2, "VEC3"),
        ] {
            accessors.push(json!({
                "bufferView": view,
                "componentType": component,
                "normalized": component == BYTE,
                "count": count,
                "type": shape,
            }));
        }

        document["buffers"][0]["byteLength"] = json!(at);
        document["nodes"][1]["extensions"] = json!({
            "EXT_mesh_gpu_instancing": { "attributes": attributes }
        });
        document["extensionsRequired"] = json!(["EXT_mesh_gpu_instancing"]);
    });

    serde_json::from_str(&text).expect("a document")
}

fn all_three() -> Value {
    json!({ "TRANSLATION": 3, "SCALE": 4, "ROTATION": 5, "_ID": 99 })
}

fn made(bench: &Bench, document: &Value) -> Result<Model, Error> {
    bench.model(&document.to_string())
}

fn is_near(found: [[f32; 4]; 3], wanted: &Affine3A) -> bool {
    found
        .as_flattened()
        .iter()
        .zip(rows_of(wanted).as_flattened())
        .all(|(found, wanted)| (found - wanted).abs() < 1e-2)
}

#[test]
fn each_instance_is_placed_within_its_node_and_the_mesh_is_kept_once() {
    let bench = Bench::set_up();

    let model = made(&bench, &with_instances(&bench, all_three())).expect("a model");
    let node = Affine3A::from_scale_rotation_translation(
        Vec3::splat(TWICE),
        Quat::IDENTITY,
        PARENT + Vec3::Y * TWICE,
    );

    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.placings.len(), 3);
    assert!(model.rig.is_empty());

    for (placing, own) in model.placings.iter().zip(instances()) {
        assert!(is_near(placing.rows, &(node * own)), "{placing:?}");
        assert_eq!(placing.follows, Follows::Nothing);
    }
}

#[test]
fn what_is_not_told_of_instances_is_as_if_it_changed_nothing() {
    let bench = Bench::set_up();

    let sized = made(&bench, &with_instances(&bench, json!({ "SCALE": 4 }))).expect("a model");
    let of_nothing_known =
        made(&bench, &with_instances(&bench, json!({ "_ID": 99 }))).expect("a model");

    let sizes: Vec<f32> = sized
        .placings
        .iter()
        .map(|placing| placing.rows[0][0])
        .collect();

    assert_eq!(sizes, [2.0, 4.0, 2.0]);
    assert!(
        sized
            .placings
            .iter()
            .all(|placing| placing.rows[0][3] == PARENT.x)
    );
    assert_eq!(of_nothing_known.placings.len(), 1);
}

#[test]
fn instances_on_a_moving_node_go_with_it() {
    let bench = Bench::set_up();
    let mut document = with_instances(&bench, all_three());

    document["animations"] = json!([{
        "samplers": [{ "input": 6, "output": 7 }],
        "channels": [{ "sampler": 0, "target": { "node": 1, "path": "translation" } }],
    }]);

    let model = made(&bench, &document).expect("a model");
    let stands = model.rig.stands(&[Playing {
        clip: 0,
        seconds: 1.0,
        share: 1.0,
    }]);
    let node = Affine3A::from_scale_rotation_translation(
        Vec3::splat(TWICE),
        Quat::IDENTITY,
        PARENT + Vec3::Y * 3.0 * TWICE,
    );

    for (placing, own) in model.placings.iter().zip(instances()) {
        let Follows::Joint(joint) = placing.follows else {
            panic!("{placing:?}");
        };
        let now = rows_of(&stands[joint as usize]);

        assert!(is_near(now, &(node * own)), "{now:?}");
    }

    assert_eq!(model.placings.len(), 3);
    assert_eq!(
        Model::unpacked(&model.packed()).expect("what was packed"),
        model
    );
}

#[test]
fn instances_that_make_no_sense_are_refused_by_what_is_wrong() {
    const MORE_THAN_MAY_BE: usize = (1 << 20) + 1;

    let bench = Bench::set_up();
    let wrong = |change: &dyn Fn(&mut Value)| {
        let mut document = with_instances(&bench, all_three());

        change(&mut document);

        made(&bench, &document).err()
    };
    let says = "/nodes/1/extensions/EXT_mesh_gpu_instancing/attributes";

    assert!(matches!(
        wrong(&|document| document["accessors"][4]["count"] = json!(2)),
        Some(Error::UnevenInstances { node: 1 })
    ));
    assert!(matches!(
        wrong(&|document| {
            document["accessors"][3]["count"] = json!(MORE_THAN_MAY_BE);
            *document.pointer_mut(says).expect("attributes") = json!({ "TRANSLATION": 3 });
        }),
        Some(Error::TooManyInstances { node: 1, .. })
    ));
    assert!(matches!(
        wrong(&|document| document.pointer_mut(says).expect("attributes")["SCALE"] = json!(99)),
        Some(Error::Missing {
            part: Part::Accessor,
            index: 99
        })
    ));
    assert!(
        wrong(&|document| document.pointer_mut(says).expect("attributes")["SCALE"] = json!(3))
            .is_none()
    );

    let document = with_instances(&bench, all_three());
    let mut bytes = std::fs::read(bench.scratch.path("square.bin")).expect("the buffer");

    bytes[BYTES_OF_THE_SQUARE..][..4].copy_from_slice(&f32::NAN.to_le_bytes());
    bench.scratch.write("square.bin", &bytes);

    assert!(matches!(
        made(&bench, &document).err(),
        Some(Error::NotFinite { .. })
    ));
}

#[test]
fn what_a_skin_holds_is_placed_once_however_many_instances_its_node_asks_for() {
    let bench = Bench::set_up();
    let mut held: Value = serde_json::from_str(include_str!("held.gltf")).expect("a document");

    for image in held["images"].as_array_mut().expect("images") {
        *image = json!({ "uri": "a%20picture.png" });
    }

    let before = made(&bench, &held).expect("a model");
    let place = held["meshes"][0]["primitives"][0]["attributes"]["POSITION"].clone();

    for node in [0, 4] {
        held["nodes"][node]["extensions"]["EXT_mesh_gpu_instancing"] =
            json!({ "attributes": { "TRANSLATION": place } });
    }

    let model = made(&bench, &held).expect("a model");
    let of_the_skin = |model: &Model| {
        model
            .placings
            .iter()
            .filter(|placing| placing.follows == Follows::Skin(0))
            .count()
    };

    assert_eq!(of_the_skin(&before), 1);
    assert_eq!(of_the_skin(&model), 1);
    assert!(model.placings.len() > before.placings.len());
}
