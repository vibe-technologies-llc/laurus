use std::collections::BTreeMap;

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::Without,
    resource::Resource,
    system::{Commands, Query, Res, ResMut},
    world::World,
};
use glam::{DVec2, DVec3, Vec3};
use laurus_navigation::{Crowd, MOST_SEARCHED, Mover, TileAt, Way};
use laurus_physics::{Moving, Walker, Walking};
use laurus_scene::{Clock, Kind as Unit, Place};
use rayon::prelude::*;

use super::tiles::{Kind, Lineage, Navigation};
use crate::verbs::tells_it_and_all_above;

const ARRIVED: &str = "arrived";
const METRES: Unit = Unit::number(0.01, 1000.0, "m");
const MOST_PLANNED_IN_A_STEP: usize = 16;
const STEPS_BEFORE_A_WAY_SHORT_OF_IT_IS_SOUGHT_AGAIN: u64 = 60;
const STEPS_JUDGED_OVER: u64 = 30;
const SHARE_OF_THE_PACE_THAT_IS_NOT_STUCK: f64 = 0.2;
const CORNER_REACHED_WITHIN: f64 = 0.3;
const SLOWS_WITHIN_SECONDS: f64 = 0.4;
const DEGREES_TURNED_IN_A_SECOND: f64 = 360.0;
const LEAST_SPEED_TURNED_TO: f64 = 0.1;

laurus_scene::part! {
    "navigates" => Navigates says "Lets a walker be sent somewhere and led there around what stands in its way." {
        to: Option<[f64; 3]> = None, Unit::Place, "Where the walker is sent, or nowhere while it stands.";
        speed: f32 = 1.4, Unit::number(0.0, 100.0, "m/s"), "How fast it goes, in metres a second.";
        radius: Option<f32> = None, METRES, "How far it keeps from the others of a crowd, or half its walker's width.";
        within: f32 = 0.25, METRES, "How near the place it was sent counts as arrived, in metres.";
        arrived: bool = false, Unit::Flag, "Whether it has come where it was sent, which a save keeps.";
    }
}

#[derive(Clone, Debug, Default)]
struct Heading {
    goal: Option<DVec3>,
    way: Option<Way>,
    next: usize,
    laid: Vec<(TileAt, Option<u64>)>,
    planned_at: u64,
    velocity: DVec2,
    judged_at: u64,
    judged_from: DVec3,
    is_stuck: bool,
}

#[derive(Default, Resource)]
pub struct Headings(BTreeMap<Entity, Heading>);

struct Agent {
    entity: Entity,
    kind: Kind,
    feet: DVec3,
    goal: Option<DVec3>,
    speed: f64,
    radius: f64,
    height: f64,
    within: f64,
}

type Agents<'a> = (
    Entity,
    &'a Walker,
    &'a mut Navigates,
    &'a mut Walking,
    &'a mut Place,
    Option<&'a ChildOf>,
);
type Others<'a> = (Entity, &'a Walker, &'a Place, Option<&'a Moving>);

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Heading {
    fn needs_a_way(&self, navigation: &Navigation, kind: &Kind, step: u64) -> bool {
        let Some(mesh) = navigation.mesh_of(kind) else {
            return false;
        };
        let Some(way) = &self.way else {
            return true;
        };

        self.is_stuck
            || self
                .laid
                .iter()
                .any(|(tile, laid)| mesh.laid_as(*tile) != *laid)
            || (!way.reaches
                && step >= self.planned_at + STEPS_BEFORE_A_WAY_SHORT_OF_IT_IS_SOUGHT_AGAIN)
    }

    fn takes(&mut self, way: Option<Way>, navigation: &Navigation, kind: &Kind, step: u64) {
        let laid = navigation.mesh_of(kind).map(|mesh| {
            way.iter()
                .flat_map(Way::tiles)
                .map(|tile| (tile, mesh.laid_as(tile)))
                .collect()
        });

        self.laid = laid.unwrap_or_default();
        self.way = way;
        self.next = 1;
        self.planned_at = step;
        self.is_stuck = false;
    }

    fn wanted(&mut self, agent: &Agent) -> (DVec2, bool) {
        let Some(way) = &self.way else {
            return (DVec2::ZERO, false);
        };
        let last = way.points.len().saturating_sub(1);

        while self.next < last {
            let (from, to) = (flat(way.points[self.next - 1]), flat(way.points[self.next]));

            let along = to - from;
            let gone =
                (flat(agent.feet) - from).dot(along) / along.length_squared().max(f64::EPSILON);

            if flat(agent.feet).distance(to) > CORNER_REACHED_WITHIN && gone < 1.0 {
                break;
            }

            self.next += 1;
        }

        let Some(toward) = way.points.get(self.next) else {
            return (DVec2::ZERO, way.reaches);
        };
        let left = flat(*toward) - flat(agent.feet);
        let is_the_end = self.next >= last;

        if is_the_end
            && left.length() <= agent.within
            && (toward.y - agent.feet.y).abs() < agent.height
        {
            return (DVec2::ZERO, way.reaches);
        }

        let pace = if is_the_end {
            agent.speed.min(left.length() / SLOWS_WITHIN_SECONDS)
        } else {
            agent.speed
        };

        (left.normalize_or_zero() * pace, false)
    }

    fn judge(&mut self, feet: DVec3, speed: f64, step: u64, seconds: f64) {
        if step < self.judged_at + STEPS_JUDGED_OVER {
            return;
        }

        let over = (step - self.judged_at) as f64 * seconds;
        let gone = flat(feet).distance(flat(self.judged_from));

        self.is_stuck = self.velocity.length() > speed * SHARE_OF_THE_PACE_THAT_IS_NOT_STUCK
            && gone < speed * SHARE_OF_THE_PACE_THAT_IS_NOT_STUCK * over;
        self.judged_at = step;
        self.judged_from = feet;
    }
}

pub(crate) fn turned_toward(bearing: f32, velocity: DVec2, seconds: f64) -> f32 {
    if velocity.length() < LEAST_SPEED_TURNED_TO {
        return bearing;
    }

    let wanted = velocity.x.atan2(-velocity.y).to_degrees();
    let apart = (wanted - f64::from(bearing) + 540.0).rem_euclid(360.0) - 180.0;
    let most = DEGREES_TURNED_IN_A_SECOND * seconds;

    (f64::from(bearing) + apart.clamp(-most, most)) as f32
}

pub fn agents_go(
    mut commands: Commands<'_, '_>,
    (clock, navigation): (Res<'_, Clock>, Res<'_, Navigation>),
    mut headings: ResMut<'_, Headings>,
    mut agents: Query<'_, '_, Agents<'_>>,
    others: Query<'_, '_, Others<'_>, Without<Navigates>>,
    lineage: Lineage<'_, '_>,
) {
    let step = clock.steps;
    let seconds = f64::from(clock.seconds());

    let mut found: Vec<Agent> = agents
        .iter()
        .map(|(entity, walker, navigates, _, place, parent)| Agent {
            entity,
            kind: Kind::of(walker),
            feet: lineage.feet_of(entity, place, parent),
            goal: navigates.to.map(DVec3::from),
            speed: f64::from(navigates.speed),
            radius: f64::from(navigates.radius.unwrap_or(walker.width / 2.0)),
            height: f64::from(walker.height),
            within: f64::from(navigates.within),
        })
        .collect();

    found.sort_by_key(|agent| agent.entity);
    headings.0.retain(|entity, _| agents.contains(*entity));

    let mut stopped = Vec::new();

    for agent in &found {
        let heading = headings.0.entry(agent.entity).or_default();

        if heading.goal != agent.goal {
            if agent.goal.is_none() {
                stopped.push(agent.entity);
            }

            *heading = Heading {
                goal: agent.goal,
                judged_at: step,
                judged_from: agent.feet,
                ..Heading::default()
            };

            if let Ok((.., mut navigates, _, _, _)) = agents.get_mut(agent.entity) {
                navigates.arrived = false;
            }
        }
    }

    let asked: Vec<&Agent> = found
        .iter()
        .filter(|agent| {
            agent.goal.is_some()
                && headings.0[&agent.entity].needs_a_way(&navigation, &agent.kind, step)
        })
        .take(MOST_PLANNED_IN_A_STEP)
        .collect();
    let ways: Vec<(Entity, Option<Way>)> = asked
        .par_iter()
        .map(|agent| {
            let way = navigation
                .mesh_of(&agent.kind)
                .and_then(|mesh| mesh.way_toward(agent.feet, agent.goal?, MOST_SEARCHED).ok());

            (agent.entity, way)
        })
        .collect();

    for (entity, way) in ways {
        if let Some(agent) = found.iter().find(|agent| agent.entity == entity) {
            headings
                .0
                .entry(entity)
                .or_default()
                .takes(way, &navigation, &agent.kind, step);
        }
    }

    let mut movers = Vec::new();
    let mut led = Vec::new();
    let mut arriving = Vec::new();

    for agent in &found {
        let heading = headings.0.entry(agent.entity).or_default();
        let is_led = agent.goal.is_some()
            && agents
                .get(agent.entity)
                .is_ok_and(|(_, _, navigates, ..)| !navigates.arrived);

        let (wanted, arrives) = if is_led {
            heading.wanted(agent)
        } else {
            (DVec2::ZERO, false)
        };

        if arrives {
            arriving.push(agent.entity);
        }

        led.push(is_led && !arrives);
        movers.push(Mover {
            at: agent.feet,
            velocity: heading.velocity,
            wanted,
            radius: agent.radius,
            height: agent.height,
            fastest: agent.speed,
            gives_way: is_led && !arrives,
        });
    }

    let mut others: Vec<_> = others.iter().collect();

    others.sort_by_key(|(entity, ..)| *entity);
    movers.extend(others.into_iter().map(|(_, walker, place, moving)| {
        let velocity = flat(
            moving
                .map_or(Vec3::ZERO, |moving| moving.velocity)
                .as_dvec3(),
        );

        Mover {
            at: DVec3::from(place.at),
            velocity,
            wanted: velocity,
            radius: f64::from(walker.width / 2.0),
            height: f64::from(walker.height),
            fastest: velocity.length(),
            gives_way: false,
        }
    }));

    let steered = Crowd::default().steered(&movers, seconds);

    for ((agent, is_led), velocity) in found.iter().zip(led).zip(steered) {
        let heading = headings.0.entry(agent.entity).or_default();
        let Ok((_, _, mut navigates, mut walking, mut place, _)) = agents.get_mut(agent.entity)
        else {
            continue;
        };

        if stopped.contains(&agent.entity) || arriving.contains(&agent.entity) {
            walking.wanted = Vec3::ZERO;
        }

        if arriving.contains(&agent.entity) {
            navigates.arrived = true;

            let entity = agent.entity;

            commands.queue(move |world: &mut World| tells_it_and_all_above(world, entity, ARRIVED));
        }

        if !is_led {
            heading.velocity = DVec2::ZERO;

            continue;
        }

        heading.velocity = velocity;
        heading.judge(agent.feet, agent.speed, step, seconds);
        walking.wanted = Vec3::new(velocity.x as f32, 0.0, velocity.y as f32);

        let bearing = turned_toward(place.bearing, velocity, seconds);

        if bearing != place.bearing {
            place.bearing = bearing;
        }
    }
}
