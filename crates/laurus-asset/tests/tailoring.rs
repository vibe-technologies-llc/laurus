use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Affine3A, EulerRot, Mat4, Quat, Vec3};
use laurus_asset::{
    BROUGHT, Between, Error, Follows, Keys, Library, Made, Model, Plain, Playing, imported,
    name_of_a_model, nodes_of,
};
use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Hold};
use serde_json::{Value, json};

use crate::{Scratch, bringing::affine};

const A_SECOND: i64 = 46_186_158_000;

fn rule(named: &str, body: &str) -> String {
    format!("laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"{named}\"\n{body}\n")
}

fn turned(degrees: [f64; 3]) -> Quat {
    let [x, y, z] = degrees.map(|part| (part % 360.0).to_radians() as f32);

    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

fn root_transform(scale: f64, degrees: [f64; 3]) -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::splat(scale as f32),
        turned(degrees),
        Vec3::ZERO,
    )
}

fn pack_bytes(chunks: &[&[u8]]) -> (Vec<u8>, Vec<(usize, usize)>) {
    let mut bytes = Vec::new();
    let mut views = Vec::new();

    for chunk in chunks {
        while bytes.len() % 4 != 0 {
            bytes.push(0);
        }

        views.push((bytes.len(), chunk.len()));
        bytes.extend_from_slice(chunk);
    }

    (bytes, views)
}

fn floats<const N: usize>(values: &[[f32; N]]) -> Vec<u8> {
    values
        .as_flattened()
        .iter()
        .flat_map(|part| part.to_le_bytes())
        .collect()
}

fn scalars(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|part| part.to_le_bytes()).collect()
}

fn u16s(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|part| part.to_le_bytes()).collect()
}

fn posed_corners(model: &Model, placing_index: usize, playing: &[Playing]) -> Vec<Vec3> {
    let placing = &model.placings[placing_index];
    let mesh = &model.meshes[placing.mesh as usize];
    let stands = model.rig.stands(playing);
    let (corners, _) = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>();

    match placing.follows {
        Follows::Nothing => {
            let rows = affine(&placing.rows);

            corners
                .iter()
                .map(|corner| rows.transform_point3(mesh.grid.unpacked(corner).position.into()))
                .collect()
        }

        Follows::Joint(joint) => {
            let rows = stands[joint as usize];

            corners
                .iter()
                .map(|corner| rows.transform_point3(mesh.grid.unpacked(corner).position.into()))
                .collect()
        }

        Follows::Skin(skin) => {
            let bends: Vec<Affine3A> = model
                .rig
                .bends(skin as usize, &stands)
                .iter()
                .map(affine)
                .collect();
            let (holds, _) = mesh.holds.as_chunks::<BYTES_OF_A_HOLD>();

            corners
                .iter()
                .zip(holds)
                .map(|(corner, hold)| {
                    let place = Vec3::from(mesh.grid.unpacked(corner).position);
                    let hold = Hold::unpacked(hold);

                    hold.pulls()
                        .map(|(joint, share)| {
                            bends[usize::from(joint)].transform_point3(place) * share
                        })
                        .sum()
                })
                .collect()
        }
    }
}

fn write_gltf(
    scratch: &Scratch,
    name: &str,
    bin_name: &str,
    document: &Value,
    bin: &[u8],
) -> std::path::PathBuf {
    scratch.write(bin_name, bin);
    scratch.write(name, document.to_string().as_bytes())
}

fn skinned_gltf(scratch: &Scratch, name: &str) -> std::path::PathBuf {
    let positions = floats(&[
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ]);
    let indices = u16s(&[0, 1, 2, 1, 3, 2]);
    let joints: Vec<u8> = [[0_u8, 0, 0, 0], [0, 1, 0, 0], [1, 0, 0, 0], [1, 0, 0, 0]]
        .as_flattened()
        .to_vec();
    let weights = floats(&[
        [1.0, 0.0, 0.0, 0.0],
        [0.5, 0.5, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
    ]);
    let ibm0 = Mat4::IDENTITY.to_cols_array();
    let ibm1 = Mat4::from_translation(Vec3::new(0.0, -0.5, 0.0)).to_cols_array();

    let ibms = floats(&[ibm0, ibm1]);
    let times = scalars(&[0.0, 0.5, 1.0]);
    let root_places = floats(&[[0.0, 0.0, 0.0], [1.0, 0.5, -0.25], [2.0, 0.0, 0.5]]);
    let root_turns = floats(&[
        Quat::IDENTITY.to_array(),
        Quat::from_rotation_y(FRAC_PI_2).to_array(),
        Quat::from_rotation_x(0.6).to_array(),
    ]);
    let root_sizes = floats(&[[1.0, 1.0, 1.0], [1.2, 1.2, 1.2], [0.8, 0.8, 0.8]]);
    let tip_turns = floats(&[
        Quat::IDENTITY.to_array(),
        Quat::from_rotation_z(0.8).to_array(),
        Quat::from_rotation_z(-0.5).to_array(),
    ]);

    let (bin, views) = pack_bytes(&[
        &positions,
        &indices,
        &joints,
        &weights,
        &ibms,
        &times,
        &root_places,
        &root_turns,
        &root_sizes,
        &tip_turns,
    ]);
    let buffer_views: Vec<Value> = views
        .iter()
        .map(|(offset, length)| json!({ "buffer": 0, "byteOffset": offset, "byteLength": length }))
        .collect();

    let document = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0, 2] }],
        "nodes": [
            { "name": "Root", "children": [1] },
            { "name": "Tip", "translation": [0.0, 0.5, 0.0] },
            { "name": "Body", "mesh": 0, "skin": 0 }
        ],
        "meshes": [{
            "primitives": [{
                "attributes": {
                    "POSITION": 0,
                    "JOINTS_0": 2,
                    "WEIGHTS_0": 3
                },
                "indices": 1
            }]
        }],
        "skins": [{
            "inverseBindMatrices": 4,
            "joints": [0, 1]
        }],
        "animations": [{
            "name": "move",
            "samplers": [
                { "input": 5, "output": 6, "interpolation": "LINEAR" },
                { "input": 5, "output": 7, "interpolation": "LINEAR" },
                { "input": 5, "output": 8, "interpolation": "LINEAR" },
                { "input": 5, "output": 9, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                { "sampler": 1, "target": { "node": 0, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 0, "path": "scale" } },
                { "sampler": 3, "target": { "node": 1, "path": "rotation" } }
            ]
        }],
        "buffers": [{ "uri": "skinned.bin", "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR" },
            { "bufferView": 2, "componentType": 5121, "count": 4, "type": "VEC4" },
            { "bufferView": 3, "componentType": 5126, "count": 4, "type": "VEC4" },
            { "bufferView": 4, "componentType": 5126, "count": 2, "type": "MAT4" },
            { "bufferView": 5, "componentType": 5126, "count": 3, "type": "SCALAR" },
            { "bufferView": 6, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 7, "componentType": 5126, "count": 3, "type": "VEC4" },
            { "bufferView": 8, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 9, "componentType": 5126, "count": 3, "type": "VEC4" }
        ]
    });

    write_gltf(scratch, name, "skinned.bin", &document, &bin)
}

#[test]
fn a_gltf_model_is_scaled_and_turned_with_its_nodes_lamps_views_and_morphs() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let positions = floats(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let delta = floats(&[[0.0, 0.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 0.25]]);
    let indices = u16s(&[0, 1, 2]);

    let (bin, views) = pack_bytes(&[&positions, &delta, &indices]);
    let buffer_views: Vec<Value> = views
        .iter()
        .map(|(offset, length)| json!({ "buffer": 0, "byteOffset": offset, "byteLength": length }))
        .collect();

    let document = json!({
        "asset": { "version": "2.0" },
        "extensions": {
            "KHR_lights_punctual": {
                "lights": [{ "type": "spot", "color": [1.0, 1.0, 1.0], "intensity": 10.0 }]
            }
        },
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2] }],
        "nodes": [
            { "name": "Mesh", "mesh": 0, "translation": [2.0, 0.5, -1.0] },
            {
                "name": "Lamp",
                "translation": [0.0, 3.0, 0.0],
                "extensions": { "KHR_lights_punctual": { "light": 0 } }
            },
            { "name": "Camera", "camera": 0, "translation": [0.0, 1.0, 4.0] }
        ],
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "indices": 2,
                "targets": [{ "POSITION": 1 }]
            }],
            "weights": [0.5]
        }],
        "cameras": [{ "name": "Eye", "perspective": { "yfov": 1.0 } }],
        "buffers": [{ "uri": "scene.bin", "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR" }
        ]
    });
    let file = write_gltf(&scratch, "scene.gltf", "scene.bin", &document, &bin);

    let plain = imported(&file, &library).expect("plain").it;

    let scale = 2.5;
    let angles = [20.0, 90.0, -30.0];

    scratch.write(
        BROUGHT,
        rule("scene.gltf", "scale = 2.5\nturned = [20, 90, -30]").as_bytes(),
    );

    let moved = imported(&file, &library).expect("tailored").it;
    let root = root_transform(scale, angles);
    let rotation = turned(angles);

    let plain_corners = posed_corners(&plain, 0, &[]);
    let moved_corners = posed_corners(&moved, 0, &[]);

    assert_eq!(plain_corners.len(), moved_corners.len());

    for (before, after) in plain_corners.iter().zip(&moved_corners) {
        let wanted = root.transform_point3(*before);

        assert!(after.distance(wanted) < 1e-4, "{after} vs {wanted}");
    }

    let morphed = |model: &Model| {
        let mesh = &model.meshes[0];
        let stands = model.rig.stands(&[]);
        let Follows::Joint(joint) = model.placings[0].follows else {
            panic!("{:?}", model.placings[0].follows);
        };
        let (corners, _) = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>();

        let mut places: Vec<Vec3> = corners
            .iter()
            .map(|corner| Vec3::from(mesh.grid.unpacked(corner).position))
            .collect();

        for (corner, shift) in mesh.morphs[0].each() {
            places[corner as usize] += Vec3::from(shift.place) * 0.5;
        }

        places
            .into_iter()
            .map(|place| stands[joint as usize].transform_point3(place))
            .collect::<Vec<_>>()
    };

    for (before, after) in morphed(&plain).iter().zip(morphed(&moved)) {
        let wanted = root.transform_point3(*before);

        assert!(after.distance(wanted) < 1e-4, "{after} vs {wanted}");
    }

    let lamp_at = Vec3::from(moved.lamps[0].position);
    let lamp_wanted = root.transform_point3(plain.lamps[0].position.into());
    let lamp_toward = Vec3::from(moved.lamps[0].toward);
    let lamp_toward_wanted = (rotation * Vec3::from(plain.lamps[0].toward)).normalize();

    assert!(lamp_at.distance(lamp_wanted) < 1e-4);
    assert!(lamp_toward.distance(lamp_toward_wanted) < 1e-4);

    let view_at = Vec3::from(moved.views[0].position);
    let view_wanted = root.transform_point3(plain.views[0].position.into());
    let view_toward = Vec3::from(moved.views[0].toward);
    let view_toward_wanted = (rotation * Vec3::from(plain.views[0].toward)).normalize();

    assert!(view_at.distance(view_wanted) < 1e-4);
    assert!(view_toward.distance(view_toward_wanted) < 1e-4);
}

#[test]
fn a_skinned_model_scaled_and_turned_poses_as_the_unscaled_one_scaled_and_turned_including_a_keyed_root()
 {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let file = skinned_gltf(&scratch, "skinned.gltf");

    let plain = imported(&file, &library).expect("plain").it;

    let scale = 0.25;
    let angles = [-90.0, 45.0, 15.0];

    scratch.write(
        BROUGHT,
        rule("skinned.gltf", "scale = 0.25\nturned = [-90, 45, 15]").as_bytes(),
    );

    let moved = imported(&file, &library).expect("tailored").it;
    let root = root_transform(scale, angles);

    for seconds in [0.0, 0.2, 0.5, 0.75, 1.0] {
        let playing = [Playing {
            clip: 0,
            seconds,
            share: 1.0,
        }];
        let before = posed_corners(&plain, 0, &playing);
        let after = posed_corners(&moved, 0, &playing);

        assert_eq!(before.len(), after.len());

        for (before, after) in before.iter().zip(&after) {
            let wanted = root.transform_point3(*before);

            assert!(
                after.distance(wanted) < 1e-4,
                "at {seconds}s: {after} vs {wanted}"
            );
        }
    }

    let figure = scratch.write("figure.glb", &Plain::Figure.as_glb());
    let plain_figure = imported(&figure, &library).expect("plain figure").it;

    scratch.write(
        BROUGHT,
        rule("figure.glb", "scale = 2.0\nturned = [0, 180, 0]").as_bytes(),
    );

    let big_figure = imported(&figure, &library).expect("big figure").it;
    let big_root = root_transform(2.0, [0.0, 180.0, 0.0]);

    for seconds in [0.0, 0.3, 0.6] {
        let playing = [Playing {
            clip: 0,
            seconds,
            share: 1.0,
        }];

        for placing in 0..plain_figure.placings.len() {
            let before = posed_corners(&plain_figure, placing, &playing);
            let after = posed_corners(&big_figure, placing, &playing);

            for (before, after) in before.iter().zip(&after) {
                let wanted = big_root.transform_point3(*before);

                assert!(
                    after.distance(wanted) < 2e-3,
                    "placing {placing} at {seconds}s: {after} vs {wanted}"
                );
            }
        }
    }

    if !plain_figure.rig.skulls.is_empty() {
        assert_eq!(plain_figure.rig.skulls.len(), big_figure.rig.skulls.len());

        for (before, after) in plain_figure.rig.skulls.iter().zip(&big_figure.rig.skulls) {
            assert!((after.round - before.round * 2.0).abs() < 1e-3);
            assert!((after.reaches - before.reaches * 2.0).abs() < 1e-3);
        }
    }
}

#[test]
fn nodes_matching_leaves_out_go_with_all_beneath_them_and_leaving_everything_out_names_the_file() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let positions = floats(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let indices = u16s(&[0, 1, 2]);

    let (bin, views) = pack_bytes(&[&positions, &indices]);
    let buffer_views: Vec<Value> = views
        .iter()
        .map(|(offset, length)| json!({ "buffer": 0, "byteOffset": offset, "byteLength": length }))
        .collect();

    let document = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [
            { "name": "Root", "children": [1, 2, 4] },
            { "name": "Keep", "mesh": 0 },
            { "name": "LOD0", "mesh": 0, "children": [3] },
            { "name": "LOD0_detail", "mesh": 0 },
            { "name": "Helper", "mesh": 0 }
        ],
        "meshes": [{
            "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1 }]
        }],
        "buffers": [{ "uri": "tree.bin", "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }
        ]
    });
    let file = write_gltf(&scratch, "tree.gltf", "tree.bin", &document, &bin);

    assert_eq!(
        nodes_of(&file).expect("node names"),
        ["Root", "Keep", "LOD0", "LOD0_detail", "Helper"]
    );
    assert_eq!(imported(&file, &library).expect("all").it.placings.len(), 4);

    scratch.write(
        BROUGHT,
        rule("tree.gltf", "leaves_out = [\"LOD*\", \"Helper\"]").as_bytes(),
    );

    let trimmed = imported(&file, &library).expect("trimmed").it;

    assert_eq!(trimmed.placings.len(), 1);

    scratch.write(
        BROUGHT,
        rule("tree.gltf", "leaves_out = [\"Keep\", \"LOD*\", \"Helper\"]").as_bytes(),
    );

    let error = imported(&file, &library).expect_err("everything left out");

    assert!(
        matches!(&error, Error::AllLeftOut { path } if path == &file),
        "{error:?}"
    );
    assert!(error.to_string().contains("tree.gltf"), "{error}");
}

#[test]
fn a_joint_of_a_staying_skin_is_never_left_out_and_loses_its_mesh_alone() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let positions = floats(&[
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ]);
    let indices = u16s(&[0, 1, 2, 1, 3, 2]);
    let joints: Vec<u8> = [[0_u8, 0, 0, 0]; 4].as_flattened().to_vec();
    let weights = floats(&[[1.0, 0.0, 0.0, 0.0]; 4]);
    let ibm = floats(&[Mat4::IDENTITY.to_cols_array()]);
    let times = scalars(&[0.0, 1.0]);
    let turns = floats(&[
        Quat::IDENTITY.to_array(),
        Quat::from_rotation_y(FRAC_PI_2).to_array(),
    ]);

    let (bin, views) = pack_bytes(&[
        &positions, &indices, &joints, &weights, &ibm, &times, &turns,
    ]);
    let buffer_views: Vec<Value> = views
        .iter()
        .map(|(offset, length)| json!({ "buffer": 0, "byteOffset": offset, "byteLength": length }))
        .collect();

    let document = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0, 3, 4, 5] }],
        "nodes": [
            { "name": "Armature", "translation": [0.0, 1.0, 0.0], "children": [1] },
            { "name": "Hip", "mesh": 1, "children": [2] },
            { "name": "Belt", "mesh": 1 },
            { "name": "Body", "mesh": 0, "skin": 0 },
            { "name": "ExtraJoint" },
            { "name": "ExtraBody", "mesh": 0, "skin": 1 }
        ],
        "meshes": [
            {
                "primitives": [{
                    "attributes": { "POSITION": 0, "JOINTS_0": 2, "WEIGHTS_0": 3 },
                    "indices": 1
                }]
            },
            {
                "primitives": [{
                    "attributes": { "POSITION": 0 },
                    "indices": 1
                }]
            }
        ],
        "skins": [
            { "inverseBindMatrices": 4, "joints": [1] },
            { "inverseBindMatrices": 4, "joints": [4] }
        ],
        "animations": [{
            "name": "turn",
            "samplers": [{ "input": 5, "output": 6, "interpolation": "LINEAR" }],
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "rotation" } }]
        }],
        "buffers": [{ "uri": "joint.bin", "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR" },
            { "bufferView": 2, "componentType": 5121, "count": 4, "type": "VEC4" },
            { "bufferView": 3, "componentType": 5126, "count": 4, "type": "VEC4" },
            { "bufferView": 4, "componentType": 5126, "count": 1, "type": "MAT4" },
            { "bufferView": 5, "componentType": 5126, "count": 2, "type": "SCALAR" },
            { "bufferView": 6, "componentType": 5126, "count": 2, "type": "VEC4" }
        ]
    });
    let file = write_gltf(&scratch, "joint.gltf", "joint.bin", &document, &bin);

    let plain = imported(&file, &library).expect("plain").it;
    let body_plain = plain
        .placings
        .iter()
        .position(|placing| placing.follows == Follows::Skin(0))
        .expect("body");

    assert_eq!(plain.placings.len(), 4);

    scratch.write(
        BROUGHT,
        rule("joint.gltf", "leaves_out = [\"Hip\", \"Extra*\"]").as_bytes(),
    );

    let trimmed = imported(&file, &library).expect("trimmed").it;

    assert_eq!(trimmed.placings.len(), 1);
    assert_eq!(trimmed.rig.skins.len(), 1);
    assert!(trimmed.rig.joint_named("Hip").is_some());
    assert!(trimmed.rig.joint_named("Belt").is_none());
    assert!(trimmed.rig.joint_named("ExtraJoint").is_none());

    for seconds in [0.0, 0.2, 0.6, 1.0] {
        let playing = [Playing {
            clip: 0,
            seconds,
            share: 1.0,
        }];

        assert_eq!(
            posed_corners(&plain, body_plain, &playing),
            posed_corners(&trimmed, 0, &playing)
        );
    }

    scratch.write(
        BROUGHT,
        rule("joint.gltf", "leaves_out = [\"Armature\", \"Extra*\"]").as_bytes(),
    );

    let without_armature = imported(&file, &library).expect("still keeps skin").it;

    assert_eq!(without_armature.placings.len(), 1);
    assert!(without_armature.rig.joint_named("Hip").is_some());
    assert_eq!(
        posed_corners(
            &plain,
            body_plain,
            &[Playing {
                clip: 0,
                seconds: 0.5,
                share: 1.0,
            }]
        ),
        posed_corners(
            &without_armature,
            0,
            &[Playing {
                clip: 0,
                seconds: 0.5,
                share: 1.0,
            }]
        )
    );
}

#[test]
fn clips_a_second_thins_dense_tracks_by_sampling_keeping_ends_and_never_adding_keys() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let positions = floats(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let delta = floats(&[[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]]);
    let indices = u16s(&[0, 1, 2]);

    let dense_times: Vec<f32> = (0..=60).map(|step| step as f32 / 60.0).collect();
    let dense_places: Vec<[f32; 3]> = dense_times
        .iter()
        .map(|seconds| [*seconds * 2.0, (*seconds * PI).sin(), 0.0])
        .collect();
    let dense_turns: Vec<[f32; 4]> = dense_times
        .iter()
        .map(|seconds| Quat::from_rotation_y(*seconds * FRAC_PI_2).to_array())
        .collect();
    let dense_weights = dense_times.clone();
    let dense_curved: Vec<[f32; 3]> = dense_times
        .iter()
        .flat_map(|seconds| [[0.0, 0.0, 0.0], [*seconds, 0.0, 0.0], [0.0, 0.0, 0.0]])
        .collect();

    let sparse_times = [0.0_f32, 0.5, 1.0];
    let sparse_places = [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
    let burst_times = [0.0_f32, 0.01, 0.02, 0.03, 1.0];
    let burst_places = [
        [0.0_f32, 0.0, 0.0],
        [0.1, 0.0, 0.0],
        [0.2, 0.0, 0.0],
        [0.3, 0.0, 0.0],
        [1.0, 0.0, 0.0],
    ];

    let dense_t = scalars(&dense_times);
    let dense_p = floats(&dense_places);
    let dense_r = floats(&dense_turns);
    let dense_w = scalars(&dense_weights);
    let dense_c = floats(&dense_curved);
    let sparse_t = scalars(&sparse_times);
    let sparse_p = floats(&sparse_places);
    let burst_t = scalars(&burst_times);
    let burst_p = floats(&burst_places);

    let (bin, views) = pack_bytes(&[
        &positions, &delta, &indices, &dense_t, &dense_p, &dense_r, &dense_w, &dense_c, &sparse_t,
        &sparse_p, &burst_t, &burst_p,
    ]);
    let buffer_views: Vec<Value> = views
        .iter()
        .map(|(offset, length)| json!({ "buffer": 0, "byteOffset": offset, "byteLength": length }))
        .collect();

    let document = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0, 1, 2, 3] }],
        "nodes": [
            { "name": "Dense", "mesh": 0 },
            { "name": "Curved", "mesh": 0 },
            { "name": "Sparse", "mesh": 0 },
            { "name": "Burst", "mesh": 0 }
        ],
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "indices": 2,
                "targets": [{ "POSITION": 1 }]
            }],
            "weights": [0.0]
        }],
        "animations": [{
            "name": "all",
            "samplers": [
                { "input": 3, "output": 4, "interpolation": "LINEAR" },
                { "input": 3, "output": 5, "interpolation": "LINEAR" },
                { "input": 3, "output": 6, "interpolation": "LINEAR" },
                { "input": 3, "output": 7, "interpolation": "CUBICSPLINE" },
                { "input": 8, "output": 9, "interpolation": "LINEAR" },
                { "input": 10, "output": 11, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                { "sampler": 1, "target": { "node": 0, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 0, "path": "weights" } },
                { "sampler": 3, "target": { "node": 1, "path": "translation" } },
                { "sampler": 4, "target": { "node": 2, "path": "translation" } },
                { "sampler": 5, "target": { "node": 3, "path": "translation" } }
            ]
        }],
        "buffers": [{ "uri": "clips.bin", "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR" },
            { "bufferView": 3, "componentType": 5126, "count": 61, "type": "SCALAR" },
            { "bufferView": 4, "componentType": 5126, "count": 61, "type": "VEC3" },
            { "bufferView": 5, "componentType": 5126, "count": 61, "type": "VEC4" },
            { "bufferView": 6, "componentType": 5126, "count": 61, "type": "SCALAR" },
            { "bufferView": 7, "componentType": 5126, "count": 183, "type": "VEC3" },
            { "bufferView": 8, "componentType": 5126, "count": 3, "type": "SCALAR" },
            { "bufferView": 9, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 10, "componentType": 5126, "count": 5, "type": "SCALAR" },
            { "bufferView": 11, "componentType": 5126, "count": 5, "type": "VEC3" }
        ]
    });
    let file = write_gltf(&scratch, "clips.gltf", "clips.bin", &document, &bin);

    let plain = imported(&file, &library).expect("plain").it;

    scratch.write(
        BROUGHT,
        rule("clips.gltf", "clips_a_second = 10").as_bytes(),
    );

    let thinned = imported(&file, &library).expect("thinned").it;
    let clip = &thinned.rig.clips[0];

    let dense_place = clip
        .tracks
        .iter()
        .find(|track| track.joint == 0 && matches!(track.keys, Keys::Places(_)))
        .expect("dense place");
    let dense_turn = clip
        .tracks
        .iter()
        .find(|track| track.joint == 0 && matches!(track.keys, Keys::Turns(_)))
        .expect("dense turn");
    let curved_place = clip
        .tracks
        .iter()
        .find(|track| track.joint == 1)
        .expect("curved");
    let sparse_place = clip
        .tracks
        .iter()
        .find(|track| track.joint == 2)
        .expect("sparse");
    let burst_place = clip
        .tracks
        .iter()
        .find(|track| track.joint == 3)
        .expect("burst");

    assert_eq!(dense_place.seconds.len(), 11);
    assert_eq!(dense_place.seconds.first(), Some(&0.0));
    assert_eq!(dense_place.seconds.last(), Some(&1.0));
    assert_eq!(dense_turn.seconds.len(), 11);
    assert_eq!(curved_place.seconds.len(), 11);
    assert_eq!(curved_place.between, Between::Straight);
    assert_eq!(sparse_place.seconds, [0.0, 0.5, 1.0]);
    assert_eq!(burst_place.seconds, [0.0, 1.0]);
    assert_eq!(clip.weighings[0].seconds.len(), 11);
    assert_eq!(clip.weighings[0].seconds.first(), Some(&0.0));
    assert_eq!(clip.weighings[0].seconds.last(), Some(&1.0));

    for seconds in &dense_place.seconds {
        let playing = [Playing {
            clip: 0,
            seconds: *seconds,
            share: 1.0,
        }];
        let before = plain.rig.stands(&playing);
        let after = thinned.rig.stands(&playing);

        for joint in [0, 1] {
            assert!(
                Vec3::from(before[joint].translation).distance(after[joint].translation.into())
                    < 1e-4,
                "joint {joint} at {seconds}s"
            );
        }
    }
}

#[test]
fn obj_and_fbx_models_heed_scale_turned_leaves_out_and_clips_a_second() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));

    let obj = scratch.write(
        "boxes.obj",
        b"o Main\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\no LOD1\nv 5 0 0\nv 6 0 0\nv 5 1 0\nf 4 5 6\n",
    );

    assert_eq!(nodes_of(&obj).expect("obj nodes"), ["Main", "LOD1"]);

    let plain_obj = imported(&obj, &library).expect("plain obj").it;

    assert_eq!(plain_obj.placings.len(), 2);

    scratch.write(
        BROUGHT,
        rule(
            "boxes.obj",
            "scale = 2.0\nturned = [0, 90, 0]\nleaves_out = [\"LOD*\"]",
        )
        .as_bytes(),
    );

    let moved_obj = imported(&obj, &library).expect("tailored obj").it;
    let obj_root = root_transform(2.0, [0.0, 90.0, 0.0]);

    assert_eq!(moved_obj.placings.len(), 1);

    for (before, after) in
        posed_corners(&plain_obj, 0, &[])
            .iter()
            .zip(posed_corners(&moved_obj, 0, &[]))
    {
        assert!(after.distance(obj_root.transform_point3(*before)) < 1e-4);
    }

    scratch.write(
        BROUGHT,
        rule("boxes.obj", "leaves_out = [\"Main\", \"LOD*\"]").as_bytes(),
    );

    assert!(matches!(
        imported(&obj, &library),
        Err(Error::AllLeftOut { path }) if path == obj
    ));

    let fbx_times: Vec<String> = (0..=30)
        .map(|step| (step as i64 * A_SECOND / 30).to_string())
        .collect();
    let fbx_values: Vec<String> = (0..=30)
        .map(|step| {
            format!(
                "{:.6}",
                (step as f64 / 30.0 * std::f64::consts::PI).sin() * 2.0
            )
        })
        .collect();
    let fbx_flags = vec!["8"; 31].join(",");
    let fbx_data = vec!["0"; 124].join(",");
    let fbx_refs = vec!["1"; 31].join(",");

    let fbx_text = format!(
        "FBXHeaderExtension: {{ FBXVersion: 7400 }}\n\
         GlobalSettings: {{ Properties70: {{ P: \"UnitScaleFactor\", \"double\", \"\", \"\", 100 }} }}\n\
         Objects: {{\n\
         Model: 10, \"Model::Main\", \"Mesh\" {{ Version: 232 }}\n\
         Model: 11, \"Model::LOD1\", \"Mesh\" {{ Version: 232 }}\n\
         Geometry: 20, \"Geometry::\", \"Mesh\" {{\n\
         Vertices: *9 {{ a: 0,0,0, 1,0,0, 0,1,0 }}\n\
         PolygonVertexIndex: *3 {{ a: 0,1,-3 }}\n\
         }}\n\
         AnimationStack: 30, \"AnimStack::wave\", \"\" {{\n\
         Properties70: {{ P: \"LocalStop\", \"KTime\", \"Time\", \"\", {A_SECOND} }}\n\
         }}\n\
         AnimationLayer: 31, \"AnimLayer::Base\", \"\" {{}}\n\
         AnimationCurveNode: 32, \"AnimCurveNode::T\", \"\" {{}}\n\
         AnimationCurve: 33, \"AnimCurve::\", \"\" {{\n\
         KeyTime: *31 {{ a: {} }}\n\
         KeyValueFloat: *31 {{ a: {} }}\n\
         KeyAttrFlags: *31 {{ a: {fbx_flags} }}\n\
         KeyAttrDataFloat: *124 {{ a: {fbx_data} }}\n\
         KeyAttrRefCount: *31 {{ a: {fbx_refs} }}\n\
         }}\n\
         }}\n\
         Connections: {{\n\
         C: \"OO\",10,0\n\
         C: \"OO\",11,0\n\
         C: \"OO\",20,10\n\
         C: \"OO\",20,11\n\
         C: \"OO\",31,30\n\
         C: \"OO\",32,31\n\
         C: \"OP\",32,10, \"Lcl Translation\"\n\
         C: \"OP\",33,32, \"d|X\"\n\
         }}\n",
        fbx_times.join(","),
        fbx_values.join(","),
    );
    let fbx = scratch.write("boxes.fbx", fbx_text.as_bytes());

    assert_eq!(nodes_of(&fbx).expect("fbx nodes"), ["Main", "LOD1"]);

    let plain_fbx = imported(&fbx, &library).expect("plain fbx").it;

    assert_eq!(plain_fbx.placings.len(), 2);
    assert!(plain_fbx.rig.clips[0].tracks[0].seconds.len() > 10);

    scratch.write(
        BROUGHT,
        rule(
            "boxes.fbx",
            "scale = 0.5\nturned = [90, 0, 0]\nleaves_out = [\"LOD*\"]\nclips_a_second = 5",
        )
        .as_bytes(),
    );

    let moved_fbx = imported(&fbx, &library).expect("tailored fbx").it;
    let fbx_root = root_transform(0.5, [90.0, 0.0, 0.0]);

    assert_eq!(moved_fbx.placings.len(), 1);
    assert_eq!(moved_fbx.rig.clips[0].tracks[0].seconds.len(), 6);
    assert_eq!(moved_fbx.rig.clips[0].tracks[0].seconds.first(), Some(&0.0));
    assert_eq!(moved_fbx.rig.clips[0].tracks[0].seconds.last(), Some(&1.0));

    for seconds in [0.0, 0.2, 0.6, 1.0] {
        let playing = [Playing {
            clip: 0,
            seconds,
            share: 1.0,
        }];

        for (before, after) in posed_corners(&plain_fbx, 0, &playing)
            .iter()
            .zip(posed_corners(&moved_fbx, 0, &playing))
        {
            assert!(
                after.distance(fbx_root.transform_point3(*before)) < 1e-4,
                "at {seconds}s"
            );
        }
    }
}

#[test]
fn model_names_in_the_library_are_unchanged_where_nothing_is_asked_and_change_when_something_is() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let file = skinned_gltf(&scratch, "skinned.gltf");

    let bare_name = name_of_a_model(&file).expect("bare name");
    let cooked = imported(&file, &library).expect("cooked");

    assert_eq!(cooked.name, bare_name);
    assert_eq!(cooked.made, Made::JustNow);

    scratch.write(
        BROUGHT,
        rule(
            "skinned.gltf",
            "scale = 1.0\nturned = [360, -360, 0]\nleaves_out = []",
        )
        .as_bytes(),
    );

    assert_eq!(name_of_a_model(&file).expect("no-op name"), bare_name);
    assert_eq!(
        imported(&file, &library).expect("cached").made,
        Made::Before
    );

    let mut names = vec![bare_name];

    for body in [
        "scale = 2.0",
        "turned = [0, 90, 0]",
        "leaves_out = [\"None\"]",
        "clips_a_second = 10",
    ] {
        scratch.write(BROUGHT, rule("skinned.gltf", body).as_bytes());

        let name = name_of_a_model(&file).expect("tailored name");

        assert!(!names.contains(&name), "{body} collided");

        names.push(name);
    }
}
