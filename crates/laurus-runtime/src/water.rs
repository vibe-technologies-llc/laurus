mod falling;

use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_core::{
    Besides, Corner, Grid,
    sea::{
        Sea, SeaNow,
        coast::Coast,
        shore::{Shoals, Shore},
        surf::{Ashore, Over},
    },
};
use laurus_physics::{Basin, Basins, Room, Shores, Stirs};
use laurus_render::{
    ColoursIn, Finish, Fog, Inside, Material, MeshId, Parcel, ParcelId, Placing, Pose, Shape,
    Stillness, Stir, Stirred, Stirring, Swell, Textured, World,
};
use laurus_scene::{Clock, Standing, Tide, Water, wind_that_blows};

use self::falling::Falls;
use crate::{
    error::{Error, Result},
    game::STEP,
    regions::Afar,
    stage::LOST_WHERE_NOTHING_IS_MADE_OUT,
};

const INDEX_OF_WATER: f32 = 1.333;
const SEEN_SO_MANY_TIMES_AS_FAR: f32 = 4.0;
const THROWN_FORWARD: f32 = 0.7;
const SHARE_OF_GREY_IN_THE_MURK: f32 = 0.25;
const ENDS_AT_ITS_FACE: f32 = 0.01;
const LEAST_UPRIGHT: f32 = 0.9999;
const STIRS_ARE_SEEN_WITHIN: f64 = 48.0;
const LEAST_RUFFLED: f32 = 1e-4;
const TWO_TRIANGLES: [u32; 6] = [0, 1, 2, 0, 2, 3];

#[derive(Clone, Debug)]
enum Sounded {
    Shore(Arc<Shore>),
    Coast(Arc<Coast>),
}

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    water: Water,
    scale: f32,
    shore: Option<Sounded>,
    is_of_a_room: bool,
}

struct Made {
    still: MeshId,
    swelling: Option<MeshId>,
    parcel: ParcelId,
}

struct Sheet {
    asked: Asked,
    made: Option<Made>,
}

pub struct Beneath {
    sea: Option<(SeaNow, f64, Option<Sounded>)>,
    from_the_sheet: Mat3,
    at: DVec3,
    half: Vec3,
    bottom: f64,
    murk: Fog,
}

struct Wet {
    room: Room,
    standing: Standing,
    beneath: Option<Beneath>,
}

#[derive(Default)]
pub struct Waters {
    sheets: BTreeMap<Entity, Sheet>,
    of_rooms: BTreeMap<Entity, Sheet>,
    rooms: BTreeMap<Entity, Wet>,
    falls: Falls,
    sea: Option<SeaNow>,
    stirred: Vec<Stirred>,
    share_of_a_step: f32,
}

impl PartialEq for Sounded {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Shore(one), Self::Shore(other)) => Arc::ptr_eq(one, other),
            (Self::Coast(one), Self::Coast(other)) => Arc::ptr_eq(one, other),
            _ => false,
        }
    }
}

impl Sounded {
    fn of(water: Entity, shores: &Shores) -> Option<Self> {
        let coast = || shores.coast_of(water).cloned().map(Self::Coast);

        shores.of(water).cloned().map(Self::Shore).or_else(coast)
    }

    fn shoals(&self) -> &dyn Shoals {
        match self {
            Self::Shore(shore) => &**shore,
            Self::Coast(coast) => &**coast,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filled {
    pub colour: [f32; 3],
    pub clear: f32,
    pub murky: f32,
    pub ripples: f32,
    pub runs: Option<f32>,
}

impl Filled {
    pub fn murk(&self, level: f64) -> Fog {
        let colour = Vec3::from(self.colour);

        Fog {
            lost_a_metre: LOST_WHERE_NOTHING_IS_MADE_OUT / (self.clear * SEEN_SO_MANY_TIMES_AS_FAR),
            reflects: colour.lerp(
                Vec3::splat(colour.element_sum() / 3.0),
                SHARE_OF_GREY_IN_THE_MURK,
            ),
            forward: THROWN_FORWARD,
            level,
            thins_over: ENDS_AT_ITS_FACE,
        }
    }
}

const fn filled(water: &Water) -> Filled {
    Filled {
        colour: water.colour,
        clear: water.clear,
        murky: water.murky,
        ripples: water.ripples,
        runs: None,
    }
}

fn lies_in(basin: &Basin, room: &Room) -> Water {
    let [wide, _, long] = (room.half() * 2.0).as_vec3().to_array();

    Water {
        wide,
        long,
        colour: basin.colour,
        clear: basin.clear,
        murky: basin.murky,
        ripples: basin.ripples,
    }
}

pub fn dressed(filled: &Filled) -> Material {
    let [red, green, blue] = filled.colour;

    Material {
        colour: Textured {
            factor: [red, green, blue, 1.0],
            texture: None,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.0,
            texture: None,
        },
        transmission: 1.0 - filled.murky,
        index: INDEX_OF_WATER,
        inside: Inside::Filled {
            left: Vec3::from(filled.colour),
            after_metres: filled.clear,
        },
        waves: filled.ripples,
        runs: filled.runs,
        colours_in: ColoursIn::Bt709,
        ..Material::default()
    }
}

fn half_of(water: &Water) -> Vec3 {
    Vec3::new(water.wide, 0.0, water.long) * 0.5
}

fn sheet(
    Asked {
        water,
        scale,
        shore,
        is_of_a_room,
    }: &Asked,
    world: &World,
) -> laurus_render::Result<(MeshId, Option<MeshId>, Parcel)> {
    let half = half_of(water);
    let grid = Grid {
        centre: [0.0; 3],
        half: half.max_element(),
    };

    let corners: Vec<u8> = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]]
        .into_iter()
        .flat_map(|[x, z]| {
            let position = half * Vec3::new(x, 0.0, z);

            grid.packed(&Corner {
                position: position.to_array(),
                normal: Vec3::Y.to_array(),
                tangent: [1.0, 0.0, 0.0, 1.0],
                at: [position.x * scale, position.z * scale],
            })
        })
        .collect();
    let mut loader = world.loader();
    let mut filled = filled(water);

    if *is_of_a_room {
        filled.ripples = filled.ripples.max(LEAST_RUFFLED);
    }

    let material = match shore {
        Some(Sounded::Shore(shore)) => loader.water_ashore(&dressed(&filled), shore)?,
        Some(Sounded::Coast(coast)) => loader.water_along(&dressed(&filled), coast)?,
        None => loader.material(&dressed(&filled))?,
    };
    let still = loader.mesh(&Shape {
        grid,
        corners: &corners,
        indices: &TWO_TRIANGLES,
        material,
        holds: &[],
        besides: Besides::NOTHING,
        morphs: &[],
    })?;

    let swelling = (filled.ripples > 0.0)
        .then(|| loader.sheet_of_water(flat(half * *scale), material))
        .transpose()?;

    Ok((still, swelling, loader.parcel()?))
}

const fn flat(of: Vec3) -> Vec2 {
    Vec2::new(of.x, of.z)
}

fn sea_in(entities: &mut Entities) -> Option<SeaNow> {
    let shown = entities.resource::<Tide>().shown;
    let wind = wind_that_blows(entities)?;

    Some(Sea::raised_by(Vec2::from(wind.blows()), wind.speed).at(shown))
        .filter(|sea| !sea.is_calm())
}

fn stirs_in(entities: &Entities) -> Vec<Stirred> {
    let stirs = entities.resource::<Stirs>();

    if stirs.lies_still() {
        return Vec::new();
    }

    stirs
        .past()
        .map(|stirred| Stirred {
            step: stirred.step,
            stirs: stirred
                .stirs
                .iter()
                .map(|stir| Stir {
                    whose: stir.whose,
                    at: DVec2::new(stir.at.x, stir.at.z),
                    right: stir.right,
                    half: stir.half,
                    carried: stir.carried,
                    draught: stir.draught,
                    churn: stir.churn,
                    is_round: stir.is_round,
                })
                .collect(),
        })
        .collect()
}

fn are_laid(
    sheets: &mut BTreeMap<Entity, Sheet>,
    asked: BTreeMap<Entity, Asked>,
    world: &mut World,
) {
    for (_, gone) in sheets.extract_if(.., |entity, sheet| asked.get(entity) != Some(&sheet.asked))
    {
        gone.goes(world);
    }

    for (entity, asked) in asked {
        sheets
            .entry(entity)
            .or_insert_with(|| Sheet::of(asked, world));
    }
}

impl Waters {
    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        self.sea = sea_in(entities);
        self.stirred = stirs_in(entities);
        self.share_of_a_step = entities.resource::<Clock>().share_of_a_step;

        let mut waters = entities.query_filtered::<(Entity, &Water, &Standing), Without<Afar>>();
        let shores = entities.resource::<Shores>();

        let asked: BTreeMap<Entity, Asked> = waters
            .iter(entities)
            .map(|(entity, water, standing)| {
                (
                    entity,
                    Asked {
                        water: water.clone(),
                        scale: standing.scale(),
                        shore: Sounded::of(entity, shores),
                        is_of_a_room: false,
                    },
                )
            })
            .collect();

        are_laid(&mut self.sheets, asked, world);
        self.follow_the_rooms(entities, world);
        self.falls.follow(entities, world);
    }

    fn follow_the_rooms(&mut self, entities: &mut Entities, world: &mut World) {
        let mut parts = entities.query_filtered::<&Basin, Without<Afar>>();

        let of_the_part = |(entity, room): (Entity, &Room)| {
            let water = lies_in(parts.get(entities, entity).ok()?, room);

            Some((entity, (water, room.clone())))
        };
        let rooms: BTreeMap<Entity, (Water, Room)> = entities
            .resource::<Basins>()
            .all()
            .filter_map(of_the_part)
            .collect();
        let asked = rooms
            .iter()
            .map(|(entity, (water, _))| {
                (
                    *entity,
                    Asked {
                        water: water.clone(),
                        scale: 1.0,
                        shore: None,
                        is_of_a_room: true,
                    },
                )
            })
            .collect();

        are_laid(&mut self.of_rooms, asked, world);
        self.rooms = rooms
            .into_iter()
            .map(|(entity, (_, room))| {
                let standing = room.standing(self.share_of_a_step);
                let beneath = self
                    .of_rooms
                    .get(&entity)
                    .filter(|_| !room.is_dry())
                    .map(|sheet| self.beneath_it(&sheet.asked, &standing, room.bottom()));

                let wet = Wet {
                    room,
                    standing,
                    beneath,
                };

                (entity, wet)
            })
            .collect();
    }

    pub fn stood_in_rooms(&self) -> BTreeMap<Entity, Vec<Placing>> {
        let sheets = self.rooms.iter().filter_map(|(entity, wet)| {
            let sheet = self
                .of_rooms
                .get(entity)
                .filter(|_| wet.beneath.is_some())?;

            Some((*entity, self.placed(*entity, sheet, &wet.standing)?))
        });
        let mut stood: BTreeMap<Entity, Vec<Placing>> = BTreeMap::new();

        for (entity, placing) in sheets.chain(self.falls.stood()) {
            stood.entry(entity).or_default().push(placing);
        }

        stood
    }

    pub fn murk_of_a_room_seen_from(&self, eye: DVec3) -> Option<Fog> {
        self.rooms
            .values()
            .filter_map(|wet| wet.beneath.as_ref()?.murk_seen_from(eye))
            .max_by(|one, other| one.level.total_cmp(&other.level))
    }

    pub fn is_kept_dry(&self, eye: DVec3) -> bool {
        self.rooms.values().any(|wet| wet.room.keeps_dry(eye))
    }

    pub fn reach_of(&self, entity: Entity) -> Option<[Vec3; 2]> {
        let half = half_of(&self.sheets.get(&entity)?.asked.water);

        Some([-half, half])
    }

    pub fn stirring_near(&self, eye: DVec3) -> Option<Stirring<'_>> {
        let eye = DVec2::new(eye.x, eye.z);
        let is_near = |stir: &Stir| stir.at.distance(eye) < STIRS_ARE_SEEN_WITHIN;
        let is_seen = self
            .stirred
            .iter()
            .any(|stirred| stirred.stirs.iter().any(is_near));

        is_seen.then(|| Stirring {
            past: &self.stirred,
            seconds_a_step: STEP.as_secs_f64(),
            share_of_a_step: self.share_of_a_step,
        })
    }

    pub fn beneath(&self, entity: Entity, standing: &Standing) -> Option<Beneath> {
        let asked = &self.sheets.get(&entity)?.asked;

        Some(self.beneath_it(asked, standing, f64::NEG_INFINITY))
    }

    fn beneath_it(
        &self,
        Asked { water, shore, .. }: &Asked,
        standing: &Standing,
        bottom: f64,
    ) -> Beneath {
        let sea = self
            .sea
            .clone()
            .filter(|_| water.ripples > 0.0)
            .map(|sea| (sea, f64::from(water.ripples), shore.clone()));

        Beneath {
            sea,
            from_the_sheet: standing.turned.inverse(),
            at: standing.at,
            half: half_of(water),
            bottom,
            murk: filled(water).murk(standing.at.y),
        }
    }

    pub fn stood(&self, entity: Entity, standing: &Standing) -> Option<Placing> {
        self.placed(entity, self.sheets.get(&entity)?, standing)
    }

    fn placed(
        &self,
        entity: Entity,
        Sheet { asked, made }: &Sheet,
        standing: &Standing,
    ) -> Option<Placing> {
        let made = made.as_ref()?;
        let still = Placing {
            whose: u64::from(entity.index_u32()) << 32,
            mesh: made.still,
            turned: standing.turned,
            at: standing.at,
            pose: None,
            stillness: Stillness::Moves,
        };
        let is_level = standing.toward(Vec3::Y).y > LEAST_UPRIGHT;

        Some(match made.swelling {
            Some(mesh) if (self.sea.is_some() || !self.stirred.is_empty()) && is_level => Placing {
                mesh,
                turned: standing.turned * asked.scale.recip(),
                pose: Some(Pose::swelling(Swell {
                    half: flat(half_of(&asked.water) * asked.scale),
                    strength: asked.water.ripples,
                })),
                ..still
            },
            _ => still,
        })
    }
}

impl Beneath {
    fn risen_at(&self, eye: DVec3) -> f64 {
        self.sea.as_ref().map_or(0.0, |(sea, strength, sounded)| {
            let over = Over {
                strength: *strength,
                ashore: sounded.as_ref().map(|sounded| Ashore {
                    shore: sounded.shoals(),
                    middle: DVec2::new(self.at.x, self.at.z),
                }),
            };

            sea.lifted(DVec2::new(eye.x, eye.z), 0.0, &over).height
        })
    }

    pub fn murk_seen_from(&self, eye: DVec3) -> Option<Fog> {
        let risen = self.risen_at(eye);

        self.holds(eye, risen).then_some(Fog {
            level: self.murk.level + risen,
            ..self.murk
        })
    }

    fn holds(&self, eye: DVec3, risen: f64) -> bool {
        let within = self.from_the_sheet * (eye - self.at).as_vec3();

        f64::from(within.y) < risen
            && eye.y >= self.bottom
            && within.x.abs() <= self.half.x
            && within.z.abs() <= self.half.z
    }
}

impl Sheet {
    fn of(asked: Asked, world: &mut World) -> Self {
        let made = made(&asked, world)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    "a sheet of water is left out"
                );
            })
            .ok();

        Self { asked, made }
    }

    fn goes(self, world: &mut World) {
        if let Some(made) = self.made {
            world.let_go(made.parcel);
        }
    }
}

fn made(asked: &Asked, world: &mut World) -> Result<Made> {
    let rendering = |source| Error::Render { source };

    let (still, swelling, parcel) = sheet(asked, world).map_err(rendering)?;
    let parcel = world.take_in(parcel).map_err(rendering)?;

    Ok(Made {
        still,
        swelling,
        parcel,
    })
}
