mod block;
mod blocks;
mod face;
mod figure;
mod grown;
mod raised;
mod reed;
mod sewn;
mod swatch;

use std::{
    f32::consts::{PI, TAU},
    io::Cursor,
};

use glam::{Mat4, Quat, Vec2, Vec3};
use laurus_color::Transfer;
use laurus_core::Hold;
use serde_json::{Value, json};

pub use self::{
    block::Block,
    blocks::{Stands as BlockInAModel, as_one_glb as blocks_as_one_glb},
    grown::Plant,
    swatch::{Roughness, Swatch, cut_out, rough_and_metal},
};

const MAGIC: &[u8; 4] = b"glTF";
const VERSION: u32 = 2;
const JSON_CHUNK: &[u8; 4] = b"JSON";
const BINARY_CHUNK: &[u8; 4] = b"BIN\0";
const BYTES_OF_A_HEADER: usize = 12;
const BYTES_OF_A_CHUNK_HEADER: usize = 8;

const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const UNSIGNED_SHORT: u32 = 5123;
const METRES_A_SHAPE_IS_SEEN_TO_MOVE: f32 = 1e-5;

const ACROSS_A_TILE: u32 = 256;
const LINE: u32 = 2;
const TILES_IN_A_METRE: u32 = 4;
const GREY: u8 = 168;
const GREY_OF_A_QUARTER: u8 = 152;
const GREY_OF_A_METRE: u8 = 112;

const GROUND: Vec3 = Vec3::new(40.0, 0.5, 40.0);
const ROUGHNESS_OF_PAINT: f32 = 0.55;
const ROWS_OF_A_BALL: u32 = 24;
const SIDES_OF_A_BALL: u32 = 48;
const HALF_A_CUSHION: Vec3 = Vec3::new(0.5, 0.15, 0.5);
const SIDES_OF_A_CYLINDER: u32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plain {
    Ground,
    Box,
    Ball,
    Cylinder,
    Reed,
    Figure,
    Runner,
    Rover,
    Face,
    Flag,
    Cape,
    Cushion,
    Crate,
    Wall,
}

#[derive(Clone, Copy)]
struct Paint {
    colour: [u8; 3],
    glows: f32,
}

struct Moves {
    joint: usize,
    places: Vec<Vec3>,
}

struct Swings {
    name: &'static str,
    seconds: Vec<f32>,
    turns: Vec<Vec<Quat>>,
    places: Option<Moves>,
    weights: Vec<f32>,
}

struct Jointed {
    names: Vec<String>,
    under: Vec<Option<usize>>,
    stand: Vec<Vec3>,
    clips: Vec<Swings>,
}

#[derive(Default)]
struct Built {
    places: Vec<Vec3>,
    normals: Vec<Vec3>,
    within: Vec<Vec2>,
    indices: Vec<u32>,
    holds: Vec<Hold>,
    morphs: Vec<Morphed>,
}

#[derive(Default)]
struct Morphed {
    places: Vec<Vec3>,
    normals: Vec<Vec3>,
}

impl Built {
    fn corner(&mut self, place: Vec3, normal: Vec3, within: Vec2) -> u32 {
        self.places.push(place);
        self.normals.push(normal);
        self.within.push(within);

        self.places.len() as u32 - 1
    }

    fn reach(&self) -> [Vec3; 2] {
        self.places
            .iter()
            .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |reach, place| {
                [reach[0].min(*place), reach[1].max(*place)]
            })
    }

    fn quad(&mut self, [a, b, c, d]: [u32; 4]) {
        self.indices.extend([a, b, c, a, c, d]);
    }

    fn slab(size: Vec3) -> Self {
        let mut built = Self::default();
        let half = size * 0.5;

        for (normal, right) in [
            (Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_X, Vec3::Z),
            (Vec3::Y, Vec3::X),
            (Vec3::NEG_Y, Vec3::X),
            (Vec3::Z, Vec3::X),
            (Vec3::NEG_Z, Vec3::NEG_X),
        ] {
            let up = normal.cross(right);
            let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, y]| {
                let place = (normal + right * x + up * y) * half;
                let within = Vec2::new(place.dot(right), -place.dot(up))
                    + Vec2::new(half.dot(right.abs()), half.dot(up.abs()));

                built.corner(place, normal, within)
            });

            built.quad(corners);
        }

        built
    }

    fn ball() -> Self {
        Self::rounded(|normal| [normal * 0.5, normal])
    }

    fn cushion() -> Self {
        Self::rounded(|toward| {
            let cubed = toward * toward * toward;
            let far = (cubed * toward).element_sum().powf(-0.25);

            [
                toward * far * HALF_A_CUSHION,
                (cubed / HALF_A_CUSHION).normalize(),
            ]
        })
    }

    fn rounded(stands: impl Fn(Vec3) -> [Vec3; 2]) -> Self {
        let mut built = Self::default();

        for row in 0..=ROWS_OF_A_BALL {
            let down = row as f32 / ROWS_OF_A_BALL as f32;
            let (aside, up) = (down * PI).sin_cos();

            for side in 0..=SIDES_OF_A_BALL {
                let around = side as f32 / SIDES_OF_A_BALL as f32;
                let (x, z) = (around * TAU).sin_cos();

                let [at, normal] = stands(Vec3::new(x * aside, up, z * aside));

                built.corner(at, normal, Vec2::new(around * 3.0, down * 1.5));
            }
        }

        let across = SIDES_OF_A_BALL + 1;

        for row in 0..ROWS_OF_A_BALL {
            for side in 0..SIDES_OF_A_BALL {
                let corner = row * across + side;

                if row > 0 {
                    built
                        .indices
                        .extend([corner, corner + across + 1, corner + 1]);
                }

                if row + 1 < ROWS_OF_A_BALL {
                    built
                        .indices
                        .extend([corner, corner + across, corner + across + 1]);
                }
            }
        }

        built
    }

    fn cylinder() -> Self {
        let mut built = Self::default();
        let rim = |side: u32| {
            let around = side as f32 / SIDES_OF_A_CYLINDER as f32;
            let (x, z) = (around * TAU).sin_cos();

            (Vec3::new(x, 0.0, z), around)
        };

        for side in 0..SIDES_OF_A_CYLINDER {
            let corners =
                [(side, -0.5), (side + 1, -0.5), (side + 1, 0.5), (side, 0.5)].map(|(side, y)| {
                    let (normal, around) = rim(side);

                    built.corner(
                        normal * 0.5 + Vec3::Y * y,
                        normal,
                        Vec2::new(around * 3.0, 0.5 - y),
                    )
                });

            built.quad(corners);
        }

        for up in [Vec3::Y, Vec3::NEG_Y] {
            let middle = built.corner(up * 0.5, up, Vec2::splat(0.5));
            let first = middle + 1;

            for side in 0..=SIDES_OF_A_CYLINDER {
                let (out, _) = rim(side);

                built.corner((out + up) * 0.5, up, Vec2::new(out.x, out.z) * 0.5 + 0.5);
            }

            for side in 0..SIDES_OF_A_CYLINDER {
                let [one, other] = [first + side, first + side + 1];

                if up.y > 0.0 {
                    built.indices.extend([middle, one, other]);
                } else {
                    built.indices.extend([middle, other, one]);
                }
            }
        }

        built
    }
}

fn pictured(colours: png::ColorType, [width, height]: [u32; 2], pixels: &[u8]) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());

    let mut encoder = png::Encoder::new(&mut bytes, width, height);

    encoder.set_color(colours);
    encoder.set_depth(png::BitDepth::Eight);

    if let Ok(mut writer) = encoder.write_header() {
        writer.write_image_data(pixels).ok();
    }

    bytes.into_inner()
}

pub fn tile() -> Vec<u8> {
    let quarter = ACROSS_A_TILE / TILES_IN_A_METRE;
    let pixels: Vec<u8> = (0..ACROSS_A_TILE)
        .flat_map(|row| (0..ACROSS_A_TILE).map(move |column| [row, column]))
        .map(|at| {
            let is_on = |pitch: u32| at.iter().any(|along| along % pitch < LINE);

            if is_on(ACROSS_A_TILE) {
                GREY_OF_A_METRE
            } else if is_on(quarter) {
                GREY_OF_A_QUARTER
            } else {
                GREY
            }
        })
        .collect();

    pictured(png::ColorType::Grayscale, [ACROSS_A_TILE; 2], &pixels)
}

fn padded(bytes: &mut Vec<u8>, with: u8) {
    bytes.resize(bytes.len().next_multiple_of(4), with);
}

fn chunk(into: &mut Vec<u8>, kind: &[u8; 4], bytes: &[u8]) {
    into.extend((bytes.len() as u32).to_le_bytes());
    into.extend(kind);
    into.extend(bytes);
}

#[derive(Default)]
struct Held {
    binary: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Held {
    fn view(&mut self, bytes: &[u8]) -> usize {
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": self.binary.len(),
            "byteLength": bytes.len(),
        }));
        self.binary.extend(bytes);
        padded(&mut self.binary, 0);

        self.views.len() - 1
    }

    fn accessor(
        &mut self,
        component: u32,
        shape: &str,
        count: usize,
        bytes: impl IntoIterator<Item = u8>,
    ) -> usize {
        let bytes: Vec<u8> = bytes.into_iter().collect();
        let view = self.view(&bytes);

        self.accessors.push(json!({
            "bufferView": view,
            "componentType": component,
            "count": count,
            "type": shape,
        }));

        self.accessors.len() - 1
    }

    fn floats<T, const N: usize>(
        &mut self,
        shape: &str,
        of: &[T],
        parts: impl Fn(&T) -> [f32; N],
    ) -> usize {
        let bytes: Vec<u8> = of
            .iter()
            .flat_map(parts)
            .flat_map(f32::to_le_bytes)
            .collect();

        self.accessor(FLOAT, shape, of.len(), bytes)
    }

    fn moved_of(&mut self, corners: &[u32], moved: &[Vec3]) -> usize {
        let bytes: Vec<u8> = corners
            .iter()
            .flat_map(|corner| moved[*corner as usize].to_array())
            .flat_map(f32::to_le_bytes)
            .collect();
        let at: Vec<u8> = corners
            .iter()
            .flat_map(|corner| corner.to_le_bytes())
            .collect();

        let indices = self.view(&at);
        let values = self.view(&bytes);

        self.accessors.push(json!({
            "componentType": FLOAT,
            "count": moved.len(),
            "type": "VEC3",
            "sparse": {
                "count": corners.len(),
                "indices": { "bufferView": indices, "componentType": UNSIGNED_INT },
                "values": { "bufferView": values },
            },
        }));

        self.accessors.len() - 1
    }
}

fn swung(document: &mut Value, held: &mut Held, name: &str, holds: &[Hold], jointed: &Jointed) {
    let joints = held.accessor(
        UNSIGNED_SHORT,
        "VEC4",
        holds.len(),
        holds
            .iter()
            .flat_map(|hold| hold.joints)
            .flat_map(u16::to_le_bytes),
    );
    let shares = held.floats("VEC4", holds, |hold| hold.shares);
    let into_the_joints = held.floats("MAT4", &jointed.stand, |at| {
        Mat4::from_translation(-*at).to_cols_array()
    });
    let attributes = &mut document["meshes"][0]["primitives"][0]["attributes"];

    attributes["JOINTS_0"] = json!(joints);
    attributes["WEIGHTS_0"] = json!(shares);

    let first = 1;
    let under = |above: Option<usize>| -> Vec<usize> {
        (0..jointed.under.len())
            .filter(|joint| jointed.under[*joint] == above)
            .map(|joint| first + joint)
            .collect()
    };
    let mut nodes = vec![json!({ "name": name, "mesh": 0, "skin": 0, "children": under(None) })];

    for (joint, above) in jointed.under.iter().enumerate() {
        let from = above.map_or(Vec3::ZERO, |above| jointed.stand[above]);
        let below = under(Some(joint));
        let mut node = json!({
            "name": jointed.names[joint],
            "translation": (jointed.stand[joint] - from).to_array(),
        });

        if !below.is_empty() {
            node["children"] = json!(below);
        }

        nodes.push(node);
    }

    let animations: Vec<Value> = jointed
        .clips
        .iter()
        .map(|swings| {
            let seconds = held.floats("SCALAR", &swings.seconds, |second| [*second]);
            let mut samplers = Vec::new();
            let mut channels = Vec::new();

            let mut moves = |joint: usize, path: &str, keys: usize| {
                channels.push(json!({
                    "sampler": samplers.len(),
                    "target": { "node": first + joint, "path": path },
                }));
                samplers.push(json!({ "input": seconds, "output": keys }));
            };

            for (joint, turns) in swings.turns.iter().enumerate() {
                moves(
                    joint,
                    "rotation",
                    held.floats("VEC4", turns, |turn| turn.to_array()),
                );
            }

            if let Some(Moves { joint, places }) = &swings.places {
                moves(
                    *joint,
                    "translation",
                    held.floats("VEC3", places, Vec3::to_array),
                );
            }

            if !swings.weights.is_empty() {
                let keys = held.floats("SCALAR", &swings.weights, |weight| [*weight]);

                channels.push(json!({
                    "sampler": samplers.len(),
                    "target": { "node": 0, "path": "weights" },
                }));
                samplers.push(json!({ "input": seconds, "output": keys }));
            }

            json!({ "name": swings.name, "samplers": samplers, "channels": channels })
        })
        .collect();

    document["nodes"] = Value::Array(nodes);
    document["skins"] = json!([{
        "inverseBindMatrices": into_the_joints,
        "joints": (first..first + jointed.stand.len()).collect::<Vec<_>>(),
    }]);
    document["animations"] = Value::Array(animations);
}

fn attributes_of(held: &mut Held, built: &Built) -> Value {
    let [least, most] = built.reach();

    let places = held.floats("VEC3", &built.places, Vec3::to_array);
    let normals = held.floats("VEC3", &built.normals, Vec3::to_array);
    let within = held.floats("VEC2", &built.within, Vec2::to_array);

    held.accessors[places]["min"] = json!(least.to_array());
    held.accessors[places]["max"] = json!(most.to_array());

    json!({ "POSITION": places, "NORMAL": normals, "TEXCOORD_0": within })
}

fn morphed(document: &mut Value, held: &mut Held, morphs: &[Morphed], names: &[&str]) {
    let targets: Vec<Value> = morphs
        .iter()
        .map(|morph| {
            let corners: Vec<u32> = (0..)
                .zip(&morph.places)
                .filter(|(_, moved)| moved.length() > METRES_A_SHAPE_IS_SEEN_TO_MOVE)
                .map(|(corner, _)| corner)
                .collect();

            json!({
                "POSITION": held.moved_of(&corners, &morph.places),
                "NORMAL": held.moved_of(&corners, &morph.normals),
            })
        })
        .collect();
    let mesh = &mut document["meshes"][0];

    mesh["primitives"][0]["targets"] = Value::Array(targets);
    mesh["extras"] = json!({ "targetNames": names });
}

fn indices_of(held: &mut Held, built: &Built) -> usize {
    held.accessor(
        UNSIGNED_INT,
        "SCALAR",
        built.indices.len(),
        built.indices.iter().flat_map(|index| index.to_le_bytes()),
    )
}

fn painted(name: &str, parts: &[(Built, Paint)]) -> Vec<u8> {
    let mut held = Held::default();

    let primitives: Vec<Value> = parts
        .iter()
        .enumerate()
        .map(|(material, (built, _))| {
            json!({
                "attributes": attributes_of(&mut held, built),
                "indices": indices_of(&mut held, built),
                "material": material,
            })
        })
        .collect();
    let materials: Vec<Value> = parts
        .iter()
        .map(|(_, paint)| {
            let [red, green, blue] = paint
                .colour
                .map(|part| Transfer::Srgb.decoded(f64::from(part) / 255.0));

            let mut material = json!({
                "name": "paint",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [red, green, blue, 1.0],
                    "metallicFactor": 0.0,
                    "roughnessFactor": ROUGHNESS_OF_PAINT,
                },
            });

            if paint.glows > 0.0 {
                material["emissiveFactor"] = json!([red, green, blue]);
                material["extensions"] = json!({
                    "KHR_materials_emissive_strength": { "emissiveStrength": paint.glows },
                });
            }

            material
        })
        .collect();

    as_one_file(
        json!({
            "asset": { "version": "2.0", "generator": "laurus" },
            "extensionsUsed": ["KHR_materials_emissive_strength"],
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": name, "mesh": 0 }],
            "meshes": [{ "name": name, "primitives": primitives }],
            "materials": materials,
        }),
        held,
    )
}

fn as_one_file(mut document: Value, held: Held) -> Vec<u8> {
    let Held {
        binary,
        views,
        accessors,
    } = held;

    document["accessors"] = Value::Array(accessors);
    document["bufferViews"] = Value::Array(views);
    document["buffers"] = json!([{ "byteLength": binary.len() }]);

    let mut text = document.to_string().into_bytes();

    padded(&mut text, b' ');

    let whole = BYTES_OF_A_HEADER + 2 * BYTES_OF_A_CHUNK_HEADER + text.len() + binary.len();
    let mut bytes = Vec::with_capacity(whole);

    bytes.extend(MAGIC);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend((whole as u32).to_le_bytes());
    chunk(&mut bytes, JSON_CHUNK, &text);
    chunk(&mut bytes, BINARY_CHUNK, &binary);

    bytes
}

impl Plain {
    pub const ALL: [Self; 14] = [
        Self::Ground,
        Self::Box,
        Self::Ball,
        Self::Cylinder,
        Self::Reed,
        Self::Figure,
        Self::Runner,
        Self::Rover,
        Self::Face,
        Self::Flag,
        Self::Cape,
        Self::Cushion,
        Self::Crate,
        Self::Wall,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Box => "box",
            Self::Ball => "ball",
            Self::Cylinder => "cylinder",
            Self::Reed => "reed",
            Self::Figure => "figure",
            Self::Runner => "runner",
            Self::Rover => "rover",
            Self::Face => "face",
            Self::Flag => "flag",
            Self::Cape => "cape",
            Self::Cushion => "cushion",
            Self::Crate => "crate",
            Self::Wall => "wall",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|plain| plain.name() == word)
    }

    fn picture(self) -> Vec<u8> {
        match self {
            Self::Runner => figure::clothes(),
            Self::Flag => sewn::bunting(),
            Self::Cape => sewn::hemmed(),
            Self::Crate => raised::boards(),
            Self::Wall => raised::bricks(),
            _ => tile(),
        }
    }

    fn built(self) -> Built {
        match self {
            Self::Ground => Built::slab(GROUND),
            Self::Box => Built::slab(Vec3::ONE),
            Self::Ball => Built::ball(),
            Self::Cylinder => Built::cylinder(),
            Self::Reed => reed::built(),
            Self::Figure | Self::Rover => figure::built(),
            Self::Runner => figure::dressed(),
            Self::Face => face::built(),
            Self::Flag => sewn::flag(),
            Self::Cape => sewn::cape(),
            Self::Cushion => Built::cushion(),
            Self::Crate => raised::crate_of_boards(),
            Self::Wall => raised::wall(),
        }
    }

    fn jointed(self) -> Option<Jointed> {
        match self {
            Self::Ground
            | Self::Box
            | Self::Ball
            | Self::Cylinder
            | Self::Flag
            | Self::Cape
            | Self::Cushion
            | Self::Crate
            | Self::Wall => None,

            Self::Reed => Some(reed::jointed()),
            Self::Figure | Self::Runner => Some(figure::jointed()),
            Self::Rover => Some(figure::roaming()),
            Self::Face => Some(face::jointed()),
        }
    }

    pub fn as_glb(self) -> Vec<u8> {
        let built = self.built();
        let mut held = Held::default();

        let picture = held.view(&self.picture());
        let attributes = attributes_of(&mut held, &built);
        let indices = indices_of(&mut held, &built);

        let mut document = json!({
            "asset": { "version": "2.0", "generator": "laurus" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": self.name(), "mesh": 0 }],
            "meshes": [{
                "name": self.name(),
                "primitives": [{
                    "attributes": attributes,
                    "indices": indices,
                    "material": 0,
                }],
            }],
            "materials": [{
                "name": "plain",
                "pbrMetallicRoughness": {
                    "baseColorTexture": { "index": 0 },
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.75,
                },
            }],
            "textures": [{ "source": 0, "sampler": 0 }],
            "samplers": [{ "magFilter": 9729, "minFilter": 9987 }],
            "images": [{ "bufferView": picture, "mimeType": "image/png" }],
        });

        if !built.morphs.is_empty() {
            morphed(&mut document, &mut held, &built.morphs, &face::MORPHS);
        }

        if let Some(jointed) = self.jointed() {
            swung(
                &mut document,
                &mut held,
                self.name(),
                &built.holds,
                &jointed,
            );
        }

        as_one_file(document, held)
    }
}
