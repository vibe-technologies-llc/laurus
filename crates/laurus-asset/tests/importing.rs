use std::{f32::consts::FRAC_PI_2, path::PathBuf};

use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{
    Block, BlockInAModel, Blockout, Cut, Error, Follows, Library, Light, Made, Model, Part, Plain,
    Plant, Playing, RoughnessIn, SortOfABlock, Stuff, Surface, Unsupported, Wanted,
    blocks_as_one_glb, imported,
};
use laurus_core::{BYTES_OF_A_HOLD, Coding};
use serde_json::{Value, json};

use crate::Scratch;

pub const DOCUMENT: &str = include_str!("square.gltf");

pub fn buffer(indices: [u16; 4]) -> Vec<u8> {
    let places: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let at = [
        [0_u8, 0, 9, 9],
        [255, 0, 9, 9],
        [0, 255, 9, 9],
        [255, 255, 9, 9],
    ];

    places
        .as_flattened()
        .iter()
        .flat_map(|part| part.to_le_bytes())
        .chain(at.into_iter().flatten())
        .chain(indices.into_iter().flat_map(u16::to_le_bytes))
        .collect()
}

pub fn square(changed: impl FnOnce(&mut Value)) -> String {
    let mut document: Value = serde_json::from_str(DOCUMENT).expect("a document");

    changed(&mut document);

    document.to_string()
}

pub fn picture(alphas: impl Fn(usize) -> u8) -> Vec<u8> {
    drawn(|texel| [200, 100, 50, alphas(texel)])
}

pub fn drawn(texels: impl Fn(usize) -> [u8; 4]) -> Vec<u8> {
    let texels: Vec<u8> = (0..64).flat_map(texels).collect();
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, 8, 8);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut writer = encoder.write_header().expect("a header");

    writer.write_image_data(&texels).expect("pixels");
    drop(writer);

    bytes
}

const fn with_a_hole(texel: usize) -> u8 {
    if texel == 0 { 0 } else { 255 }
}

pub struct Bench {
    pub scratch: Scratch,
    pub library: Library,
}

impl Bench {
    pub fn set_up() -> Self {
        let scratch = Scratch::made();

        scratch.write("square.bin", &buffer([0, 1, 2, 3]));
        scratch.write("a picture.png", &picture(with_a_hole));

        Self {
            library: Library::in_folder(scratch.path("library")),
            scratch,
        }
    }

    pub fn document(&self, text: &str) -> PathBuf {
        self.scratch.write("scene.gltf", text.as_bytes())
    }

    pub fn model(&self, text: &str) -> Result<Model, Error> {
        imported(&self.document(text), &self.library).map(|cooked| cooked.it)
    }
}

#[test]
fn a_document_becomes_meshes_materials_lamps_and_views_where_its_nodes_put_them() {
    let bench = Bench::set_up();
    let strip = DOCUMENT.replace(
        r#""indices": 2, "material": 0"#,
        r#""indices": 2, "material": 0, "mode": 5"#,
    );

    let model = bench.model(&strip).expect("a model");

    let [mesh] = &model.meshes[..] else {
        panic!("{:?}", model.meshes);
    };
    let corner = mesh
        .grid
        .unpacked(mesh.corners.last_chunk().expect("the last corner"));

    assert_eq!(mesh.indices, [0, 1, 2, 2, 1, 3]);
    assert!((corner.position[0] - 1.0).abs() < 1e-4);
    assert_eq!(corner.normal, [0.0, 0.0, 1.0]);
    assert!((corner.tangent[0] - 1.0).abs() < 1e-3, "{corner:?}");
    assert_eq!(corner.at, [1.0, 1.0]);
    assert_eq!(
        model.placings[0].rows,
        [
            [2.0, 0.0, 0.0, 10.0],
            [0.0, 2.0, 0.0, 2.0],
            [0.0, 0.0, 2.0, 0.0]
        ]
    );

    let material = model.materials[0];

    assert_eq!(material.cut, Cut::Below(0.5));
    assert_eq!(material.glow.factor, [1.0, 2.0, 3.0]);
    assert_eq!(material.lets_through, 0.4);
    assert!(matches!(
        material.surface,
        Surface::MetalAndRoughness {
            roughness: 0.5,
            texture: Some((_, RoughnessIn::Red)),
            ..
        }
    ));
    assert_eq!(model.textures.len(), 2);
    assert_eq!(
        model.lamps[0].light,
        Light::Lamp {
            candela: [40.0, 20.0, 0.0]
        }
    );
    assert_eq!(model.lamps[0].position, [10.0, 6.0, 0.0]);
    assert_eq!(model.views[0].name, "Front");
    assert!((model.views[0].toward[0] + 1.0).abs() < 1e-5);
}

#[test]
fn a_material_is_cut_only_where_its_picture_or_its_colour_lets_something_through() {
    let bench = Bench::set_up();
    let blended = DOCUMENT.replace("MASK", "BLEND");
    let faint = blended.replace(
        r#""roughnessFactor": 0.5"#,
        r#""roughnessFactor": 0.5, "baseColorFactor": [1, 1, 1, 0.75]"#,
    );
    let cut_of = |text: &str, alpha: fn(usize) -> u8| {
        bench.scratch.write("a picture.png", &picture(alpha));

        let cooked = imported(&bench.document(text), &bench.library).expect("a model");
        let found = cooked.tidied.expect("cooked just now").found_solid;

        (cooked.it.materials[0].cut, found)
    };

    assert_eq!(cut_of(DOCUMENT, with_a_hole), (Cut::Below(0.5), 0));
    assert_eq!(cut_of(DOCUMENT, |_| 120), (Cut::Below(0.5), 0));
    assert_eq!(cut_of(DOCUMENT, |_| 140), (Cut::Nothing, 1));
    assert_eq!(cut_of(&blended, with_a_hole), (Cut::ByChance, 0));
    assert_eq!(cut_of(&blended, |_| 250), (Cut::ByChance, 0));
    assert_eq!(cut_of(&blended, |_| 255), (Cut::Nothing, 1));
    assert_eq!(cut_of(&faint, |_| 255), (Cut::ByChance, 0));
}

#[test]
fn a_mesh_of_nothing_but_flat_triangles_is_placed_nowhere() {
    let bench = Bench::set_up();

    bench.scratch.write("square.bin", &buffer([0, 1, 0, 1]));

    let model = bench.model(DOCUMENT).expect("a model");

    assert!(model.meshes.is_empty());
    assert!(model.placings.is_empty());
    assert_eq!(model.views.len(), 1);
}

#[test]
fn a_model_is_cooked_to_the_same_bytes_however_many_threads_there_are() {
    let bench = Bench::set_up();
    let sources = [Plant::ALL[0].as_glb(3), Plain::Ball.as_glb()];

    for (number, glb) in sources.into_iter().enumerate() {
        let path = bench.scratch.write("model.glb", &glb);
        let cooked = |kept_in: &str| {
            let library = Library::in_folder(bench.scratch.path(&format!("{kept_in} {number}")));
            let cooked = imported(&path, &library).expect("a model");

            assert_eq!(cooked.made, Made::JustNow);

            (cooked.it.packed(), cooked.tidied)
        };
        let alone = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("a thread");

        let first = cooked("first");

        assert_eq!(first, cooked("again"));
        assert_eq!(first, alone.install(|| cooked("alone")));
        assert!(
            imported(
                &path,
                &Library::in_folder(bench.scratch.path(&format!("first {number}")))
            )
            .expect("what was cooked")
            .tidied
            .is_none()
        );
    }
}

#[test]
fn what_was_cooked_before_is_not_cooked_again_until_a_source_changes() {
    let bench = Bench::set_up();
    let document = bench.document(DOCUMENT);

    let made = || {
        let cooked = imported(&document, &bench.library).expect("a model");

        (cooked.made, cooked.it)
    };

    let (first, cooked) = made();
    let (second, kept) = made();

    bench.scratch.write("square.bin", &buffer([2, 1, 0, 0]));

    let (third, changed) = made();

    assert_eq!(
        [first, second, third],
        [Made::JustNow, Made::Before, Made::JustNow]
    );
    assert_eq!(cooked, kept);
    assert_ne!(cooked, changed);

    let texture = bench
        .library
        .texture(&cooked.textures[0])
        .expect("a texture on its shelf");

    assert_eq!((texture.width, texture.height), (8, 8));
    assert_eq!(texture.levels.len(), 4);
    assert!([Coding::TwoChannelBlocks, Coding::FourCurvedChannelBlocks].contains(&texture.coding));
}

#[test]
fn a_library_given_up_cooks_nothing_and_reads_nothing_more() {
    let bench = Bench::set_up();
    let document = bench.document(DOCUMENT);
    let wanted = Wanted::default();

    let library = Library::in_folder(bench.library.folder()).while_it_is(wanted.clone());
    let cooked = imported(&document, &library).expect("a model");

    wanted.give_up();

    assert!(matches!(imported(&document, &library), Err(Error::GivenUp)));
    assert!(matches!(
        library.texture(&cooked.it.textures[0]),
        Err(Error::GivenUp)
    ));
}

#[test]
fn a_document_that_is_wrong_is_refused_by_what_is_wrong_with_it() {
    let bench = Bench::set_up();
    let wrong = |from: &str, to: &str| {
        assert!(DOCUMENT.contains(from), "{from}");

        bench.model(&DOCUMENT.replace(from, to)).err()
    };

    assert!(matches!(
        wrong(r#""children": [1, 2, 3]"#, r#""children": [1, 2, 0]"#),
        Some(Error::TangledNodes { node: 0 })
    ));
    assert!(matches!(
        wrong(r#""children": [1, 2, 3]"#, r#""children": [1, 2, 9]"#),
        Some(Error::Missing { index: 9, .. })
    ));
    assert!(matches!(
        wrong("square.bin", "../square.bin"),
        Some(Error::LeavesTheFolder { .. })
    ));
    assert!(matches!(
        wrong(
            r#""componentType": 5126, "count": 4"#,
            r#""componentType": 5126, "count": 5"#
        ),
        Some(Error::PastTheEnd { .. })
    ));
    assert!(matches!(
        wrong(
            r#""componentType": 5123, "count": 4"#,
            r#""componentType": 5123, "count": 18446744073709551615"#
        ),
        Some(Error::PastTheEnd { .. })
    ));
    assert!(matches!(
        wrong(
            r#""scene": 0,"#,
            r#""scene": 0, "extensionsRequired": ["EXT_x"],"#
        ),
        Some(Error::NeedsExtension { .. })
    ));
    assert!(matches!(
        wrong("a%20picture.png", "square.bin"),
        Some(Error::Unsupported(Unsupported::ImageCoding))
    ));
    assert!(matches!(
        wrong(
            r#""TEXCOORD_0": 1 }, "indices": 2"#,
            r#""TEXCOORD_0": 1 }, "mode": 1, "indices": 2"#
        ),
        Some(Error::Unsupported(Unsupported::PrimitiveMode(1)))
    ));
    assert!(matches!(
        bench.model("{").err(),
        Some(Error::NotGltf { .. })
    ));

    bench.scratch.write("square.bin", &buffer([0, 1, 2, 4]));

    assert!(matches!(
        bench.model(DOCUMENT).err(),
        Some(Error::IndexPastTheEnd {
            corner: 4,
            corners: 4
        })
    ));
}

#[test]
fn a_normal_or_a_coordinate_that_is_no_number_spoils_nothing_but_a_place_does() {
    let bench = Bench::set_up();
    let floats = DOCUMENT
        .replace(
            r#""componentType": 5121, "normalized": true, "count": 4"#,
            r#""componentType": 5126, "count": 4"#,
        )
        .replace(
            r#""byteOffset": 48, "byteLength": 16, "byteStride": 4"#,
            r#""byteOffset": 72, "byteLength": 48"#,
        )
        .replace(r#""TEXCOORD_0": 1"#, r#""TEXCOORD_0": 1, "NORMAL": 3"#)
        .replace(
            r#""count": 4, "type": "SCALAR" }"#,
            r#""count": 4, "type": "SCALAR" },
    { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3" }"#,
        );
    let mut bytes = buffer([0, 1, 2, 3]);

    bytes.extend(f32::NAN.to_le_bytes().repeat(12));
    bench.scratch.write("square.bin", &bytes);

    let model = bench.model(&floats).expect("a model");
    let mesh = &model.meshes[0];
    let corner = mesh
        .grid
        .unpacked(mesh.corners.first_chunk().expect("the first corner"));

    assert_eq!(corner.normal, [0.0, 1.0, 0.0]);
    assert_eq!(corner.at, [0.0, 0.0]);
    assert!(corner.tangent.iter().all(|part| part.is_finite()));

    bytes[..4].copy_from_slice(&f32::INFINITY.to_le_bytes());
    bench.scratch.write("square.bin", &bytes);

    assert!(matches!(
        bench.model(&floats).err(),
        Some(Error::NotFinite { .. })
    ));
}

#[test]
fn every_plant_is_imported_and_is_the_same_again_and_becomes_lighter() {
    let bench = Bench::set_up();

    for plant in Plant::ALL {
        let grown = plant.as_glb(3);
        let path = bench.scratch.write("plant.glb", &grown);

        let model = imported(&path, &bench.library).expect("a model").it;
        let meshes = model.as_one_thing();

        assert_eq!(grown, plant.as_glb(3));
        assert_ne!(grown, plant.as_glb(4));
        assert_eq!(meshes.len(), model.meshes.len());

        for mesh in &meshes {
            let lighter = mesh.lighter(0.25).expect("a lighter one");
            let share = lighter.triangles() as f32 / mesh.triangles() as f32;

            assert!((500..200_000).contains(&mesh.triangles()), "{plant:?}");
            assert!((0.1..0.3).contains(&share), "{plant:?} {share}");
        }
    }
}

#[test]
fn every_plain_shape_is_imported_and_faces_outward() {
    let bench = Bench::set_up();

    for plain in [
        Plain::Ground,
        Plain::Box,
        Plain::Ball,
        Plain::Cylinder,
        Plain::Reed,
    ] {
        let path = bench.scratch.write("plain.glb", &plain.as_glb());

        let model = imported(&path, &bench.library).expect("a model").it;
        let [mesh] = &model.meshes[..] else {
            panic!("{plain:?} is {} meshes", model.meshes.len());
        };
        let (corners, rest) = mesh.corners.as_chunks();

        assert_eq!(model.textures.len(), 1);
        assert!(rest.is_empty());

        for side in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = side.map(|index| mesh.grid.unpacked(&corners[index as usize]));

            let [at_a, at_b, at_c] = [&a, &b, &c].map(|corner| Vec3::from(corner.position));

            let faces = (at_b - at_a).cross(at_c - at_a);

            assert!(faces.dot(at_a + at_b + at_c) > 0.0, "{plain:?} {side:?}");
            assert!(faces.dot(Vec3::from(a.normal)) > 0.0, "{plain:?} {side:?}");
        }
    }
}

#[test]
fn drawn_blocks_made_one_model_stand_where_they_stood_and_wear_what_they_wore() {
    let bench = Bench::set_up();

    let floor = Blockout::of(
        DVec3::new(6.0, 0.5, 4.0),
        SortOfABlock::Box {
            openings: Vec::new(),
        },
        1.0,
    );
    let stairs = Blockout::of(
        DVec3::new(2.0, 3.0, 5.0),
        SortOfABlock::Stairs { steps: 12 },
        2.0,
    );

    let path = bench.scratch.write(
        "room.glb",
        &blocks_as_one_glb(
            "room",
            &[
                BlockInAModel {
                    shape: &floor,
                    at: DVec3::ZERO,
                    turned: Mat3::IDENTITY,
                    slot: None,
                },
                BlockInAModel {
                    shape: &stairs,
                    at: DVec3::new(10.0, 0.5, 0.0),
                    turned: Mat3::from_rotation_y(FRAC_PI_2),
                    slot: Some("oak"),
                },
                BlockInAModel {
                    shape: &floor,
                    at: DVec3::new(0.0, 4.0, 0.0),
                    turned: Mat3::IDENTITY,
                    slot: None,
                },
            ],
        ),
    );
    let model = imported(&path, &bench.library).expect("a model").it;

    let reach_of = |material: &str| {
        let slot = model
            .slots
            .iter()
            .position(|slot| slot == material)
            .expect("a slot by that name") as u32;
        let corners = model
            .meshes
            .iter()
            .filter(|mesh| mesh.material == slot)
            .flat_map(|mesh| {
                mesh.corners
                    .as_chunks()
                    .0
                    .iter()
                    .map(|corner| Vec3::from(mesh.grid.unpacked(corner).position))
            });

        corners.fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[least, most], at| {
            [least.min(at), most.max(at)]
        })
    };

    for (material, least, most) in [
        ("grid", Vec3::new(-3.0, 0.0, -2.0), Vec3::new(3.0, 4.5, 2.0)),
        ("oak", Vec3::new(7.5, 0.5, -1.0), Vec3::new(12.5, 3.5, 1.0)),
    ] {
        let [found_least, found_most] = reach_of(material);

        assert!(found_least.abs_diff_eq(least, 1e-3), "{material}");
        assert!(found_most.abs_diff_eq(most, 1e-3), "{material}");
    }

    assert_eq!(model.textures.len(), 1);
}

#[test]
fn a_block_is_as_large_as_it_was_asked_and_faces_outward_in_its_colours() {
    let bench = Bench::set_up();
    let grey = Block {
        size: [1.0; 3],
        is_round: false,
        colour: [128; 3],
        top: None,
        glows: 0.0,
    };

    for (block, paints) in [
        (grey, 1),
        (
            Block {
                size: [4.0, 0.3, 2.5],
                top: Some([255, 90, 54]),
                ..grey
            },
            2,
        ),
        (
            Block {
                size: [1.5, 6.0, 1.5],
                is_round: true,
                top: Some([255, 90, 54]),
                glows: 40.0,
                ..grey
            },
            2,
        ),
    ] {
        let path = bench.scratch.write("block.glb", &block.as_glb());
        let model = imported(&path, &bench.library).expect("a model").it;

        let mut least = Vec3::INFINITY;
        let mut most = Vec3::NEG_INFINITY;

        let bare = 1;

        assert_eq!(model.materials.len(), bare + paints);

        for mesh in &model.meshes {
            let (corners, _) = mesh.corners.as_chunks();
            let corners: Vec<_> = corners
                .iter()
                .map(|corner| mesh.grid.unpacked(corner))
                .collect();

            for corner in &corners {
                least = least.min(corner.position.into());
                most = most.max(corner.position.into());
            }

            for side in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = side.map(|index| &corners[index as usize]);

                let [at_a, at_b, at_c] = [a, b, c].map(|corner| Vec3::from(corner.position));

                let faces = (at_b - at_a).cross(at_c - at_a);
                let normals = [a, b, c].map(|corner| Vec3::from(corner.normal));

                assert!(faces.dot(normals.iter().sum()) >= 0.0, "{block:?} {side:?}");
            }
        }

        let size = Vec3::from(block.size);

        assert!((most - least).abs_diff_eq(size, 2e-3), "{least} {most}");
        assert!((most + least).abs_diff_eq(Vec3::ZERO, 2e-3));
    }
}

const CLIPS_OF_NIMBLE_MOVES: [&str; 16] = [
    "jog",
    "run",
    "sprint",
    "creep",
    "leap",
    "fall",
    "slide",
    "vault",
    "hang",
    "pull up",
    "wall at the left",
    "wall at the right",
    "cheer",
    "climb up",
    "climb down",
    "climb still",
];

#[test]
fn a_figure_runs_leaps_and_climbs_in_place_without_a_jump_from_key_to_key() {
    let bench = Bench::set_up();

    for plain in [Plain::Figure, Plain::Runner] {
        let path = bench.scratch.write("nimble.glb", &plain.as_glb());
        let rig = imported(&path, &bench.library).expect("a model").it.rig;
        let hips = rig.joint_named("hips").expect("hips");

        for name in CLIPS_OF_NIMBLE_MOVES {
            let clip = rig.clip_named(name).expect("a clip");
            let lasts = rig.clips[clip].seconds;

            let at = |share: f32| {
                rig.stands(&[Playing {
                    clip,
                    seconds: lasts * share,
                    share: 1.0,
                }])
            };
            let mut before = at(0.0);

            for step in 1..=200_u8 {
                let now = at(f32::from(step) / 200.0);

                for (joint, (was, is)) in before.iter().zip(&now).enumerate() {
                    let [was, is] = [was, is].map(|stands| Vec3::from(stands.translation));

                    assert!(is.is_finite(), "{name} {joint}");
                    assert!(was.distance(is) < 0.08, "{name} {step} {joint} {was} {is}");
                    assert!(is.length() < 2.7, "{name} {step} {joint} {is}");
                }

                let middle = Vec3::from(now[hips].translation).with_y(0.0);

                assert!(middle.length() < 0.2, "{name} {step} {middle}");

                before = now;
            }
        }
    }
}

#[test]
fn a_figure_on_a_ladder_holds_on_without_sliding_and_never_goes_through_it() {
    const METRES_TO_A_LADDER: f32 = 0.31;
    const HOLD: [&str; 4] = ["left hand", "right hand", "left foot", "right foot"];
    const STEPS: u16 = 240;

    let bench = Bench::set_up();
    let path = bench.scratch.write("figure.glb", &Plain::Figure.as_glb());

    let model = imported(&path, &bench.library).expect("a model").it;
    let rig = &model.rig;

    let holds = HOLD.map(|name| rig.joint_named(name).expect("a joint"));

    for (name, climbs) in [
        ("climb up", 0.7),
        ("climb down", -0.7),
        ("climb still", 0.0),
    ] {
        let clip = rig.clip_named(name).expect("a clip");
        let lasts = rig.clips[clip].seconds;

        let at = |step: u16| {
            let seconds = lasts * f32::from(step) / f32::from(STEPS);

            rig.stands(&[Playing {
                clip,
                seconds,
                share: 1.0,
            }])
        };
        let went = climbs * lasts / f32::from(STEPS);

        let mut before = at(0);
        let mut held = [0_u16; 4];

        for step in 1..=STEPS {
            let now = at(step);

            for (joint, stands) in now.iter().enumerate() {
                let is = Vec3::from(stands.translation);

                assert!(
                    is.z < METRES_TO_A_LADDER - 0.03,
                    "{name} {step} {joint} {is}"
                );
            }

            for (joint, held) in holds.iter().zip(&mut held) {
                let [was, is] =
                    [&before, &now].map(|stands| Vec3::from(stands[*joint].translation));

                let slid = is - was + Vec3::Y * went;

                *held += u16::from(slid.length() < 4e-4);
            }

            before = now;
        }

        assert!(held.iter().all(|held| *held > STEPS / 2), "{name} {held:?}");
    }
}

#[test]
fn a_plain_figure_stands_on_its_feet_and_walks_without_one_sliding() {
    let bench = Bench::set_up();
    let path = bench.scratch.write("figure.glb", &Plain::Figure.as_glb());

    let model = imported(&path, &bench.library).expect("a model").it;
    let rig = &model.rig;

    let names: Vec<&str> = rig.clips.iter().map(|clip| clip.name.as_str()).collect();
    let feet = ["left foot", "right foot"].map(|foot| rig.joint_named(foot).expect("a foot"));
    let after = |clip: &str, seconds: f32| {
        rig.stands(&[Playing {
            clip: rig.clip_named(clip).expect("a clip"),
            seconds,
            share: 1.0,
        }])
    };

    let is_held = |joint: usize| {
        let hold = joint as u16;

        model.meshes.iter().any(|mesh| {
            let (holds, _) = mesh.holds.as_chunks::<BYTES_OF_A_HOLD>();

            holds
                .iter()
                .any(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]) == hold)
        })
    };

    assert_eq!(names[..3], ["stand", "walk", "turn"]);
    assert_eq!(names[3..], CLIPS_OF_NIMBLE_MOVES);
    assert!((0..rig.skins[0].joints.len()).all(is_held));

    for (clip, lasts) in [("stand", 4.0), ("walk", 1.0), ("turn", 1.2)] {
        let mut before = after(clip, 0.0);

        for step in 1..=240_u8 {
            let now = after(clip, lasts * f32::from(step) / 240.0);

            for foot in feet {
                let [was, is] = [&before, &now].map(|stands| Vec3::from(stands[foot].translation));

                let is_down = was.y < 0.0805 && is.y < 0.0805;

                assert!(is.y > 0.078, "{clip} {step} {is}");
                assert!(
                    !is_down || was.distance(is) < 2e-3,
                    "{clip} {step} {was} {is}"
                );
            }

            before = now;
        }
    }

    for mesh in &model.meshes {
        let (corners, _) = mesh.corners.as_chunks();

        for side in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = side.map(|index| mesh.grid.unpacked(&corners[index as usize]));

            let [at_a, at_b, at_c] = [&a, &b, &c].map(|corner| Vec3::from(corner.position));

            let faces = (at_b - at_a).cross(at_c - at_a);

            assert!(faces.dot(Vec3::from(a.normal)) > 0.0, "{side:?}");
        }
    }
}

#[test]
fn a_held_mesh_comes_with_the_joints_that_hold_it_and_the_clips_that_move_them() {
    let bench = Bench::set_up();
    let path = bench.scratch.write("reed.glb", &Plain::Reed.as_glb());

    let model = imported(&path, &bench.library).expect("a model").it;
    let back = Model::unpacked(&model.packed()).expect("what was packed");
    let rig = &model.rig;

    let names: Vec<&str> = rig.joints.iter().map(|joint| joint.name.as_str()).collect();
    let clips: Vec<(&str, f32)> = rig
        .clips
        .iter()
        .map(|clip| (clip.name.as_str(), clip.seconds))
        .collect();

    assert_eq!(back, model);
    assert_eq!(names, ["reed", "joint 1", "joint 2", "joint 3", "joint 4"]);
    assert_eq!(clips, [("sway", 4.0), ("bow", 2.0)]);
    assert_eq!(model.meshes[0].joints(), 4);
    assert_eq!(model.placings[0].follows, Follows::Skin(0));

    let tip_after = |seconds: f32| {
        let stands = rig.stands(&[Playing {
            clip: rig.clip_named("bow").expect("a clip"),
            seconds,
            share: 1.0,
        }]);
        let rows = rig.bends(0, &stands)[3];

        Vec3::from(rows.map(|[x, y, z, by]| x * 0.0 + y * 2.0 + z * 0.0 + by))
    };
    let bowed = tip_after(1.0);

    assert!(tip_after(0.0).distance(Vec3::Y * 2.0) < 1e-5);
    assert!(tip_after(2.0).distance(Vec3::Y * 2.0) < 1e-4);
    assert!(bowed.z > 1.0 && bowed.y < 1.5, "{bowed}");
}

#[test]
fn what_stands_on_a_moving_node_follows_it_and_clips_that_make_no_sense_are_refused() {
    let bench = Bench::set_up();
    let moving = DOCUMENT
        .replace(
            r#""type": "SCALAR" }
  ],"#,
            r#""type": "SCALAR" },
    { "bufferView": 3, "componentType": 5126, "count": 2, "type": "SCALAR" },
    { "bufferView": 4, "componentType": 5126, "count": 2, "type": "VEC3" }
  ],
  "animations": [{
    "samplers": [{ "input": 3, "output": 4 }],
    "channels": [
      { "sampler": 0, "target": { "node": 1, "path": "translation" } },
      { "sampler": 0, "target": { "node": 1, "path": "weights" } },
      { "sampler": 0, "target": { "path": "scale" } }
    ]
  }],"#,
        )
        .replace(
            r#""byteOffset": 64, "byteLength": 8 }"#,
            r#""byteOffset": 64, "byteLength": 8 },
    { "buffer": 0, "byteOffset": 72, "byteLength": 8 },
    { "buffer": 0, "byteOffset": 80, "byteLength": 24 }"#,
        );
    let timed = |seconds: [f32; 2]| {
        let mut bytes = buffer([0, 1, 2, 3]);

        bytes.extend(
            seconds
                .into_iter()
                .chain([0.0, 1.0, 0.0, 0.0, 5.0, 0.0])
                .flat_map(f32::to_le_bytes),
        );

        bench.scratch.write("square.bin", &bytes)
    };

    timed([0.0, 2.0]);

    let model = bench.model(&moving).expect("a model");
    let Follows::Joint(joint) = model.placings[0].follows else {
        panic!("{:?}", model.placings[0]);
    };
    let stands = model.rig.stands(&[Playing {
        clip: 0,
        seconds: 1.0,
        share: 1.0,
    }]);

    assert_eq!(model.rig.clips[0].name, "clip 1");
    assert_eq!(model.rig.clips[0].tracks.len(), 1);
    assert_eq!(
        stands[joint as usize].translation.to_array(),
        [10.0, 6.0, 0.0]
    );
    assert!(model.lamps[0].joint.is_some());

    timed([2.0, 0.0]);

    let backwards = bench.model(&moving).err();

    assert!(
        matches!(backwards, Some(Error::UnevenClip { clip: 0 })),
        "{backwards:?}"
    );
}

#[test]
fn a_number_too_large_to_hold_is_refused_wherever_the_document_gives_it() {
    let bench = Bench::set_up();

    for (from, to, part) in [
        (
            r#""emissiveFactor": [1, 2, 3]"#,
            r#""emissiveFactor": [1, 2, 1e39]"#,
            Part::Material,
        ),
        (
            r#""roughnessFactor": 0.5"#,
            r#""roughnessFactor": -1e40"#,
            Part::Material,
        ),
        (
            r#""type": "point""#,
            r#""type": "spot", "spot": { "innerConeAngle": 1e39 }"#,
            Part::Light,
        ),
    ] {
        let refused = bench.model(&DOCUMENT.replace(from, to)).err();

        assert!(
            matches!(refused, Some(Error::NotFinite { part: named, index: 0 }) if named == part),
            "{to}: {refused:?}"
        );
    }
}

#[test]
fn a_name_longer_than_is_kept_is_cut_short_and_the_model_is_read_again() {
    let bench = Bench::set_up();
    let long = DOCUMENT.replace("Front", &"é".repeat(4000));

    let document = bench.document(&long);

    let cooked = imported(&document, &bench.library).expect("a model");
    let again = imported(&document, &bench.library).expect("what was cooked");

    assert_eq!(cooked.it.views[0].name, "é".repeat(2048));
    assert_eq!(again.made, Made::Before);
    assert_eq!(again.it, cooked.it);
}

const CLIPS_THAT_GO_ROUND: [&str; 15] = [
    "stroll",
    "walk",
    "jog",
    "walk back",
    "walk left",
    "walk right",
    "walk hard left",
    "walk hard right",
    "jog left",
    "jog right",
    "jog hard left",
    "jog hard right",
    "step left",
    "step right",
    "stand",
];

#[test]
fn a_figure_that_roams_sets_off_turns_and_halts_without_a_foot_sliding_or_a_joint_jumping() {
    let bench = Bench::set_up();
    let path = bench.scratch.write("rover.glb", &Plain::Rover.as_glb());

    let rig = imported(&path, &bench.library).expect("a model").it.rig;
    let toes = ["left toes", "right toes"].map(|toes| rig.joint_named(toes).expect("toes"));
    let hips = rig.joint_named("hips").expect("hips");

    let at_rest: Vec<Vec3> = rig
        .stands(&[Playing {
            clip: rig.clip_named("stand").expect("a clip"),
            seconds: 0.0,
            share: 1.0,
        }])
        .iter()
        .map(|stands| stands.translation.into())
        .collect();

    for (clip, played) in rig.clips.iter().enumerate() {
        let name = &played.name;
        let steps = (played.seconds * 120.0) as u16;

        let at = |step: u16| {
            let stands = rig.stands(&[Playing {
                clip,
                seconds: played.seconds * f32::from(step) / f32::from(steps),
                share: 1.0,
            }]);

            stands
                .iter()
                .map(|stands| Vec3::from(stands.translation))
                .collect::<Vec<Vec3>>()
        };
        let mut before = at(0);
        let mut put_down = [None; 2];

        for step in 1..=steps {
            let now = at(step);

            for (was, is) in before.iter().zip(&now) {
                assert!(was.distance(*is) < 0.07, "{name} {step} {was} {is}");
            }

            for (toes, put_down) in toes.into_iter().zip(&mut put_down) {
                let stands = now[toes];

                if stands.y < 0.032 {
                    let first: Vec3 = *put_down.get_or_insert(stands);

                    assert!(first.distance(stands) < 0.013, "{name} {step} {stands}");
                } else {
                    *put_down = None;
                }
            }

            before = now;
        }

        if name.starts_with("halt") || name.starts_with("pull up") || name.starts_with("turn") {
            let apart = |joint: usize, of: &[Vec3]| (of[joint] - of[hips]).length();

            for joint in hips..before.len() {
                let off = apart(joint, &before) - apart(joint, &at_rest);

                assert!(off.abs() < 0.02, "{name} {joint} {off}");
            }
        }

        let goes_round = rig.goes_round(clip, hips);

        if CLIPS_THAT_GO_ROUND.contains(&name.as_str()) || name.starts_with("turn") {
            assert!(goes_round, "{name}");
        } else if ["set off", "stroll off", "halt", "stop", "dash", "pull up"]
            .iter()
            .any(|word| name.starts_with(word))
        {
            assert!(!goes_round, "{name}");
        }
    }
}

#[test]
fn a_file_says_that_its_coordinates_are_kept_exactly() {
    let bench = Bench::set_up();
    let mut bytes = buffer([0, 1, 2, 3]);

    bytes[52] = 100;
    bench.scratch.write("square.bin", &bytes);

    let slid = |changed: &dyn Fn(&mut Value)| {
        let cooked = imported(&bench.document(&square(changed)), &bench.library).expect("a model");
        let [mesh] = &cooked.it.meshes[..] else {
            panic!("{:?}", cooked.it.meshes);
        };

        let is_exact = mesh
            .corners
            .as_chunks()
            .0
            .iter()
            .any(|corner| mesh.grid.unpacked(corner).at[0] == 100.0 / 255.0);
        let slid = cooked.tidied.expect("cooked just now").slid_at_most;

        assert_eq!(is_exact, slid == 0.0);

        slid
    };
    let says = |part: &'static str, what: Value| {
        slid(&move |document| document[part][0]["extras"]["laurus_exact"] = what.clone())
    };

    assert!(slid(&|_| {}) > 0.0);

    for part in ["scenes", "meshes"] {
        assert_eq!(says(part, Value::Bool(true)), 0.0);
        assert_eq!(says(part, Value::from(1)), 0.0);
        assert!(says(part, Value::Bool(false)) > 0.0);
        assert!(says(part, Value::from("no word we know")) > 0.0);
    }
}

fn rough_and_metallic(metal: u8) -> Vec<u8> {
    let texels: Vec<u8> = (0..64).flat_map(|_| [0, 128, metal]).collect();
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, 8, 8);

    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);

    let mut writer = encoder.write_header().expect("a header");

    writer.write_image_data(&texels).expect("pixels");
    drop(writer);

    bytes
}

#[test]
fn what_a_material_is_made_of_is_guessed_from_what_it_says_and_is_stone_where_it_says_nothing() {
    let bench = Bench::set_up();

    bench.scratch.write("rust.png", &rough_and_metallic(40));
    bench.scratch.write("steel.png", &rough_and_metallic(230));

    let made_of = |material: Value| {
        let text = square(|document| {
            document["images"] = json!([{ "uri": "rust.png" }, { "uri": "steel.png" }]);
            document["textures"] = json!([{ "source": 0 }, { "source": 1 }]);
            document["materials"] = json!([material]);
            document["extensionsRequired"] = json!([]);
        });

        bench.model(&text).expect("a model").materials[0].made_of()
    };
    let textured = |image: u32| json!({ "metallicRoughnessTexture": { "index": image } });
    let with = |metallic: f32| json!({ "metallicFactor": metallic });
    let transmits = json!({ "KHR_materials_transmission": { "transmissionFactor": 0.9 } });
    let faint = json!({ "metallicFactor": 0, "baseColorFactor": [1, 1, 1, 0.2] });

    for (material, stuff) in [
        (json!({ "pbrMetallicRoughness": with(0.0) }), Stuff::Stone),
        (json!({ "pbrMetallicRoughness": with(1.0) }), Stuff::Metal),
        (json!({ "pbrMetallicRoughness": textured(0) }), Stuff::Stone),
        (json!({ "pbrMetallicRoughness": textured(1) }), Stuff::Metal),
        (
            json!({ "name": "Wood_01", "pbrMetallicRoughness": textured(0) }),
            Stuff::Wood,
        ),
        (
            json!({ "name": "RedCurtain", "pbrMetallicRoughness": with(0.0) }),
            Stuff::Cloth,
        ),
        (
            json!({ "name": "wood", "extensions": transmits }),
            Stuff::Glass,
        ),
        (
            json!({ "alphaMode": "BLEND", "pbrMetallicRoughness": faint }),
            Stuff::Glass,
        ),
    ] {
        assert_eq!(made_of(material.clone()), stuff, "{material}");
    }
}
