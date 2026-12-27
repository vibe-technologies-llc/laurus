use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_navigation::Link;

use super::{crossings::Placed, tiles::REACH_OF_AN_AGENT};

const LEAST_METRES_ALONG_THAT_FACE_A_WAY: f64 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct Stander {
    pub feet: DVec3,
    pub radius: f64,
    pub height: f64,
}

#[derive(Debug, Default)]
pub struct Standers(BTreeMap<Entity, Stander>);

impl Standers {
    pub fn stands(&mut self, entity: Entity, stander: Stander) {
        self.0.insert(entity, stander);
    }

    pub fn moves(&mut self, entity: Entity, to: DVec3) {
        if let Some(stander) = self.0.get_mut(&entity) {
            stander.feet = to;
        }
    }

    pub fn is_taken(&self, by: Entity, at: DVec3, radius: f64, height: f64) -> bool {
        self.0.iter().any(|(entity, other)| {
            let apart = other.feet - at;

            *entity != by
                && apart.with_y(0.0).length() < radius + other.radius
                && -other.height < apart.y
                && apart.y < height
        })
    }
}

pub fn faces(link: &Link) -> Option<f32> {
    let along: DVec2 = link.along();

    (along.length() >= LEAST_METRES_ALONG_THAT_FACE_A_WAY)
        .then(|| along.x.atan2(-along.y).to_degrees() as f32)
}

pub fn lays_about_passages(near: &mut Vec<DVec3>, placed: &BTreeMap<Entity, Placed>) {
    let mut ways: Vec<(DVec3, DVec3)> = placed.values().flat_map(Placed::passage_ways).collect();

    loop {
        let before = ways.len();

        ways.retain(|(from, to)| {
            let is_reached = near
                .iter()
                .any(|at| at.with_y(0.0).distance(from.with_y(0.0)) <= REACH_OF_AN_AGENT);

            if is_reached {
                near.push(*to);
            }

            !is_reached
        });

        if ways.len() == before {
            break;
        }
    }
}
