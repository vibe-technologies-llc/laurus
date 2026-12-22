use std::f32::consts::TAU;

use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_core::Grid;
use laurus_vk::Placed;

use crate::{
    culling::{SLOTS_OF_A_GROUP, groups_dispatched_for},
    eye::in_columns,
    shaders,
    stood::Ball,
    trodden::Listed,
    world::{AT_A_CORNER, Mesh, MeshId, World},
};

pub const MOST_DETAILS: usize = 8;
const NO_CROWD: u32 = u32::MAX;
const STEPS: f32 = 32767.0;
const WHOLE: f32 = 65535.0;
const KNOTS_OF_THE_WIND: f64 = 256.0;
const METRES_OF_A_GUST: f64 = 14.0;
const METRES_OF_A_FLUTTER: f64 = 1.7;
const OUTRUNS_THE_GUSTS: f64 = 1.6;
const LEANS_AT_A_METRE_A_SECOND: f32 = 0.045;
const NEAREST: f32 = 1e-3;
const LEANT_AT_MOST: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BedId(pub(crate) u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprig {
    pub at: Vec3,
    pub up: Vec3,
    pub turn: f32,
    pub size: f32,
    pub goes_at: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    pub mesh: MeshId,
    pub from: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Details {
    of: [Detail; MOST_DETAILS],
    count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crowd {
    pub whose: u64,
    pub bed: BedId,
    pub details: Details,
    pub turned: Mat3,
    pub at: DVec3,
    pub all_within: f32,
    pub widens_to: f32,
    pub bows: f32,
    pub yields: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    pub toward: Vec2,
    pub metres_a_second: f32,
    pub blown: DVec2,
    pub seconds: f64,
}

pub(crate) struct Bed {
    pub sprigs: Placed,
    over: Grid,
    largest: f32,
    go_at: Vec<f32>,
}

pub(crate) struct Written {
    pub bytes: Vec<u8>,
    over: Grid,
    largest: f32,
    go_at: Vec<f32>,
}

struct Drift {
    gusts: [f32; 2],
    flutters: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Standing {
    pub whose: u64,
    pub bed: BedId,
    pub first_slot: u32,
    pub count: u32,
    pub first_detail: u32,
}

fn stepped(part: f32) -> u32 {
    u32::from((part.clamp(-1.0, 1.0) * STEPS).round() as i16 as u16)
}

fn shared(part: f32) -> u32 {
    (part.clamp(0.0, 1.0) * WHOLE).round() as u32
}

fn folded(up: Vec3) -> [f32; 2] {
    let up = up.normalize_or(Vec3::Y);
    let scaled = up / (up.x.abs() + up.y.abs() + up.z.abs());

    if scaled.z >= 0.0 {
        [scaled.x, scaled.y]
    } else {
        [
            (1.0 - scaled.y.abs()).copysign(scaled.x),
            (1.0 - scaled.x.abs()).copysign(scaled.y),
        ]
    }
}

impl Written {
    pub fn of(sprigs: &[Sprig]) -> Self {
        let mut sprigs = sprigs.to_vec();

        sprigs.sort_by(|one, other| one.goes_at.total_cmp(&other.goes_at));

        let least = sprigs.iter().map(|sprig| sprig.at).reduce(Vec3::min);
        let most = sprigs.iter().map(|sprig| sprig.at).reduce(Vec3::max);

        let [least, most] = [least, most].map(Option::unwrap_or_default);

        let centre = (least + most) * 0.5;
        let half = (most - least).max_element().max(NEAREST) * 0.5;
        let largest = sprigs
            .iter()
            .map(|sprig| sprig.size)
            .fold(f32::MIN_POSITIVE, f32::max);

        let bytes = sprigs
            .iter()
            .flat_map(|sprig| {
                let at = (sprig.at - centre) / half;
                let [x, y] = folded(sprig.up);

                [
                    stepped(at.x) | stepped(at.z) << 16,
                    stepped(at.y) | shared(sprig.size / largest) << 16,
                    shared((sprig.turn / TAU).rem_euclid(1.0)) | shared(sprig.goes_at) << 16,
                    stepped(x) | stepped(y) << 16,
                ]
            })
            .flat_map(u32::to_ne_bytes)
            .collect();

        Self {
            bytes,
            over: Grid {
                centre: centre.to_array(),
                half,
            },
            largest,
            go_at: sprigs.iter().map(|sprig| sprig.goes_at).collect(),
        }
    }

    pub fn placed(self, sprigs: Placed) -> Bed {
        Bed {
            sprigs,
            over: self.over,
            largest: self.largest,
            go_at: self.go_at,
        }
    }
}

impl Wind {
    fn drift(&self, at: DVec3) -> Drift {
        let place = DVec2::new(at.x, at.z);

        let knots = |faster: f64, metres: f64| {
            ((place - self.blown * faster) / metres)
                .rem_euclid(DVec2::splat(KNOTS_OF_THE_WIND))
                .as_vec2()
                .to_array()
        };

        Drift {
            gusts: knots(1.0, METRES_OF_A_GUST),
            flutters: knots(OUTRUNS_THE_GUSTS, METRES_OF_A_FLUTTER),
        }
    }

    pub(crate) fn leans(&self) -> [f32; 2] {
        (self.toward * self.metres_a_second * LEANS_AT_A_METRE_A_SECOND).to_array()
    }
}

impl Details {
    pub fn of(finest: MeshId, coarser: impl IntoIterator<Item = Detail>) -> Self {
        let finest = Detail {
            mesh: finest,
            from: 0.0,
        };
        let mut details = Self {
            of: [finest; MOST_DETAILS],
            count: 1,
        };

        for (slot, detail) in details.of[1..].iter_mut().zip(coarser) {
            *slot = detail;
            details.count += 1;
        }

        details
    }

    pub fn all(&self) -> &[Detail] {
        &self.of[..self.count]
    }
}

impl Detail {
    pub(crate) fn written(&self, mesh: &Mesh, kind: u32) -> shaders::Detail {
        let address = mesh.bottom.address().unwrap_or(0);
        let [x, y, z] = mesh.grid.centre;

        shaders::Detail {
            grid: [x, y, z, mesh.grid.half],
            bottom: [address as u32, (address >> 32) as u32],
            corners: (mesh.corners.offset() / AT_A_CORNER) as u32,
            indices: mesh.first_index(),
            material: mesh.material,
            beside: mesh.beside(),
            from: self.from,
            count: mesh.count,
            kind,
            box_centre: mesh.over.centre.to_array(),
            box_halves: mesh.over.half.to_array(),
        }
    }
}

impl Crowd {
    pub(crate) fn rows(&self, from: DVec3) -> [[f32; 4]; 3] {
        let at = (self.at - from).as_vec3();

        [0, 1, 2].map(|row| {
            let part = self.turned.row(row);

            [part.x, part.y, part.z, at[row]]
        })
    }

    fn scale(&self) -> f32 {
        self.turned.col(1).length()
    }

    fn nearest(&self, bed: &Bed, from: DVec3) -> f32 {
        let scale = self.scale().max(f32::MIN_POSITIVE);
        let eye = self.turned.transpose() * (from - self.at).as_vec3() / (scale * scale);
        let away = (eye - Vec3::from(bed.over.centre)).abs() - Vec3::splat(bed.over.half);

        away.max(Vec3::ZERO).length() * scale
    }

    pub(crate) fn ball(&self, world: &World) -> Option<Ball> {
        let bed = world.bed(self.bed).ok()?;
        let tallest = self
            .details
            .all()
            .iter()
            .filter_map(|detail| world.mesh(detail.mesh).ok())
            .map(|mesh| {
                let over = mesh.over.centre.abs() + mesh.over.half;

                (Vec3::from(mesh.grid.centre).abs() + over * mesh.grid.half).length()
            })
            .fold(0.0, f32::max);
        let half = Vec3::splat(bed.over.half).length();
        let centre = self.turned * Vec3::from(bed.over.centre);

        Some(Ball {
            centre: self.at + centre.as_dvec3(),
            radius: (half + tallest * bed.largest * self.widens_to.max(1.0) * LEANT_AT_MOST)
                * self.scale(),
        })
    }

    pub(crate) fn standing(&self, bed: &Bed, from: DVec3) -> u32 {
        let near = self.all_within / self.nearest(bed, from).max(NEAREST);

        if near >= 1.0 {
            bed.go_at.len() as u32
        } else {
            bed.go_at.partition_point(|goes_at| *goes_at < near) as u32
        }
    }

    pub(crate) fn written(
        &self,
        bed: &Bed,
        (standing, stood): (&Standing, Option<&Standing>),
        [from, from_before]: [DVec3; 2],
        was: &Self,
        winds: [Option<&Wind>; 2],
        [trod, trod_before]: [Listed; 2],
    ) -> shaders::Crowd {
        let Grid { centre, half } = bed.over;
        let [now, before] = winds.map(|wind| {
            wind.map_or(
                Drift {
                    gusts: [0.0; 2],
                    flutters: [0.0; 2],
                },
                |wind| wind.drift(self.at),
            )
        });
        shaders::Crowd {
            world_from_bed: in_columns(&self.rows(from)),
            world_from_bed_before: in_columns(&was.rows(from_before)),
            bed: [centre[0], centre[1], centre[2], half],
            first_detail: standing.first_detail,
            details: self.details.count as u32,
            sprigs: (bed.sprigs.offset() / AT_A_CORNER) as u32,
            first_slot: standing.first_slot,
            count: standing.count,
            first_slot_before: stood.map_or(0, |stood| stood.first_slot),
            count_before: stood.map_or(0, |stood| stood.count),
            all_within: self.all_within,
            widens_to: self.widens_to,
            bows: self.bows,
            yields: self.yields,
            first_trod: trod.first,
            trod: trod.count,
            first_trod_before: trod_before.first,
            trod_before: trod_before.count,
            largest: bed.largest,
            gusts_at: now.gusts,
            gusts_at_before: before.gusts,
            flutters_at: now.flutters,
            flutters_at_before: before.flutters,
        }
    }
}

pub(crate) fn shares(standing: &[Standing]) -> Vec<u8> {
    let mut shares: Vec<u8> = (0..)
        .zip(standing)
        .flat_map(|(crowd, standing)| {
            (0..standing.count)
                .step_by(SLOTS_OF_A_GROUP as usize)
                .flat_map(move |first| shaders::Share { crowd, first }.bytes())
        })
        .collect();
    let bytes_of_one = size_of::<shaders::Share>();

    let groups = groups_dispatched_for((shares.len() / bytes_of_one) as u32);
    let nobody = shaders::Share {
        crowd: NO_CROWD,
        first: 0,
    };

    while shares.len() < groups as usize * bytes_of_one {
        shares.extend(nobody.bytes());
    }

    shares
}
