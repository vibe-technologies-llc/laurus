use std::collections::BTreeMap;

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use glam::{DVec3, Mat3, Vec3};
use laurus_core::{Besides, Corner, Grid};
use laurus_render::{
    ColoursIn, Finish, Fog, Inside, Material, MeshId, Parcel, ParcelId, Placing, Shape, Stillness,
    Textured, World,
};
use laurus_scene::{Standing, Water};

use crate::{
    error::{Error, Result},
    regions::Afar,
    stage::LOST_WHERE_NOTHING_IS_MADE_OUT,
};

const INDEX_OF_WATER: f32 = 1.333;
const SEEN_SO_MANY_TIMES_AS_FAR: f32 = 4.0;
const THROWN_FORWARD: f32 = 0.7;
const SHARE_OF_GREY_IN_THE_MURK: f32 = 0.25;
const ENDS_AT_ITS_FACE: f32 = 0.01;
const TWO_TRIANGLES: [u32; 6] = [0, 1, 2, 0, 2, 3];

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    water: Water,
    scale: f32,
}

struct Sheet {
    asked: Asked,
    made: Option<(MeshId, ParcelId)>,
}

pub struct Beneath {
    from_the_sheet: Mat3,
    at: DVec3,
    half: Vec3,
    pub murk: Fog,
}

#[derive(Default)]
pub struct Waters {
    sheets: BTreeMap<Entity, Sheet>,
}

fn dressed(water: &Water) -> Material {
    Material {
        colour: Textured {
            factor: [water.colour[0], water.colour[1], water.colour[2], 1.0],
            texture: None,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.0,
            texture: None,
        },
        transmission: 1.0 - water.murky,
        index: INDEX_OF_WATER,
        inside: Inside::Filled {
            left: Vec3::from(water.colour),
            after_metres: water.clear,
        },
        waves: water.ripples,
        colours_in: ColoursIn::Bt709,
        ..Material::default()
    }
}

fn half_of(water: &Water) -> Vec3 {
    Vec3::new(water.wide, 0.0, water.long) * 0.5
}

fn sheet(Asked { water, scale }: &Asked, world: &World) -> laurus_render::Result<(MeshId, Parcel)> {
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

    let material = loader.material(&dressed(water))?;
    let mesh = loader.mesh(&Shape {
        grid,
        corners: &corners,
        indices: &TWO_TRIANGLES,
        material,
        holds: &[],
        besides: Besides::NOTHING,
        morphs: &[],
    })?;

    Ok((mesh, loader.parcel()?))
}

impl Waters {
    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        let mut waters = entities.query_filtered::<(Entity, &Water, &Standing), Without<Afar>>();

        let asked: BTreeMap<Entity, Asked> = waters
            .iter(entities)
            .map(|(entity, water, standing)| {
                (
                    entity,
                    Asked {
                        water: water.clone(),
                        scale: standing.scale(),
                    },
                )
            })
            .collect();

        for (_, gone) in self
            .sheets
            .extract_if(.., |entity, sheet| asked.get(entity) != Some(&sheet.asked))
        {
            gone.goes(world);
        }

        for (entity, asked) in asked {
            self.sheets
                .entry(entity)
                .or_insert_with(|| Sheet::of(asked, world));
        }
    }

    pub fn reach_of(&self, entity: Entity) -> Option<[Vec3; 2]> {
        let half = half_of(&self.sheets.get(&entity)?.asked.water);

        Some([-half, half])
    }

    pub fn beneath(&self, entity: Entity, standing: &Standing) -> Option<Beneath> {
        let water = &self.sheets.get(&entity)?.asked.water;
        let colour = Vec3::from(water.colour);

        Some(Beneath {
            from_the_sheet: standing.turned.inverse(),
            at: standing.at,
            half: half_of(water),
            murk: Fog {
                lost_a_metre: LOST_WHERE_NOTHING_IS_MADE_OUT
                    / (water.clear * SEEN_SO_MANY_TIMES_AS_FAR),
                reflects: colour.lerp(
                    Vec3::splat(colour.element_sum() / 3.0),
                    SHARE_OF_GREY_IN_THE_MURK,
                ),
                forward: THROWN_FORWARD,
                level: standing.at.y,
                thins_over: ENDS_AT_ITS_FACE,
            },
        })
    }

    pub fn stood(&self, entity: Entity, standing: &Standing) -> Option<Placing> {
        let (mesh, _) = self.sheets.get(&entity)?.made?;

        Some(Placing {
            whose: u64::from(entity.index_u32()) << 32,
            mesh,
            turned: standing.turned,
            at: standing.at,
            pose: None,
            stillness: Stillness::Moves,
        })
    }
}

impl Beneath {
    pub fn holds(&self, eye: DVec3) -> bool {
        let within = self.from_the_sheet * (eye - self.at).as_vec3();

        within.y < 0.0 && within.x.abs() <= self.half.x && within.z.abs() <= self.half.z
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
        if let Some((_, parcel)) = self.made {
            world.let_go(parcel);
        }
    }
}

fn made(asked: &Asked, world: &mut World) -> Result<(MeshId, ParcelId)> {
    let rendering = |source| Error::Render { source };

    let (mesh, parcel) = sheet(asked, world).map_err(rendering)?;
    let parcel = world.take_in(parcel).map_err(rendering)?;

    Ok((mesh, parcel))
}
