#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{entity::Entity, world::World as Entities};
use glam::{Mat3, Vec2, Vec3};
use laurus_core::{Besides, Corner, Grid};
use laurus_render::{
    ColoursIn, Finish, Loader, Material, MeshId, ParcelId, Placing, Shape, Stillness, Textured,
    World,
};
use laurus_scene::{Cut, DISC, FlatShape, RECTANGLE, Standing};

use crate::{
    breaking::flat::{Asunder, DrawnPiece, FlatCuttings, FlatPieces, ShapeCut},
    meanings::as_meant,
    parallax::Layers,
    sprites::{FollowedAsItBreaks, PLACED_BEYOND_THE_EDGES, Wearers, layered, whose},
};

const ONE_METRE_ACROSS: f32 = 1.0;
const CHUNK_OF_A_SHAPE: u32 = u32::MAX;
const ACROSS: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Form {
    AnySize { is_a_disc: bool },
    Cut { asked: String, metres: [u32; 4] },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Look {
    form: Form,
    points: String,
    colour: [u32; 3],
    nits: u32,
    breaks: Option<ShapeCut>,
}

#[derive(Default)]
pub struct Shapes {
    looks: BTreeMap<Look, Option<Worn>>,
    followed: Option<FollowedAsItBreaks<FlatShape>>,
    wearers: Wearers<Look>,
    changes: u64,
}

struct Worn {
    whole: MeshId,
    pieces: Vec<Option<DrawnPiece>>,
    parcel: ParcelId,
}

fn takes_any_size(shape: &FlatShape) -> bool {
    shape.form == DISC || (shape.form == RECTANGLE && shape.round <= 0.0)
}

fn size_of(shape: &FlatShape) -> Vec2 {
    if takes_any_size(shape) {
        Vec2::new(shape.wide, shape.high)
    } else {
        Vec2::ONE
    }
}

impl Look {
    fn of(shape: &FlatShape, asunder: Option<Asunder>) -> Self {
        let form = if takes_any_size(shape) {
            Form::AnySize {
                is_a_disc: shape.form == DISC,
            }
        } else {
            Form::Cut {
                asked: shape.form.clone(),
                metres: [shape.wide, shape.high, shape.width, shape.round].map(f32::to_bits),
            }
        };

        let points = if shape.is_drawn_by_corners() {
            shape.points.clone()
        } else {
            String::new()
        };

        Self {
            form,
            points,
            colour: shape.colour.map(f32::to_bits),
            nits: shape.nits.to_bits(),
            breaks: asunder.map(|asunder| ShapeCut::of(shape, asunder.parting())),
        }
    }

    fn cut(&self) -> laurus_scene::Result<Cut> {
        let drawn = match &self.form {
            Form::AnySize { is_a_disc } => FlatShape {
                form: if *is_a_disc { DISC } else { RECTANGLE }.to_owned(),
                wide: ONE_METRE_ACROSS,
                high: ONE_METRE_ACROSS,
                ..FlatShape::default()
            },

            Form::Cut { asked, metres } => {
                let [wide, high, width, round] = metres.map(f32::from_bits);

                FlatShape {
                    form: asked.clone(),
                    wide,
                    high,
                    points: self.points.clone(),
                    width,
                    round,
                    ..FlatShape::default()
                }
            }
        };

        drawn.cut()
    }

    fn material(&self) -> Material {
        let colour = Vec3::from(self.colour.map(f32::from_bits));

        Material {
            colour: Textured {
                factor: colour.extend(1.0).to_array(),
                texture: None,
            },
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness: 1.0,
                texture: None,
            },
            nits: Textured {
                factor: colour * f32::from_bits(self.nits),
                texture: None,
            },
            colours_in: ColoursIn::Bt709,
            ..Material::default()
        }
    }

    fn loaded(
        &self,
        cut: &Cut,
        pieces: Option<&FlatPieces>,
        mut loader: Loader,
    ) -> laurus_render::Result<Option<Made>> {
        let positions = || cut.points.iter().map(|point| [point.x, point.y, 0.0]);

        let Some(grid) = Grid::around(positions()).filter(|_| !cut.triangles.is_empty()) else {
            return Ok(None);
        };
        let corners: Vec<u8> = positions()
            .flat_map(|position| {
                grid.packed(&Corner {
                    position,
                    normal: Vec3::Z.to_array(),
                    tangent: ACROSS,
                    at: [position[0], position[1]],
                })
            })
            .collect();

        let material = loader.material(&self.material())?;
        let whole = loader.mesh(&Shape {
            grid,
            corners: &corners,
            indices: cut.triangles.as_flattened(),
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })?;

        let pieces = pieces
            .map(|pieces| pieces.drawn(&mut loader, material, |at| (ACROSS, at.to_array())))
            .transpose()?
            .unwrap_or_default();

        Ok(Some(Made {
            whole,
            pieces,
            loader,
        }))
    }
}

struct Made {
    whole: MeshId,
    pieces: Vec<Option<DrawnPiece>>,
    loader: Loader,
}

impl Shapes {
    pub const fn changes(&self) -> u64 {
        self.changes
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        let mut followed = self
            .followed
            .take()
            .filter(|followed| followed.is_of(entities))
            .unwrap_or_else(|| {
                self.wearers = Wearers::default();

                FollowedAsItBreaks::new(entities)
            });

        let turned = followed.follow(entities);

        self.followed = Some(followed);

        for entity in turned.gone {
            self.wearers.is_worn(entity, None);
        }

        for entity in turned.changed {
            let look = entities.get::<FlatShape>(entity).map(|shape| {
                Look::of(
                    &as_meant(entities, entity, shape),
                    Asunder::of(entities, entity),
                )
            });

            self.wearers.is_worn(entity, look);
        }

        let wearers = &self.wearers;
        let mut lets_go_of_a_cut = false;

        for (look, gone) in self.looks.extract_if(.., |look, _| !wearers.wears(look)) {
            if let Some(worn) = gone {
                world.let_go(worn.parcel);
            }

            lets_go_of_a_cut |= look.breaks.is_some();
            self.changes += 1;
        }

        if lets_go_of_a_cut {
            let worn: BTreeSet<&ShapeCut> = wearers
                .looks()
                .filter_map(|look| look.breaks.as_ref())
                .collect();

            entities
                .resource_mut::<FlatCuttings>()
                .lets_go_of_shapes_but(|cut| worn.contains(cut));
        }

        let needed: Vec<Look> = self
            .wearers
            .looks()
            .filter(|look| !self.looks.contains_key(look))
            .cloned()
            .collect();

        if !needed.is_empty() {
            self.brings(needed, &mut entities.resource_mut::<FlatCuttings>(), world);
        }
    }

    fn brings(&mut self, needed: Vec<Look>, cuttings: &mut FlatCuttings, world: &mut World) {
        let mut drawn = Vec::new();
        let mut loaders = Vec::new();

        for look in needed {
            let pieces = look
                .breaks
                .as_ref()
                .and_then(|cut| cuttings.of_a_shape(cut));

            match look.cut() {
                Ok(cut) => match look.loaded(&cut, pieces.as_deref(), world.loader()) {
                    Ok(Some(Made {
                        whole,
                        pieces,
                        loader,
                    })) => {
                        drawn.push((look.clone(), whole, pieces));
                        loaders.push(loader);
                    }

                    Ok(None) => {}
                    Err(error) => leaves_out(&error),
                },

                Err(error) => leaves_out(&error),
            }

            self.looks.insert(look, None);
        }

        if let Err(error) = self.takes_in(drawn, loaders, world) {
            leaves_out(&error);
        }

        self.changes += 1;
    }

    fn takes_in(
        &mut self,
        drawn: Vec<(Look, MeshId, Vec<Option<DrawnPiece>>)>,
        loaders: Vec<Loader>,
        world: &mut World,
    ) -> laurus_render::Result<()> {
        for ((look, whole, pieces), parcel) in drawn.into_iter().zip(Loader::parcels(loaders)?) {
            let parcel = world.take_in(parcel)?;

            self.looks.insert(
                look,
                Some(Worn {
                    whole,
                    pieces,
                    parcel,
                }),
            );
        }

        Ok(())
    }

    pub fn stood(
        &self,
        entity: Entity,
        (shape, asunder): (&FlatShape, Option<Asunder>),
        (standing, layers): (&Standing, &Layers),
    ) -> Vec<Placing> {
        let Some(placing) = self.placing(entity, (shape, asunder), standing) else {
            return Vec::new();
        };

        layers
            .again(
                entity,
                standing,
                || self.reach_of_the(shape, asunder),
                PLACED_BEYOND_THE_EDGES,
            )
            .map(|again| Placing {
                whose: whose(entity, CHUNK_OF_A_SHAPE - again.number),
                at: placing.at + again.by,
                ..placing.clone()
            })
            .collect()
    }

    fn piece(&self, shape: &FlatShape, asunder: Asunder, number: u32) -> Option<&DrawnPiece> {
        let worn = self.looks.get(&Look::of(shape, Some(asunder)))?.as_ref()?;

        worn.pieces.get(number as usize)?.as_ref()
    }

    fn placing(
        &self,
        entity: Entity,
        (shape, asunder): (&FlatShape, Option<Asunder>),
        standing: &Standing,
    ) -> Option<Placing> {
        let piece = asunder.and_then(|asunder| Some((asunder, asunder.piece()?)));

        let (mesh, turned) = match piece {
            Some((asunder, number)) => (self.piece(shape, asunder, number)?.mesh, standing.turned),

            None => (
                self.looks.get(&Look::of(shape, asunder))?.as_ref()?.whole,
                standing.turned * Mat3::from_diagonal(size_of(shape).extend(1.0)),
            ),
        };

        Some(Placing {
            whose: whose(entity, CHUNK_OF_A_SHAPE),
            mesh,
            turned,
            at: layered(standing.at, shape.layer),
            pose: None,
            stillness: Stillness::Moves,
        })
    }

    pub fn reach_of(&self, entities: &Entities, entity: Entity) -> Option<[Vec3; 2]> {
        let shape = as_meant(entities, entity, entities.get(entity)?);

        self.reach_of_the(&shape, Asunder::of(entities, entity))
    }

    fn reach_of_the(&self, shape: &FlatShape, asunder: Option<Asunder>) -> Option<[Vec3; 2]> {
        match asunder {
            Some(asunder @ Asunder::PieceOf(_, number)) => {
                Some(self.piece(shape, asunder, number)?.reach)
            }

            _ => reach_of_a_shape(shape),
        }
    }
}

fn leaves_out(error: &(dyn std::error::Error + 'static)) {
    tracing::error!(error, "a flat shape is left out");
}

pub(crate) fn reach_of_a_shape(shape: &FlatShape) -> Option<[Vec3; 2]> {
    let [least, most] = shape.cut().ok()?.bounds()?;

    Some([least, most].map(|corner| corner.extend(0.0)))
}
