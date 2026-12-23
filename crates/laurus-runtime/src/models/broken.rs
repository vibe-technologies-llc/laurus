use std::{collections::BTreeMap, mem, sync::Arc};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::{Added, Changed, Or, With, Without},
    resource::Resource,
    system::{Commands, Local, Query},
    world::World,
};
use glam::{Mat3, Vec3};
use laurus_asset::{Chip, Cutting, Library, MOST_CHIPS_IN_ALL, Model, Placing};
use laurus_core::{Further, Through, span};
use laurus_physics::{Breaks, Cast, Cuts, Form, Piece, Plane, Shard};
use laurus_scene::{
    Dress, Flat, Id, Model as Wears, Place, Scene, Standing, Whole, truly_standing,
};
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    motion::stands_now,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    Into(Arc<Vec<Chip>>),
    NotAtAll,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct Cuttings(Arc<BTreeMap<(Dress, Cuts), Cut>>);

impl Cuttings {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn of(&self, dress: Dress, cuts: Cuts) -> Option<&Cut> {
        self.0.get(&(dress, cuts))
    }

    pub fn keep(&mut self, dress: Dress, cuts: Cuts, cut: Cut) {
        Arc::make_mut(&mut self.0).insert((dress, cuts), cut);
    }

    pub fn let_go_but(&mut self, file: &str, is_worn: impl Fn(&str, Cuts) -> bool) {
        let goes = |(of, cuts): &(Dress, Cuts)| of.file == file && !is_worn(&of.variant, *cuts);

        if self.0.keys().any(goes) {
            Arc::make_mut(&mut self.0).retain(|key, _| !goes(key));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Component)]
#[component(summary_tick)]
pub struct LookedThrough(pub Through);

type MayBreak = (With<Breaks>, With<Wears>, Without<Shard>);
type Stirred = Or<(Changed<Standing>, Added<Breaks>, Added<Wears>)>;

pub fn looked_through(world: &World, entity: Entity) -> Option<Through> {
    Plane::of_the_world(world)?;

    Plane::looks_through(&stands_now(world, entity))
}

pub fn looked_through_as_written(scene: &Scene, id: &Id) -> Option<Through> {
    scene.part::<Flat>()?;

    let written = |id: &Id| scene.entities.get(id);

    Plane::looks_through(&truly_standing(
        id,
        |id| written(id)?.part::<Place>(),
        |id| written(id)?.parent.as_ref(),
    ))
}

fn looks_through_what_stirred(
    mut commands: Commands<'_, '_>,
    mut was_flat: Local<'_, bool>,
    flat: Query<'_, '_, (), (With<Flat>, With<Whole>)>,
    wholes: Query<'_, '_, Entity, MayBreak>,
    stirred: Query<'_, '_, Entity, (MayBreak, Stirred)>,
    looked_through: Query<'_, '_, (Entity, &LookedThrough)>,
    (places, above): (Query<'_, '_, &Place>, Query<'_, '_, &ChildOf>),
) {
    let is_flat = !flat.is_empty();
    let was_flat = mem::replace(&mut *was_flat, is_flat);

    if !is_flat {
        if was_flat {
            for (entity, _) in &looked_through {
                commands.entity(entity).remove::<LookedThrough>();
            }
        }

        return;
    }

    let look_through = |entity| {
        let now = Plane::looks_through(&truly_standing(
            entity,
            |entity| places.get(entity).ok().cloned(),
            |entity| above.get(entity).ok().map(ChildOf::parent),
        ))
        .map(LookedThrough);

        if now == looked_through.get(entity).ok().map(|(_, before)| *before) {
            return;
        }

        match now {
            Some(now) => commands.entity(entity).insert(now),
            None => commands.entity(entity).remove::<LookedThrough>(),
        };
    };

    if was_flat {
        stirred.iter().for_each(look_through);
    } else {
        wholes.iter().for_each(look_through);
    }
}

pub fn wholes_are_looked_through(world: &mut World) {
    if let Err(failed) = world.run_system_cached(looks_through_what_stirred) {
        tracing::warn!(%failed, "what breaks in a flat scene could not be looked through");
    }
}

pub struct Broken {
    pub model: Model,
    pub cut: Cut,
    pub forms: Vec<Form>,
}

fn hull_of(cut: &Model, chip: &Chip, placings: &[Placing], through: Option<Through>) -> Form {
    let points: Vec<[f32; 3]> = placings
        .iter()
        .flat_map(|placing| {
            let mesh = &cut.meshes[placing.mesh as usize];
            let (corners, _) = mesh.corners.as_chunks();

            corners
                .iter()
                .map(|corner| mesh.grid.unpacked(corner).position)
        })
        .collect();

    through
        .and_then(|through| Form::as_seen_through(&points, through, f64::from(chip.cubic_metres)))
        .unwrap_or_else(|| {
            Form::cast(
                Cast::Hull,
                &[Piece {
                    points,
                    triangles: Vec::new(),
                    placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
                }],
            )
        })
}

fn hulls_of(cut: &Model, through: Option<Through>) -> Vec<Form> {
    let mut placings = &cut.placings[..];

    let of_each: Vec<(&Chip, &[Placing])> = cut
        .chips
        .iter()
        .map(|chip| {
            let (own, others) = placings.split_at(chip.placings as usize);

            placings = others;

            (chip, own)
        })
        .collect();

    of_each
        .into_par_iter()
        .map_init(
            || span("wrap pieces in hulls"),
            |_, (chip, placings)| hull_of(cut, chip, placings, through),
        )
        .collect()
}

fn coloured_inside(cut: &mut Model, [red, green, blue]: [f32; 3]) {
    if let Some(inside) = cut.materials.last_mut()
        && inside.transmission <= 0.0
    {
        inside.colour.factor = [red, green, blue, 1.0];
    }
}

pub fn cutting_as(cuts: Cuts) -> Cutting {
    Cutting::into(cuts.pieces, cuts.seed)
        .seen_through(cuts.through)
        .breaking_further(cuts.further)
}

fn says_what_there_is_no_room_for(file: &str, cutting: Cutting) {
    let asked = cutting.further().map_or(0, Further::times);
    let times = cutting.times_there_is_room_for();

    if times < asked {
        tracing::warn!(
            file,
            asked,
            times,
            most = MOST_CHIPS_IN_ALL,
            "pieces break fewer times than they are said to, for they would be too many"
        );
    }
}

pub fn broken(
    whole: Model,
    (file, library): (&str, &Library),
    cuts: Cuts,
    inside: [f32; 3],
) -> Result<Broken> {
    let mut cut = match library.chips_of(&whole, cutting_as(cuts)) {
        Ok(cooked) => cooked.it,

        Err(laurus_asset::Error::Uncut(why)) => {
            tracing::error!(
                error = &why as &dyn std::error::Error,
                file,
                "a model that cannot be cut into pieces never breaks"
            );

            return Ok(Broken {
                model: whole,
                cut: Cut::NotAtAll,
                forms: Vec::new(),
            });
        }

        Err(source) => return Err(Error::Asset { source }),
    };

    says_what_there_is_no_room_for(file, cutting_as(cuts));
    coloured_inside(&mut cut, inside);

    Ok(Broken {
        forms: hulls_of(&cut, cuts.through),
        cut: Cut::Into(Arc::new(cut.chips.clone())),
        model: whole.beside_its_chips(cut),
    })
}
