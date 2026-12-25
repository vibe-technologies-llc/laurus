use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

use bevy_ecs::component::Component;
use glam::{DMat3, DVec3};
use laurus_asset::{Ground, MOST_LAID_OVER};
use laurus_physics::{Surface, Surfacing};
use laurus_scene::Standing;

use super::patches::Patches;

const LIES_UNDERFOOT_WITHIN: f64 = 0.5;
const CELLS_A_CHANGE_REACHES_PAST_ITSELF: u32 = 1;

type Shares = [f32; MOST_LAID_OVER];

#[derive(Clone, Component)]
pub struct Covers {
    ground: Arc<Ground>,
    kinds: Arc<[String]>,
    surfaces: Arc<[Surface]>,
    patches: Patches,
}

#[derive(Clone)]
pub struct Land {
    pub covers: Covers,
    at: DVec3,
    back: DMat3,
    scale: f64,
}

pub struct Sampled {
    least: [u32; 2],
    wide: u32,
    shares: Vec<Shares>,
}

impl Covers {
    pub fn now(
        before: Option<&Self>,
        ground: &Arc<Ground>,
        kinds: &Arc<[String]>,
        surfaces: &Arc<[Surface]>,
    ) -> Option<Self> {
        let made = |patches: Patches| Self {
            ground: Arc::clone(ground),
            kinds: Arc::clone(kinds),
            surfaces: Arc::clone(surfaces),
            patches,
        };
        let Some(before) = before else {
            return Some(made(Patches::default()));
        };

        let is_the_same_ground = Arc::ptr_eq(&before.ground, ground);

        if is_the_same_ground && before.kinds == *kinds && before.surfaces == *surfaces {
            return None;
        }

        let mut patches = before.patches.clone();

        if before.kinds != *kinds {
            patches.turned_whole();
        } else if let Some(area) = ground.relief().differs_in(before.ground.relief()) {
            let area = area.wider_by(CELLS_A_CHANGE_REACHES_PAST_ITSELF);

            patches.turned_within(area.least, area.most);
        }

        Some(made(patches))
    }

    pub fn kinds(&self) -> &[String] {
        &self.kinds
    }

    pub fn says_kinds(&self) -> bool {
        self.kinds.iter().any(|kind| !kind.is_empty())
    }

    fn cells(&self) -> [u32; 2] {
        self.ground.relief().cells_across(0)
    }

    fn spacing(&self) -> f64 {
        f64::from(self.ground.lay().spacing(self.ground.heights()))
    }

    fn cell_of(&self, [x, z]: [f64; 2]) -> [f64; 2] {
        let size = self.ground.size().as_dvec3();
        let spacing = self.spacing();

        [
            (x + size.x / 2.0) / spacing - 0.5,
            (z + size.z / 2.0) / spacing - 0.5,
        ]
    }

    fn shares(&self, [x, z]: [u32; 2]) -> Shares {
        self.ground.relief().cell(0, x, z).shares
    }
}

impl Surfacing for Land {
    fn surface_at(&self, place: DVec3) -> Option<Surface> {
        let cover = self.cover_at(place, None)?;

        self.covers.surfaces.get(cover).copied()
    }

    fn says_how_it_grips(&self) -> bool {
        self.covers
            .surfaces
            .iter()
            .any(|surface| surface.friction.is_some() || surface.bounce.is_some())
    }
}

fn thickest(shares: Shares) -> usize {
    let base = 1.0 - shares.iter().sum::<f32>();

    shares
        .iter()
        .enumerate()
        .fold((0, base), |(thickest, most), (over, share)| {
            if *share > most {
                (over + 1, *share)
            } else {
                (thickest, most)
            }
        })
        .0
}

impl Sampled {
    fn at(&self, [x, z]: [u32; 2]) -> Option<Shares> {
        let [x, z] = [x.checked_sub(self.least[0])?, z.checked_sub(self.least[1])?];

        (x < self.wide)
            .then(|| self.shares.get((z * self.wide + x) as usize))
            .flatten()
            .copied()
    }
}

impl Land {
    pub fn of(covers: &Covers, standing: &Standing) -> Self {
        let scale = f64::from(standing.scale()).max(f64::MIN_POSITIVE);

        Self {
            covers: covers.clone(),
            at: standing.at,
            back: standing.turned.as_dmat3().transpose() * (scale * scale).recip(),
            scale,
        }
    }

    fn cells_between(&self, least: DVec3, most: DVec3) -> Option<[[u32; 2]; 2]> {
        let corners = [
            [least.x, least.z],
            [most.x, least.z],
            [most.x, most.z],
            [least.x, most.z],
        ]
        .map(|[x, z]| {
            let within = self.back * (DVec3::new(x, self.at.y, z) - self.at);

            self.covers.cell_of([within.x, within.z])
        });

        let reach = |axis: usize| {
            let along = corners.iter().map(|corner| corner[axis]);
            let cells = f64::from(self.covers.cells()[axis]);

            let low = along.clone().fold(f64::INFINITY, f64::min).floor();
            let high = along.fold(f64::NEG_INFINITY, f64::max).floor() + 1.0;

            (high >= -1.0 && low <= cells)
                .then(|| [low, high].map(|cell| cell.clamp(0.0, (cells - 1.0).max(0.0)) as u32))
        };
        let ([low_x, high_x], [low_z, high_z]) = (reach(0)?, reach(1)?);

        Some([[low_x, low_z], [high_x, high_z]])
    }

    pub fn is_met_by(&self, least: DVec3, most: DVec3) -> bool {
        self.cells_between(least, most).is_some()
    }

    pub fn sampled_between(&self, least: DVec3, most: DVec3) -> Option<Sampled> {
        let [low, high] = self.cells_between(least, most)?;

        Some(Sampled {
            least: low,
            wide: high[0] - low[0] + 1,
            shares: (low[1]..=high[1])
                .flat_map(|z| (low[0]..=high[0]).map(move |x| [x, z]))
                .map(|cell| self.covers.shares(cell))
                .collect(),
        })
    }

    pub fn cover_at(&self, place: DVec3, sampled: Option<&Sampled>) -> Option<usize> {
        let within = self.back * (place - self.at);
        let height = self
            .covers
            .ground
            .height_at(within.x as f32, within.z as f32)?;

        if (within.y - f64::from(height)).abs() * self.scale > LIES_UNDERFOOT_WITHIN {
            return None;
        }

        let cells = self.covers.cells();
        let at = self.covers.cell_of([within.x, within.z]);
        let first = at.map(f64::floor);

        let [right, down] = [0, 1].map(|axis| (at[axis] - first[axis]) as f32);

        let share_of = |x: f64, z: f64| {
            let cell = [(x, cells[0]), (z, cells[1])]
                .map(|(at, many)| at.clamp(0.0, f64::from(many.saturating_sub(1))) as u32);

            sampled
                .and_then(|sampled| sampled.at(cell))
                .unwrap_or_else(|| self.covers.shares(cell))
        };
        let [near, aside, below, across] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
            .map(|[x, z]| share_of(first[0] + x, first[1] + z));

        Some(thickest(std::array::from_fn(|over| {
            let over_it = near[over] + (aside[over] - near[over]) * right;
            let under_it = below[over] + (across[over] - below[over]) * right;

            over_it + (under_it - over_it) * down
        })))
    }

    pub fn sign(&self, least: DVec3, most: DVec3, hasher: &mut impl Hasher) {
        for along in [self.at, self.back.x_axis, self.back.y_axis] {
            along.to_array().map(f64::to_bits).hash(hasher);
        }

        if let Some([low, high]) = self.cells_between(least, most) {
            self.covers.patches.sign(low, high, hasher);
        }
    }
}
