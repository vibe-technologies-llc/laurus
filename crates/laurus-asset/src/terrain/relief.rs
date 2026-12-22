use std::sync::Arc;

use glam::{Vec2, Vec3};

use crate::terrain::{
    Covering, Heights, Lay, MOST_LAID_OVER,
    paged::{Area, Paged},
};

const FADES_OVER_DEGREES: f32 = 6.0;
const FADES_OVER_A_SHARE_OF_THE_RISE: f32 = 0.02;
const METRES_OF_A_RAGGED_EDGE: [f32; 2] = [23.0, 6.0];
const RAGGED: f32 = 1.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub normal: [f32; 2],
    pub shares: [f32; MOST_LAID_OVER],
}

pub struct Relief {
    heights: Arc<Heights>,
    lay: Lay,
    coverings: Vec<Covering>,
    coarser: Vec<Paged<Cell>>,
}

fn scrambled(x: i32, z: i32) -> f32 {
    let mut mixed = (x as u32)
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add((z as u32).wrapping_mul(0x85eb_ca77));

    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0xc2b2_ae3d);
    mixed ^= mixed >> 13;

    (mixed & 0xffff) as f32 / 65_535.0
}

pub fn rolling(at: Vec2) -> f32 {
    let first = at.floor();
    let within = at - first;

    let eased = within * within * (Vec2::splat(3.0) - within * 2.0);
    let corner = |x: i32, z: i32| scrambled(first.x as i32 + x, first.y as i32 + z);

    let near = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * eased.x;
    let far = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * eased.x;

    near + (far - near) * eased.y
}

fn ragged(at: Vec2) -> f32 {
    let [wide, fine] = METRES_OF_A_RAGGED_EDGE;

    (rolling(at / wide) * 2.0 + rolling(at / fine) - 1.5) * RAGGED
}

fn rises_past(least: f32, over: f32, value: f32) -> f32 {
    let share = ((value - least) / over.max(f32::MIN_POSITIVE) + 0.5).clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

impl Covering {
    pub fn lies(&self, lay: &Lay, (at, across): (Vec2, Vec2), height: f32, degrees: f32) -> f32 {
        let aside = ragged(at + lay.aside);

        let metres = (lay.rises * FADES_OVER_A_SHARE_OF_THE_RISE).max(f32::MIN_POSITIVE);
        let degrees = degrees + aside * FADES_OVER_DEGREES;
        let height = height + aside * metres;
        let under = |most: f32, over: f32, value: f32| 1.0 - rises_past(most, over, value);

        let steep = if self.flattest > 0.0 {
            rises_past(self.flattest, FADES_OVER_DEGREES, degrees)
        } else {
            1.0
        };
        let flat = if self.steepest < 90.0 {
            under(self.steepest, FADES_OVER_DEGREES, degrees)
        } else {
            1.0
        };
        let high = self
            .lowest
            .map_or(1.0, |lowest| rises_past(lowest, metres, height));
        let low = self
            .highest
            .map_or(1.0, |highest| under(highest, metres, height));

        let painted = self.painted.as_ref().map_or(1.0, |painted| {
            painted.between(
                across.x * (painted.wide() - 1) as f32,
                across.y * (painted.deep() - 1) as f32,
            )
        });

        steep * flat * high * low * painted
    }
}

impl Cell {
    fn mean(cells: [Self; 4]) -> Self {
        let mean = |part: fn(&Self, usize) -> f32, index| {
            cells.iter().map(|cell| part(cell, index)).sum::<f32>() / 4.0
        };

        Self {
            normal: [0, 1].map(|index| mean(|cell, index| cell.normal[index], index)),
            shares: std::array::from_fn(|index| mean(|cell, index| cell.shares[index], index)),
        }
    }
}

impl Relief {
    pub fn of(heights: Arc<Heights>, lay: Lay, coverings: &[Covering]) -> Self {
        let mut relief = Self {
            heights,
            lay,
            coverings: coverings.iter().take(MOST_LAID_OVER).cloned().collect(),
            coarser: Vec::new(),
        };

        let (mut wide, mut deep) = (relief.heights.wide() - 1, relief.heights.deep() - 1);

        while wide > 1 || deep > 1 {
            let finer = relief.coarser.len();

            wide = wide.div_ceil(2);
            deep = deep.div_ceil(2);

            let cells = Paged::made(wide, deep, |x, z| relief.mean_of(finer, x, z));

            relief.coarser.push(cells);
        }

        relief
    }

    pub fn coverings(&self) -> &[Covering] {
        &self.coverings
    }

    pub const fn heights(&self) -> &Arc<Heights> {
        &self.heights
    }

    #[must_use]
    pub fn only_at_the_edge(&self, toward: [i32; 2]) -> Self {
        Self {
            heights: Arc::new(self.heights.only_at_the_edge(toward)),
            lay: self.lay,
            coverings: self.coverings.clone(),
            coarser: self
                .coarser
                .iter()
                .map(|cells| cells.only_at_the_edge(toward))
                .collect(),
        }
    }

    pub fn cells_across(&self, level: usize) -> [u32; 2] {
        let coarser = level
            .checked_sub(1)
            .and_then(|level| self.coarser.get(level).or_else(|| self.coarser.last()));

        coarser.map_or_else(
            || [self.heights.wide() - 1, self.heights.deep() - 1],
            |cells| [cells.wide(), cells.deep()],
        )
    }

    pub fn is_covered_otherwise_in(&self, coverings: &[Covering]) -> Option<Area> {
        let coverings = &coverings[..coverings.len().min(MOST_LAID_OVER)];
        let whole = Area::whole(self.heights.wide(), self.heights.deep());

        if self.coverings.len() != coverings.len() {
            return Some(whole);
        }

        self.coverings
            .iter()
            .zip(coverings)
            .map(|(before, after)| after.lies_otherwise_in(before, &self.heights))
            .fold(None, Area::of_both)
    }

    pub fn differs_in(&self, before: &Self) -> Option<Area> {
        if !self.heights.is_as_large_as(&before.heights) || self.lay != before.lay {
            return Some(Area::whole(self.heights.wide(), self.heights.deep()));
        }

        Area::of_both(
            self.heights.differs_in(&before.heights),
            before.is_covered_otherwise_in(&self.coverings),
        )
    }

    pub fn changed_in(
        &self,
        heights: Arc<Heights>,
        coverings: &[Covering],
        samples: Option<Area>,
    ) -> Self {
        let mut relief = Self {
            heights,
            lay: self.lay,
            coverings: coverings.iter().take(MOST_LAID_OVER).cloned().collect(),
            coarser: self.coarser.clone(),
        };
        let Some(samples) = samples else {
            return relief;
        };

        let cells = Area {
            least: samples.least.map(|least| least.saturating_sub(1)),
            ..samples
        };
        let mut area = cells.within(relief.heights.wide() - 1, relief.heights.deep() - 1);

        for finer in 0..relief.coarser.len() {
            area = area.in_steps_of(2);

            relief.coarser[finer] =
                relief.coarser[finer].with(area, |x, z| relief.mean_of(finer, x, z));
        }

        relief
    }

    fn mean_of(&self, finer: usize, x: u32, z: u32) -> Cell {
        Cell::mean(
            [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(right, down)| self.cell(finer, x * 2 + right, z * 2 + down)),
        )
    }

    pub fn cell(&self, level: usize, x: u32, z: u32) -> Cell {
        let Some(level) = level.checked_sub(1) else {
            return self.finest(x, z);
        };

        self.coarser
            .get(level)
            .or_else(|| self.coarser.last())
            .map_or_else(Cell::default, |level| {
                level.at(x.min(level.wide() - 1), z.min(level.deep() - 1))
            })
    }

    fn finest(&self, x: u32, z: u32) -> Cell {
        let heights = &self.heights;
        let x = x.min(heights.wide() - 2);
        let z = z.min(heights.deep() - 2);

        let [near, aside, below, across] =
            [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| heights.at(x + right, z + down));
        let spacing = self.lay.spacing(heights);
        let rise = self.lay.rises / spacing * 0.5;

        let normal = Vec3::new(
            (near + below - aside - across) * rise,
            1.0,
            (near + aside - below - across) * rise,
        )
        .normalize_or(Vec3::Y);

        let mut left = 1.0;
        let mut shares = [0.0; MOST_LAID_OVER];

        if !self.coverings.is_empty() {
            let cells = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
            let across_it =
                cells / Vec2::new((heights.wide() - 1) as f32, (heights.deep() - 1) as f32);
            let height = (near + aside + below + across) * 0.25 * self.lay.rises;
            let degrees = normal.y.clamp(-1.0, 1.0).acos().to_degrees();

            for (index, covering) in self.coverings.iter().enumerate().rev() {
                let lies = covering.lies(&self.lay, (cells * spacing, across_it), height, degrees);

                shares[index] = lies * left;
                left *= 1.0 - lies;
            }
        }

        Cell {
            normal: [normal.x, normal.z],
            shares,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::Vec2;

    use super::Relief;
    use crate::terrain::{Covering, Heights, Lay};

    const LAY: Lay = Lay {
        across: 64.0,
        rises: 64.0,
        aside: Vec2::ZERO,
    };

    fn covering() -> Covering {
        Covering {
            flattest: 0.0,
            steepest: 90.0,
            lowest: None,
            highest: None,
            painted: None,
        }
    }

    #[test]
    fn a_slope_leans_away_from_where_it_rises_at_every_level() {
        let rises_along_x = Heights::made(65, 65, |x, _| x as f32 / 64.0);
        let relief = Relief::of(Arc::new(rises_along_x), LAY, &[]);

        for level in 0..6 {
            let [x, z] = relief.cell(level, 0, 0).normal;

            assert!((x + 0.5_f32.sqrt()).abs() < 1e-3, "{level}: {x}");
            assert!(z.abs() < 1e-3);
        }
    }

    #[test]
    fn what_is_laid_last_covers_what_is_under_it() {
        let flat = Arc::new(Heights::made(9, 9, |_, _| 0.5));
        let half = Covering {
            painted: Some(Arc::new(Heights::made(2, 2, |_, _| 0.5))),
            ..covering()
        };

        let relief = Relief::of(flat, LAY, &[covering(), half]);

        let shares = relief.cell(0, 3, 3).shares;

        assert!((shares[0] - 0.5).abs() < 1e-3 && (shares[1] - 0.5).abs() < 1e-3);
        assert!(shares[2] == 0.0 && shares[3] == 0.0);
    }

    #[test]
    fn rock_lies_where_it_is_steep_and_snow_where_it_is_high() {
        let step = Heights::made(129, 129, |x, _| if x < 64 { 0.1 } else { 0.9 });
        let rock = Covering {
            flattest: 35.0,
            ..covering()
        };
        let snow = Covering {
            lowest: Some(40.0),
            steepest: 35.0,
            ..covering()
        };

        let relief = Relief::of(Arc::new(step), LAY, &[rock, snow]);

        let [low, steep, high] = [10, 63, 120].map(|x| relief.cell(0, x, 5).shares);

        assert!(low[0] < 0.01 && low[1] < 0.01);
        assert!(steep[0] > 0.99);
        assert!(high[1] > 0.99);
    }
}
