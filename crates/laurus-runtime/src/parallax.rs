use std::{collections::BTreeSet, mem};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::{Entity, EntityHashMap},
    hierarchy::Children,
    query::{QueryState, With},
    resource::Resource,
    world::{Mut, World},
};
use glam::{DVec2, DVec3, Vec3};
use laurus_scene::{Flat, Parallax, Standing, View, Whole};

use crate::sprites::Seen;

const MOST_TIMES_AGAIN: i64 = 64;
const LEAST_METRES_APART: f64 = 1e-3;
const BITS_OF_A_TIME: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layer {
    by: DVec3,
    apart: DVec2,
    first: [i64; 2],
}

#[derive(Clone, Copy, Debug)]
struct Gone {
    truly: Standing,
    shown: Standing,
    layer: Layer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Again {
    pub number: u32,
    pub by: DVec3,
}

#[derive(Default, Resource)]
pub struct Layers {
    asked: Option<QueryState<(Entity, &'static Parallax)>>,
    gone: EntityHashMap<Gone>,
    are_away: bool,
    come_round: Vec<Entity>,
    from: DVec2,
    seen: Vec<Seen>,
}

fn gone_by(gone: f64, share: f32, apart: f64) -> (f64, i64) {
    let by = gone * (1.0 - f64::from(share));

    if apart < LEAST_METRES_APART {
        return (by, 0);
    }

    let first = ((gone - by) / apart).round();

    (by + first * apart, first as i64)
}

fn times(shown: [f64; 2], seen: [f64; 2], apart: f64) -> impl Iterator<Item = i64> {
    let (least, most) = if apart < LEAST_METRES_APART {
        (0, 0)
    } else {
        let least = ((seen[0] - shown[1]) / apart).ceil() as i64;
        let most = ((seen[1] - shown[0]) / apart).floor() as i64;

        let beyond = (most.saturating_sub(least) - MOST_TIMES_AGAIN).max(0) / 2;

        (least.saturating_add(beyond), most.saturating_sub(beyond))
    };

    least..=most
}

impl Again {
    pub fn of(&self, standing: &Standing) -> Standing {
        Standing {
            at: standing.at + self.by,
            ..*standing
        }
    }
}

impl Layer {
    fn of(parallax: &Parallax, from: DVec2) -> Self {
        let gone = from - DVec2::new(parallax.from_across, parallax.from_up);

        let (across, first_across) = gone_by(gone.x, parallax.across, parallax.again_across);
        let (up, first_up) = gone_by(gone.y, parallax.up, parallax.again_up);

        Self {
            by: DVec3::new(across, up, 0.0),
            apart: DVec2::new(parallax.again_across, parallax.again_up),
            first: [first_across, first_up],
        }
    }

    fn comes_again(&self) -> bool {
        self.apart.max_element() >= LEAST_METRES_APART
    }

    fn number_of(&self, times: [i64; 2]) -> u32 {
        let [across, up] = [0, 1].map(|axis| (self.first[axis] + times[axis]) as u16);

        u32::from(across) << BITS_OF_A_TIME | u32::from(up)
    }

    fn seen_again(
        &self,
        standing: &Standing,
        [least, most]: [Vec3; 2],
        seen: impl Iterator<Item = Seen>,
    ) -> BTreeSet<[i64; 2]> {
        let corners = [
            [least.x, least.y],
            [most.x, least.y],
            [most.x, most.y],
            [least.x, most.y],
        ]
        .map(|[x, y]| standing.point(Vec3::new(x, y, 0.0)).truncate());
        let low = corners.into_iter().fold(DVec2::INFINITY, DVec2::min);
        let high = corners.into_iter().fold(DVec2::NEG_INFINITY, DVec2::max);

        seen.flat_map(|seen| {
            let [from, to] = [seen.middle - seen.half, seen.middle + seen.half];

            times([low.y, high.y], [from.y, to.y], self.apart.y).flat_map(move |up| {
                times([low.x, high.x], [from.x, to.x], self.apart.x).map(move |across| [across, up])
            })
        })
        .collect()
    }
}

impl Layers {
    pub fn gone_by(&self, entity: Entity) -> DVec3 {
        self.gone
            .get(&entity)
            .filter(|_| self.are_away)
            .map_or(DVec3::ZERO, |gone| gone.layer.by)
    }

    pub fn again(
        &self,
        entity: Entity,
        standing: &Standing,
        reach: impl FnOnce() -> Option<[Vec3; 2]>,
        beyond: f64,
    ) -> impl Iterator<Item = Again> {
        let layer = self
            .gone
            .get(&entity)
            .filter(|_| self.are_away)
            .map(|gone| gone.layer)
            .filter(Layer::comes_again)
            .filter(|_| !self.seen.is_empty());
        let times = layer
            .zip(reach_where(layer.is_some(), reach))
            .map(|(layer, reach)| {
                let seen = self.seen.iter().map(|seen| seen.grown_by(beyond));

                (layer, layer.seen_again(standing, reach, seen))
            });

        let itself = times.is_none().then(Again::default);
        let again = times.into_iter().flat_map(|(layer, times)| {
            times.into_iter().map(move |times| Again {
                number: layer.number_of(times),
                by: DVec3::new(
                    times[0] as f64 * layer.apart.x,
                    times[1] as f64 * layer.apart.y,
                    0.0,
                ),
            })
        });

        itself.into_iter().chain(again)
    }

    pub fn come_round(&mut self) -> Vec<Entity> {
        mem::take(&mut self.come_round)
    }

    fn come_back(&mut self, world: &mut World) {
        if !self.are_away {
            return;
        }

        self.are_away = false;

        for (entity, gone) in &self.gone {
            if let Some(mut standing) = world.get_mut::<Standing>(*entity)
                && *standing == gone.shown
            {
                *standing.bypass_change_detection() = gone.truly;
            }
        }
    }

    fn all_in(&mut self, world: &mut World) -> Vec<(Entity, Parallax)> {
        self.asked
            .get_or_insert_with(|| world.query())
            .iter(world)
            .map(|(entity, parallax)| (entity, parallax.clone()))
            .collect()
    }

    fn go_by(&mut self, world: &mut World, (from, seen): (DVec2, Vec<Seen>)) -> bool {
        self.come_back(world);

        let layers = self.all_in(world);

        if layers.is_empty() && self.gone.is_empty() {
            return false;
        }

        let is_flat = world
            .query_filtered::<(), (With<Flat>, With<Whole>)>()
            .iter(world)
            .next()
            .is_some();
        let is_seen_otherwise = self.from != from || self.seen != seen;
        let mut before = mem::take(&mut self.gone);
        let mut stands_otherwise = false;

        self.are_away = true;
        self.from = from;
        self.seen = seen;

        for (top, parallax) in layers.into_iter().filter(|_| is_flat) {
            let layer = Layer::of(&parallax, from);
            let mut to_go = vec![top];

            while let Some(entity) = to_go.pop() {
                let is_of_another = entity != top && world.get::<Parallax>(entity).is_some();

                if is_of_another || world.get::<View>(entity).is_some() {
                    continue;
                }

                to_go.extend(world.get::<Children>(entity).into_iter().flatten());

                let Some(mut standing) = world.get_mut::<Standing>(entity) else {
                    continue;
                };
                let truly = *standing;
                let shown = Standing {
                    at: truly.at + layer.by,
                    ..truly
                };

                let was = before.remove(&entity);

                if was.is_some_and(|was| was.layer.first != layer.first) {
                    self.come_round.push(entity);
                }

                let is_as_it_was = was.is_some_and(|was| {
                    was.shown == shown
                        && was.layer == layer
                        && !(is_seen_otherwise && layer.comes_again())
                });

                if is_as_it_was {
                    *standing.bypass_change_detection() = shown;
                } else {
                    *standing = shown;
                    stands_otherwise = true;
                }

                self.gone.insert(
                    entity,
                    Gone {
                        truly,
                        shown,
                        layer,
                    },
                );
            }
        }

        for entity in before.into_keys() {
            if let Some(mut standing) = world.get_mut::<Standing>(entity) {
                standing.set_changed();
                stands_otherwise = true;
            }
        }

        stands_otherwise
    }
}

fn reach_where(comes_again: bool, reach: impl FnOnce() -> Option<[Vec3; 2]>) -> Option<[Vec3; 2]> {
    comes_again.then(reach).flatten()
}

pub fn layers_come_back(world: &mut World) {
    if world.resource::<Layers>().are_away {
        world.resource_scope(|world, mut layers: Mut<'_, Layers>| layers.come_back(world));
    }
}

pub fn layers_go_by(world: &mut World, from: DVec2, seen: Vec<Seen>) -> bool {
    world.resource_scope(|world, mut layers: Mut<'_, Layers>| layers.go_by(world, (from, seen)))
}

#[cfg(test)]
mod tests;
