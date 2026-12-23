use std::{collections::BTreeMap, iter, sync::Arc};

use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    resource::Resource,
    world::World,
};
use glam::{Mat3, Vec2, Vec3};
use laurus_asset::{Chip, Cutout, Cutting, FlatChip, Uncut};
use laurus_core::{Besides, Corner, Grid, Through};
use laurus_physics::{Breaks, Cast, Form, LaidForm, Piece, Shard, Solid};
use laurus_render::{Loader, MaterialId, MeshId, Shape};
use laurus_scene::{FlatShape, Model, Sprite};

use crate::{models::broken::Cut, sprites::PictureCut};

const LEAST_METRES_DEEP: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Parting {
    pub pieces: u32,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asunder {
    Whole(Parting),
    PieceOf(Parting, u32),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShapeCut {
    form: String,
    points: String,
    metres: [u32; 4],
    parting: Parting,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlatPieces(Vec<FlatChip>);

pub type PicturesCut = BTreeMap<PictureCut, Vec<Option<Arc<FlatPieces>>>>;

#[derive(Default, Resource)]
pub struct FlatCuttings {
    shapes: BTreeMap<ShapeCut, Option<Arc<FlatPieces>>>,
    pub pictures: Arc<PicturesCut>,
}

#[derive(Clone, Copy, Debug)]
pub struct DrawnPiece {
    pub mesh: MeshId,
    pub reach: [Vec3; 2],
}

impl Parting {
    pub fn cutting(self) -> Cutting {
        Cutting::into(self.pieces, self.seed)
    }
}

impl Asunder {
    pub fn of(world: &World, entity: Entity) -> Option<Self> {
        if let Some(shard) = world.get::<Shard>(entity) {
            let parting = Parting {
                pieces: shard.pieces,
                seed: shard.seed,
            };

            return Some(Self::PieceOf(parting, shard.number));
        }

        if world.get::<Model>(entity).is_some() {
            return None;
        }

        world.get::<Breaks>(entity).map(|breaks| {
            Self::Whole(Parting {
                pieces: breaks.pieces,
                seed: breaks.seed,
            })
        })
    }

    pub const fn parting(self) -> Parting {
        match self {
            Self::Whole(parting) | Self::PieceOf(parting, _) => parting,
        }
    }

    pub const fn piece(self) -> Option<u32> {
        match self {
            Self::Whole(_) => None,
            Self::PieceOf(_, number) => Some(number),
        }
    }
}

impl ShapeCut {
    pub fn of(shape: &FlatShape, parting: Parting) -> Self {
        Self {
            form: shape.form.clone(),
            points: if shape.is_drawn_by_corners() {
                shape.points.clone()
            } else {
                String::new()
            },
            metres: [shape.wide, shape.high, shape.width, shape.round].map(f32::to_bits),
            parting,
        }
    }

    fn in_pieces(&self) -> Option<FlatPieces> {
        let [wide, high, width, round] = self.metres.map(f32::from_bits);

        let shape = FlatShape {
            form: self.form.clone(),
            points: self.points.clone(),
            wide,
            high,
            width,
            round,
            ..FlatShape::default()
        };

        let cut = shape.cut().ok()?;
        let corners: Vec<[f32; 2]> = cut.points.iter().map(Vec2::to_array).collect();

        FlatPieces::of(&Cutout::outlined(&corners, &cut.triangles), self.parting)
            .inspect_err(|why| {
                tracing::error!(
                    error = why as &dyn std::error::Error,
                    form = self.form,
                    "a flat shape that cannot be cut into pieces never breaks"
                );
            })
            .ok()
    }
}

impl FlatPieces {
    pub fn of(cutout: &Cutout, parting: Parting) -> Result<Self, Uncut> {
        cutout.in_pieces(parting.cutting()).map(Self)
    }

    pub fn chips(&self, metres_deep: f32) -> Vec<Chip> {
        self.0
            .iter()
            .map(|chip| chip.as_deep_as(metres_deep))
            .collect()
    }

    fn form(&self, number: u32, metres_deep: f32, through: Option<Through>) -> Option<Form> {
        let chip = self.0.get(number as usize)?;
        let laid_at = |depth: f32| {
            chip.outline
                .iter()
                .map(move |[right, up]| [*right, *up, depth])
        };

        let in_the_plane = through.and_then(|through| {
            let points: Vec<[f32; 3]> = laid_at(0.0).collect();

            Form::as_seen_through(
                &points,
                through,
                f64::from(chip.square_metres) * f64::from(metres_deep),
            )
        });

        Some(in_the_plane.unwrap_or_else(|| {
            Form::cast(
                Cast::Hull,
                &[Piece {
                    points: iter::chain(laid_at(-metres_deep / 2.0), laid_at(metres_deep / 2.0))
                        .collect(),
                    triangles: Vec::new(),
                    placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
                }],
            )
        }))
    }

    pub fn drawn(
        &self,
        loader: &mut Loader,
        material: MaterialId,
        dressed: impl Fn(Vec2) -> ([f32; 4], [f32; 2]),
    ) -> laurus_render::Result<Vec<Option<DrawnPiece>>> {
        self.0
            .iter()
            .map(|chip| {
                let middle = Vec2::from(chip.middle);
                let positions = || chip.corners.iter().map(|[right, up]| [*right, *up, 0.0]);

                let Some(grid) = Grid::around(positions()) else {
                    return Ok(None);
                };
                let corners: Vec<u8> = positions()
                    .flat_map(|position| {
                        let [right, up, _] = position;

                        let (tangent, at) = dressed(middle + Vec2::new(right, up));

                        grid.packed(&Corner {
                            position,
                            normal: Vec3::Z.to_array(),
                            tangent,
                            at,
                        })
                    })
                    .collect();

                let mesh = loader.mesh(&Shape {
                    grid,
                    corners: &corners,
                    indices: chip.triangles.as_flattened(),
                    material,
                    holds: &[],
                    besides: Besides::NOTHING,
                    morphs: &[],
                })?;

                Ok(Some(DrawnPiece {
                    mesh,
                    reach: chip
                        .reach
                        .map(|corner| (Vec2::from(corner) - middle).extend(0.0)),
                }))
            })
            .collect()
    }
}

impl FlatCuttings {
    pub fn of_a_shape(&mut self, cut: &ShapeCut) -> Option<Arc<FlatPieces>> {
        if let Some(known) = self.shapes.get(cut) {
            return known.clone();
        }

        let pieces = cut.in_pieces().map(Arc::new);

        self.shapes.insert(cut.clone(), pieces.clone());

        pieces
    }

    pub fn lets_go_of_shapes_but(&mut self, is_worn: impl Fn(&ShapeCut) -> bool) {
        self.shapes.retain(|cut, _| is_worn(cut));
    }
}

fn metres_deep(world: &World, entity: Entity) -> f32 {
    let [.., deep] = world
        .get::<Solid>(entity)
        .map_or_else(|| Solid::default().size, |solid| solid.size);

    (deep as f32).max(LEAST_METRES_DEEP)
}

enum Pieces {
    Coming,
    Here(Arc<FlatPieces>),
    NotAtAll,
}

fn pieces_of(world: &mut World, entity: Entity, parting: Parting) -> Pieces {
    let known = |pieces: Option<Arc<FlatPieces>>| pieces.map_or(Pieces::NotAtAll, Pieces::Here);

    if let Some(shape) = world.get::<FlatShape>(entity) {
        let cut = ShapeCut::of(shape, parting);

        return known(world.resource_mut::<FlatCuttings>().of_a_shape(&cut));
    }

    let Some(sprite) = world.get::<Sprite>(entity) else {
        return Pieces::NotAtAll;
    };
    let pictures = &world.resource::<FlatCuttings>().pictures;

    pictures
        .get(&PictureCut::of(sprite, parting))
        .map_or(Pieces::Coming, |frames| {
            known(frames.get(sprite.frame as usize).cloned().flatten())
        })
}

pub fn cut_of(world: &mut World, entity: Entity) -> Option<Cut> {
    let parting = Asunder::of(world, entity)?.parting();
    let metres_deep = metres_deep(world, entity);

    match pieces_of(world, entity, parting) {
        Pieces::Coming => None,
        Pieces::Here(pieces) => Some(Cut::Into(Arc::new(pieces.chips(metres_deep)))),
        Pieces::NotAtAll => Some(Cut::NotAtAll),
    }
}

pub fn flat_pieces_are_formed(world: &mut World) {
    let mut unformed = world
        .query_filtered::<(Entity, &Shard), (With<Solid>, Without<Model>, Without<LaidForm>)>();

    let unformed: Vec<(Entity, Shard)> = unformed
        .iter(world)
        .map(|(entity, shard)| (entity, shard.clone()))
        .collect();

    for (entity, shard) in unformed {
        let cuts = shard.cuts();
        let parting = Parting {
            pieces: cuts.pieces,
            seed: cuts.seed,
        };

        let form = match pieces_of(world, entity, parting) {
            Pieces::Coming => continue,

            Pieces::Here(pieces) => {
                pieces.form(shard.number, metres_deep(world, entity), cuts.through)
            }

            Pieces::NotAtAll => None,
        };

        world.entity_mut(entity).insert(LaidForm(form));
    }
}
