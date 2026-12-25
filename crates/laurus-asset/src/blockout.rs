mod walls;

use std::sync::OnceLock;

use glam::{DVec2, DVec3, Vec3};
use laurus_core::{Besides, Corner, Filled, Grid};

use self::walls::Walls;
use crate::{
    along::{Draws, Part, Strip, tangent},
    model::BYTES_OF_A_NAME,
};

pub const MOST_DOORWAYS: usize = 32;

const DRAWN_AS: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    AlongX,
    AlongZ,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub through: Way,
    pub across: [f64; 2],
    pub up: [f64; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sort {
    Box { openings: Vec<Opening> },
    Ramp,
    Stairs { steps: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Face {
    pub corners: Vec<DVec3>,
    pub triangles: Vec<[u32; 3]>,
    pub normal: DVec3,
    pub right: DVec3,
}

#[derive(Clone, Debug)]
pub struct Blockout {
    size: DVec3,
    sort: Sort,
    covers: f64,
    part: [Part; 1],
    strip: OnceLock<Strip>,
}

fn quad(corners: [DVec3; 4], normal: DVec3, right: DVec3) -> Face {
    Face {
        corners: corners.into(),
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        normal,
        right,
    }
}

impl Face {
    fn up(&self) -> DVec3 {
        self.normal.cross(self.right)
    }

    pub fn at(&self, corner: DVec3, from: DVec3, covers: f64) -> DVec2 {
        let gone = corner - from;

        DVec2::new(gone.dot(self.right), -gone.dot(self.up())) / covers
    }

    fn is_laid_from(&self, size: DVec3) -> DVec3 {
        let half = DVec3::new(size.x / 2.0, 0.0, size.z / 2.0);
        let ways = self.right + self.up();
        let foremost = DVec3::new(ways.x.signum(), 0.0, ways.z.signum());

        -half * foremost
    }
}

fn sloped(size: DVec3) -> Vec<Face> {
    let [half, high, deep] = [size.x / 2.0, size.y, size.z / 2.0];

    let at = |x: f64, y: f64, z: f64| DVec3::new(x * half, y * high, z * deep);

    let side = |x: f64| {
        let corners = vec![at(x, 0.0, 1.0), at(x, 0.0, -1.0), at(x, 1.0, -1.0)];

        Face {
            corners,
            triangles: vec![if x > 0.0 { [0, 1, 2] } else { [0, 2, 1] }],
            normal: DVec3::X * x,
            right: DVec3::NEG_Z * x,
        }
    };

    vec![
        quad(
            [
                at(-1.0, 0.0, 1.0),
                at(1.0, 0.0, 1.0),
                at(1.0, 1.0, -1.0),
                at(-1.0, 1.0, -1.0),
            ],
            DVec3::new(0.0, size.z, size.y).normalize_or(DVec3::Y),
            DVec3::X,
        ),
        side(1.0),
        side(-1.0),
        behind(size),
        beneath(size),
    ]
}

fn behind(size: DVec3) -> Face {
    let [half, high, deep] = [size.x / 2.0, size.y, size.z / 2.0];

    quad(
        [
            DVec3::new(half, 0.0, -deep),
            DVec3::new(-half, 0.0, -deep),
            DVec3::new(-half, high, -deep),
            DVec3::new(half, high, -deep),
        ],
        DVec3::NEG_Z,
        DVec3::NEG_X,
    )
}

fn beneath(size: DVec3) -> Face {
    let [half, deep] = [size.x / 2.0, size.z / 2.0];

    quad(
        [
            DVec3::new(-half, 0.0, -deep),
            DVec3::new(half, 0.0, -deep),
            DVec3::new(half, 0.0, deep),
            DVec3::new(-half, 0.0, deep),
        ],
        DVec3::NEG_Y,
        DVec3::X,
    )
}

fn edge_of_a_step(size: DVec3, steps: u32, step: u32) -> [f64; 2] {
    let gone = f64::from(step) / f64::from(steps);

    [size.z / 2.0 - size.z * gone, size.y * gone]
}

fn stepped(size: DVec3, steps: u32) -> Vec<Face> {
    let half = size.x / 2.0;
    let edge = |step: u32| edge_of_a_step(size, steps, step);

    let each = (0..steps).flat_map(|step| {
        let [near, low] = edge(step);
        let [far, high] = edge(step + 1);

        [
            quad(
                [
                    DVec3::new(-half, low, near),
                    DVec3::new(half, low, near),
                    DVec3::new(half, high, near),
                    DVec3::new(-half, high, near),
                ],
                DVec3::Z,
                DVec3::X,
            ),
            quad(
                [
                    DVec3::new(-half, high, near),
                    DVec3::new(half, high, near),
                    DVec3::new(half, high, far),
                    DVec3::new(-half, high, far),
                ],
                DVec3::Y,
                DVec3::X,
            ),
        ]
    });
    let side = |out: f64| {
        let within = (0..=steps).map(|step| {
            let [z, y] = edge(step);

            DVec3::new(half * out, y, z)
        });
        let noses = (0..steps).map(|step| {
            let [z, _] = edge(step);
            let [_, y] = edge(step + 1);

            DVec3::new(half * out, y, z)
        });
        let foot = DVec3::new(half * out, 0.0, -size.z / 2.0);

        let nose = |step: u32| steps + 1 + step;
        let of_the_foot = steps * 2 + 1;

        Face {
            corners: within.chain(noses).chain([foot]).collect(),
            triangles: (0..steps)
                .flat_map(|step| [[of_the_foot, step + 1, step], [step, step + 1, nose(step)]])
                .map(|[a, b, c]| if out > 0.0 { [a, b, c] } else { [a, c, b] })
                .collect(),
            normal: DVec3::X * out,
            right: DVec3::NEG_Z * out,
        }
    };

    each.chain([side(1.0), side(-1.0), behind(size), beneath(size)])
        .collect()
}

impl PartialEq for Blockout {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name()
    }
}

impl Blockout {
    pub fn of(size: DVec3, sort: Sort, covers: f64) -> Self {
        let mut hasher = blake3::Hasher::new();

        hasher.update(b"a block drawn in a view");
        hasher.update(&DRAWN_AS.to_le_bytes());

        for part in size.to_array().into_iter().chain([covers]) {
            hasher.update(&part.to_le_bytes());
        }

        match &sort {
            Sort::Box { openings } => {
                hasher.update(b"box");

                for opening in openings {
                    hasher.update(&[u8::from(opening.through == Way::AlongZ)]);

                    for end in opening.across.into_iter().chain(opening.up) {
                        hasher.update(&end.to_le_bytes());
                    }
                }
            }

            Sort::Ramp => {
                hasher.update(b"ramp");
            }

            Sort::Stairs { steps } => {
                hasher.update(b"stairs");
                hasher.update(&steps.to_le_bytes());
            }
        }

        let name: [u8; BYTES_OF_A_NAME] = *hasher.finalize().as_bytes();

        Self {
            part: [Part::alone(name, DVec3::Y * size.y / 2.0, size / 2.0)],
            size,
            sort,
            covers,
            strip: OnceLock::new(),
        }
    }

    const fn name(&self) -> [u8; BYTES_OF_A_NAME] {
        let [part] = &self.part;

        part.name
    }

    pub fn strip(&self, _part: &Part) -> Strip {
        self.strip.get_or_init(|| self.drawn()).clone()
    }

    pub const fn doorways(&self) -> usize {
        match &self.sort {
            Sort::Box { openings } => openings.len(),
            Sort::Ramp | Sort::Stairs { .. } => 0,
        }
    }

    pub const fn size(&self) -> DVec3 {
        self.size
    }

    pub(crate) fn faces(&self) -> Vec<Face> {
        match &self.sort {
            Sort::Box { openings } => Walls::cut(self.size, openings).faces(),
            Sort::Ramp => sloped(self.size),
            Sort::Stairs { steps } => stepped(self.size, (*steps).max(1)),
        }
    }

    pub(crate) fn at(&self, face: &Face, corner: DVec3) -> [f32; 2] {
        face.at(corner, face.is_laid_from(self.size), self.covers)
            .as_vec2()
            .to_array()
    }

    pub fn filled(&self) -> Vec<Filled> {
        let half = DVec3::new(self.size.x / 2.0, 0.0, self.size.z / 2.0);

        match &self.sort {
            Sort::Box { openings } => Walls::cut(self.size, openings)
                .boxes()
                .into_iter()
                .map(Filled::Box)
                .collect(),

            Sort::Ramp => {
                let edge = |y: f64, z: f64| {
                    [-1.0, 1.0].map(|x| DVec3::new(half.x * x, self.size.y * y, half.z * z))
                };
                let [[a, b], [c, d], [e, f]] = [edge(0.0, 1.0), edge(0.0, -1.0), edge(1.0, -1.0)];

                vec![Filled::Wedge([a, b, c, d, e, f])]
            }

            Sort::Stairs { steps } => {
                let steps = (*steps).max(1);

                (0..steps)
                    .map(|step| {
                        let [near, _] = edge_of_a_step(self.size, steps, step);
                        let [far, high] = edge_of_a_step(self.size, steps, step + 1);

                        Filled::Box([
                            DVec3::new(-half.x, 0.0, far),
                            DVec3::new(half.x, high, near),
                        ])
                    })
                    .collect()
            }
        }
    }

    fn drawn(&self) -> Strip {
        let middle = DVec3::Y * self.size.y / 2.0;
        let half = (self.size.max_element() / 2.0) as f32;
        let step = f64::from(half) / f64::from(i16::MAX);

        let mut strip = Strip {
            grid: Grid {
                centre: [0.0; 3],
                half,
            },
            corners: Vec::new(),
            indices: Vec::new(),
            material: 0,
            besides: Besides::default(),
        };

        for face in self.faces() {
            let first = strip.corners.len() as u32;
            let normal: Vec3 = face.normal.as_vec3();
            let tangent = tangent(face.right.as_vec3(), normal);

            strip.corners.extend(face.corners.iter().map(|corner| {
                Corner {
                    position: (((*corner - middle) / step).round() * step)
                        .as_vec3()
                        .to_array(),
                    normal: normal.to_array(),
                    tangent,
                    at: self.at(&face, *corner),
                }
            }));

            for triangle in face.triangles {
                strip.takes(triangle.map(|corner| first + corner));
            }
        }

        strip
    }
}

impl Draws for Blockout {
    fn parts(&self) -> &[Part] {
        &self.part
    }

    fn across(&self) -> f64 {
        self.size.length()
    }

    fn strips(&self, part: &Part) -> Vec<Strip> {
        vec![self.strip(part)]
    }
}

#[cfg(test)]
mod tests;
