pub mod grid;
#[cfg(test)]
mod tests;

use std::{collections::BTreeSet, sync::Arc};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    lifecycle::Remove,
    observer::On,
    query::{Changed, Or, With},
    system::{Commands, Query},
    world::{Mut, World},
};
use glam::DVec3;
use laurus_asset::{Blockout, MOST_DOORWAYS, Opening, SortOfABlock, ThroughAWall};
use laurus_physics::{Form, LaidForm, Solid, SolidByItself};
use laurus_scene::{Block, BlockSort, Place};

const A_QUARTER_TURN: f32 = 90.0;

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Shaped(pub Option<Arc<Blockout>>);

type Reshaped = Or<(Changed<Block>, Changed<Children>)>;
type AsADoorwayMoves = (With<Block>, Or<(Changed<Block>, Changed<Place>)>);

fn goes_through(bearing: f32) -> ThroughAWall {
    let quarters = (bearing / A_QUARTER_TURN).round() as i64;

    if quarters.rem_euclid(2) == 0 {
        ThroughAWall::AlongZ
    } else {
        ThroughAWall::AlongX
    }
}

fn opening_of(doorway: &Block, place: &Place) -> Opening {
    let [wide, high] = [doorway.size[0], doorway.size[1]].map(|side| side * f64::from(place.scale));
    let through = goes_through(place.bearing);

    let [x, sill, z] = place.at;

    let middle = match through {
        ThroughAWall::AlongZ => x,
        ThroughAWall::AlongX => z,
    };

    Opening {
        through,
        across: [middle - wide / 2.0, middle + wide / 2.0],
        up: [sill, sill + high],
    }
}

fn openings_through<'a>(doorways: impl Iterator<Item = (&'a Block, &'a Place)>) -> Vec<Opening> {
    let mut openings: Vec<Opening> = doorways
        .filter(|(block, _)| block.sorted() == BlockSort::Doorway)
        .map(|(block, place)| opening_of(block, place))
        .collect();

    openings.sort_by(|one, other| {
        let ends = |opening: &Opening| [opening.across, opening.up].concat();

        ends(one)
            .iter()
            .zip(ends(other))
            .map(|(one, other)| one.total_cmp(&other))
            .find(|order| order.is_ne())
            .unwrap_or((one.through as u8).cmp(&(other.through as u8)))
    });

    if openings.len() > MOST_DOORWAYS {
        tracing::warn!(
            openings = openings.len(),
            most = MOST_DOORWAYS,
            "a box has more doorways than one may; the last are left out"
        );
        openings.truncate(MOST_DOORWAYS);
    }

    openings
}

pub fn shaped_as<'a>(
    block: &Block,
    doorways: impl Iterator<Item = (&'a Block, &'a Place)>,
) -> Option<Blockout> {
    let sort = match block.sorted() {
        BlockSort::Doorway => return None,
        BlockSort::Ramp => SortOfABlock::Ramp,
        BlockSort::Stairs { steps } => SortOfABlock::Stairs { steps },

        BlockSort::Box => SortOfABlock::Box {
            openings: openings_through(doorways),
        },
    };

    Some(Blockout::of(
        DVec3::from(block.size),
        sort,
        f64::from(block.covers),
    ))
}

pub fn blocks_take_shape(
    reshaped: Query<'_, '_, Entity, (With<Block>, Reshaped)>,
    moved: Query<'_, '_, (&Block, &ChildOf), AsADoorwayMoves>,
    doorways: Query<'_, '_, (&Block, &Place)>,
    mut shaped: Query<
        '_,
        '_,
        (
            Entity,
            &Block,
            Option<&Children>,
            &mut Shaped,
            &mut LaidForm,
        ),
    >,
) {
    let mut stirred: BTreeSet<Entity> = reshaped.iter().collect();

    for (block, below) in &moved {
        let above = below.parent();

        if stirred.contains(&above) || block.sorted() != BlockSort::Doorway {
            continue;
        }

        stirred.insert(above);
    }

    let no_longer_cut = shaped
        .iter()
        .filter(|(_, block, children, shape, _)| {
            block.sorted() == BlockSort::Box && !has_as_many(*children, &doorways, shape)
        })
        .map(|(entity, ..)| entity);

    stirred.extend(no_longer_cut);

    for entity in stirred {
        let Ok((_, block, children, shape, laid)) = shaped.get_mut(entity) else {
            continue;
        };
        let below = children
            .into_iter()
            .flatten()
            .filter_map(|child| doorways.get(*child).ok());

        takes_shape(shaped_as(block, below), shape, laid);
    }
}

fn has_as_many(
    children: Option<&Children>,
    doorways: &Query<'_, '_, (&Block, &Place)>,
    shape: &Shaped,
) -> bool {
    let cut_through_it = shape.0.as_ref().map_or(0, |shape| shape.doorways());

    if cut_through_it == 0 {
        return true;
    }

    let there = children
        .into_iter()
        .flatten()
        .filter_map(|child| doorways.get(*child).ok())
        .filter(|(block, _)| block.sorted() == BlockSort::Doorway)
        .count();

    cut_through_it == there.min(MOST_DOORWAYS)
}

fn takes_shape(new: Option<Blockout>, mut shape: Mut<'_, Shaped>, mut laid: Mut<'_, LaidForm>) {
    if new.as_ref() == shape.0.as_deref() {
        return;
    }

    laid.0 = new.as_ref().map(|new| Form::filled(new.filled()));
    shape.0 = new.map(Arc::new);
}

fn is_no_block_any_more(lost: On<'_, '_, Remove<Block>>, mut commands: Commands<'_, '_>) {
    if let Ok(mut entity) = commands.get_entity(lost.entity) {
        entity.try_remove::<(Shaped, SolidByItself, LaidForm)>();
    }
}

fn is_solid_by_itself_again(
    lost: On<'_, '_, Remove<Solid>>,
    mut blocks: Query<'_, '_, &mut LaidForm, With<Block>>,
) {
    if let Ok(mut laid) = blocks.get_mut(lost.entity) {
        laid.set_changed();
    }
}

pub fn blocks_are_known(world: &mut World) {
    world.register_required_components::<Block, Shaped>();
    world.register_required_components::<Block, SolidByItself>();
    world.register_required_components_with::<Block, LaidForm>(|| LaidForm(None));
    world.add_observer(is_no_block_any_more);
    world.add_observer(is_solid_by_itself_again);
}

pub fn take_shape_at_once(world: &mut World) {
    if let Err(error) = world.run_system_cached(blocks_take_shape) {
        tracing::error!(
            error = &error as &dyn std::error::Error,
            "blocks drawn in a view are left in the shape they had"
        );
    }
}
