use std::{collections::BTreeSet, f32::consts::FRAC_PI_2, fmt::Write as _};

use glam::{DAffine3, DMat3, DQuat, DVec3, Vec3};
use laurus_asset::{Cut, Error, Follows, Mesh, Model, Placing, Playing, links_of, name_of_a_model};
use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Hold, unpacked_tint};

use crate::bringing::{Bench, affine, finish, is_near, material, stand_alike, stood, wear_alike};

const PICTURES: [&str; 3] = ["checks.png", "rough.png", "bumps.png"];
const EACH_THING: [&str; 4] = ["Wood_planks", "Steel", "Lamp", "Pane"];
const A_SECOND: i64 = 46_186_158_000;
const SHEET: &str = "\
Vertices: *12 { a: 0,0,0, 1,0,0, 1,1,0, 0,1,0 }
PolygonVertexIndex: *4 { a: 0,1,2,-4 }
LayerElementMaterial: 0 { MappingInformationType: \"AllSame\"
ReferenceInformationType: \"IndexToDirect\"
Materials: *1 { a: 0 } }
";

#[derive(Default)]
struct Written {
    settings: String,
    objects: String,
    connections: String,
}

struct Placed {
    at_rest: Vec3,
    place: Vec3,
    normal: Vec3,
}

fn property(name: &str, values: &[f64]) -> String {
    let values: Vec<String> = values.iter().map(|value| format!("{value:?}")).collect();

    format!("P: \"{name}\", \"\", \"\", \"A\", {}\n", values.join(","))
}

impl Written {
    fn says(mut self, name: &str, value: i64) -> Self {
        writeln!(self.settings, "P: \"{name}\", \"int\", \"\", \"\", {value}").expect("room");

        self
    }

    fn with(mut self, kind: &str, number: u32, name: &str, class: &str, holds: &str) -> Self {
        writeln!(
            self.objects,
            "{kind}: {number}, \"{kind}::{name}\", \"{class}\" {{\n{holds}\n}}"
        )
        .expect("room");

        self
    }

    fn model(self, number: u32, name: &str, class: &str, properties: &[(&str, &[f64])]) -> Self {
        let properties: String = properties
            .iter()
            .map(|(name, values)| property(name, values))
            .collect();

        self.with(
            "Model",
            number,
            name,
            class,
            &format!("Version: 232\nProperties70: {{\n{properties}}}"),
        )
    }

    fn sheet(self, number: u32, besides: &str) -> Self {
        self.with("Geometry", number, "", "Mesh", &format!("{SHEET}{besides}"))
    }

    fn hangs(mut self, child: u32, parent: u32) -> Self {
        writeln!(self.connections, "C: \"OO\",{child},{parent}").expect("room");

        self
    }

    fn fills(mut self, child: u32, parent: u32, property: &str) -> Self {
        writeln!(
            self.connections,
            "C: \"OP\",{child},{parent}, \"{property}\""
        )
        .expect("room");

        self
    }

    fn curve(self, number: u32, node: u32, property: &str, keys: &[Key]) -> Self {
        let each = |of: &dyn Fn(&Key) -> String| -> String {
            keys.iter().map(of).collect::<Vec<_>>().join(",")
        };
        let count = keys.len();

        let holds = format!(
            "KeyTime: *{count} {{ a: {} }}\nKeyValueFloat: *{count} {{ a: {} }}\n\
             KeyAttrFlags: *{count} {{ a: {} }}\nKeyAttrDataFloat: *{} {{ a: {} }}\n\
             KeyAttrRefCount: *{count} {{ a: {} }}",
            each(&|key| ((key.seconds * A_SECOND as f64) as i64).to_string()),
            each(&|key| format!("{:?}", key.value)),
            each(&|key| key.how.to_string()),
            count * 4,
            each(&|key| {
                let [leaves, next_comes] = [key.leaves, key.next_comes]
                    .map(|slope| (slope as f32).to_bits().cast_signed());

                format!("{leaves},{next_comes},218434821,0")
            }),
            each(&|_| "1".to_owned()),
        );

        self.with("AnimationCurve", number, "", "", &holds)
            .fills(number, node, property)
    }

    fn clip(self, number: u32, name: &str, ends: f64) -> Self {
        let ends = (ends * A_SECOND as f64) as i64;

        self.with(
            "AnimationStack",
            number,
            name,
            "",
            &format!(
                "Properties70: {{\nP: \"LocalStart\", \"KTime\", \"Time\", \"\", 0\nP: \"LocalStop\", \"KTime\", \"Time\", \"\", {ends}\n\
                 P: \"ReferenceStop\", \"KTime\", \"Time\", \"\", {ends}\n}}"
            ),
        )
        .with("AnimationLayer", number + 1, "BaseLayer", "", "")
        .hangs(number + 1, number)
    }

    fn animated(self, number: u32, layer: u32, object: u32, property: &str) -> Self {
        self.with("AnimationCurveNode", number, "T", "", "")
            .hangs(number, layer)
            .fills(number, object, property)
    }

    fn text(&self) -> String {
        let Self {
            settings,
            objects,
            connections,
        } = self;

        format!(
            "; FBX 7.4.0 project file\nFBXHeaderExtension:  {{\nFBXVersion: 7400\n}}\n\
             GlobalSettings:  {{\nVersion: 1000\nProperties70:  {{\n{settings}}}\n}}\n\
             Objects:  {{\n{objects}}}\nConnections:  {{\n{connections}}}\n"
        )
    }

    fn made(&self, bench: &Bench) -> Model {
        bench
            .made(&[("written.fbx", &self.text())])
            .expect("a model")
    }
}

#[derive(Clone, Copy)]
struct Key {
    seconds: f64,
    value: f64,
    how: u32,
    leaves: f64,
    next_comes: f64,
}

impl Key {
    const HELD: u32 = 0x2;
    const STRAIGHT: u32 = 0x4;
    const CURVED_AND_BROKEN: u32 = 0x8 | 0x400 | 0x800;

    const fn at(seconds: f64, value: f64, how: u32) -> Self {
        Self {
            seconds,
            value,
            how,
            leaves: 0.0,
            next_comes: 0.0,
        }
    }

    const fn sloping(self, leaves: f64, next_comes: f64) -> Self {
        Self {
            leaves,
            next_comes,
            ..self
        }
    }
}

fn in_metres() -> Written {
    Written::default().says("UnitScaleFactor", 100)
}

fn joint_stands(model: &Model, name: &str, playing: &[Playing]) -> glam::Affine3A {
    let joint = model.rig.joint_named(name).expect("a joint");

    model.rig.stands(playing)[joint]
}

fn drawn(model: &Model, placing: &Placing, playing: &[Playing]) -> Vec<Placed> {
    let mesh: &Mesh = &model.meshes[placing.mesh as usize];
    let stands = model.rig.stands(playing);
    let at_rest = model.rig.stands(&[]);
    let weights = model.rig.weights_under(playing, &[]);

    let morphs = placing
        .morphs
        .map_or(&[][..], |first| &weights[first as usize..]);
    let moved = mesh.weighed(morphs);
    let holds = mesh.holds.as_chunks::<BYTES_OF_A_HOLD>().0;
    let corners = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>().0;

    corners
        .iter()
        .zip(&moved)
        .enumerate()
        .map(|(at, (corner, moved))| {
            let still: Vec3 = mesh.grid.unpacked(corner).position.into();
            let [place, normal] = [moved.position, moved.normal].map(Vec3::from);

            let bent =
                |stands: &[glam::Affine3A], place: Vec3, is_a_way: bool| match placing.follows {
                    Follows::Nothing => affine(&placing.rows).transform_point3(place),

                    Follows::Joint(joint) => {
                        let whole = stands[joint as usize];

                        if is_a_way {
                            whole.transform_vector3(place)
                        } else {
                            whole.transform_point3(place)
                        }
                    }

                    Follows::Skin(skin) => {
                        let bends = model.rig.bends(skin as usize, stands);
                        let hold = Hold::unpacked(&holds[at]);

                        hold.joints
                            .iter()
                            .zip(hold.shares)
                            .map(|(joint, share)| {
                                let bend = affine(&bends[usize::from(*joint)]);

                                share
                                    * if is_a_way {
                                        bend.transform_vector3(place)
                                    } else {
                                        bend.transform_point3(place)
                                    }
                            })
                            .sum()
                    }
                };

            Placed {
                at_rest: bent(&at_rest, still, false),
                place: bent(&stands, place, false),
                normal: bent(&stands, normal, true).normalize(),
            }
        })
        .collect()
}

fn move_alike(one: &Model, other: &Model, clip: &str, seconds: f32) {
    let [ours, theirs] = [one, other].map(|model| {
        let playing = [Playing {
            clip: model.rig.clip_named(clip).expect("a clip"),
            seconds,
            share: 1.0,
        }];

        model
            .placings
            .iter()
            .flat_map(|placing| drawn(model, placing, &playing))
            .collect::<Vec<_>>()
    });

    for corner in &ours {
        let has_one_like_it = theirs.iter().any(|other| {
            corner.at_rest.distance(other.at_rest) < 1e-3
                && corner.place.distance(other.place) < 3e-3
                && corner.normal.distance(other.normal) < 0.03
        });

        assert!(
            has_one_like_it,
            "{clip} at {seconds}: {} is at {}",
            corner.at_rest, corner.place
        );
    }
}

#[test]
fn an_fbx_stands_and_is_worn_as_the_gltf_of_the_same_scene_whether_binary_or_text() {
    let bench = Bench::set_up();
    let gltf = bench.model(&bench.brings(&["things.glb"]));
    let with_everything_in_it = bench.model(&bench.brings(&["things-text.fbx"]));
    let binary = bench.model(&bench.brings(&[&["things.fbx"], &PICTURES[..]].concat()));

    for fbx in [&binary, &with_everything_in_it] {
        assert_eq!(fbx.placings.len(), gltf.placings.len());
        assert_eq!(fbx.meshes.len(), gltf.meshes.len());
        assert_eq!(fbx.textures.len(), 3);

        stand_alike(fbx, &gltf, 2e-3, 0.01);
        wear_alike(fbx, &gltf, &EACH_THING);

        let tints = |model: &Model| -> BTreeSet<[u8; 8]> {
            model
                .meshes
                .iter()
                .filter(|mesh| mesh.besides.what.is_tinted)
                .flat_map(|mesh| mesh.besides.bytes.as_chunks::<8>().0.iter().copied())
                .collect()
        };
        let [ours, theirs] = [fbx, &gltf].map(tints);

        assert!(!ours.is_empty());

        for tint in &ours {
            assert!(
                theirs
                    .iter()
                    .any(|other| { is_near(&unpacked_tint(tint), &unpacked_tint(other)) }),
                "{:?}",
                unpacked_tint(tint)
            );
        }
    }
}

#[test]
fn a_picture_an_fbx_moves_turns_and_scales_lies_as_in_the_gltf() {
    let bench = Bench::set_up();

    let fbx = bench.model(&bench.brings(&["laid.fbx", "checks.png"]));
    let gltf = bench.model(&bench.brings(&["laid.glb"]));

    stand_alike(&fbx, &gltf, 2e-3, 0.01);
    wear_alike(&fbx, &gltf, &["Laid"]);
}

#[test]
fn the_clips_of_an_fbx_move_its_skin_and_its_morphs_as_those_of_the_gltf_do() {
    let bench = Bench::set_up();

    let fbx = bench.model(&bench.brings(&["moves.fbx"]));
    let gltf = bench.model(&bench.brings(&["moves.glb"]));

    let clips = |model: &Model| -> Vec<(String, u32)> {
        let mut clips: Vec<_> = model
            .rig
            .clips
            .iter()
            .map(|clip| (clip.name.clone(), (clip.seconds * 100.0).round() as u32))
            .collect();

        clips.sort();

        clips
    };
    let morphs = |model: &Model| -> Vec<(String, u32)> {
        model
            .rig
            .morphs
            .iter()
            .map(|morph| (morph.name.clone(), (morph.at_rest * 100.0) as u32))
            .collect()
    };
    let hang_from = |model: &Model| -> BTreeSet<(String, String)> {
        model
            .rig
            .joints
            .iter()
            .filter(|joint| joint.name != "Body")
            .map(|joint| {
                let under = joint
                    .under
                    .map(|under| model.rig.joints[under as usize].name.clone());

                (joint.name.clone(), under.unwrap_or_default())
            })
            .collect()
    };

    assert_eq!(
        clips(&fbx),
        [("Walk".to_owned(), 40), ("Wave".to_owned(), 40)]
    );
    assert_eq!(morphs(&fbx), morphs(&gltf));
    assert_eq!(
        morphs(&fbx),
        [("swell".to_owned(), 0), ("lean".to_owned(), 25)]
    );
    assert_eq!(hang_from(&fbx), hang_from(&gltf));

    for clip in ["Walk", "Wave"] {
        for seconds in [0.0, 0.1, 0.137, 0.25, 0.3, 0.4] {
            move_alike(&fbx, &gltf, clip, seconds);
        }
    }
}

#[test]
fn a_rig_of_an_fbx_wears_the_clips_of_a_gltf_and_its_own_are_worn_by_the_other() {
    let bench = Bench::set_up();

    let fbx = bench.model(&bench.brings(&["moves.fbx"]));
    let gltf = bench.model(&bench.brings(&["moves.glb"]));

    for ([wears, of], above_the_hips) in [[&fbx, &gltf], [&gltf, &fbx]]
        .into_iter()
        .flat_map(|both| ["Figure", "elsewhere"].map(|named| (both, named)))
    {
        let mut clips_of = (*of.rig).clone();

        let figure = clips_of.joint_named("Figure").expect("a joint");

        clips_of.joints[figure].name = above_the_hips.to_owned();

        let pairing = wears.rig.paired_with(&clips_of);
        let clip = clips_of.clip_named("Walk").expect("a clip");

        let worn = wears.rig.worn(&clips_of, &pairing, clip);
        let mut rig = wears.rig.to_wear(&clips_of);

        rig.clips[clip] = worn.expect("a clip that is worn");

        for seconds in [0.0, 0.1, 0.25, 0.4] {
            let playing = [Playing {
                clip,
                seconds,
                share: 1.0,
            }];
            let [stands, theirs] = [&rig, &clips_of].map(|rig| rig.stands(&playing));

            for name in ["Hips", "Arm.L", "Leg.R"] {
                let [own, other] = [(&rig, &stands), (&clips_of, &theirs)].map(|(rig, stands)| {
                    stands[rig.joint_named(name).expect("a joint")].translation
                });

                assert!(
                    own.distance(other) < 3e-3,
                    "{name} below {above_the_hips} at {seconds}: {own} and {other}"
                );
            }
        }
    }
}

const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 2, 0],
    [1, 0, 2],
    [2, 0, 1],
    [2, 1, 0],
];

fn turned(degrees: [f64; 3], order: [usize; 3]) -> DQuat {
    order.iter().fold(DQuat::IDENTITY, |turned, axis| {
        DQuat::from_axis_angle(DVec3::AXES[*axis], degrees[*axis].to_radians()) * turned
    })
}

#[test]
fn a_node_turns_in_its_own_order_about_its_pivots_and_carries_what_lies_askew_in_it() {
    let bench = Bench::set_up();

    let place = [1.0, 2.0, 3.0];
    let turn = [20.0, -35.0, 50.0];
    let size = [1.5, 0.5, 2.0];
    let [before, after] = [[10.0, 20.0, -30.0], [-15.0, 5.0, 25.0]];
    let [turns_about, turns_off] = [[0.3, 0.1, -0.2], [0.05, 0.4, 0.1]];
    let [scales_about, scales_off] = [[-0.5, 0.25, 0.1], [0.2, -0.1, 0.3]];
    let [askew_place, askew_turn, askew_size] =
        [[0.5, 0.0, -0.25], [0.0, 90.0, 10.0], [2.0, 1.0, 0.5]];

    for (number, order) in ORDERS.into_iter().enumerate() {
        let model = in_metres()
            .model(
                1,
                "Under",
                "Mesh",
                &[
                    ("RotationOrder", &[number as f64]),
                    ("RotationActive", &[1.0]),
                    ("Lcl Translation", &place),
                    ("Lcl Rotation", &turn),
                    ("Lcl Scaling", &size),
                    ("PreRotation", &before),
                    ("PostRotation", &after),
                    ("RotationPivot", &turns_about),
                    ("RotationOffset", &turns_off),
                    ("ScalingPivot", &scales_about),
                    ("ScalingOffset", &scales_off),
                    ("GeometricTranslation", &askew_place),
                    ("GeometricRotation", &askew_turn),
                    ("GeometricScaling", &askew_size),
                ],
            )
            .model(2, "Below", "Mesh", &[("Lcl Translation", &[0.0, 0.0, 4.0])])
            .sheet(3, "")
            .hangs(1, 0)
            .hangs(2, 1)
            .hangs(3, 1)
            .hangs(3, 2)
            .made(&bench);

        let moved = |by: [f64; 3]| DAffine3::from_translation(by.into());
        let back = |by: [f64; 3]| DAffine3::from_translation(-DVec3::from(by));
        let turns = |turn: DQuat| DAffine3::from_quat(turn);
        let xyz = ORDERS[0];

        let under = moved(place)
            * moved(turns_off)
            * moved(turns_about)
            * turns(turned(before, xyz))
            * turns(turned(turn, order))
            * turns(turned(after, xyz).inverse())
            * back(turns_about)
            * moved(scales_off)
            * moved(scales_about)
            * DAffine3::from_scale(size.into())
            * back(scales_about);
        let askew = moved(askew_place)
            * turns(turned(askew_turn, xyz))
            * DAffine3::from_mat3(DMat3::from_diagonal(askew_size.into()));

        let places: Vec<Vec3> = stood(&model)
            .into_values()
            .flatten()
            .flatten()
            .map(|corner| corner.place)
            .collect();

        for stands in [under * askew, under * moved([0.0, 0.0, 4.0])] {
            for corner in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
                let wanted = stands
                    .transform_point3(DVec3::new(corner[0], corner[1], 0.0))
                    .as_vec3();

                assert!(
                    places.iter().any(|place| place.distance(wanted) < 2e-3),
                    "{order:?}: {wanted} among {places:?}"
                );
            }
        }
    }
}

#[test]
fn an_fbx_in_inches_with_z_up_stands_in_metres_with_y_up() {
    let bench = Bench::set_up();

    for (unit, metres) in [("2.54", 0.0254), ("1", 0.01), ("100", 1.0)] {
        let text = Written::default()
            .says("UpAxis", 2)
            .says("UpAxisSign", 1)
            .says("FrontAxis", 1)
            .says("FrontAxisSign", -1)
            .says("CoordAxis", 0)
            .says("CoordAxisSign", 1)
            .model(1, "Sheet", "Mesh", &[("Lcl Translation", &[0.0, 0.0, 2.0])])
            .sheet(2, "")
            .hangs(1, 0)
            .hangs(2, 1)
            .text()
            .replace(
                "Properties70:  {\n",
                &format!(
                    "Properties70:  {{\nP: \"UnitScaleFactor\", \"double\", \"\", \"\", {unit}\n"
                ),
            );

        let model = bench.made(&[("written.fbx", &text)]).expect("a model");
        let stood = stood(&model);

        for corner in stood.values().flatten().flatten() {
            assert!((corner.normal - Vec3::Y).length() < 1e-3, "{corner:?}");
            assert!((corner.place.y - 2.0 * metres).abs() < 1e-4, "{corner:?}");
        }

        assert!(stood.values().flatten().flatten().any(|corner| {
            corner.place.distance(Vec3::new(1.0, 2.0, -1.0) * metres) < metres * 2e-3
        }));
    }
}

#[test]
fn a_clip_goes_along_held_straight_and_curved_keys_and_lasts_as_long_as_it_says() {
    let bench = Bench::set_up();
    let model = in_metres()
        .model(1, "Sheet", "Mesh", &[])
        .sheet(2, "")
        .hangs(1, 0)
        .hangs(2, 1)
        .clip(10, "Sheet|Slides|BaseLayer", 5.0)
        .animated(12, 11, 1, "Lcl Translation")
        .curve(
            13,
            12,
            "d|X",
            &[
                Key::at(0.0, 1.0, Key::HELD),
                Key::at(1.0, 3.0, Key::STRAIGHT),
                Key::at(2.0, 5.0, Key::CURVED_AND_BROKEN).sloping(4.0, -2.0),
                Key::at(3.0, 5.0, Key::STRAIGHT),
            ],
        )
        .made(&bench);

    let across = |seconds: f32| {
        let playing = [Playing {
            clip: model.rig.clip_named("Slides").expect("a clip"),
            seconds,
            share: 1.0,
        }];

        joint_stands(&model, "Sheet", &playing).translation.x
    };
    let curved = |at: f32| {
        let left = 1.0 - at;

        5.0 + 4.0 * at * left * left + 2.0 * at * at * left
    };

    assert!(
        (model.rig.clips[0].seconds - 5.0).abs() < 1e-3,
        "{:?}",
        model.rig.clips
    );

    for (seconds, wanted) in [
        (0.0, 1.0),
        (0.5, 1.0),
        (0.98, 1.0),
        (1.0, 3.0),
        (1.25, 3.5),
        (2.0, 5.0),
        (2.2, curved(0.2)),
        (2.5, curved(0.5)),
        (2.8, curved(0.8)),
        (3.0, 5.0),
        (5.0, 5.0),
    ] {
        let found = across(seconds);

        assert!((found - wanted).abs() < 0.02, "{seconds}: {found} {wanted}");
    }
}

#[test]
fn an_fbx_with_clips_alone_holds_them_for_a_rig_of_the_same_names() {
    let bench = Bench::set_up();
    let model = in_metres()
        .model(1, "Hips", "LimbNode", &[])
        .hangs(1, 0)
        .clip(10, "Falls", 1.0)
        .animated(12, 11, 1, "Lcl Rotation")
        .curve(
            13,
            12,
            "d|Z",
            &[
                Key::at(0.0, 0.0, Key::STRAIGHT),
                Key::at(1.0, 90.0, Key::STRAIGHT),
            ],
        )
        .made(&bench);
    let falls = [Playing {
        clip: model.rig.clip_named("Falls").expect("a clip"),
        seconds: 1.0,
        share: 1.0,
    }];

    let across = joint_stands(&model, "Hips", &falls).transform_vector3(Vec3::X);

    assert!(model.meshes.is_empty());
    assert!(across.distance(Vec3::Y) < 1e-3, "{across}");
}

#[test]
fn a_morph_with_a_step_between_goes_through_it_at_rest_and_in_a_clip() {
    let bench = Bench::set_up();
    let shape = |lifted: f64| {
        format!(
            "Version: 100\nIndexes: *1 {{ a: 2 }}\nVertices: *3 {{ a: 0,0,{lifted:?} }}\n\
             Normals: *3 {{ a: 0,0,0 }}"
        )
    };
    let written = |weighs: f64| {
        in_metres()
            .model(1, "Sheet", "Mesh", &[])
            .sheet(2, "")
            .with("Geometry", 3, "half", "Shape", &shape(3.0))
            .with("Geometry", 4, "whole", "Shape", &shape(1.0))
            .with("Deformer", 5, "", "BlendShape", "Version: 100")
            .with(
                "Deformer",
                6,
                "lift",
                "BlendShapeChannel",
                &format!(
                    "Version: 100\nDeformPercent: {weighs:?}\nFullWeights: *2 {{ a: 50,100 }}\n\
                     Properties70: {{\nP: \"DeformPercent\", \"Number\", \"\", \"A\", {weighs:?}\n}}"
                ),
            )
            .hangs(1, 0)
            .hangs(2, 1)
            .hangs(5, 2)
            .hangs(6, 5)
            .hangs(3, 6)
            .hangs(4, 6)
    };
    let highest = |model: &Model, playing: &[Playing]| {
        drawn(model, &model.placings[0], playing)
            .iter()
            .map(|corner| corner.place.z)
            .fold(0.0, f32::max)
    };

    for (weighs, wanted) in [
        (0.0, 0.0),
        (25.0, 1.5),
        (50.0, 3.0),
        (75.0, 2.0),
        (100.0, 1.0),
    ] {
        let model = written(weighs).made(&bench);
        let found = highest(&model, &[]);

        assert!((found - wanted).abs() < 0.01, "{weighs}: {found} {wanted}");
    }

    let model = written(0.0)
        .clip(10, "Lifts", 1.0)
        .animated(12, 11, 6, "DeformPercent")
        .curve(
            13,
            12,
            "d|DeformPercent",
            &[
                Key::at(0.0, 0.0, Key::STRAIGHT),
                Key::at(1.0, 100.0, Key::STRAIGHT),
            ],
        )
        .made(&bench);

    for (seconds, wanted) in [(0.0, 0.0), (0.25, 1.5), (0.5, 3.0), (0.75, 2.0), (1.0, 1.0)] {
        let playing = [Playing {
            clip: 0,
            seconds,
            share: 1.0,
        }];
        let found = highest(&model, &playing);

        assert!((found - wanted).abs() < 0.01, "{seconds}: {found} {wanted}");
    }
}

#[test]
fn a_corner_no_bone_holds_stays_with_its_mesh() {
    let bench = Bench::set_up();
    let raised = "1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1";
    let model = in_metres()
        .model(1, "Sheet", "Mesh", &[("Lcl Translation", &[0.0, 7.0, 0.0])])
        .sheet(2, "")
        .model(
            3,
            "Bone",
            "LimbNode",
            &[("Lcl Translation", &[0.0, 0.0, 2.0])],
        )
        .with("Deformer", 4, "", "Skin", "Version: 101")
        .with(
            "Deformer",
            5,
            "",
            "Cluster",
            &format!(
                "Version: 100\nIndexes: *2 {{ a: 1,2 }}\nWeights: *2 {{ a: 1,0.5 }}\n\
                 Transform: *16 {{ a: {raised} }}\nTransformLink: *16 {{ a: {raised} }}"
            ),
        )
        .hangs(1, 0)
        .hangs(3, 0)
        .hangs(2, 1)
        .hangs(4, 2)
        .hangs(5, 4)
        .hangs(3, 5)
        .made(&bench);

    let places: Vec<Vec3> = drawn(&model, &model.placings[0], &[])
        .iter()
        .map(|corner| corner.place)
        .collect();

    for wanted in [
        [0.0, 7.0, 0.0],
        [0.0, 8.0, 0.0],
        [1.0, 0.0, 2.0],
        [1.0, 1.0, 2.0],
    ] {
        assert!(
            places
                .iter()
                .any(|place| place.distance(wanted.into()) < 2e-3),
            "{wanted:?} among {places:?}"
        );
    }
}

const FOLDED: &str = "\
Vertices: *18 { a: 0,0,0, 1,0,0, 1,1,0, 0,1,0, 2,0,0.1, 1,0,-1 }
PolygonVertexIndex: *10 { a: 0,1,2,-4, 1,4,-3, 0,5,-2 }
";

#[test]
fn a_mesh_without_normals_is_smooth_where_it_hardly_folds_unless_it_says_where() {
    let bench = Bench::set_up();

    let normals = |besides: &str| -> Vec<(Vec3, Vec3)> {
        let model = in_metres()
            .model(1, "Fold", "Mesh", &[])
            .with("Geometry", 2, "", "Mesh", &format!("{FOLDED}{besides}"))
            .hangs(1, 0)
            .hangs(2, 1)
            .made(&bench);

        stood(&model)
            .into_values()
            .flatten()
            .flatten()
            .map(|corner| (corner.place, corner.normal))
            .collect()
    };
    let at = |normals: &[(Vec3, Vec3)], wanted: Vec3| -> Vec<Vec3> {
        let mut found: Vec<Vec3> = Vec::new();

        for (place, normal) in normals {
            if place.distance(wanted) < 1e-3
                && found.iter().all(|held| held.distance(*normal) > 1e-2)
            {
                found.push(*normal);
            }
        }

        found
    };

    let unsaid = normals("");
    let flat = normals(
        "LayerElementSmoothing: 0 { MappingInformationType: \"ByPolygon\"\n\
         ReferenceInformationType: \"Direct\"\nSmoothing: *3 { a: 0,0,0 } }",
    );
    let round = normals(
        "LayerElementSmoothing: 0 { MappingInformationType: \"ByPolygon\"\n\
         ReferenceInformationType: \"Direct\"\nSmoothing: *3 { a: 1,1,1 } }",
    );

    assert_eq!(at(&unsaid, Vec3::X).len(), 2);
    assert_eq!(at(&unsaid, Vec3::new(1.0, 1.0, 0.0)).len(), 1);
    assert_eq!(at(&flat, Vec3::X).len(), 3);
    assert_eq!(at(&flat, Vec3::new(1.0, 1.0, 0.0)).len(), 2);
    assert_eq!(at(&round, Vec3::X).len(), 1);
}

#[test]
fn what_is_hidden_and_the_lower_levels_of_a_group_are_left_out() {
    let bench = Bench::set_up();
    let away = |across: f64| [across, 0.0, 0.0];

    let model = in_metres()
        .model(1, "Levels", "LodGroup", &[])
        .with(
            "NodeAttribute",
            9,
            "",
            "LodGroup",
            "TypeFlags: \"LodGroup\"",
        )
        .model(2, "fine", "Mesh", &[("Lcl Translation", &away(10.0))])
        .model(3, "coarse", "Mesh", &[("Lcl Translation", &away(20.0))])
        .model(4, "seen", "Mesh", &[("Lcl Translation", &away(30.0))])
        .model(
            5,
            "hidden",
            "Mesh",
            &[("Lcl Translation", &away(40.0)), ("Visibility", &[0.0])],
        )
        .sheet(6, "")
        .hangs(9, 1)
        .hangs(1, 0)
        .hangs(2, 1)
        .hangs(3, 1)
        .hangs(4, 0)
        .hangs(5, 0)
        .hangs(6, 2)
        .hangs(6, 3)
        .hangs(6, 4)
        .hangs(6, 5)
        .made(&bench);

    let mut stand: Vec<f32> = model
        .placings
        .iter()
        .map(|placing| placing.rows[0][3])
        .collect();

    stand.sort_by(f32::total_cmp);

    assert_eq!(model.meshes.len(), 1);
    assert_eq!(stand, [10.0, 30.0]);
}

fn layer_of(number: u32, name: &str, shifted: f64) -> String {
    let uvs: Vec<String> = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
        .iter()
        .map(|[across, up]| format!("{:?},{up:?}", across + shifted))
        .collect();

    format!(
        "LayerElementUV: {number} {{ Name: \"{name}\"\nMappingInformationType: \"ByPolygonVertex\"\n\
         ReferenceInformationType: \"Direct\"\nUV: *8 {{ a: {} }} }}\n",
        uvs.join(",")
    )
}

fn bound_to_a_shader(written: Written) -> Written {
    let entries: String = [
        "base",
        "baseColor",
        "metalness",
        "specular",
        "specularColor",
        "specularRoughness",
        "specularIOR",
        "emission",
        "emissionColor",
        "specularAnisotropy",
        "specularRotation",
        "coat",
        "coatColor",
        "coatRoughness",
        "coatNormal",
    ]
    .iter()
    .map(|name| {
        format!("Entry: \"Maya|{name}\", \"FbxPropertyEntry\", \"{name}\", \"FbxSemanticEntry\"\n")
    })
    .collect();

    written
        .with(
            "Implementation",
            40,
            "worn",
            "",
            "Properties70: {\nP: \"RenderAPI\", \"KString\", \"\", \"\", \"ARNOLD_SHADER_ID\"\n}",
        )
        .with("BindingTable", 41, "table", "", &entries)
        .hangs(3, 40)
        .hangs(41, 40)
}

fn dressed(bench: &Bench, shading: &str, properties: &str, textures: &[(&str, &str)]) -> Model {
    let layers = "Layer: 0 { LayerElement: { Type: \"LayerElementUV\"\nTypedIndex: 0 }\n\
        LayerElement: { Type: \"LayerElementMaterial\"\nTypedIndex: 0 } }\n\
        Layer: 1 { LayerElement: { Type: \"LayerElementUV\"\nTypedIndex: 1 } }";
    let uvs = [layer_of(0, "first", 0.0), layer_of(1, "second", 5.0)].concat();

    let mut written = in_metres()
        .model(1, "Sheet", "Mesh", &[])
        .sheet(2, &format!("{uvs}{layers}"))
        .with(
            "Material",
            3,
            "worn",
            "",
            &format!(
                "Version: 102\nShadingModel: \"{shading}\"\nProperties70: {{\n{properties}\n}}"
            ),
        )
        .hangs(1, 0)
        .hangs(2, 1)
        .hangs(3, 1);

    if properties.contains("Maya|") {
        written = bound_to_a_shader(written);
    }

    for (number, (file, fills)) in textures.iter().enumerate() {
        let number = 20 + number as u32;

        written = written
            .with(
                "Texture",
                number,
                "picture",
                "",
                &format!(
                    "Type: \"TextureVideoClip\"\nFileName: \"C:\\elsewhere\\{file}\"\n\
                     RelativeFilename: \"..\\elsewhere\\{file}\"\nProperties70: {{\n\
                     P: \"UVSet\", \"KString\", \"\", \"\", \"second\"\n}}"
                ),
            )
            .fills(number, 3, fills);
    }

    bench
        .made(&[("written.fbx", &written.text())])
        .expect("a model")
}

#[test]
fn a_picture_lies_by_the_set_its_texture_names_and_is_found_wherever_it_was_written_from() {
    let bench = Bench::set_up();

    bench.brings(&["checks.png"]);

    let model = dressed(&bench, "phong", "", &[("checks.png", "DiffuseColor")]);
    let across: BTreeSet<i32> = stood(&model)
        .into_values()
        .flatten()
        .flatten()
        .map(|corner| corner.at.x.round() as i32)
        .collect();

    assert_eq!(model.textures.len(), 1);
    assert_eq!(across, [5, 6].into());

    let path = bench.scratch.path("written.fbx");

    assert_eq!(
        links_of(&path).expect("its links"),
        [bench.scratch.path("checks.png")]
    );

    let before = name_of_a_model(&path).expect("a name");

    std::fs::remove_file(bench.scratch.path("checks.png")).expect("a file");

    assert_ne!(name_of_a_model(&path).expect("a name"), before);
    assert!(links_of(&path).expect("its links").is_empty());
}

#[test]
fn the_materials_of_other_programs_are_told_as_near_as_they_can_be_said() {
    let bench = Bench::set_up();

    bench.brings(&["checks.png", "rough.png", "bumps.png"]);

    let coloured = |name: &str, [red, green, blue]: [f64; 3]| {
        format!("P: \"{name}\", \"Color\", \"\", \"A\", {red:?},{green:?},{blue:?}\n")
    };
    let number =
        |name: &str, value: f64| format!("P: \"{name}\", \"Number\", \"\", \"A\", {value:?}\n");
    let worn = |shading: &str, properties: &[String], textures: &[(&str, &str)]| {
        *material(
            &dressed(&bench, shading, &properties.concat(), textures),
            "worn",
        )
    };

    let lambert = worn(
        "lambert",
        &[
            coloured("DiffuseColor", [0.2, 0.4, 0.6]),
            number("DiffuseFactor", 0.5),
            coloured("EmissiveColor", [1.0, 0.5, 0.0]),
            number("EmissiveFactor", 0.5),
        ],
        &[],
    );

    assert!(is_near(&lambert.colour.factor, &[0.1, 0.2, 0.3, 1.0]));
    assert!(is_near(&lambert.glow.factor, &[0.5, 0.25, 0.0]));
    assert_eq!(finish(&lambert), [0.0, 1.0]);
    assert_eq!(lambert.reflects.strength.factor, 0.0);

    let phong = worn(
        "phong",
        &[
            coloured("DiffuseColor", [1.0; 3]),
            coloured("SpecularColor", [0.5, 0.25, 0.0]),
            number("SpecularFactor", 0.5),
            number("ShininessExponent", 100.0),
            number("BumpFactor", 0.3),
            coloured("TransparentColor", [1.0; 3]),
            number("TransparencyFactor", 0.75),
        ],
        &[("bumps.png", "NormalMap")],
    );

    assert!(is_near(&finish(&phong), &[0.0, 0.374]), "{phong:?}");
    assert_eq!(phong.reflects.strength.factor, 0.5);
    assert!(is_near(&phong.reflects.colour.factor, &[1.0, 0.5, 0.0]));
    assert!(phong.relief.texture.is_some());
    assert_eq!(phong.cut, Cut::ByChance);
    assert!(is_near(&phong.colour.factor, &[1.0, 1.0, 1.0, 0.25]));

    let of_maya = worn(
        "unknown",
        &[
            "P: \"Maya\", \"Compound\", \"\", \"\"\n".to_owned(),
            number("Maya|base", 1.0),
            coloured("Maya|baseColor", [0.1, 0.2, 0.3]),
            number("Maya|metalness", 1.0),
            number("Maya|specular", 1.0),
            coloured("Maya|specularColor", [1.0; 3]),
            number("Maya|specularRoughness", 0.35),
            number("Maya|specularIOR", 1.4),
            number("Maya|emission", 2.0),
            coloured("Maya|emissionColor", [0.0, 1.0, 0.0]),
        ],
        &[("checks.png", "Maya|baseColor")],
    );

    assert_eq!(finish(&of_maya), [1.0, 0.35]);
    assert_eq!(of_maya.index, 1.4);
    assert!(of_maya.colour.texture.is_some());
    assert!(
        is_near(&of_maya.glow.factor, &[0.0, 2.0, 0.0]),
        "{of_maya:?}"
    );

    let of_3ds_max = worn(
        "",
        &[
            "P: \"3dsMax|ClassIDa\", \"Integer\", \"\", \"\", 1030429932\n".to_owned(),
            "P: \"3dsMax|ClassIDb\", \"Integer\", \"\", \"\", -559038463\n".to_owned(),
            number("3dsMax|Parameters|base_weight", 1.0),
            "P: \"3dsMax|Parameters|base_color\", \"ColorAndAlpha\", \"\", \"A\", 0.1,0.2,0.3,1\n"
                .to_owned(),
            number("3dsMax|Parameters|metalness", 0.75),
            number("3dsMax|Parameters|anisotropy", 1.0),
            number("3dsMax|Parameters|roughness", 0.6),
            "P: \"3dsMax|Parameters|roughness_inv\", \"Bool\", \"\", \"A\", 1\n".to_owned(),
        ],
        &[],
    );

    assert!(is_near(&of_3ds_max.colour.factor, &[0.1, 0.2, 0.3, 1.0]));
    assert!(
        is_near(&finish(&of_3ds_max), &[0.75, 0.4]),
        "{of_3ds_max:?}"
    );
    assert_eq!((of_3ds_max.coat, of_3ds_max.grain), (None, None));

    let lacquered = worn(
        "unknown",
        &[
            "P: \"Maya\", \"Compound\", \"\", \"\"\n".to_owned(),
            number("Maya|specularRoughness", 0.5),
            number("Maya|specularAnisotropy", 0.5),
            number("Maya|specularRotation", 0.25),
            number("Maya|coat", 0.9),
            coloured("Maya|coatColor", [1.0; 3]),
            number("Maya|coatRoughness", 0.1),
        ],
        &[("bumps.png", "Maya|coatNormal")],
    );
    let coat = lacquered.coat.expect("a coat");
    let grain = lacquered.grain.expect("a grain");

    assert_eq!([coat.strength.factor, coat.roughness.factor], [0.9, 0.1]);
    assert!(coat.relief.texture.is_some());
    assert_eq!(lacquered.relief.texture, None);

    let across = finish(&lacquered)[1].powi(2);
    let along = across + (1.0 - across) * grain.strength.factor.powi(2);

    assert!((along / across - 1.0 / 0.55).abs() < 1e-3);
    assert!((grain.turned - FRAC_PI_2).abs() < 1e-6);
}

#[test]
fn an_fbx_of_the_older_kind_that_puts_a_mesh_into_its_node_is_read_too() {
    let bench = Bench::set_up();
    let text = "; FBX 6.1.0 project file\nFBXHeaderExtension:  {\nFBXVersion: 6100\n}\n\
        Objects:  {\nModel: \"Model::Slope\", \"Mesh\" {\nVersion: 232\nProperties60:  {\n\
        Property: \"Lcl Translation\", \"Lcl Translation\", \"A+\",100,200,300\n}\n\
        Vertices: 0,0,0,100,0,0,0,100,0\nPolygonVertexIndex: 0,1,-3\n}\n}\n\
        Connections:  {\nConnect: \"OO\", \"Model::Slope\", \"Model::Scene\"\n}\n";

    let model = bench.made(&[("older.fbx", text)]).expect("a model");
    let stood = stood(&model);
    let places: Vec<Vec3> = stood
        .values()
        .flatten()
        .flatten()
        .map(|corner| corner.place)
        .collect();

    assert_eq!(places.len(), 3);

    for wanted in [[1.0, 2.0, 3.0], [2.0, 2.0, 3.0], [1.0, 3.0, 3.0]] {
        assert!(
            places
                .iter()
                .any(|place| place.distance(wanted.into()) < 1e-3),
            "{wanted:?} among {places:?}"
        );
    }
}

#[test]
fn an_fbx_that_cannot_be_read_says_why() {
    let bench = Bench::set_up();

    let of_version = |text: &str| bench.made(&[("wrong.fbx", text)]).expect_err("a refusal");
    let whole = in_metres().text();

    assert!(matches!(
        of_version(&whole.replace("7.4.0", "4.0.0").replace("7400", "4000")),
        Error::FbxOfVersion { version: 4000 }
    ));
    assert!(matches!(of_version(""), Error::GarbledFbx { .. }));
    assert!(matches!(
        of_version("a model of clay"),
        Error::GarbledFbx { .. }
    ));
    assert!(matches!(of_version(&whole), Error::HoldsNoFace { .. }));

    let mut binary = b"Kaydara FBX Binary  \0\x1a\0".to_vec();

    binary.extend(5000_u32.to_le_bytes());
    bench.scratch.write("old.fbx", &binary);

    assert!(matches!(
        laurus_asset::imported(&bench.scratch.path("old.fbx"), &bench.library),
        Err(Error::FbxOfVersion { version: 5000 })
    ));
}
