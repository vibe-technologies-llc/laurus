use std::{collections::BTreeSet, mem, sync::Arc};

use glam::{DVec3, Vec3};
use laurus_vk::Shared;

use crate::{
    bodies::{Bodies, Cast, Posing},
    boughs::{Boughs, Grown, Shines, Within},
    error::Result,
    eye::stood,
    glowing::Glowing,
    kindled::{Ember, Kindled, Kindles, kindled_from, strongest_of_each_cell},
    placings::{Edition, Placings},
    scene::{Lamp, Placing, Scene},
    shaders,
    world::{MeshId, Stock, World},
};

pub const NO_LIGHT: u32 = u32::MAX;
const A_LAMP: u32 = 1 << 31;
const HAS_A_PATTERN: u32 = 1 << 30;
const FARTHEST_FROM_WHAT_IT_IS_SAID_FROM: f64 = 512.0;
const GROWN_SO_MUCH_IT_IS_SPLIT_ANEW: f64 = 1.5;
const COSINE_OF_A_FACE_SEEN_ANYHOW: f32 = 0.5;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Who {
    standing: Vec<(u32, MeshId)>,
    lamps: u32,
}

pub struct Lights {
    who: Who,
    first_of: Vec<u32>,
    first_lamp: u32,
    count: u32,
    table: Shared,
    said_from: DVec3,
    shining: Vec<Shines>,
    boughs: Boughs,
    spans_when_split: f64,
    grown: Shared,
    shines_at_all: bool,
    of: Arc<[(u32, Glows)]>,
    kindled: Arc<[Kindled]>,
    kindles: Kindles,
}

struct Known {
    edition: Edition,
    stock: Stock,
    lamps: Vec<Lamp>,
    glowing: BTreeSet<u32>,
}

#[derive(Default)]
pub struct Lighting {
    known: Option<Known>,
    lights: Option<Lights>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glows {
    pub first_light: u32,
    pub boughs: u32,
    pub slot: u32,
    pub is_kindled: bool,
}

impl Glows {
    pub const NOT: Self = Self {
        first_light: NO_LIGHT,
        boughs: 0,
        slot: 0,
        is_kindled: false,
    };
}

#[derive(Clone)]
pub struct Lit {
    pub count: u32,
    pub first_lamp: u32,
    pub table: Shared,
    pub boughs: Shared,
    pub levels: u32,
    pub said_from: DVec3,
    pub of: Arc<[(u32, Glows)]>,
    pub kindled: Arc<[Kindled]>,
}

struct Shining<'a> {
    number: u32,
    placing: &'a Placing,
    cast: Cast,
    glowing: &'a Glowing,
}

struct Over {
    middle: Vec3,
    half: Vec3,
}

impl Shining<'_> {
    fn kindled(&self) -> Vec<Kindled> {
        let (over, area) = self.over_and_area();
        let columns = [Vec3::X, Vec3::Y, Vec3::Z]
            .map(|axis| self.placing.turned * (axis * over.half * self.cast.grid.half));
        let middle = self.placing.turned
            * (Vec3::from(self.cast.grid.centre) + over.middle * self.cast.grid.half);

        kindled_from(&Ember {
            source: self.number,
            middle: self.placing.at + middle.as_dvec3(),
            columns,
            area: area * self.grown(),
            nits: self.glowing.nits,
        })
    }

    fn over_and_area(&self) -> (Over, f32) {
        match &self.cast.glows {
            Some(glows) => (
                Over {
                    middle: self.cast.over.centre,
                    half: self.cast.over.half,
                },
                glows.area,
            ),

            None => {
                let [least, most] = self.glowing.over;

                (
                    Over {
                        middle: (least + most) * 0.5,
                        half: (most - least) * 0.5,
                    },
                    self.glowing.areas.at_rest,
                )
            }
        }
    }

    fn grown(&self) -> f32 {
        self.placing.turned.determinant().abs().powf(2.0 / 3.0)
    }

    fn seen_from(&self, from: DVec3) -> Shines {
        let rows = stood(self.placing, &self.cast.grid, from);
        let (over, area) = self.over_and_area();

        let centre =
            Vec3::from(rows.map(|row| Vec3::new(row[0], row[1], row[2]).dot(over.middle) + row[3]));
        let reach =
            Vec3::from(rows.map(|row| Vec3::new(row[0], row[1], row[2]).abs().dot(over.half)));

        Shines {
            least: centre - reach,
            most: centre + reach,
            power: self.glowing.nits * area * self.grown() * COSINE_OF_A_FACE_SEEN_ANYHOW,
            within: Within::AllWays,
            has_a_pattern: false,
        }
    }
}

fn lamp_seen_from(lamp: &Lamp, from: DVec3) -> Shines {
    let at = (lamp.at - from).as_vec3();
    let reach = Vec3::splat(lamp.radius.max(0.0));

    Shines {
        least: at - reach,
        most: at + reach,
        power: lamp.candela.max_element(),
        within: lamp
            .shines_within()
            .map_or(Within::AllWays, |angle| Within::Cone {
                axis: lamp.toward.normalize_or(Vec3::NEG_Y),
                angle,
            }),
        has_a_pattern: lamp.pattern.is_some(),
    }
}

impl Lights {
    fn of(who: Who, said_from: DVec3, world: &World, shining: Vec<Shines>) -> Result<Self> {
        let mut first_of = Vec::with_capacity(who.standing.len());
        let mut table = Vec::new();
        let mut count = 0;

        for (number, mesh) in &who.standing {
            let triangles = world.mesh(*mesh)?.count / 3;

            first_of.push(count);
            table.extend((0..triangles).flat_map(|triangle| {
                shaders::Light {
                    source: *number,
                    triangle,
                }
                .bytes()
            }));
            count += triangles;
        }

        let first_lamp = count;

        table.extend((0..who.lamps).flat_map(|lamp| {
            shaders::Light {
                source: lamp | A_LAMP,
                triangle: 0,
            }
            .bytes()
        }));
        count += who.lamps;

        if table.is_empty() {
            table.extend(shaders::Light::ZEROED.bytes());
        }

        let boughs = Boughs::over(&shining);
        let grown = grown(&boughs, &who, &shining);

        Ok(Self {
            first_of,
            first_lamp,
            count,
            table: Shared::of(&table),
            said_from,
            shining,
            boughs,
            spans_when_split: grown.spans,
            shines_at_all: grown.power > 0.0,
            grown: Shared::of(&grown.bytes),
            of: Arc::default(),
            kindled: Arc::default(),
            kindles: Kindles::Nothing,
            who,
        })
    }

    fn shine_now(&mut self, said_from: DVec3, shining: Vec<Shines>) {
        if self.said_from == said_from && self.shining == shining {
            return;
        }

        let mut grown_now = grown(&self.boughs, &self.who, &shining);

        if grown_now.spans > self.spans_when_split * GROWN_SO_MUCH_IT_IS_SPLIT_ANEW {
            self.boughs = Boughs::over(&shining);
            grown_now = grown(&self.boughs, &self.who, &shining);
            self.spans_when_split = grown_now.spans;
        }

        self.said_from = said_from;
        self.shining = shining;
        self.shines_at_all = grown_now.power > 0.0;
        self.grown = Shared::of(&grown_now.bytes);
    }
}

fn grown(boughs: &Boughs, who: &Who, shining: &[Shines]) -> Grown {
    let standing = who.standing.len();

    boughs.grown(shining, |item| {
        let of_a_pattern = if shining[item as usize].has_a_pattern {
            HAS_A_PATTERN
        } else {
            0
        };

        who.standing.get(item as usize).map_or_else(
            || (item - standing as u32) | A_LAMP | of_a_pattern,
            |(number, _)| *number,
        )
    })
}

impl Lights {
    fn kindles(&mut self, shining: &[Shining<'_>], kindles: Kindles) -> BTreeSet<u32> {
        let kindled: Vec<Kindled> = match kindles {
            Kindles::WhatGlows if self.shines_at_all => {
                strongest_of_each_cell(shining.iter().map(Shining::kindled))
            }

            Kindles::WhatGlows | Kindles::Nothing => Vec::new(),
        };

        self.kindles = kindles;

        if *self.kindled != *kindled {
            self.kindled = kindled.into();
        }

        self.kindled.iter().map(|kindled| kindled.source).collect()
    }

    fn shone_by(&mut self, shining: &[Shining<'_>], kindled: &BTreeSet<u32>) {
        let of: Vec<(u32, Glows)> = shining
            .iter()
            .zip(&self.first_of)
            .zip(self.boughs.slots())
            .map(|((shining, first_light), slot)| {
                let resting = || (shining.glowing.boughs.offset() / 4) as u32;
                let glows = Glows {
                    first_light: *first_light,
                    boughs: shining
                        .cast
                        .glows
                        .map_or_else(resting, |glows| glows.boughs),
                    slot: *slot,
                    is_kindled: kindled.contains(&shining.number),
                };

                (
                    shining.number,
                    if self.shines_at_all {
                        glows
                    } else {
                        Glows::NOT
                    },
                )
            })
            .collect();

        if *self.of != *of {
            self.of = of.into();
        }
    }

    fn lit(&self) -> Lit {
        Lit {
            count: if self.shines_at_all { self.count } else { 0 },
            first_lamp: self.first_lamp,
            table: self.table.clone(),
            boughs: self.grown.clone(),
            levels: self.boughs.levels(),
            said_from: self.said_from,
            of: Arc::clone(&self.of),
            kindled: Arc::clone(&self.kindled),
        }
    }
}

fn glows(world: &World, placings: &Placings, slot: u32) -> Result<bool> {
    placings.get(slot).map_or(Ok(false), |placing| {
        Ok(world.mesh(placing.mesh)?.glowing.is_some())
    })
}

impl Known {
    fn of(scene: &Scene<'_>, world: &World) -> Result<Self> {
        let mut glowing = BTreeSet::new();

        for (slot, _) in scene.placings.all() {
            if glows(world, scene.placings, slot)? {
                glowing.insert(slot);
            }
        }

        Ok(Self {
            edition: scene.placings.edition(),
            stock: world.stock(),
            lamps: scene.lamps.to_vec(),
            glowing,
        })
    }

    fn follows(&mut self, scene: &Scene<'_>, world: &World, posing: &Posing) -> Result<bool> {
        let stock = world.stock();
        let Some(changed) = scene
            .placings
            .changed_since(&self.edition)
            .filter(|_| self.stock.is_of_the_same_world(&stock))
        else {
            *self = Self::of(scene, world)?;

            return Ok(true);
        };

        let mut is_lit_otherwise = self.stock != stock || self.lamps != scene.lamps;

        for slot in changed {
            let glowed = self.glowing.contains(&slot);
            let glows = glows(world, scene.placings, slot)?;

            if glows {
                self.glowing.insert(slot);
            } else {
                self.glowing.remove(&slot);
            }

            is_lit_otherwise |= glows || glowed;
        }

        is_lit_otherwise |= posing
            .bent_anew
            .iter()
            .any(|slot| self.glowing.contains(slot));

        self.edition = scene.placings.edition();
        self.stock = stock;
        self.lamps.clear();
        self.lamps.extend(scene.lamps);

        Ok(is_lit_otherwise)
    }
}

impl Lighting {
    pub fn lit(
        &mut self,
        scene: &Scene<'_>,
        world: &World,
        (bodies, posing): (&Bodies, &Posing),
        (from, kindles): (DVec3, Kindles),
    ) -> Result<(Lit, bool)> {
        let Self { known, lights } = self;

        let mut held = mem::take(lights);

        let (known, is_lit_otherwise) = match known {
            Some(known) => {
                let is_lit_otherwise = known.follows(scene, world, posing)?;

                (known, is_lit_otherwise)
            }

            None => (known.insert(Known::of(scene, world)?), true),
        };
        let said_from = held
            .as_ref()
            .map(|held| held.said_from)
            .filter(|said_from| said_from.distance(from) < FARTHEST_FROM_WHAT_IT_IS_SAID_FROM)
            .unwrap_or(from);

        if let Some(held) = held.take_if(|held| {
            !is_lit_otherwise && held.said_from == said_from && held.kindles == kindles
        }) {
            return Ok((lights.insert(held).lit(), true));
        }

        let mut shining = Vec::with_capacity(known.glowing.len());

        for (number, placing) in known
            .glowing
            .iter()
            .filter_map(|slot| Some((*slot, scene.placings.get(*slot)?)))
        {
            let mesh = world.mesh(placing.mesh)?;

            if let Some(glowing) = &mesh.glowing {
                shining.push(Shining {
                    number,
                    placing,
                    cast: bodies.cast(world, placing, posing)?,
                    glowing,
                });
            }
        }

        let who = Who {
            standing: shining
                .iter()
                .map(|shining| (shining.number, shining.placing.mesh))
                .collect(),
            lamps: scene.lamps.len() as u32,
        };
        let seen: Vec<Shines> = shining
            .iter()
            .map(|shining| shining.seen_from(said_from))
            .chain(
                scene
                    .lamps
                    .iter()
                    .map(|lamp| lamp_seen_from(lamp, said_from)),
            )
            .collect();

        let are_the_same = held.as_ref().is_some_and(|held| held.who == who);
        let held = lights.insert(match held {
            Some(mut held) if are_the_same => {
                held.shine_now(said_from, seen);

                held
            }

            _ => Lights::of(who, said_from, world, seen)?,
        });

        let kindled = held.kindles(&shining, kindles);

        held.shone_by(&shining, &kindled);

        Ok((held.lit(), are_the_same))
    }
}
