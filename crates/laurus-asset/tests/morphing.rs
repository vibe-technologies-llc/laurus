use std::fs;

use glam::Vec3;
use laurus_asset::{Above, Follows, Mesh, Model, Plain, Playing, imported};
use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Corner, Hold};
use serde_json::{Value, json};

use crate::importing::Bench;

const DOCUMENT: &str = include_str!("morphed.gltf");
const NEAR: f32 = 2e-3;

fn sheet(changed: impl FnOnce(&mut Value)) -> String {
    let mut document: Value = serde_json::from_str(DOCUMENT).expect("a document");

    changed(&mut document);

    document.to_string()
}

fn corner_at(corners: &[Corner], mesh: &Mesh, [x, y]: [f32; 2]) -> Corner {
    let packed = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>().0;

    let at = packed
        .iter()
        .position(|corner| {
            let [is_x, is_y, _] = mesh.grid.unpacked(corner).position;

            (is_x - x).abs() < NEAR && (is_y - y).abs() < NEAR
        })
        .expect("a corner there");

    corners[at]
}

fn is_near(found: &[f32], wanted: &[f32]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < NEAR)
}

const fn whole(clip: usize, seconds: f32) -> Playing {
    Playing {
        clip,
        seconds,
        share: 1.0,
    }
}

fn weights_of(model: &Model, clip: &str, seconds: f32) -> Vec<f32> {
    let clip = model.rig.clip_named(clip).expect("a clip");

    model.rig.weights_under(&[whole(clip, seconds)], &[])
}

#[test]
fn a_morph_moves_places_normals_and_tangents_as_its_target_says() {
    let bench = Bench::set_up();
    let model = bench.model(DOCUMENT).expect("a model");
    let mesh = &model.meshes[0];

    let lifted = mesh.weighed(&[1.0, 0.0]);
    let swollen = mesh.weighed(&[0.0, 2.0]);
    let both = mesh.weighed(&[0.5, -1.0]);

    let half = 0.5_f32.sqrt();
    let far = corner_at(&lifted, mesh, [1.0, 1.0]);
    let turned = corner_at(&lifted, mesh, [0.0, 1.0]);

    assert_eq!(model.rig.morphs.len(), 2);
    assert_eq!(mesh.morphs.len(), 2);
    assert_eq!(mesh.morphs[0].corners.len(), 2);
    assert_eq!(mesh.morphs[1].corners.len(), 2);
    assert!(is_near(&far.position, &[1.0, 1.0, 1.0]), "{far:?}");
    assert!(is_near(&far.normal, &[-half, 0.0, half]), "{far:?}");
    assert!(is_near(&far.tangent, &[half, 0.0, half, 1.0]), "{far:?}");
    assert!(is_near(&turned.position, &[0.0, 1.0, 0.0]), "{turned:?}");
    assert!(
        is_near(&turned.tangent, &[0.0, 1.0, 0.0, 1.0]),
        "{turned:?}"
    );

    let beside = corner_at(&swollen, mesh, [1.0, 0.0]).position;
    let far = corner_at(&both, mesh, [1.0, 1.0]).position;
    let still = corner_at(&both, mesh, [0.0, 0.0]).position;

    assert!(is_near(&beside, &[2.0, 0.0, 0.0]), "{beside:?}");
    assert!(is_near(&far, &[1.0, 0.75, 0.5]), "{far:?}");
    assert!(is_near(&still, &[0.0; 3]), "{still:?}");
}

#[test]
fn weights_are_the_nodes_before_the_meshs_and_shapes_with_no_name_are_numbered() {
    let bench = Bench::set_up();

    let own = bench.model(DOCUMENT).expect("a model");
    let of_the_mesh = bench
        .model(&sheet(|document| {
            document["nodes"][0]["weights"] = json!([]);
            document["meshes"][0]["extras"] = json!("nothing we know");
        }))
        .expect("a model");

    let names = |model: &Model| -> Vec<String> {
        let morphs = &model.rig.morphs;

        morphs.iter().map(|morph| morph.name.clone()).collect()
    };

    assert_eq!(names(&own), ["lift", "swell"]);
    assert_eq!(own.rig.weights_at_rest(), [0.25, 0.0]);
    assert_eq!(own.placings[0].morphs, Some(0));
    assert_eq!(own.placings[0].follows, Follows::Joint(0));
    assert_eq!(names(&of_the_mesh), ["morph 1", "morph 2"]);
    assert_eq!(of_the_mesh.rig.weights_at_rest(), [0.75, 0.5]);
}

#[test]
fn clips_weigh_morphs_along_every_kind_of_curve_and_blend_as_joints_do() {
    let bench = Bench::set_up();
    let model = bench.model(DOCUMENT).expect("a model");
    let back = Model::unpacked(&model.packed()).expect("what was packed");

    for (clip, seconds, wanted) in [
        ("straight", 0.5, [0.5, 0.5]),
        ("straight", 9.0, [0.0, 0.5]),
        ("held", 0.99, [0.0, 0.0]),
        ("held", 1.5, [1.0, 0.0]),
        ("held", 2.0, [1.0, 0.5]),
        ("curved", 0.5, [0.75, 0.0]),
        ("curved", 1.5, [0.5, 0.0]),
    ] {
        let found = weights_of(&model, clip, seconds);

        assert!(is_near(&found, &wanted), "{clip} {seconds}: {found:?}");
    }

    let half = [Playing {
        share: 0.5,
        ..whole(0, 1.0)
    }];
    let over = |adds, below| Above {
        playing: &[Playing {
            clip: 1,
            seconds: 2.0,
            share: 1.0,
        }],
        below,
        adds,
        from: None,
        share: 0.5,
        nudged: &[],
        weighs_besides: &[],
    };
    let blended = model.rig.weights_under(&half, &[]);

    let laid = model.rig.weights_under(&half, &[over(false, None)]);
    let added = model.rig.weights_under(&half, &[over(true, Some(0))]);

    assert_eq!(back, model);
    assert!((model.rig.clips[0].seconds - 2.0).abs() < f32::EPSILON);
    assert_eq!(model.rig.clips[0].weighings[1].keys, [0.5]);
    assert!(is_near(&blended, &[0.625, 0.25]), "{blended:?}");
    assert!(is_near(&laid, &[0.8125, 0.375]), "{laid:?}");
    assert!(is_near(&added, &[1.125, 0.5]), "{added:?}");
}

#[test]
fn shapes_of_whole_numbers_and_of_corners_that_do_not_match_are_told_apart() {
    let bench = Bench::set_up();
    let whole_numbers = sheet(|document| {
        let bytes: Vec<u8> = [0_i16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, i16::MAX, 0]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();

        fs::write(bench.scratch.path("deltas.bin"), &bytes).expect("a buffer");

        document["extensionsRequired"] = json!(["KHR_mesh_quantization"]);
        document["buffers"]
            .as_array_mut()
            .expect("buffers")
            .push(json!({ "byteLength": bytes.len(), "uri": "deltas.bin" }));

        let views = document["bufferViews"].as_array_mut().expect("views");

        views.push(json!({ "buffer": 1, "byteLength": bytes.len(), "byteStride": 8 }));

        let view = views.len() - 1;

        document["accessors"][3] = json!({
            "bufferView": view,
            "componentType": 5122,
            "normalized": true,
            "count": 4,
            "type": "VEC3",
        });
    });
    let too_few = sheet(|document| document["accessors"][3]["count"] = json!(3));
    let unlike = sheet(|document| {
        let primitives = document["meshes"][0]["primitives"]
            .as_array_mut()
            .expect("primitives");
        let mut second = primitives[0].clone();

        second["targets"].as_array_mut().expect("targets").pop();
        primitives.push(second);
    });
    let too_few_weights = sheet(|document| {
        document["animations"][0]["samplers"][0]["output"] = json!(7);
    });

    let model = bench.model(&whole_numbers).expect("a model");
    let mesh = &model.meshes[0];
    let far = corner_at(&mesh.weighed(&[1.0]), mesh, [1.0, 1.0]);

    assert!(is_near(&far.position, &[1.0, 1.0, 1.0]), "{far:?}");

    for refused in [too_few, unlike, too_few_weights] {
        assert!(bench.model(&refused).is_err());
    }
}

#[test]
fn a_mesh_without_normals_or_tangents_is_given_those_of_each_shape() {
    let bench = Bench::set_up();
    let bare = sheet(|document| {
        let primitive = &mut document["meshes"][0]["primitives"][0];

        primitive["attributes"] = json!({ "POSITION": 0 });
        primitive["targets"][0] = json!({ "POSITION": 3 });
    });

    let model = bench.model(&bare).expect("a model");
    let mesh = &model.meshes[0];

    let lifted = mesh.weighed(&[1.0]);

    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corners = triangle.map(|corner| lifted[corner as usize]);
        let [a, b, c] = corners.map(|corner| Vec3::from(corner.position));

        let faces = (b - a).cross(c - a).normalize();

        for corner in corners {
            let [x, y, z, _] = corner.tangent;

            assert!(Vec3::from(corner.normal).dot(faces) > 0.9999, "{corner:?}");
            assert!(faces.dot(Vec3::new(x, y, z)).abs() < NEAR, "{corner:?}");
        }
    }
}

#[test]
fn a_face_is_pulled_by_its_head_and_its_shapes_are_kept_small() {
    let bench = Bench::set_up();
    let path = bench.scratch.write("face.glb", &Plain::Face.as_glb());

    let model = imported(&path, &bench.library).expect("a model").it;
    let mesh = &model.meshes[0];
    let head = model.rig.joint_named("head").expect("a head");
    let corners = mesh.corners.len() / BYTES_OF_A_CORNER;
    let holds = mesh.holds.as_chunks::<BYTES_OF_A_HOLD>().0;

    assert_eq!(model.placings[0].follows, Follows::Skin(0));
    assert_eq!(mesh.clumps.len(), 1);
    assert!(mesh.hierarchy.is_empty());
    assert!(
        model
            .rig
            .morphs
            .iter()
            .all(|morph| morph.joint as usize == head)
    );
    assert_eq!(model.rig.clips[0].weighings.len(), model.rig.morphs.len());
    assert!(model.rig.clips[1].weighings.is_empty());

    for morph in &mesh.morphs {
        assert!(
            morph.corners.len() < corners * 6 / 10,
            "{}",
            morph.corners.len()
        );
        assert!(
            morph
                .corners
                .iter()
                .all(|corner| { Hold::unpacked(&holds[*corner as usize]).joints[0] == 1 })
        );
    }
}

#[test]
fn what_a_shape_opens_is_kept_and_shapes_that_move_nothing_are_not() {
    let bench = Bench::set_up();
    let folded_away = sheet(|document| {
        let accessors = document["accessors"].as_array_mut().expect("accessors");

        accessors.push(json!({ "componentType": 5126, "count": 4, "type": "VEC3" }));

        let nowhere = accessors.len() - 1;
        let primitive = &mut document["meshes"][0]["primitives"][0];

        primitive["attributes"]["POSITION"] = json!(nowhere);
        primitive["targets"] = json!([{ "POSITION": 0 }, {}]);
    });
    let nothing = sheet(|document| {
        document["meshes"][0]["primitives"][0]["targets"] = json!([{}, {}]);
    });

    let opened = bench.model(&folded_away).expect("a model");
    let still = bench.model(&nothing).expect("a model");

    assert_eq!(opened.meshes[0].triangles(), 2);
    assert_eq!(opened.meshes[0].morphs.len(), 2);
    assert!(opened.meshes[0].morphs[1].is_still());
    assert!(still.meshes[0].morphs.is_empty());
    assert!(!still.meshes[0].deforms());
    assert_eq!(still.placings[0].morphs, None);
    assert_eq!(still.rig.morphs.len(), 2);
}
