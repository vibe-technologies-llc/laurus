use std::f32::consts::TAU;

use glam::{Mat3, Quat, Vec2, Vec3};
use laurus_core::across;

use crate::terrain::{Area, Covering, Ground, relief::rolling};

const STAND_IN_A_PATCH: f32 = 700.0;
const MOST_ACROSS_A_PATCH: f32 = 64.0;
const LEFT_TO_A_FINER_PATCH: f32 = 0.75;
const GATHERED_BETWEEN: [f32; 2] = [0.42, 0.58];
const HIGHEST_LEVEL: u32 = 15;
const SAMPLES_READ_AROUND_A_PLANT: u32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Sowing {
    pub a_square_metre: f32,
    pub sizes: [f32; 2],
    pub leans: f32,
    pub sinks: f32,
    pub gathers: f32,
    pub number: u32,
    pub grows: Covering,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct PatchId {
    pub level: u32,
    pub x: u32,
    pub z: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grown {
    pub at: Vec3,
    pub up: Vec3,
    pub turn: f32,
    pub size: f32,
    pub goes_at: f32,
}

#[derive(Clone, Copy)]
struct Plot {
    stands: f32,
    across: u32,
    cell: f32,
    corner: Vec2,
    goes_at: [f32; 2],
}

struct Chance(u64);

impl Chance {
    fn of(numbers: [u32; 6]) -> Self {
        Self(
            numbers
                .into_iter()
                .fold(0x243f_6a88_85a3_08d3, |mixed, number| {
                    let mixed = (mixed ^ u64::from(number)).wrapping_mul(0x9e37_79b9_7f4a_7c15);

                    mixed ^ (mixed >> 29)
                }),
        )
    }

    fn one(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mut mixed = self.0;

        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;

        (mixed >> 40) as f32 / (1_u64 << 24) as f32
    }
}

impl Sowing {
    pub fn largest(&self) -> f32 {
        self.sizes[0].max(self.sizes[1])
    }

    fn density(&self) -> f32 {
        self.a_square_metre.max(f32::MIN_POSITIVE)
    }

    fn metres_of(&self, level: u32) -> f32 {
        (STAND_IN_A_PATCH / self.density()).sqrt() * (1_u32 << level) as f32
    }

    fn gathered(&self, at: Vec2) -> f32 {
        if self.gathers <= 0.0 {
            return 1.0;
        }

        let [least, most] = GATHERED_BETWEEN;
        let away = Vec2::splat(self.number as f32 * 37.3);
        let found = rolling(at / self.gathers + away) * 0.75
            + rolling(at / self.gathers * 3.1 + away) * 0.25;

        let share = ((found - least) / (most - least)).clamp(0.0, 1.0);

        share * share * (3.0 - 2.0 * share)
    }
}

impl Grown {
    pub fn turned(&self) -> Quat {
        let [first, second] = across(self.up.to_array()).map(Vec3::from);

        let x = first * self.turn.cos() + second * self.turn.sin();

        Quat::from_mat3(&Mat3::from_cols(x, self.up, x.cross(self.up)))
    }
}

impl PatchId {
    pub fn goes_at(self, top: u32) -> [f32; 2] {
        let most = 0.5_f32.powi(self.level as i32);

        [if self.level == top { 0.0 } else { most * 0.5 }, most]
    }
}

impl Ground {
    pub fn top_of(&self, sowing: &Sowing) -> u32 {
        let across = self.size().x.max(self.size().z);

        (0..HIGHEST_LEVEL)
            .find(|level| sowing.metres_of(*level) >= across)
            .unwrap_or(HIGHEST_LEVEL)
    }

    pub fn around_patch(&self, sowing: &Sowing, patch: PatchId) -> [Vec3; 2] {
        let metres = sowing.metres_of(patch.level);
        let half = self.size() * 0.5;
        let [least, most] = self.around(self.whole());

        let from = Vec2::new(patch.x as f32, patch.z as f32) * metres - Vec2::new(half.x, half.z);
        let to = (from + metres).min(Vec2::new(half.x, half.z));

        [
            Vec3::new(from.x, least.y, from.y),
            Vec3::new(to.x, most.y, to.y),
        ]
    }

    pub fn grows_in(&self, sowing: &Sowing, patch: PatchId, samples: Area) -> bool {
        let metres = sowing.metres_of(patch.level);
        let spacing = self.lay().spacing(self.heights());

        let last = |from: u32| ((from + 1) as f32 * metres / spacing).ceil() as u32;

        Area {
            least: [patch.x, patch.z].map(|from| (from as f32 * metres / spacing).floor() as u32),
            most: [patch.x, patch.z].map(last),
        }
        .wider_by(SAMPLES_READ_AROUND_A_PLANT)
        .touches(samples)
    }

    pub fn patches_near(
        &self,
        sowing: &Sowing,
        level: u32,
        at: Vec3,
        within: f32,
    ) -> impl Iterator<Item = PatchId> + use<> {
        let metres = sowing.metres_of(level);
        let size = self.size();
        let half = size * 0.5;

        let between = |at: f32, half: f32, across: f32| {
            let last = (across / metres).ceil().max(1.0) as u32 - 1;
            let first = ((at - within + half) / metres).floor().max(0.0) as u32;
            let end = ((at + within + half) / metres).floor();

            (end >= 0.0).then(|| first..=(end as u32).min(last))
        };

        between(at.x, half.x, size.x)
            .zip(between(at.z, half.z, size.z))
            .into_iter()
            .flat_map(move |(across, down)| {
                down.flat_map(move |z| across.clone().map(move |x| PatchId { level, x, z }))
            })
    }

    fn plot_of(&self, sowing: &Sowing, patch: PatchId) -> Plot {
        let top = self.top_of(sowing);
        let PatchId { level, x, z } = patch;
        let metres = sowing.metres_of(level);

        let left = if level == top {
            1.0
        } else {
            LEFT_TO_A_FINER_PATCH
        };

        let wanted = STAND_IN_A_PATCH * left;
        let across = wanted.sqrt().ceil().min(MOST_ACROSS_A_PATCH);

        let half = self.size() * 0.5;

        Plot {
            stands: wanted / (across * across),
            across: across as u32,
            cell: metres / across,
            corner: Vec2::new(x as f32, z as f32) * metres - Vec2::new(half.x, half.z),
            goes_at: patch.goes_at(top),
        }
    }

    pub fn grown_in(&self, sowing: &Sowing, patch: PatchId) -> Vec<Grown> {
        let plot = self.plot_of(sowing, patch);

        self.grown_of(sowing, patch, plot, 0..plot.across * plot.across)
    }

    pub fn grown_between(&self, sowing: &Sowing, least: Vec2, most: Vec2) -> Vec<Grown> {
        let middle = (least + most) * 0.5;
        let reach = (most - least).max_element() * 0.5;
        let around = Vec3::new(middle.x, 0.0, middle.y);

        (0..=self.top_of(sowing))
            .flat_map(|level| self.patches_near(sowing, level, around, reach))
            .flat_map(|patch| {
                let plot = self.plot_of(sowing, patch);
                let cells = |from: f32, to: f32| {
                    let last = plot.across as f32 - 1.0;

                    (from / plot.cell).floor().clamp(0.0, last) as u32
                        ..=(to / plot.cell).floor().clamp(0.0, last) as u32
                };

                let [from, to] = [least - plot.corner, most - plot.corner];

                let numbers = cells(from.y, to.y).flat_map(|down| {
                    cells(from.x, to.x).map(move |across| down * plot.across + across)
                });

                self.grown_of(sowing, patch, plot, numbers)
            })
            .filter(|grown| {
                let at = Vec2::new(grown.at.x, grown.at.z);

                at.cmpge(least).all() && at.cmplt(most).all()
            })
            .collect()
    }

    fn grown_of(
        &self,
        sowing: &Sowing,
        patch: PatchId,
        plot: Plot,
        numbers: impl Iterator<Item = u32>,
    ) -> Vec<Grown> {
        let PatchId { level, x, z } = patch;
        let Plot {
            stands,
            across,
            cell,
            corner,
            goes_at: [least, most],
        } = plot;

        let lies = self.lay().number();

        numbers
            .filter_map(|number| {
                let mut chance = Chance::of([sowing.number, level, x, z, number, lies]);

                let within = Vec2::new((number % across) as f32, (number / across) as f32)
                    + Vec2::new(chance.one(), chance.one());

                let at = corner + within * cell;

                if self.roads().iter().any(|road| road.keeps_off(at)) {
                    return None;
                }

                let height = self.height_at(at.x, at.y)?;
                let normal = self.facing_at(at.x, at.y)?;

                let is_there = chance.one()
                    < stands
                        * sowing.gathered(at + self.lay().aside)
                        * self.lets_stand(&sowing.grows, at, height, normal);
                let [smallest, largest] = sowing.sizes;

                let grown = Grown {
                    at: Vec3::new(at.x, height - sowing.sinks, at.y),
                    up: Vec3::Y
                        .lerp(normal, sowing.leans.clamp(0.0, 1.0))
                        .normalize_or(Vec3::Y),
                    turn: chance.one() * TAU,
                    size: smallest + (largest - smallest) * chance.one(),
                    goes_at: (least * least + (most * most - least * least) * (1.0 - chance.one()))
                        .sqrt(),
                };

                is_there.then_some(grown)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Vec2, Vec3};

    use super::{Grown, PatchId, Sowing};
    use crate::terrain::{Area, Beside, Covering, Ground, Heights, Lay};

    const ACROSS: f32 = 512.0;

    fn ground() -> Ground {
        let heights = Heights::made(257, 257, |x, _| x as f32 / 256.0);

        Ground::of(
            Arc::new(heights),
            Lay {
                across: ACROSS,
                rises: 100.0,
                aside: Vec2::ZERO,
            },
            &[],
        )
    }

    fn sowing() -> Sowing {
        Sowing {
            a_square_metre: 0.5,
            sizes: [0.5, 1.5],
            leans: 1.0,
            sinks: 0.0,
            gathers: 0.0,
            number: 4,
            grows: Covering {
                flattest: 0.0,
                steepest: 90.0,
                lowest: None,
                highest: None,
                painted: None,
            },
        }
    }

    fn all_of(ground: &Ground, sowing: &Sowing, level: u32) -> Vec<PatchId> {
        ground
            .patches_near(sowing, level, Vec3::ZERO, ACROSS)
            .collect()
    }

    #[test]
    fn as_much_grows_as_was_sown_and_a_quarter_of_it_is_seen_twice_as_far() {
        let ground = ground();
        let sowing = sowing();

        let top = ground.top_of(&sowing);
        let grown: Vec<_> = (0..=top)
            .flat_map(|level| all_of(&ground, &sowing, level))
            .flat_map(|patch| ground.grown_in(&sowing, patch))
            .collect();
        let wanted = ACROSS * ACROSS * sowing.a_square_metre;

        let share = |goes_at: f32| {
            grown.iter().filter(|one| one.goes_at <= goes_at).count() as f32 / wanted
        };

        assert!((share(1.0) - 1.0).abs() < 0.02, "{}", share(1.0));
        assert!((share(0.5) - 0.25).abs() < 0.02, "{}", share(0.5));
        assert!((share(0.1) - 0.01).abs() < 0.003, "{}", share(0.1));

        for one in &grown {
            let height = ground.height_at(one.at.x, one.at.z).expect("within it");

            assert!((one.at.y - height).abs() < 1e-3);
            assert!(one.up.x < -0.1 && one.up.y > 0.9);
            assert!((0.5..=1.5).contains(&one.size));
        }
    }

    #[test]
    fn a_patch_grows_the_same_again_and_within_its_bounds() {
        let ground = ground();
        let sowing = sowing();

        let patch = PatchId {
            level: 1,
            x: 2,
            z: 1,
        };
        let [least, most] = ground.around_patch(&sowing, patch);
        let grown = ground.grown_in(&sowing, patch);

        assert_eq!(grown, ground.grown_in(&sowing, patch));
        assert!(grown.len() > 400, "{}", grown.len());
        assert!(
            grown
                .iter()
                .all(|one| { one.at.cmpge(least - 1e-3).all() && one.at.cmple(most + 1e-3).all() })
        );
        assert!(
            ground
                .patches_near(&sowing, 1, (least + most) * 0.5, 1.0)
                .eq([patch])
        );
    }

    #[test]
    fn what_grows_between_two_corners_is_what_the_patches_grow_there() {
        let ground = ground();
        let sowing = sowing();
        let [least, most] = [Vec2::new(-31.0, 12.5), Vec2::new(-19.0, 24.5)];

        let in_order = |mut grown: Vec<Grown>| {
            grown.sort_by(|one, other| one.at.x.total_cmp(&other.at.x));
            grown
        };
        let between = in_order(ground.grown_between(&sowing, least, most));
        let wanted = in_order(
            (0..=ground.top_of(&sowing))
                .flat_map(|level| all_of(&ground, &sowing, level))
                .flat_map(|patch| ground.grown_in(&sowing, patch))
                .filter(|one| {
                    (least.x..most.x).contains(&one.at.x) && (least.y..most.y).contains(&one.at.z)
                })
                .collect(),
        );

        assert!(between.len() > 40, "{}", between.len());
        assert_eq!(between, wanted);
        assert!(
            ground
                .grown_between(&sowing, Vec2::splat(ACROSS), Vec2::splat(ACROSS + 9.0))
                .is_empty()
        );

        for one in &between {
            assert!((one.turned() * Vec3::Y).abs_diff_eq(one.up, 1e-5));
        }
    }

    #[test]
    fn only_the_patches_over_what_was_changed_grow_otherwise() {
        let ground = ground();
        let sowing = sowing();
        let area = Area {
            least: [100, 40],
            most: [109, 52],
        };

        let heights = ground.heights();
        let raised = heights.with(area, |x, z| heights.steps_at(x, z) as u16 + 500);
        let (changed, _) = ground.changed_to(Arc::new(raised), &[], Beside::default());

        let mut kept = 0;
        let mut grown_otherwise = 0;

        for level in 0..=ground.top_of(&sowing) {
            for patch in all_of(&ground, &sowing, level) {
                let is_as_before =
                    ground.grown_in(&sowing, patch) == changed.grown_in(&sowing, patch);

                if ground.grows_in(&sowing, patch, area) {
                    grown_otherwise += usize::from(!is_as_before);
                } else {
                    kept += 1;

                    assert!(is_as_before, "{patch:?}");
                }
            }
        }

        assert!(
            kept > 100 && grown_otherwise > 1,
            "{kept} {grown_otherwise}"
        );
    }

    #[test]
    fn nothing_grows_where_it_is_not_let() {
        let ground = ground();
        let only_high = Sowing {
            grows: Covering {
                lowest: Some(50.0),
                ..sowing().grows
            },
            ..sowing()
        };

        let grown: Vec<_> = all_of(&ground, &only_high, 1)
            .into_iter()
            .flat_map(|patch| ground.grown_in(&only_high, patch))
            .collect();

        assert!(grown.len() > 500);
        assert!(grown.iter().all(|one| one.at.y > 40.0));
        assert!(grown.iter().any(|one| one.at.y < 60.0));
    }
}
