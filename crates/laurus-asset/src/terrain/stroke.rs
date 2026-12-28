use std::{collections::BTreeMap, sync::Arc};

use glam::Vec2;
use laurus_core::span;
use rayon::prelude::*;

use crate::terrain::{
    heights::{HIGHEST, Heights, step_of},
    hills::{Washed, washed},
    paged::Area,
    stroke::shapes::{roughness_at, terraced},
};

mod laid;
mod shapes;

pub use crate::terrain::stroke::shapes::Limit;

const SECONDS_A_DAB: f32 = 1.0 / 60.0;
const LONGEST_MOMENT: f32 = 0.25;
const DABS_A_RADIUS: f32 = 4.0;
const MOST_DABS_AT_ONCE: f32 = 256.0;
const SAMPLES_ALWAYS_REACHED: f32 = 0.75;
const SHARE_EVENED_OVER: f32 = 0.25;
const ACROSS_A_PATCH: u32 = 64;
const SAMPLES_A_RIM_FADES_OVER: f32 = 4.0;
const SAMPLES_WASHED_PAST_THE_BRUSH: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub radius: f32,
    pub softness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Adds {
        a_second: f32,
    },
    Levels {
        to: f32,
        a_second: f32,
    },
    Evens {
        a_second: f32,
    },
    Opens,
    Closes,
    Terraces {
        step: f32,
        a_second: f32,
    },
    Roughens {
        breadth: f32,
        from: Vec2,
        a_second: f32,
    },
    Wears {
        tall: f32,
        a_second: f32,
    },
    Ramps {
        from: Vec2,
    },
    Stamps {
        high: f32,
        turned: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Stroke {
    size: Vec2,
    begun: Arc<Heights>,
    heights: Arc<Heights>,
    limit: Option<Limit>,
    stamp: Option<Arc<Heights>>,
    is_stamped: bool,
    worked: BTreeMap<[u32; 2], Vec<f32>>,
    at: Option<Vec2>,
    dabbed_at: Option<Vec2>,
    left: f32,
    dabs: u32,
}

#[derive(Clone, Copy)]
struct Dab {
    middle: Vec2,
    radii: Vec2,
    inner: f32,
    does: Does,
    seconds: f32,
    apart: u32,
    metres_a_sample: Vec2,
}

impl Dab {
    fn share_at(&self, x: u32, z: u32) -> f32 {
        let away = ((Vec2::new(x as f32, z as f32) - self.middle) / self.radii).length();

        if away >= 1.0 {
            return 0.0;
        }

        let eased = ((1.0 - away) / (1.0 - self.inner).max(f32::EPSILON)).min(1.0);

        eased * eased * (3.0 - 2.0 * eased)
    }

    fn area(&self, heights: &Heights) -> Option<Area> {
        let last = Vec2::new((heights.wide() - 1) as f32, (heights.deep() - 1) as f32);
        let reach = match self.does {
            Does::Opens | Does::Closes => self.radii + SAMPLES_A_RIM_FADES_OVER,
            Does::Adds { .. }
            | Does::Levels { .. }
            | Does::Evens { .. }
            | Does::Terraces { .. }
            | Does::Roughens { .. }
            | Does::Wears { .. }
            | Does::Ramps { .. }
            | Does::Stamps { .. } => self.radii,
        };
        let least = (self.middle - reach).ceil().max(Vec2::ZERO);

        let most = (self.middle + reach).floor().min(last);

        (least.cmple(most).all()).then(|| Area {
            least: least.to_array().map(|side| side as u32),
            most: most.to_array().map(|side| side as u32),
        })
    }

    fn opened_at(&self, x: u32, z: u32) -> f32 {
        let away = Vec2::new(x as f32, z as f32) - self.middle;
        let samples_within = (1.0 - (away / self.radii).length()) * self.radii.min_element();
        let share = 0.5 + samples_within / (SAMPLES_A_RIM_FADES_OVER * 2.0);

        share.clamp(0.0, 1.0) * HIGHEST
    }

    fn worked(
        &self,
        (x, z): (u32, u32),
        share: f32,
        steps: &impl Fn(u32, u32) -> f32,
        begun: &Heights,
    ) -> f32 {
        let before = steps(x, z);

        let toward = |to: f32, a_second: f32| {
            before + (to - before) * (1.0 - (-a_second * self.seconds * share).exp())
        };

        match self.does {
            Does::Opens => before.max(self.opened_at(x, z)),
            Does::Closes => before.min(HIGHEST - self.opened_at(x, z)),

            _ if share == 0.0 => before,

            Does::Adds { a_second } => {
                (before + a_second * HIGHEST * self.seconds * share).clamp(0.0, HIGHEST)
            }

            Does::Levels { to, a_second } => toward(to * HIGHEST, a_second),

            Does::Evens { a_second } => {
                let apart = self.apart;
                let columns = [x.saturating_sub(apart), x, x + apart];
                let rows = [z.saturating_sub(apart), z, z + apart];

                let around: f32 = rows
                    .into_iter()
                    .flat_map(|z| columns.map(|x| (x, z)))
                    .map(|(x, z)| steps(x, z))
                    .sum();

                toward(around / 9.0, a_second)
            }

            Does::Terraces { step, a_second } => terraced(begun.steps_at(x, z), step * HIGHEST)
                .map_or(before, |to| toward(to.clamp(0.0, HIGHEST), a_second)),

            Does::Roughens {
                breadth,
                from,
                a_second,
            } => {
                let place = Vec2::new(x as f32, z as f32) * self.metres_a_sample + from;
                let rough = roughness_at(place, breadth);

                (before + rough * a_second * HIGHEST * self.seconds * share).clamp(0.0, HIGHEST)
            }

            Does::Wears { .. } | Does::Ramps { .. } | Does::Stamps { .. } => before,
        }
    }
}

impl Stroke {
    pub fn over(heights: Arc<Heights>, across: f32, deep: f32) -> Self {
        Self {
            size: Vec2::new(across, deep),
            begun: Arc::clone(&heights),
            heights,
            limit: None,
            stamp: None,
            is_stamped: false,
            worked: BTreeMap::new(),
            at: None,
            dabbed_at: None,
            left: SECONDS_A_DAB,
            dabs: 0,
        }
    }

    #[must_use]
    pub const fn limited(mut self, limit: Option<Limit>) -> Self {
        self.limit = limit;
        self
    }

    #[must_use]
    pub fn stamping(mut self, picture: Arc<Heights>) -> Self {
        self.stamp = Some(picture);
        self
    }

    pub const fn heights(&self) -> &Arc<Heights> {
        &self.heights
    }

    pub fn takes_rim(&mut self, heights: Arc<Heights>) {
        if Arc::ptr_eq(&self.heights, &heights) {
            return;
        }

        let current = Arc::clone(&self.heights);
        let last = [current.wide() - 1, current.deep() - 1];

        for ([page_x, page_z], worked) in &mut self.worked {
            let least = [*page_x, *page_z].map(|page| page * ACROSS_A_PATCH);

            for z in 0..ACROSS_A_PATCH {
                for x in 0..ACROSS_A_PATCH {
                    let [x, z] = [x + least[0], z + least[1]];

                    if x <= last[0]
                        && z <= last[1]
                        && (x == 0 || z == 0 || x == last[0] || z == last[1])
                    {
                        let at =
                            (z % ACROSS_A_PATCH * ACROSS_A_PATCH + x % ACROSS_A_PATCH) as usize;

                        if current.steps_at(x, z) != heights.steps_at(x, z) {
                            worked[at] = heights.steps_at(x, z);
                        }
                    }
                }
            }
        }

        self.heights = Arc::new(current.with(Area::whole(last[0] + 1, last[1] + 1), |x, z| {
            if x == 0 || z == 0 || x == last[0] || z == last[1] {
                step_of(heights.steps_at(x, z))
            } else {
                step_of(current.steps_at(x, z))
            }
        }));
    }

    pub const fn lifts(&mut self) {
        self.at = None;
        self.dabbed_at = None;
    }

    pub fn goes(&mut self, to: Vec2, seconds: f32, brush: &Brush, does: Does) {
        match does {
            Does::Ramps { from } => self.lays_a_ramp([from, to], brush),
            Does::Stamps { high, turned } => self.presses_a_stamp(to, brush, high, turned),
            _ => self.goes_by_time(to, seconds, brush, does),
        }
    }

    fn samples_a_metre(&self) -> Vec2 {
        Vec2::new(
            (self.heights.wide() - 1) as f32,
            (self.heights.deep() - 1) as f32,
        ) / self.size.max(Vec2::splat(f32::MIN_POSITIVE))
    }

    fn lets(&self, x: u32, z: u32) -> f32 {
        self.limit.map_or(1.0, |limit| {
            limit.lets(&self.begun, self.samples_a_metre().recip(), [x, z])
        })
    }

    fn goes_by_time(&mut self, to: Vec2, seconds: f32, brush: &Brush, does: Does) {
        let seconds = seconds.clamp(0.0, LONGEST_MOMENT);
        let from = self.at.replace(to).unwrap_or(to);
        let mut touched = None;
        let mut next = SECONDS_A_DAB - self.left;

        while next <= seconds {
            let share = if seconds > 0.0 { next / seconds } else { 1.0 };
            let here = from.lerp(to, share);

            touched = Area::of_both(touched, self.dabs_along_to(here, brush, does));
            next += SECONDS_A_DAB;
        }

        self.left = SECONDS_A_DAB - (next - seconds);

        if let Some(touched) = touched {
            self.is_seen_in(touched);
        }
    }

    fn dabs_along_to(&mut self, here: Vec2, brush: &Brush, does: Does) -> Option<Area> {
        let before = self.dabbed_at.replace(here).unwrap_or(here);
        let apart = brush.radius.max(f32::MIN_POSITIVE) / DABS_A_RADIUS;

        let dabs = (before.distance(here) / apart)
            .ceil()
            .clamp(1.0, MOST_DABS_AT_ONCE);

        (1..=dabs as u32)
            .map(|dab| before.lerp(here, dab as f32 / dabs))
            .filter_map(|middle| self.dab(middle, SECONDS_A_DAB / dabs, brush, does))
            .reduce(Area::with)
    }

    fn dab(&mut self, middle: Vec2, seconds: f32, brush: &Brush, does: Does) -> Option<Area> {
        let heights = &self.heights;
        let samples = self.samples_a_metre();
        let radii = (samples * brush.radius).max(Vec2::splat(SAMPLES_ALWAYS_REACHED));
        let doublings = (radii.max_element() * SHARE_EVENED_OVER).max(1.0).log2() as u32 + 1;

        let dab = Dab {
            middle: middle * samples,
            radii,
            inner: 1.0 - brush.softness.clamp(0.0, 1.0),
            does,
            seconds,
            apart: 1 << (self.dabs % doublings),
            metres_a_sample: samples.recip(),
        };

        self.dabs += 1;

        let area = dab.area(heights)?;
        let steps = |x: u32, z: u32| self.steps_at(x, z);
        let share = |x: u32, z: u32| dab.share_at(x, z) * self.lets(x, z);

        let washes = match dab.does {
            Does::Wears { tall, a_second } => {
                Some(self.washed_under(&dab, area, tall, a_second, &share))
            }

            _ => None,
        };

        let patches: Vec<([u32; 2], Vec<f32>)> = area
            .in_steps_of(ACROSS_A_PATCH)
            .all()
            .collect::<Vec<_>>()
            .into_par_iter()
            .map_init(
                || span("stroke patches"),
                |_, (right, down)| {
                    let least = [right * ACROSS_A_PATCH, down * ACROSS_A_PATCH];
                    let worked = (0..ACROSS_A_PATCH * ACROSS_A_PATCH)
                        .map(|at| {
                            let x = least[0] + at % ACROSS_A_PATCH;
                            let z = least[1] + at / ACROSS_A_PATCH;

                            if !area.holds(x, z) {
                                steps(x, z)
                            } else if let Some((held, washed)) = &washes {
                                let at = (z - held.least[1]) * (held.most[0] - held.least[0] + 1)
                                    + x
                                    - held.least[0];

                                washed[at as usize]
                            } else {
                                dab.worked((x, z), share(x, z), &steps, &self.begun)
                            }
                        })
                        .collect();

                    ([right, down], worked)
                },
            )
            .collect();

        self.worked.extend(patches);

        Some(area)
    }

    fn washed_under(
        &self,
        dab: &Dab,
        area: Area,
        tall: f32,
        a_second: f32,
        share: &impl Fn(u32, u32) -> f32,
    ) -> (Area, Vec<f32>) {
        let held = area
            .wider_by(SAMPLES_WASHED_PAST_THE_BRUSH)
            .within(self.heights.wide(), self.heights.deep());
        let tall = tall.max(f32::MIN_POSITIVE);
        let a_step = tall / HIGHEST;

        let before: Vec<f32> = held.all().map(|(x, z)| self.steps_at(x, z)).collect();
        let ground = Washed {
            wide: (held.most[0] - held.least[0] + 1) as usize,
            heights: before.iter().map(|steps| steps * a_step).collect(),
            open: held
                .all()
                .map(|(x, z)| if area.holds(x, z) { share(x, z) } else { 0.0 })
                .collect(),
        };
        let washed = washed(ground, a_second * dab.seconds, self.dabs);

        let worked = before
            .iter()
            .zip(washed)
            .map(|(steps, washed)| (steps + (washed - steps * a_step) / a_step).clamp(0.0, HIGHEST))
            .collect();

        (held, worked)
    }

    fn steps_at(&self, x: u32, z: u32) -> f32 {
        let x = x.min(self.heights.wide() - 1);
        let z = z.min(self.heights.deep() - 1);

        self.worked
            .get(&[x / ACROSS_A_PATCH, z / ACROSS_A_PATCH])
            .map_or_else(
                || self.heights.steps_at(x, z),
                |patch| patch[(z % ACROSS_A_PATCH * ACROSS_A_PATCH + x % ACROSS_A_PATCH) as usize],
            )
    }

    fn is_seen_in(&mut self, touched: Area) {
        let heights = self
            .heights
            .with(touched, |x, z| step_of(self.steps_at(x, z)));

        self.heights = Arc::new(heights);
    }
}

#[cfg(test)]
mod tests;
