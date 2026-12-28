use std::{
    collections::BTreeMap,
    f32::consts::{PI, TAU},
    mem,
};

use bevy_ecs::{entity::Entity, world::World as Entities};
use glam::{DVec3, Mat3, Vec2, Vec3};
use laurus_core::{Besides, Corner, Grid};
use laurus_physics::{Basin, Basins, Past, Physics, Ran};
use laurus_render::{MeshId, ParcelId, Placing, Shape, Stillness, World};

use super::{Filled, dressed};
use crate::{hidden::is_in_sight, meanings::as_meant};

const PARTS_DOWN: usize = 20;
const SIDES_OF_A_ROPE: usize = 12;
const RISES_BY_STEPS_OF: f32 = 1.12;
const LEAST_TOLD_APART: f32 = 1e-3;
const LEAST_THAT_SHOWS: f64 = 0.01;
const LEAST_THAT_RUNS: f64 = 2e-4;
const DIPS_UNDER: f32 = 0.08;
const BEGINS_BEHIND_ITS_OPENING: f32 = 0.3;
const FALLS_AT_MOST: f64 = 40.0;
const FALLS_WHERE_NOTHING_IS_FOUND: f64 = 6.0;
const LOOKS_AHEAD_OF_ITS_OPENING: f64 = 0.4;
const RUFFLED: f32 = 1.2;
const CLOUDED_BY_AIR: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falling {
    pub wide: f32,
    pub thick: f32,
    pub speed: f32,
    pub falls: f32,
    pub is_a_rope: bool,
    pub weight: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    steps: [i32; 4],
    is_a_rope: bool,
    look: Filled,
}

#[derive(Debug, Default)]
pub struct Laid {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
}

struct Fall {
    asked: Asked,
    made: Option<(MeshId, ParcelId)>,
    stands: Stands,
}

#[derive(Clone, Copy, Debug)]
struct Stands {
    at: DVec3,
    turned: Mat3,
}

#[derive(Default)]
pub struct Falls {
    of: BTreeMap<(Entity, usize), Fall>,
}

fn in_steps(of: f32) -> i32 {
    (of.max(LEAST_TOLD_APART).ln() / RISES_BY_STEPS_OF.ln()).round() as i32
}

fn at_a_step(step: i32) -> f32 {
    RISES_BY_STEPS_OF.powi(step)
}

impl Falling {
    fn of(ran: &Ran, lands_at: f64, gravity: f64) -> Option<Self> {
        let is_a_rope = ran.runs_down();
        let lowest = ran.lowest.max(lands_at);
        let falls = lowest - lands_at;
        let thick = ran.highest - lowest;

        let shows = if is_a_rope { falls } else { thick };

        (shows > LEAST_THAT_SHOWS && ran.cubic_metres_a_second.abs() > LEAST_THAT_RUNS).then_some(
            Self {
                wide: ran.wide as f32,
                thick: thick as f32,
                speed: ran.metres_a_second as f32,
                falls: falls as f32,
                is_a_rope,
                weight: gravity as f32,
            },
        )
    }

    fn steps(&self) -> [i32; 4] {
        [self.wide, self.thick, self.speed, self.falls].map(in_steps)
    }

    fn as_laid(&self) -> Self {
        let [wide, thick, speed, falls] = self.steps().map(at_a_step);

        Self {
            wide,
            thick,
            speed,
            falls,
            ..*self
        }
    }

    fn high(&self) -> f32 {
        if self.is_a_rope {
            self.falls
        } else {
            self.falls + self.thick
        }
    }

    fn seconds(&self, falls: f32) -> f32 {
        (2.0 * falls / self.weight).sqrt()
    }

    fn reaches(&self) -> f32 {
        self.speed * self.seconds(self.high())
    }

    fn scaled_from(&self, laid: &Self) -> Vec3 {
        let high = self.high() / laid.high();

        if self.is_a_rope {
            return Vec3::new(self.wide / laid.wide, high, self.wide / laid.wide);
        }

        Vec3::new(self.reaches() / laid.reaches(), high, self.wide / laid.wide)
    }

    pub fn laid(&self) -> Laid {
        if self.is_a_rope {
            self.as_a_rope()
        } else {
            self.as_a_sheet()
        }
    }

    fn down(&self, from: f32) -> Vec<(Vec2, Vec2, f32)> {
        let ends = self.seconds(from + self.falls + DIPS_UNDER);
        let mut gone = -BEGINS_BEHIND_ITS_OPENING;
        let mut before = Vec2::new(-BEGINS_BEHIND_ITS_OPENING, from);

        [(before, Vec2::Y, gone)]
            .into_iter()
            .chain((0..=PARTS_DOWN).map(|part| {
                let seconds = ends * part as f32 / PARTS_DOWN as f32;
                let at = Vec2::new(
                    self.speed * seconds,
                    from - 0.5 * self.weight * seconds * seconds,
                );
                let upward = Vec2::new(self.weight * seconds, self.speed).normalize_or(Vec2::Y);

                gone += at.distance(before);
                before = at;

                (at, upward, gone)
            }))
            .collect()
    }

    fn as_a_sheet(&self) -> Laid {
        let half = self.wide * 0.5;
        let over = self.down(self.thick);
        let under = self.down(0.0);
        let mut laid = Laid::default();

        let across = |down: &[(Vec2, Vec2, f32)], facing: f32| -> Vec<[Corner; 2]> {
            down.iter()
                .map(|(at, upward, gone)| {
                    [-half, half].map(|aside| Corner {
                        position: [at.x, at.y, aside],
                        normal: [upward.x * facing, upward.y * facing, 0.0],
                        tangent: [0.0, 0.0, 1.0, facing],
                        at: [aside, *gone],
                    })
                })
                .collect()
        };

        laid.strip(&across(&over, 1.0), Vec3::Y);
        laid.strip(&across(&under, -1.0), Vec3::NEG_Y);

        for side in [-1.0, 1.0] {
            let along: Vec<[Corner; 2]> = over
                .iter()
                .zip(&under)
                .map(|((above, _, gone), (below, ..))| {
                    [above, below].map(|at| Corner {
                        position: [at.x, at.y, half * side],
                        normal: [0.0, 0.0, side],
                        tangent: [0.0, -side, 0.0, 1.0],
                        at: [at.y, *gone],
                    })
                })
                .collect();

            laid.strip(&along, Vec3::Z * side);
        }

        laid
    }

    fn as_a_rope(&self) -> Laid {
        let radius = self.wide * PI.recip().sqrt();
        let deep = self.falls + DIPS_UNDER;
        let mut laid = Laid::default();

        let rings: Vec<Vec<Corner>> = (0..=PARTS_DOWN)
            .map(|part| {
                let gone = deep * part as f32 / PARTS_DOWN as f32;
                let faster = (self.speed * self.speed + 2.0 * self.weight * gone).sqrt();
                let radius = radius * (self.speed / faster).sqrt();

                (0..=SIDES_OF_A_ROPE)
                    .map(|side| {
                        let (sine, cosine) = (TAU * side as f32 / SIDES_OF_A_ROPE as f32).sin_cos();

                        Corner {
                            position: [cosine * radius, -gone, sine * radius],
                            normal: [cosine, 0.0, sine],
                            tangent: [sine, 0.0, -cosine, 1.0],
                            at: [TAU * radius * side as f32 / SIDES_OF_A_ROPE as f32, gone],
                        }
                    })
                    .collect()
            })
            .collect();

        for side in 0..SIDES_OF_A_ROPE {
            let strip: Vec<[Corner; 2]> = rings
                .iter()
                .map(|ring| [ring[side], ring[side + 1]])
                .collect();
            let outward = Vec3::from(strip[0][0].normal) + Vec3::from(strip[0][1].normal);

            laid.strip(&strip, outward);
        }

        laid
    }
}

impl Stands {
    fn of(ran: &Ran, falling: &Falling, laid: &Falling) -> Self {
        let scaled = Mat3::from_diagonal(falling.scaled_from(laid));
        let lowest = ran.highest - f64::from(falling.thick);

        if falling.is_a_rope {
            return Self {
                at: ran.from.with_y(ran.lowest),
                turned: scaled,
            };
        }

        let onward = ran.toward.with_y(0.0).normalize_or(DVec3::X).as_vec3();

        Self {
            at: ran.from.with_y(lowest),
            turned: Mat3::from_cols(onward, Vec3::Y, onward.cross(Vec3::Y)) * scaled,
        }
    }
}

impl Laid {
    fn strip(&mut self, along: &[[Corner; 2]], outward: Vec3) {
        let first = self.corners.len() as u32;
        let [a, b, c] = [along[0][0], along[0][1], along[1][0]].map(|it| Vec3::from(it.position));

        let is_outward = (b - a).cross(c - a).dot(outward) > 0.0;

        self.corners.extend(along.iter().flatten().copied());
        self.indices
            .extend((0..along.len() as u32 - 1).flat_map(|part| {
                let [a, b, c, d] = [0, 1, 2, 3].map(|corner| first + part * 2 + corner);

                if is_outward {
                    [a, b, c, c, b, d]
                } else {
                    [a, c, b, c, d, b]
                }
            }));
    }

    fn made(&self, look: &Filled, world: &mut World) -> laurus_render::Result<(MeshId, ParcelId)> {
        let half = self
            .corners
            .iter()
            .flat_map(|corner| corner.position)
            .fold(0.0_f32, |most, part| most.max(part.abs()));
        let grid = Grid {
            centre: [0.0; 3],
            half,
        };
        let corners: Vec<u8> = self
            .corners
            .iter()
            .flat_map(|corner| grid.packed(corner))
            .collect();
        let mut loader = world.loader();

        let material = loader.material(&dressed(look))?;
        let mesh = loader.mesh(&Shape {
            grid,
            corners: &corners,
            indices: &self.indices,
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })?;
        let parcel = loader.parcel()?;

        Ok((mesh, world.take_in(parcel)?))
    }
}

fn made(laid: &Laid, look: &Filled, world: &mut World) -> Option<(MeshId, ParcelId)> {
    laid.made(look, world)
        .inspect_err(|error| {
            tracing::error!(
                error = error as &dyn std::error::Error,
                "water that falls is left out"
            );
        })
        .ok()
}

fn lands_at(ran: &Ran, physics: &Physics) -> f64 {
    ran.lands_at.unwrap_or_else(|| {
        let ahead = ran.from + ran.toward * LOOKS_AHEAD_OF_ITS_OPENING;

        physics
            .ray(ahead, Vec3::NEG_Y, FALLS_AT_MOST, Past::default())
            .map_or(ran.lowest - FALLS_WHERE_NOTHING_IS_FOUND, |met| met.at.y)
    })
}

pub(crate) fn look_of(ran: &Ran, entities: &Entities, speed: f32) -> Option<Filled> {
    let basin = ran.basins.iter().flatten().find_map(|entity| {
        entities
            .get::<Basin>(*entity)
            .map(|basin| as_meant(entities, *entity, basin))
    })?;

    Some(Filled {
        colour: basin.colour,
        clear: basin.clear,
        murky: basin.murky.max(CLOUDED_BY_AIR),
        ripples: RUFFLED,
        runs: Some(speed),
    })
}

impl Falls {
    pub fn follow(&mut self, entities: &Entities, world: &mut World) {
        let basins = entities.resource::<Basins>();
        let physics = entities.resource::<Physics>();
        let gravity = physics.weighs_down();
        let mut before = mem::take(&mut self.of);

        let seen = basins
            .streams()
            .filter(|((opening, _), _)| is_in_sight(entities, *opening));

        for (whose, ran) in seen {
            let Some(falling) = Falling::of(ran, lands_at(ran, physics), gravity) else {
                continue;
            };
            let laid = falling.as_laid();
            let speed = laid
                .speed
                .hypot(laid.weight * laid.seconds(laid.high()) * 0.5);
            let Some(look) = look_of(ran, entities, speed) else {
                continue;
            };

            let asked = Asked {
                steps: falling.steps(),
                is_a_rope: falling.is_a_rope,
                look,
            };
            let stands = Stands::of(ran, &falling, &laid);
            let is_as_asked = before.get(&whose).is_some_and(|fall| fall.asked == asked);

            let made = if is_as_asked {
                before.remove(&whose).and_then(|fall| fall.made)
            } else {
                made(&laid.laid(), &asked.look, world)
            };

            self.of.insert(
                whose,
                Fall {
                    asked,
                    made,
                    stands,
                },
            );
        }

        for (_, parcel) in before.into_values().filter_map(|fall| fall.made) {
            world.let_go(parcel);
        }
    }

    pub fn stood(&self) -> impl Iterator<Item = (Entity, Placing)> {
        self.of.iter().filter_map(|((whose, _), fall)| {
            let (mesh, _) = fall.made?;
            let placing = Placing {
                whose: u64::from(whose.index_u32()) << 32,
                mesh,
                turned: fall.stands.turned,
                at: fall.stands.at,
                pose: None,
                stillness: Stillness::Moves,
            };

            Some((*whose, placing))
        })
    }
}

#[cfg(test)]
mod tests;
