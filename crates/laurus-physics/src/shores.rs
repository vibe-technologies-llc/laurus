use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash},
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::{DVec2, DVec3, Vec3};
use laurus_core::{
    sea::{
        coast::{Coast, Tile, half_sounded, middle_of, tiles_told_of},
        shore::{Shoals, Shore, Soundings},
    },
    span,
};
use laurus_scene::{Clock, Standing, Water};

use crate::{
    groundwork::Groundwork,
    hanging::{Hanging, Whereabouts},
    physics::Physics,
    sounding::{AllSounded, FirstSounded, Lies, STEPS_BETWEEN_TWO_LOOKS},
    still::Stood,
    swells::Winds,
    vehicles::IsABody,
};

const HIGHEST_GROUND: f64 = 1.0e4;
const LEAST_UPRIGHT: f32 = 0.9999;

type Sheets = BTreeMap<Entity, Lying>;

#[derive(Clone, Copy, PartialEq)]
struct Lying {
    middle: DVec3,
    half: DVec2,
    tile: Option<Tile>,
}

#[derive(Default, Resource)]
pub struct Shores {
    of: AllSounded<(Entity, Option<Tile>), Lying>,
    told_to: BTreeMap<Entity, BTreeSet<Tile>>,
    coasts: BTreeMap<Entity, Arc<Coast>>,
}

impl Lying {
    fn of(water: &Water, standing: &Standing) -> Option<Self> {
        let [right, down] = [Vec3::X * water.wide * 0.5, Vec3::Z * water.long * 0.5]
            .map(|half| (standing.turned * half).as_dvec3().abs());

        (standing.toward(Vec3::Y).y > LEAST_UPRIGHT).then(|| Self {
            middle: standing.at,
            half: DVec2::new(right.x + down.x, right.z + down.z),
            tile: None,
        })
    }

    fn is_in_tiles(&self) -> bool {
        Soundings::are_too_far_apart_over(self.half)
    }

    fn tiles_reached_by(&self, bounds: &[[DVec3; 2]]) -> BTreeSet<Tile> {
        let within = |at: DVec3| {
            DVec2::new(at.x - self.middle.x, at.z - self.middle.z).clamp(-self.half, self.half)
        };

        bounds
            .iter()
            .filter(|[_, most]| most.y >= self.middle.y)
            .flat_map(|[least, most]| tiles_told_of(within(*least), within(*most)))
            .collect()
    }

    fn sounded_about(&self) -> (DVec3, DVec2) {
        self.tile.map_or((self.middle, self.half), |tile| {
            let aside = middle_of(tile);

            (
                self.middle + DVec3::new(aside.x, 0.0, aside.y),
                DVec2::splat(half_sounded()),
            )
        })
    }
}

impl Lies for Lying {
    type Sounded = Shore;

    fn bounds(&self) -> [DVec3; 2] {
        let (middle, half) = self.sounded_about();
        let half = DVec3::new(half.x, 0.0, half.y);

        [
            middle - half - DVec3::Y * Soundings::deepest(),
            middle + half + DVec3::Y * HIGHEST_GROUND,
        ]
    }

    fn signs(&self, hasher: &mut DefaultHasher) {
        for part in self
            .middle
            .to_array()
            .into_iter()
            .chain(self.half.to_array())
        {
            part.to_bits().hash(hasher);
        }
    }

    fn sounds(&self, stands: &[Stood]) -> Option<Shore> {
        let _sounds = span("sound a shore");
        let (middle, half) = self.sounded_about();
        let mut soundings = if self.tile.is_some() {
            Soundings::of_a_tile()
        } else {
            Soundings::over(half)
        }?;

        for stands in stands {
            let is_ground = stands.is_ground();

            stands.each_triangle(&mut |corners| {
                soundings.meets(corners.map(|corner| corner - middle), is_ground);
            });
        }

        self.tile
            .map_or_else(|| soundings.shore(), |tile| soundings.shore_of(tile))
    }
}

impl Shores {
    pub fn of(&self, water: Entity) -> Option<&Arc<Shore>> {
        self.of.get(&(water, None))
    }

    pub fn coast_of(&self, water: Entity) -> Option<&Arc<Coast>> {
        self.coasts.get(&water)
    }

    pub(crate) fn shoals(&self, water: Entity) -> Option<&dyn Shoals> {
        let whole = self.of(water).map(|shore| &**shore as &dyn Shoals);

        whole.or_else(|| self.coast_of(water).map(|coast| &**coast as &dyn Shoals))
    }

    fn knows_which_tiles(
        &mut self,
        sheets: &Sheets,
        bounds: impl Fn(DVec3, DVec3) -> Vec<[DVec3; 2]>,
    ) {
        self.told_to = sheets
            .iter()
            .filter(|(_, lying)| lying.is_in_tiles())
            .map(|(water, lying)| {
                let [least, most] = lying.bounds();

                (*water, lying.tiles_reached_by(&bounds(least, most)))
            })
            .collect();
    }

    fn all_of(&self, sheets: Sheets) -> BTreeMap<(Entity, Option<Tile>), Lying> {
        sheets
            .into_iter()
            .flat_map(|(water, lying)| {
                let tiles: Vec<Option<Tile>> = if lying.is_in_tiles() {
                    let told_to = self.told_to.get(&water).into_iter().flatten();

                    told_to.copied().map(Some).collect()
                } else {
                    vec![None]
                };

                tiles
                    .into_iter()
                    .map(move |tile| ((water, tile), Lying { tile, ..lying }))
            })
            .collect()
    }

    fn are_laid_together(&mut self) {
        self.coasts
            .retain(|water, _| self.told_to.contains_key(water));

        for (water, told_to) in &self.told_to {
            let tiles = told_to
                .iter()
                .filter_map(|tile| Some((*tile, Arc::clone(self.of.get(&(*water, Some(*tile)))?))))
                .collect();
            let coast = Coast { tiles };

            if coast.is_empty() {
                self.coasts.remove(water);
            } else if self
                .coasts
                .get(water)
                .is_none_or(|before| !coast.is_as(before))
            {
                self.coasts.insert(*water, Arc::new(coast));
            }
        }
    }
}

fn waved(
    whereabouts: &Whereabouts<'_, '_>,
    winds: &Winds<'_, '_>,
    waters: &Query<'_, '_, (Entity, &Water)>,
) -> Sheets {
    waters
        .iter()
        .filter(|(_, water)| water.ripples > 0.0 && winds.blow())
        .filter_map(|(entity, water)| {
            Some((entity, Lying::of(water, &whereabouts.standing(entity))?))
        })
        .collect()
}

pub fn shores_are_sounded(
    mut shores: ResMut<'_, Shores>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    winds: Winds<'_, '_>,
    waters: Query<'_, '_, (Entity, &Water)>,
) {
    let shores = &mut *shores;
    let sheets = waved(&whereabouts, &winds, &waters);
    let is_the_first = shores.of.knows_nothing_yet();

    if is_the_first || clock.steps.is_multiple_of(STEPS_BETWEEN_TWO_LOOKS) {
        shores.knows_which_tiles(&sheets, |least, most| physics.still_bounds(least, most));
    }

    let all = shores.all_of(sheets);

    shores
        .of
        .follow(&all, &physics, clock.steps, |(_, tile)| match tile {
            Some(_) if !is_the_first => FirstSounded::Beside,
            _ => FirstSounded::AtOnce,
        });
    shores.are_laid_together();
}

pub fn shores_are_sounded_at_rest(
    mut shores: ResMut<'_, Shores>,
    groundwork: Res<'_, Groundwork>,
    whereabouts: Whereabouts<'_, '_>,
    winds: Winds<'_, '_>,
    waters: Query<'_, '_, (Entity, &Water)>,
    bodies: Query<'_, '_, (), IsABody>,
) {
    let shores = &mut *shores;
    let stays = |entity| whereabouts.is_carried_by_none_of(entity, &bodies);
    let sheets = waved(&whereabouts, &winds, &waters);

    shores.knows_which_tiles(&sheets, |least, most| {
        groundwork.still_bounds(least, most, stays)
    });

    let all = shores.all_of(sheets);

    shores.of.follow_at_rest(&all, &groundwork, stays);
    shores.are_laid_together();
}
