use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_navigation::{Able, Mesh, Mover, Oncoming, Seen};
use laurus_physics::{Comes, Physics};

const MOST_ROUNDS_HEEDED_BY_ALL: usize = 128;
const MOST_ROUNDS_HEEDED_BY_ONE: usize = 16;
const HEEDED_WITHIN: f64 = 6.0;
const SECONDS_OF_ITS_WAY_HEEDED: f64 = 2.0;
const LOW_ENOUGH_TO_BE_UNDER_THE_FEET: f64 = 0.05;
const SECONDS_OF_A_STEP_ASIDE_FELT_FOR: f64 = 0.25;
const SHARE_OF_A_RADIUS_OFF_THE_MESH: f64 = 0.8;

#[derive(Clone, Copy, Debug)]
pub struct Comer {
    pub comes: Comes,
    pub mover: Mover,
}

#[derive(Clone, Copy)]
pub struct Meets<'a> {
    pub physics: &'a Physics,
    pub passes: &'a str,
    pub borne_by: &'a [Entity],
    pub feet: DVec3,
    pub height: f64,
    pub step: f64,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Comer {
    fn of(comes: Comes, seen: Seen) -> Self {
        let velocity = flat(seen.laid(comes.velocity));
        let (lowest, height) = match seen {
            Seen::InDepth => (comes.lowest, comes.highest - comes.lowest),
            Seen::FromTheSide | Seen::FromAbove => (0.0, f64::INFINITY),
        };

        Self {
            comes,
            mover: Mover {
                at: seen.laid(comes.middle).with_y(lowest),
                velocity,
                wanted: velocity,
                radius: comes.round,
                height,
                fastest: velocity.length(),
                gives_way: false,
            },
        }
    }

    fn away_from(&self, feet: DVec3) -> f64 {
        let ahead = self.mover.velocity.length() * SECONDS_OF_ITS_WAY_HEEDED;

        flat(self.mover.at).distance(flat(feet)) - self.mover.radius - ahead
    }
}

impl Meets<'_> {
    pub fn is_in_the_way(&self, comer: &Comer) -> bool {
        let Mover { at, height, .. } = comer.mover;
        let highest_underfoot = if comer.comes.is_loose {
            LOW_ENOUGH_TO_BE_UNDER_THE_FEET
        } else {
            self.step.max(LOW_ENOUGH_TO_BE_UNDER_THE_FEET)
        };

        let is_over_the_head = at.y >= self.feet.y + self.height;
        let is_under_the_feet = at.y + height <= self.feet.y + highest_underfoot;
        let is_its_own = self.borne_by.contains(&comer.comes.body);

        !is_over_the_head
            && !is_under_the_feet
            && !is_its_own
            && self.physics.is_stopped_by(&comer.comes, self.passes)
    }

    pub fn heeded(&self, comers: &[Comer]) -> Vec<Oncoming> {
        let mut near: Vec<(f64, &Comer)> = comers
            .iter()
            .map(|comer| (comer.away_from(self.feet), comer))
            .filter(|(away, comer)| *away < HEEDED_WITHIN && self.is_in_the_way(comer))
            .collect();

        near.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        near.truncate(MOST_ROUNDS_HEEDED_BY_ONE);

        let mut things: Vec<(Entity, Oncoming)> = Vec::new();

        for (_, comer) in near {
            let body = comer.comes.body;

            match things.iter_mut().find(|(known, _)| *known == body) {
                Some((_, thing)) => thing.rounds.push(comer.mover),

                None => things.push((
                    body,
                    Oncoming {
                        rounds: vec![comer.mover],
                    },
                )),
            }
        }

        things.into_iter().map(|(_, thing)| thing).collect()
    }
}

pub fn comers_near(physics: &Physics, seen: Seen, near: &[DVec3]) -> Vec<Comer> {
    if near.is_empty() || seen == Seen::FromTheSide {
        return Vec::new();
    }

    let mut found: Vec<(f64, Comer)> = physics
        .what_comes()
        .into_iter()
        .map(|comes| Comer::of(comes, seen))
        .map(|comer| {
            let away = near
                .iter()
                .map(|feet| comer.away_from(*feet))
                .fold(f64::INFINITY, f64::min);

            (away, comer)
        })
        .filter(|(away, _)| *away < HEEDED_WITHIN)
        .collect();

    found.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    found.truncate(MOST_ROUNDS_HEEDED_BY_ALL);
    found.into_iter().map(|(_, comer)| comer).collect()
}

pub fn kept_on_the_ground(mesh: &Mesh, feet: DVec3, radius: f64, steered: DVec2) -> DVec2 {
    let goes = steered * SECONDS_OF_A_STEP_ASIDE_FELT_FOR;
    let at = feet + DVec3::new(goes.x, 0.0, goes.y);

    let ground_by = |at: DVec3| mesh.nearest(at).map(|(_, on)| on);
    let off_by = |at: DVec3| ground_by(at).map_or(f64::INFINITY, |on| flat(on).distance(flat(at)));
    let is_off = off_by(at);

    if is_off <= radius * SHARE_OF_A_RADIUS_OFF_THE_MESH || is_off <= off_by(feet) {
        return steered;
    }

    ground_by(at).map_or(DVec2::ZERO, |on| {
        ((flat(on) - flat(feet)) / SECONDS_OF_A_STEP_ASIDE_FELT_FOR)
            .clamp_length_max(steered.length())
    })
}

pub fn kept_off_what_is_never_walked(
    mesh: &Mesh,
    able: &Able,
    feet: DVec3,
    steered: DVec2,
) -> DVec2 {
    let goes = steered * SECONDS_OF_A_STEP_ASIDE_FELT_FOR;
    let at = feet + DVec3::new(goes.x, 0.0, goes.y);

    let is_never = |at: DVec3| mesh.is_on_what_is_never_walked(able, at);

    if is_never(feet) || !is_never(at) {
        return steered;
    }

    mesh.nearest_walked(able, at).map_or(DVec2::ZERO, |on| {
        ((flat(on) - flat(feet)) / SECONDS_OF_A_STEP_ASIDE_FELT_FOR)
            .clamp_length_max(steered.length())
    })
}
