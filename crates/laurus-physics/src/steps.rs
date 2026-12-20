use std::{iter, mem};

use bevy_ecs::{
    change_detection::{DetectChanges, DetectChangesMut, Ref},
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    query::{Added, Changed, Has, Or, With, Without},
    system::{Commands, Query, Res, ResMut, SystemParam},
};
use glam::{DQuat, DVec3, Mat3};
use laurus_scene::{Between, Clock, Model, Place, Standing, Strewn, Terrain, truly_standing};

use crate::{
    fluids::Fluid,
    form::{Forms, vector},
    hanging::{Hanging, Whereabouts},
    parts::{Body, Solid, Walker},
    physics::{Embodied, Heard, InSolids, Moving, Physics, Touches, near, pose_of},
    sorting::{Looks, Sorting, dressed},
    walking::Walking,
};

type Bodies<'a> = (
    Entity,
    Option<Ref<'a, Body>>,
    Option<Ref<'a, Walker>>,
    Option<&'a mut Embodied>,
);
type AsOneThing = (With<Solid>, Without<Strewn>);
type Solids<'a> = (
    Entity,
    &'a Solid,
    Option<&'a Model>,
    Option<&'a Terrain>,
    Option<&'a mut InSolids>,
    Has<Walker>,
    Has<Fluid>,
);
type ToBeBuilt = (
    With<Solid>,
    Without<Strewn>,
    Or<(
        Changed<Solid>,
        Changed<Model>,
        Changed<Terrain>,
        Changed<ChildOf>,
        Without<InSolids>,
        Added<Fluid>,
    )>,
);
type PutElsewhere = Or<(Changed<Place>, Changed<ChildOf>)>;
type IsABody = Or<(With<Body>, With<Walker>)>;
type NoLongerABody = (With<Embodied>, Without<Body>, Without<Walker>);
type NoLongerSolid = (With<InSolids>, Or<(Without<Solid>, With<Strewn>)>);

#[derive(SystemParam)]
pub struct Changes<'w, 's> {
    moved: Query<'w, 's, Entity, PutElsewhere>,
    to_build: Query<'w, 's, Entity, ToBeBuilt>,
    no_longer_bodies: Query<'w, 's, Entity, NoLongerABody>,
    no_longer_solid: Query<'w, 's, Entity, NoLongerSolid>,
}

pub fn bodies_take_their_places(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    mut forms: ResMut<'_, Forms>,
    whereabouts: Whereabouts<'_, '_>,
    changes: Changes<'_, '_>,
    mut bodies: Query<'_, '_, Bodies<'_>, IsABody>,
    mut solids: Query<'_, '_, Solids<'_>, AsOneThing>,
) {
    for entity in &changes.no_longer_bodies {
        commands
            .entity(entity)
            .remove::<(Embodied, Between, Moving, Walking)>();
    }

    for entity in &changes.no_longer_solid {
        commands.entity(entity).remove::<InSolids>();
    }

    let mut to_build = physics.lets_go();

    to_build.extend(&changes.to_build);

    if forms.is_changed() {
        let cast_anew = forms.bypass_change_detection().take_what_was_cast_anew();

        to_build.extend(
            solids
                .iter()
                .filter(|(_, _, model, terrain, held, ..)| {
                    let looks = Looks {
                        model: *model,
                        terrain: *terrain,
                    };

                    held.is_some_and(|held| held.waits_for_its_form)
                        || looks.are_of_one_in(&cast_anew)
                })
                .map(|(entity, ..)| entity),
        );
    }

    let mut sorting = Sorting {
        physics: &mut physics,
        whereabouts: &whereabouts,
        borne: EntityHashMap::default(),
        to_build,
        to_weigh: EntityHashSet::default(),
        held_up: EntityHashSet::default(),
    };
    let mut made_anew = Vec::new();

    for (entity, body, walker, embodied) in &mut bodies {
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

            (Some(walker), _) if walker.is_changed() => {
                sorting.given_other_legs(entity, handle, &walker);
            }

            (None, Some(body)) if is_new || body.is_changed() => {
                dressed(&mut sorting.physics.world.bodies[handle], &body);
                sorting.to_weigh.insert(entity);
            }

            _ => {}
        }

        if let Some(mut embodied) = embodied
            && let Ok(place) = whereabouts.places.get(entity)
            && embodied.stood != *place
        {
            if embodied.stood.scale != place.scale {
                made_anew.push(entity);
            }

            embodied.stood = place.clone();
            sorting.is_put_where_it_stands(entity, handle);
        }
    }

    for entity in made_anew {
        sorting.rebuild_below(entity);
    }

    for top in &changes.moved {
        if sorting.borne.contains_key(&top) {
            continue;
        }

        whereabouts.each_below(top, |entity| {
            if let Some((body, _)) = sorting.borne.get(&entity).copied() {
                sorting.is_put_where_it_stands(entity, body);

                return false;
            }

            if let Ok((_, _, _, _, Some(held), ..)) = solids.get(entity)
                && !sorting.to_build.contains(&entity)
            {
                sorting.placed_anew(entity, held);
            }

            true
        });
    }

    for entity in mem::take(&mut sorting.to_build) {
        let Ok((_, solid, model, terrain, held, walks, is_a_fluid)) = solids.get_mut(entity) else {
            continue;
        };

        for (_, solid) in held.iter().flat_map(|held| &held.solids) {
            sorting.physics.world.remove_collider(*solid);
        }

        let built = if walks {
            InSolids::default()
        } else {
            sorting.built(entity, solid, is_a_fluid, Looks { model, terrain }, &forms)
        };

        match held {
            Some(mut held) => *held = built,

            None => {
                commands.entity(entity).insert(built);
            }
        }
    }

    for entity in mem::take(&mut sorting.to_weigh) {
        if let Ok((_, Some(body), None, _)) = bodies.get(entity)
            && let Some((handle, _)) = sorting.borne.get(&entity).copied()
        {
            let is_whole = !sorting.held_up.contains(&entity);

            sorting.weighed(handle, body.into_inner());
            sorting.physics.world.bodies[handle].set_enabled(is_whole);
        }
    }

    for (entity, body, walker, _) in &bodies {
        if walker.is_none()
            && body.is_some_and(|body| body.is_led())
            && let Some((handle, _)) = sorting.borne.get(&entity).copied()
        {
            let pose = pose_of(&whereabouts.standing(entity));

            sorting.physics.world.bodies[handle].set_next_kinematic_position(pose);
        }
    }
}

type Moved<'a> = (Entity, &'a mut Embodied, &'a mut Moving);
type Loose = (With<Body>, Without<Walker>);

pub fn bodies_move(
    mut physics: ResMut<'_, Physics>,
    mut touches: ResMut<'_, Touches>,
    clock: Res<'_, Clock>,
    mut bodies: Query<'_, '_, Moved<'_>, Loose>,
    mut places: Query<'_, '_, &mut Place>,
    above: Query<'_, '_, &ChildOf>,
) {
    for (_, embodied, moving) in &bodies {
        if embodied.moved == *moving {
            continue;
        }

        if let Some(body) = physics.world.bodies.get_mut(embodied.body) {
            body.set_linvel(vector(moving.velocity.as_dvec3()), true);
            body.set_angvel(vector(moving.spin.as_dvec3()), true);
        }
    }

    let (heard, events) = Heard::listening();

    physics.world.integration_parameters.dt = clock.passed.as_secs_f64();
    physics.world.step_with_events(&(), &heard);
    touches.hear(&physics, events.try_iter());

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
        let Ok((_, mut embodied, mut moving)) = bodies.get_mut(entity) else {
            continue;
        };
        let Some(body) = physics.world.bodies.get(embodied.body) else {
            continue;
        };
        let moves = Moving {
            velocity: near(body.linvel()),
            spin: near(body.angvel()),
        };

        let is_at_rest = moves == *moving && moves == Moving::default();

        if !body.is_dynamic() || (is_at_rest && hangs_from == 0) {
            continue;
        }

        moving.set_if_neq(moves);
        embodied.moved = moves;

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
        let pose = body.position();

        let stands = Place {
            scale: place.scale,
            ..parent.place_of(&Standing {
                at: DVec3::from_array(pose.translation.to_array()),
                turned: Mat3::from_quat(DQuat::from_array(pose.rotation.to_array()).as_quat())
                    * (parent.scale() * place.scale),
            })
        };

        embodied.stood = stands.clone();
        place.set_if_neq(stands);
    }
}
