use std::{
    f32::consts::{PI, TAU},
    io::Cursor,
};

use glam::{Vec2, Vec3};
use serde_json::json;

const MAGIC: &[u8; 4] = b"glTF";
const VERSION: u32 = 2;
const JSON_CHUNK: &[u8; 4] = b"JSON";
const BINARY_CHUNK: &[u8; 4] = b"BIN\0";
const BYTES_OF_A_HEADER: usize = 12;
const BYTES_OF_A_CHUNK_HEADER: usize = 8;

const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;

const ACROSS_A_TILE: u32 = 256;
const LINE: u32 = 2;
const TILES_IN_A_METRE: u32 = 4;
const GREY: u8 = 168;
const GREY_OF_A_QUARTER: u8 = 152;
const GREY_OF_A_METRE: u8 = 112;

const GROUND: Vec3 = Vec3::new(40.0, 0.5, 40.0);
const ROWS_OF_A_BALL: u32 = 24;
const SIDES_OF_A_BALL: u32 = 48;
const SIDES_OF_A_CYLINDER: u32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plain {
    Ground,
    Box,
    Ball,
    Cylinder,
}

#[derive(Default)]
struct Built {
    places: Vec<Vec3>,
    normals: Vec<Vec3>,
    within: Vec<Vec2>,
    indices: Vec<u32>,
}

impl Built {
    fn corner(&mut self, place: Vec3, normal: Vec3, within: Vec2) -> u32 {
        self.places.push(place);
        self.normals.push(normal);
        self.within.push(within);

        self.places.len() as u32 - 1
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
        let mut built = Self::default();

        for row in 0..=ROWS_OF_A_BALL {
            let down = row as f32 / ROWS_OF_A_BALL as f32;
            let (aside, up) = (down * PI).sin_cos();

            for side in 0..=SIDES_OF_A_BALL {
                let around = side as f32 / SIDES_OF_A_BALL as f32;
                let (x, z) = (around * TAU).sin_cos();

                let normal = Vec3::new(x * aside, up, z * aside);

                built.corner(normal * 0.5, normal, Vec2::new(around * 3.0, down * 1.5));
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

fn tile() -> Vec<u8> {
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
    let mut bytes = Cursor::new(Vec::new());

    let mut encoder = png::Encoder::new(&mut bytes, ACROSS_A_TILE, ACROSS_A_TILE);

    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);

    if let Ok(mut writer) = encoder.write_header() {
        writer.write_image_data(&pixels).ok();
    }

    bytes.into_inner()
}

fn padded(bytes: &mut Vec<u8>, with: u8) {
    bytes.resize(bytes.len().next_multiple_of(4), with);
}

fn chunk(into: &mut Vec<u8>, kind: &[u8; 4], bytes: &[u8]) {
    into.extend((bytes.len() as u32).to_le_bytes());
    into.extend(kind);
    into.extend(bytes);
}

impl Plain {
    const fn named(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Box => "box",
            Self::Ball => "ball",
            Self::Cylinder => "cylinder",
        }
    }

    fn built(self) -> Built {
        match self {
            Self::Ground => Built::slab(GROUND),
            Self::Box => Built::slab(Vec3::ONE),
            Self::Ball => Built::ball(),
            Self::Cylinder => Built::cylinder(),
        }
    }

    pub fn as_glb(self) -> Vec<u8> {
        let built = self.built();
        let corners = built.places.len();
        let reach = built
            .places
            .iter()
            .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |reach, place| {
                [reach[0].min(*place), reach[1].max(*place)]
            });
        let mut binary = Vec::new();
        let mut views = Vec::new();

        let mut viewed = |bytes: Vec<u8>| {
            views.push(json!({
                "buffer": 0,
                "byteOffset": binary.len(),
                "byteLength": bytes.len(),
            }));
            binary.extend(bytes);
            padded(&mut binary, 0);
        };
        let threes = |of: &[Vec3]| -> Vec<u8> {
            of.iter()
                .flat_map(|one| one.to_array())
                .flat_map(f32::to_le_bytes)
                .collect()
        };

        viewed(threes(&built.places));
        viewed(threes(&built.normals));
        viewed(
            built
                .within
                .iter()
                .flat_map(|one| one.to_array())
                .flat_map(f32::to_le_bytes)
                .collect(),
        );
        viewed(
            built
                .indices
                .iter()
                .flat_map(|index| index.to_le_bytes())
                .collect(),
        );
        viewed(tile());

        let document = json!({
            "asset": { "version": "2.0", "generator": "laurus" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "name": self.named(), "mesh": 0 }],
            "meshes": [{
                "name": self.named(),
                "primitives": [{
                    "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
                    "indices": 3,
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
            "images": [{ "bufferView": 4, "mimeType": "image/png" }],
            "accessors": [
                {
                    "bufferView": 0,
                    "componentType": FLOAT,
                    "count": corners,
                    "type": "VEC3",
                    "min": reach[0].to_array(),
                    "max": reach[1].to_array(),
                },
                { "bufferView": 1, "componentType": FLOAT, "count": corners, "type": "VEC3" },
                { "bufferView": 2, "componentType": FLOAT, "count": corners, "type": "VEC2" },
                {
                    "bufferView": 3,
                    "componentType": UNSIGNED_INT,
                    "count": built.indices.len(),
                    "type": "SCALAR",
                },
            ],
            "bufferViews": views,
            "buffers": [{ "byteLength": binary.len() }],
        });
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
}
