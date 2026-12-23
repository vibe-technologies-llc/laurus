use std::{collections::BTreeMap, sync::Arc};

use glam::Vec2;
use laurus_core::span;
use rayon::prelude::*;

use crate::terrain::{
    heights::{HIGHEST, Heights, step_of},
    paged::Area,
};

const SECONDS_A_DAB: f32 = 1.0 / 60.0;
const LONGEST_MOMENT: f32 = 0.25;
const DABS_A_RADIUS: f32 = 4.0;
const MOST_DABS_AT_ONCE: f32 = 256.0;
const SAMPLES_ALWAYS_REACHED: f32 = 0.75;
const SHARE_EVENED_OVER: f32 = 0.25;
const ACROSS_A_PATCH: u32 = 64;
const SAMPLES_A_RIM_FADES_OVER: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub radius: f32,
    pub softness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Adds { a_second: f32 },
    Levels { to: f32, a_second: f32 },
    Evens { a_second: f32 },
    Opens,
    Closes,
}

#[derive(Clone, Debug)]
pub struct Stroke {
    size: Vec2,
    heights: Arc<Heights>,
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
            Does::Adds { .. } | Does::Levels { .. } | Does::Evens { .. } => self.radii,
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

    fn worked(&self, x: u32, z: u32, steps: &impl Fn(u32, u32) -> f32) -> f32 {
        let before = steps(x, z);
        let share = self.share_at(x, z);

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
        }
    }
}

impl Stroke {
    pub const fn over(heights: Arc<Heights>, across: f32, deep: f32) -> Self {
        Self {
            size: Vec2::new(across, deep),
            heights,
            worked: BTreeMap::new(),
            at: None,
            dabbed_at: None,
            left: SECONDS_A_DAB,
            dabs: 0,
        }
    }

    pub const fn heights(&self) -> &Arc<Heights> {
        &self.heights
    }

    pub const fn lifts(&mut self) {
        self.at = None;
        self.dabbed_at = None;
    }

    pub fn goes(&mut self, to: Vec2, seconds: f32, brush: &Brush, does: Does) {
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
        let samples = Vec2::new((heights.wide() - 1) as f32, (heights.deep() - 1) as f32)
            / self.size.max(Vec2::splat(f32::MIN_POSITIVE));
        let radii = (samples * brush.radius).max(Vec2::splat(SAMPLES_ALWAYS_REACHED));
        let doublings = (radii.max_element() * SHARE_EVENED_OVER).max(1.0).log2() as u32 + 1;

        let dab = Dab {
            middle: middle * samples,
            radii,
            inner: 1.0 - brush.softness.clamp(0.0, 1.0),
            does,
            seconds,
            apart: 1 << (self.dabs % doublings),
        };

        self.dabs += 1;

        let area = dab.area(heights)?;
        let steps = |x: u32, z: u32| self.steps_at(x, z);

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

                            if area.holds(x, z) {
                                dab.worked(x, z, &steps)
                            } else {
                                steps(x, z)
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
mod tests {
    use std::sync::Arc;

    use glam::Vec2;

    use super::{Brush, Does, Heights, Stroke};

    const ACROSS: f32 = 200.0;
    const BRUSH: Brush = Brush {
        radius: 12.0,
        softness: 0.5,
    };
    const RAISES: Does = Does::Adds { a_second: 0.2 };

    fn rolling() -> Arc<Heights> {
        Arc::new(Heights::made(201, 201, |x, z| {
            0.4 + 0.1 * (x as f32 * 0.2).sin() + 0.1 * (z as f32 * 1.7).cos()
        }))
    }

    fn drawn(frames: u32, seconds: f32, does: Does) -> Heights {
        let mut stroke = Stroke::over(rolling(), ACROSS, ACROSS);
        let [from, to] = [Vec2::new(30.0, 60.0), Vec2::new(150.0, 100.0)];

        stroke.goes(from, 0.0, &BRUSH, does);

        for frame in 1..=frames {
            let share = frame as f32 / frames as f32;

            stroke.goes(from.lerp(to, share), seconds / frames as f32, &BRUSH, does);
        }

        Heights::clone(stroke.heights())
    }

    #[test]
    fn a_stroke_changes_only_what_is_under_it() {
        let before = rolling();

        for does in [
            RAISES,
            Does::Evens { a_second: 5.0 },
            Does::Levels {
                to: 0.9,
                a_second: 5.0,
            },
        ] {
            let after = drawn(40, 0.66, does);
            let mut changed = 0;

            for z in 0..201 {
                for x in 0..201 {
                    let at = Vec2::new(x as f32, z as f32);
                    let along = Vec2::new(120.0, 40.0);

                    let share = ((at - Vec2::new(30.0, 60.0)).dot(along) / along.length_squared())
                        .clamp(0.0, 1.0);
                    let away = at.distance(Vec2::new(30.0, 60.0) + along * share);

                    if after.steps_at(x, z) != before.steps_at(x, z) {
                        changed += 1;

                        assert!(away <= BRUSH.radius + 1e-3, "{x} {z}");
                    } else if does == RAISES {
                        assert!(away > BRUSH.radius * 0.8, "{x} {z}");
                    }
                }
            }

            assert!(changed > 2000, "{changed}");
        }
    }

    #[test]
    fn a_stroke_is_the_same_at_any_number_of_frames_a_second() {
        for does in [RAISES, Does::Evens { a_second: 5.0 }] {
            let wanted = drawn(400, 0.99, does);

            for frames in [4, 30, 59, 144] {
                let other = drawn(frames, 0.99, does);

                for z in 0..201 {
                    for x in 0..201 {
                        let off = (other.steps_at(x, z) - wanted.steps_at(x, z)).abs();

                        assert!(off <= 2.0, "{frames}: {off} at {x} {z}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_press_alone_is_a_stroke_and_one_lifted_leaves_no_line_behind() {
        let mut stroke = Stroke::over(rolling(), ACROSS, ACROSS);
        let [one, other] = [Vec2::splat(40.0), Vec2::splat(160.0)];

        stroke.goes(one, 0.0, &BRUSH, RAISES);

        assert!(stroke.heights().at(40, 40) > rolling().at(40, 40));

        stroke.lifts();
        stroke.goes(other, 0.1, &BRUSH, RAISES);

        assert!(stroke.heights().at(160, 160) > rolling().at(160, 160));
        assert_eq!(stroke.heights().at(100, 100), rolling().at(100, 100));
    }

    #[test]
    fn what_is_raised_too_slowly_for_one_dab_to_show_rises_all_the_same() {
        let flat = Arc::new(Heights::made(101, 101, |_, _| 0.5));
        let mut stroke = Stroke::over(Arc::clone(&flat), 100.0, 100.0);

        for _ in 0..240 {
            stroke.goes(
                Vec2::splat(50.0),
                1.0 / 60.0,
                &BRUSH,
                Does::Adds { a_second: 1e-4 },
            );
        }

        let risen = stroke.heights().steps_at(50, 50) - flat.steps_at(50, 50);

        assert!((risen - 26.0).abs() <= 1.0, "{risen}");
    }

    #[test]
    fn smoothing_leaves_less_of_what_stands_up_and_flattening_none() {
        let spread = |heights: &Heights| {
            let around = (40..60).flat_map(|z| (40..60).map(move |x| (x, z)));

            let [least, most] = around
                .map(|(x, z)| heights.at(x, z))
                .fold([1.0_f32, 0.0_f32], |[least, most], height| {
                    [least.min(height), most.max(height)]
                });

            most - least
        };
        let wide = Brush {
            radius: 30.0,
            softness: 0.2,
        };

        let held = |does: Does| {
            let mut stroke = Stroke::over(rolling(), ACROSS, ACROSS);

            for _ in 0..120 {
                stroke.goes(Vec2::splat(50.0), 1.0 / 60.0, &wide, does);
            }

            spread(stroke.heights())
        };

        let before = spread(&rolling());

        assert!(held(Does::Evens { a_second: 10.0 }) < before * 0.3);
        assert!(
            held(Does::Levels {
                to: 0.6,
                a_second: 10.0
            }) < 1e-3
        );
    }
}
