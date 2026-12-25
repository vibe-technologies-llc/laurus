use std::{iter, mem};

use bevy_ecs::{
    change_detection::{DetectChanges, DetectChangesMut, Ref},
    entity::{Entities, Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    query::{Has, Or, With, Without},
    system::{Commands, Query, Res, ResMut, SystemParam},
};
use glam::DVec3;
use laurus_scene::{
    Between, Clock, Elsewhere, FlatShape, Found, Model, Place, Rows, Standing, Strewn, Terrain,
    Tilemap, truly_standing,
};
use rapier3d_f64::prelude::RigidBodyHandle;

use crate::{
    apart::KeptApart,
    breaking::Shard,
    fluids::Fluid,
    form::{Forms, LaidForm, vector},
    hanging::{Hanging, Whereabouts},
    kept::without_what_is_kept,
    parts::{Body, IsSolid, Solid, SolidByItself, Walker},
    physics::{Embodied, Heard, InSolids, Moving, Physics, Touches, near},
    plane::{Flattened, Plane},
    shoves::Shoved,
    sorting::{Looks, Sorting, dressed},
    underway::place_after_a_step,
    vehicles::Vehicle,
    walking::Walking,
};

pub const METRES_A_STEP_THAT_ARE_A_LEAP: f64 = 2.0;

type Bodies<'a> = (
    Entity,
    Option<Ref<'a, Body>>,
    Option<Ref<'a, Walker>>,
    Option<&'a mut Embodied>,
    Option<&'a mut Between>,
);
type AsOneThing = (IsSolid, Without<Strewn>);
type Solids<'a> = (
    Entity,
    Option<&'a Solid>,
    Option<&'a Model>,
    (
        Option<&'a Terrain>,
        Option<&'a LaidForm>,
        Has<SolidByItself>,
    ),
    Option<&'a Tilemap>,
    Option<&'a FlatShape>,
    Option<&'a Shard>,
    Option<&'a mut InSolids>,
    Has<Walker>,
    Has<Fluid>,
);
type Rebuilt = (
    Entity,
    Option<Ref<'static, Solid>>,
    Option<Ref<'static, Model>>,
    Option<Ref<'static, Terrain>>,
    Option<Ref<'static, LaidForm>>,
    Option<Ref<'static, Tilemap>>,
    Option<Ref<'static, FlatShape>>,
    Option<Ref<'static, Fluid>>,
);
type NotBuilt = (IsSolid, Without<Strewn>, Without<InSolids>);
type IsABody = Or<(With<Body>, With<Walker>)>;
type NoLongerABody = (With<Embodied>, Without<Body>, Without<Walker>);
type NoLongerSolid = (
    With<InSolids>,
    Or<((Without<Solid>, Without<SolidByItself>), With<Strewn>)>,
);

#[derive(SystemParam)]
pub struct Changes<'w, 's> {
    elsewhere: Elsewhere<'w, 's>,
    rebuilt: Query<'w, 's, Rebuilt, AsOneThing>,
    not_built: Query<'w, 's, Entity, NotBuilt>,
    solid: Query<'w, 's, (), AsOneThing>,
    no_longer_bodies: Query<'w, 's, Entity, NoLongerABody>,
    no_longer_solid: Query<'w, 's, Entity, NoLongerSolid>,
}

pub struct Asked {
    pub moved: Found,
    pub to_be_built: Found,
}

impl Changes<'_, '_> {
    pub fn asked(&self) -> Asked {
        let hung = self.elsewhere.hung_from_another();
        let to_be_built = self.to_be_built(&hung);
        let mut moved = self.elsewhere.put_in_another_place();

        moved.looked_at += hung.looked_at;
        moved.entities.extend(hung.entities);

        Asked { moved, to_be_built }
    }

    fn to_be_built(&self, hung: &Found) -> Found {
        let mut found = Found::default();

        found.entities.extend(
            hung.entities
                .iter()
                .filter(|entity| self.solid.contains(**entity)),
        );
        found.entities.extend(&self.not_built);

        for (entities, solids, models, terrains, laid, tilemaps, shapes, fluids) in self
            .rebuilt
            .contiguous_iter()
            .expect("parts stand in tables")
        {
            let (_, solids) = solids.map(Rows::changed_among).unzip();
            let (_, models) = models.map(Rows::changed_among).unzip();
            let (_, terrains) = terrains.map(Rows::changed_among).unzip();
            let (_, laid) = laid.map(Rows::changed_among).unzip();
            let (_, tilemaps) = tilemaps.map(Rows::changed_among).unzip();
            let (_, shapes) = shapes.map(Rows::changed_among).unzip();
            let (_, fluids) = fluids.map(Rows::changed_among).unzip();

            let changed = [
                solids.flatten(),
                models.flatten(),
                terrains.flatten(),
                laid.flatten(),
                tilemaps.flatten(),
                shapes.flatten(),
            ];
            let fluids = fluids.flatten();

            if changed.iter().all(Option::is_none) && fluids.is_none() {
                continue;
            }

            found.looked_at += entities.len();
            found.entities.extend(
                entities
                    .iter()
                    .enumerate()
                    .filter(|(row, _)| {
                        changed.iter().flatten().any(|rows| rows.is_changed(*row))
                            || fluids.as_ref().is_some_and(|rows| rows.is_added(*row))
                    })
                    .map(|(_, entity)| *entity),
            );
        }

        found
    }
}

fn is_set_down_elsewhere(from: &Place, to: &Place) -> bool {
    DVec3::from(from.at).distance(DVec3::from(to.at)) > METRES_A_STEP_THAT_ARE_A_LEAP
}

fn by_number(entities: EntityHashSet) -> Vec<Entity> {
    let mut entities: Vec<Entity> = entities.into_iter().collect();

    entities.sort_unstable();
    entities
}

pub fn bodies_take_their_places(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    mut forms: ResMut<'_, Forms>,
    whereabouts: Whereabouts<'_, '_>,
    (changes, flattened): (Changes<'_, '_>, Flattened<'_, '_>),
    mut bodies: Query<'_, '_, Bodies<'_>, IsABody>,
    mut solids: Query<'_, '_, Solids<'_>, AsOneThing>,
) {
    for entity in &changes.no_longer_bodies {
        commands
            .entity(entity)
            .remove::<(Embodied, Between, Moving, Walking, Shoved)>();
    }

    for entity in &changes.no_longer_solid {
        commands.entity(entity).remove::<InSolids>();
    }

    let is_laid_anew = physics.is_laid_in(flattened.plane());
    let is_in_a_plane = physics.plane.is_some();
    let mut to_build = physics.lets_go();

    if is_laid_anew {
        to_build.extend(solids.iter().map(|(entity, ..)| entity));
    }

    let asked = changes.asked();

    to_build.extend(asked.to_be_built.entities);

    if forms.is_changed() {
        let cast_anew = forms.bypass_change_detection().take_what_was_cast_anew();

        to_build.extend(
            solids
                .iter()
                .filter(
                    |(
                        _,
                        _,
                        model,
                        (terrain, laid, is_by_itself),
                        tilemap,
                        shape,
                        shard,
                        held,
                        ..,
                    )| {
                        let looks = Looks {
                            model: *model,
                            terrain: *terrain,
                            laid: *laid,
                            is_by_itself: *is_by_itself,
                            tilemap: *tilemap,
                            shape: *shape,
                            shard: *shard,
                        };

                        held.is_some_and(|held| held.waits_for_its_form)
                            || looks.are_of_one_in(&cast_anew)
                    },
                )
                .map(|(entity, ..)| entity),
        );
    }

    let mut sorting = Sorting {
        physics: &mut physics,
        whereabouts: &whereabouts,
        borne: EntityHashMap::default(),
        to_build,
        to_weigh: EntityHashSet::default(),
        to_keep: EntityHashSet::default(),
        held_up: EntityHashSet::default(),
    };
    let (mut made_anew, mut turned) = (Vec::new(), Vec::new());

    for (entity, body, walker, embodied, between) in &mut bodies {
        let is_new = embodied.is_none();
        let is_loose = walker.is_none() && body.as_ref().is_some_and(|body| !body.is_led());
        let handle = embodied.as_ref().map_or_else(
            || sorting.made(entity, walker.is_some(), &mut commands.entity(entity)),
            |embodied| embodied.body,
        );

        sorting.borne.insert(entity, (handle, is_loose));

        if is_new {
            made_anew.push(entity);
        }

        match (walker, body) {
            (Some(walker), _) if is_new || walker.is_added() => {
                sorting.given_legs(entity, handle, &walker);
            }

            (Some(walker), _) if walker.is_changed() || is_laid_anew => {
                sorting.given_other_legs(entity, handle, &walker);
            }

            (None, Some(body)) if is_new || body.is_changed() || is_laid_anew => {
                dressed(
                    &mut sorting.physics.world.bodies[handle],
                    &body,
                    is_in_a_plane,
                );
                sorting.to_weigh.insert(entity);
            }

            _ => {}
        }

        if is_laid_anew && !is_new {
            sorting.is_put_where_it_stands(entity, handle);
        }

        if let Some(mut embodied) = embodied
            && let Ok(place) = whereabouts.places.get(entity)
            && embodied.stood != *place
        {
            if embodied.stood.scale != place.scale {
                made_anew.push(entity);
            }

            if let Some(mut between) = between
                && is_set_down_elsewhere(&embodied.stood, place)
            {
                between.before = place.clone();
            }

            let is_turned = !place.is_turned_as(&embodied.stood);

            embodied.stood = place.clone();
            embodied.lay = sorting.is_put_where_it_stands(entity, handle);

            if is_turned {
                turned.push(entity);
            }
        }
    }

    for entity in made_anew {
        sorting.rebuild_below(entity);
    }

    let held_by = |entity| solids.get(entity).ok()?.7;

    for entity in turned {
        sorting.is_turned_out_below(entity, held_by);
    }

    for top in asked.moved.entities {
        if sorting.borne.contains_key(&top) {
            continue;
        }

        whereabouts.each_below(top, |entity| {
            if let Some((body, _)) = sorting.borne.get(&entity).copied() {
                sorting.is_put_where_it_stands(entity, body);
                sorting.is_turned_out_below(entity, held_by);

                return false;
            }

            if let Ok((_, _, _, _, _, _, _, Some(held), ..)) = solids.get(entity)
                && !sorting.to_build.contains(&entity)
            {
                sorting.placed_anew(entity, held);
            }

            true
        });
    }

    for entity in by_number(mem::take(&mut sorting.to_build)) {
        let Ok((
            _,
            solid,
            model,
            (terrain, laid, is_by_itself),
            tilemap,
            shape,
            shard,
            held,
            walks,
            is_a_fluid,
        )) = solids.get_mut(entity)
        else {
            continue;
        };
        let solid = Solid::said_or_not(solid);

        let looks = Looks {
            model,
            terrain,
            laid,
            is_by_itself,
            tilemap,
            shape,
            shard,
        };

        let is_painted = !walks
            && looks
                .tiles_felt_in_blocks(solid)
                .is_some_and(|tilemap| sorting.painted(entity, (solid, is_a_fluid), tilemap));

        if is_painted {
            continue;
        }

        for (_, solid) in held.iter().flat_map(|held| &held.solids) {
            sorting.physics.world.remove_collider(*solid);
        }

        sorting.physics.lifts_tiles_of(entity);

        let built = if walks {
            InSolids::default()
        } else {
            sorting.built(entity, solid, is_a_fluid, looks, &forms)
        };

        match held {
            Some(mut held) => *held = built,

            None => {
                commands.entity(entity).insert(built);
            }
        }
    }

    sorting.to_keep.extend(sorting.to_weigh.iter().copied());

    for entity in mem::take(&mut sorting.to_weigh) {
        if let Ok((_, Some(body), None, ..)) = bodies.get(entity)
            && let Some((handle, _)) = sorting.borne.get(&entity).copied()
        {
            let is_whole = !sorting.held_up.contains(&entity);
            let made_of = solids
                .get(entity)
                .ok()
                .and_then(|(_, solid, .., shard, _, _, _)| {
                    shard.map(|_| Solid::said_or_not(solid).density)
                });

            if let (Some(density), Some(kilograms)) = (made_of, body.kilograms) {
                sorting.fills_what_it_weighs(entity, handle, f64::from(kilograms / density));
            }

            sorting.weighed(handle, body.into_inner());
            sorting.physics.world.bodies[handle].set_enabled(is_whole);
        }
    }

    for entity in by_number(mem::take(&mut sorting.to_keep)) {
        if let Ok((_, Some(body), None, ..)) = bodies.get(entity)
            && let Some((handle, _)) = sorting.borne.get(&entity).copied()
        {
            sorting.physics.keeps(handle, body.moves_kept());
        }
    }

    for (entity, body, walker, ..) in &bodies {
        if walker.is_none()
            && body.is_some_and(|body| body.is_led())
            && let Some((handle, _)) = sorting.borne.get(&entity).copied()
        {
            let pose = sorting.physics.pose_of(&whereabouts.standing(entity));

            sorting.physics.world.bodies[handle].set_next_kinematic_position(pose);
        }
    }
}

type Told<'a> = (
    &'a Embodied,
    &'a Moving,
    Option<&'a mut Shoved>,
    Option<&'a InSolids>,
);
type Moved<'a> = (Entity, &'a mut Embodied, &'a mut Moving);
type Loose = (With<Body>, Without<Walker>);
type Shards<'a> = (Entity, &'a Shard, &'a ChildOf);

pub fn bodies_are_told(
    mut physics: ResMut<'_, Physics>,
    mut bodies: Query<'_, '_, Told<'_>, Loose>,
) {
    let plane = physics.plane;

    physics.lets_go_of_solids();

    for (embodied, moving, ..) in &bodies {
        if embodied.moved == *moving {
            continue;
        }

        if let Some(body) = physics.world.bodies.get_mut(embodied.body) {
            let Moving { velocity, spin } = moving.felt_in(plane);

            body.set_linvel(vector(velocity.as_dvec3()), true);

            let spin = without_what_is_kept(vector(spin.as_dvec3()), body.locked_axes());

            body.set_angvel(spin, true);
        }
    }

    for (embodied, _, shoved, held) in &mut bodies {
        if let Some(mut shoved) = shoved
            && !shoved.0.is_empty()
        {
            let waits = held.is_some_and(|held| held.waits_for_its_form);

            physics.takes_its_shoves(embodied.body, &mut shoved, waits);
        }
    }
}

pub fn bodies_move(
    mut physics: ResMut<'_, Physics>,
    mut touches: ResMut<'_, Touches>,
    clock: Res<'_, Clock>,
    mut bodies: Query<'_, '_, Moved<'_>, Loose>,
    mut places: Query<'_, '_, &mut Place>,
    (above, there): (Query<'_, '_, &ChildOf>, &Entities),
    (shards, on_wheels): (Query<'_, '_, Shards<'_>>, Query<'_, '_, (), With<Vehicle>>),
) {
    let plane = physics.plane;

    physics.lets_go_of_solids();

    let seconds = clock.passed.as_secs_f64();

    if physics.plane.is_some_and(Plane::is_seen_from_above) {
        let lying: Vec<RigidBodyHandle> = bodies
            .iter()
            .filter(|(entity, embodied, ..)| {
                !on_wheels.contains(*entity) && !physics.afloat.contains(&embodied.body)
            })
            .map(|(_, embodied, ..)| embodied.body)
            .collect();

        physics.grips_what_lies_on_it(lying, seconds);
    }

    let kept_apart = KeptApart::now(&clock, &shards, plane);
    let (heard, events) = Heard::listening(&physics, seconds);

    physics.world.integration_parameters.dt = seconds;

    let drawn = physics.draws_what_swings(seconds);

    physics.goes_a_step(&kept_apart, &heard);
    physics.draws_no_longer(drawn);
    physics.is_pressed_no_longer();
    physics.sleeps_as_lightly_as_ever();

    let touched = physics.takes_what_it_found_to_touch();

    touches.hear(
        &mut physics,
        touched.into_iter().chain(events.try_iter()),
        |entity| there.contains(entity),
    );

    let mut in_order: Vec<(usize, Entity)> = bodies
        .iter()
        .map(|(entity, ..)| {
            let hangs_from = iter::successors(Some(entity), |entity| {
                above.get(*entity).ok().map(ChildOf::parent)
            })
            .skip(1)
            .filter(|above| bodies.contains(*above))
            .count();

            (hangs_from, entity)
        })
        .collect();

    in_order.sort_by_key(|(hangs_from, _)| *hangs_from);

    for (hangs_from, entity) in in_order {
        let Ok((_, mut embodied, mut moving, ..)) = bodies.get_mut(entity) else {
            continue;
        };
        let Some(body) = physics.world.bodies.get(embodied.body) else {
            continue;
        };
        let moves = Moving {
            velocity: near(body.linvel()),
            spin: near(body.angvel()),
        }
        .felt_in(plane);

        let is_where_it_lay = *body.position() == embodied.lay;
        let is_at_rest = is_where_it_lay && moves == *moving && moves == Moving::default();

        if !body.is_dynamic() || (is_at_rest && hangs_from == 0) {
            continue;
        }

        moving.set_if_neq(moves);
        embodied.moved = moves;
        embodied.lay = *body.position();

        let parent = above.get(entity).map_or_else(
            |_| Standing::default(),
            |parent| {
                truly_standing(
                    parent.parent(),
                    |entity| places.get(entity).ok().cloned(),
                    |entity| above.get(entity).ok().map(ChildOf::parent),
                )
            },
        );
        let Ok(mut place) = places.get_mut(entity) else {
            continue;
        };

        let stands = place_after_a_step(physics.plane, &parent, &place, body);

        embodied.stood = stands.clone();
        place.set_if_neq(stands);
    }
}

impl Physics {
    fn takes_its_shoves(&mut self, body: RigidBodyHandle, shoved: &mut Shoved, waits: bool) {
        let plane = self.plane;

        let Some(body) = self.world.bodies.get_mut(body) else {
            return;
        };

        body.recompute_mass_properties_from_colliders(&self.world.colliders);

        if waits && body.mass() == 0.0 {
            return;
        }

        for shove in shoved.0.drain(..) {
            shove.is_taken_by(body, plane);
        }
    }
}

#[cfg(test)]
mod tests;
