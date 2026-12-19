use glam::{DVec3, Vec3};
use laurus_vk::Shared;

use crate::{
    bodies::Cast,
    boughs::{Boughs, Grown, Shines, Within},
    error::Result,
    eye::stood,
    scene::{Lamp, Placing, Scene},
    shaders,
    world::{Glowing, Mesh, MeshId, World},
};

pub const NO_LIGHT: u32 = u32::MAX;
const A_LAMP: u32 = 1 << 31;
const IS_BENT: u32 = 1 << 31;
const FARTHEST_FROM_WHAT_IT_IS_SAID_FROM: f64 = 512.0;
const GROWN_SO_MUCH_IT_IS_SPLIT_ANEW: f64 = 1.5;
const COSINE_OF_A_FACE_SEEN_ANYHOW: f32 = 0.5;
const WHOLE_BOX: [Vec3; 2] = [Vec3::NEG_ONE, Vec3::ONE];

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glows {
    pub first_light: u32,
    pub boughs: u32,
    pub slot: u32,
}

impl Glows {
    pub const NOT: Self = Self {
        first_light: NO_LIGHT,
        boughs: 0,
        slot: 0,
    };
}

pub struct Lit {
    pub count: u32,
    pub first_lamp: u32,
    pub table: Shared,
    pub boughs: Shared,
    pub levels: u32,
    pub said_from: DVec3,
    pub of: Vec<(u32, Glows)>,
}

struct Shining<'a> {
    number: u32,
    placing: &'a Placing,
    cast: &'a Cast,
    mesh: &'a Mesh,
    glowing: &'a Glowing,
}

impl Shining<'_> {
    fn is_bent(&self) -> bool {
        self.cast.corners as u64 * 4 != self.mesh.corners.offset()
    }

    fn seen_from(&self, from: DVec3) -> Shines {
        let rows = stood(self.placing, &self.cast.grid, from);
        let [least, most] = if self.is_bent() {
            WHOLE_BOX
        } else {
            self.glowing.over
        };

        let (middle, half) = ((least + most) * 0.5, (most - least) * 0.5);
        let centre =
            Vec3::from(rows.map(|row| Vec3::new(row[0], row[1], row[2]).dot(middle) + row[3]));
        let reach = Vec3::from(rows.map(|row| Vec3::new(row[0], row[1], row[2]).abs().dot(half)));
        let grown = self.placing.turned.determinant().abs().powf(2.0 / 3.0);

        Shines {
            least: centre - reach,
            most: centre + reach,
            power: self.glowing.nits * self.glowing.area * grown * COSINE_OF_A_FACE_SEEN_ANYHOW,
            within: Within::AllWays,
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
        within: lamp.cone.map_or(Within::AllWays, |cone| Within::Cone {
            axis: lamp.toward.normalize_or(Vec3::NEG_Y),
            angle: cone.outer,
        }),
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
        who.standing
            .get(item as usize)
            .map_or_else(|| (item - standing as u32) | A_LAMP, |(number, _)| *number)
    })
}

pub fn lit(
    held: &mut Option<Lights>,
    scene: &Scene<'_>,
    casts: &[Cast],
    world: &World,
    from: DVec3,
) -> Result<(Lit, bool)> {
    let mut shining = Vec::new();

    for ((number, placing), cast) in (0..).zip(scene.placings).zip(casts) {
        let mesh = world.mesh(placing.mesh)?;

        if let Some(glowing) = &mesh.glowing {
            shining.push(Shining {
                number,
                placing,
                cast,
                mesh,
                glowing,
            });
        }
    }

    let said_from = held
        .as_ref()
        .map(|held| held.said_from)
        .filter(|said_from| said_from.distance(from) < FARTHEST_FROM_WHAT_IT_IS_SAID_FROM)
        .unwrap_or(from);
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
    let lights = match held.take() {
        Some(mut lights) if are_the_same => {
            lights.shine_now(said_from, seen);

            lights
        }

        _ => Lights::of(who, said_from, world, seen)?,
    };
    let lights = held.insert(lights);

    let of = shining
        .iter()
        .zip(&lights.first_of)
        .zip(lights.boughs.slots())
        .map(|((shining, first_light), slot)| {
            let boughs = (shining.glowing.boughs.offset() / 4) as u32;
            let glows = Glows {
                first_light: *first_light,
                boughs: if shining.is_bent() {
                    boughs | IS_BENT
                } else {
                    boughs
                },
                slot: *slot,
            };

            (
                shining.number,
                if lights.shines_at_all {
                    glows
                } else {
                    Glows::NOT
                },
            )
        })
        .collect();

    Ok((
        Lit {
            count: if lights.shines_at_all {
                lights.count
            } else {
                0
            },
            first_lamp: lights.first_lamp,
            table: lights.table.clone(),
            boughs: lights.grown.clone(),
            levels: lights.boughs.levels(),
            said_from,
            of,
        },
        are_the_same,
    ))
}
