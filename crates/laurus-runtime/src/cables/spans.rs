use bevy_ecs::{entity::Entity, hierarchy::Children, world::World};
use glam::DVec3;
use laurus_core::MOST_POINTS;
use laurus_physics::{Catenary, Plane, Rope, joint_of};
use laurus_scene::{Id, Known, Standing};

use super::Cable;
use crate::{cutscenes::points_of, motion::stands_now};

const LONGER_THAN_ITS_WAY: f64 = 1.02;
const METRES_ONE_HANGS_WHOSE_LENGTH_IS_NOT_SAID: f64 = 2.0;
const PLACES_A_WAY_IS_TOLD_BY: u32 = 24;
const SHORTEST_PIECE: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub by: Entity,
    pub at: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub from: Option<Held>,
    pub to: Option<Held>,
    pub begins: DVec3,
    pub metres: f64,
    pub falls: DVec3,
    pub link: usize,
    pub of_the_link: [f64; 2],
    pub metres_before: f64,
    pub ends_the_way: bool,
    pub metres_a_unit: f64,
    pub parted: Option<f32>,
}

fn length_of(cable: &Cable, rope: Option<&Rope>, scale: f64) -> Option<f64> {
    cable
        .length
        .map(|length| f64::from(length) * scale)
        .or(rope.map(|rope| f64::from(rope.length)))
}

fn falls_in(plane: Option<Plane>, apart: DVec3) -> DVec3 {
    match plane {
        Some(plane) if plane.is_seen_from_above() => apart
            .cross(DVec3::Z)
            .try_normalize()
            .unwrap_or(DVec3::NEG_Y),

        _ => DVec3::NEG_Y,
    }
}

impl Span {
    pub fn holders(&self) -> impl Iterator<Item = Held> {
        [self.from, self.to].into_iter().flatten()
    }

    pub fn is_held_as(&self, other: &Self) -> bool {
        let by = |span: &Self| [span.from, span.to].map(|held| held.map(|held| held.by));

        by(self) == by(other)
    }

    pub fn is_a_piece_of_its_link(&self) -> bool {
        self.of_the_link != [0.0, 1.0]
    }

    pub fn is_the_same_piece(&self, other: &Self) -> bool {
        self.link == other.link
            && self.is_held_as(other)
            && self.is_a_piece_of_its_link() == other.is_a_piece_of_its_link()
            && (!self.is_a_piece_of_its_link() || self.parted == other.parted)
    }

    pub fn metres_of_its_link(&self) -> f64 {
        self.metres / (self.of_the_link[1] - self.of_the_link[0])
    }

    pub fn apart(&self) -> Option<f64> {
        self.from
            .zip(self.to)
            .map(|(from, to)| to.at.distance(from.at))
    }

    pub fn pivot(&self) -> DVec3 {
        self.from.or(self.to).map_or(self.begins, |held| held.at)
    }

    pub fn hangs_toward(&self, falls: DVec3) -> Catenary {
        match (self.from, self.to) {
            (Some(from), Some(to)) => Catenary::between([from.at, to.at], self.metres, falls),
            (None, Some(to)) => Catenary::loose_by_its_end(to.at, self.metres, falls),

            _ => Catenary::loose(self.pivot(), self.metres, falls),
        }
    }

    pub fn hangs(&self) -> Catenary {
        self.hangs_toward(self.falls)
    }

    pub fn way(&self) -> Vec<DVec3> {
        let hangs = self.hangs();

        (0..=PLACES_A_WAY_IS_TOLD_BY)
            .map(|place| hangs.at(f64::from(place) / f64::from(PLACES_A_WAY_IS_TOLD_BY)))
            .collect()
    }

    fn parted_at(self, metres: f64) -> [Option<Self>; 2] {
        let cut = metres.clamp(0.0, self.metres);
        let share = if self.metres > 0.0 {
            cut / self.metres
        } else {
            0.0
        };

        let first = (cut > SHORTEST_PIECE).then_some(Self {
            to: None,
            metres: cut,
            of_the_link: [0.0, share],
            ..self
        });
        let last = (self.metres - cut > SHORTEST_PIECE).then(|| Self {
            from: None,
            begins: self.hangs().at(share),
            metres: self.metres - cut,
            of_the_link: [share, 1.0],
            ..self
        });

        [first, last]
    }
}

fn parted(links: Vec<Span>) -> Vec<Span> {
    links
        .into_iter()
        .flat_map(|link| {
            let at = link
                .parted
                .map(|parted| f64::from(parted) * link.metres_a_unit - link.metres_before);

            match at {
                Some(at)
                    if (at < link.metres || link.ends_the_way)
                        && (at >= 0.0 || link.metres_before == 0.0) =>
                {
                    link.parted_at(at)
                }

                _ => [Some(link), None],
            }
        })
        .flatten()
        .collect()
}

pub fn spans_of(world: &World, entity: Entity, stands: impl Fn(Entity) -> Standing) -> Vec<Span> {
    let Some(cable) = world.get::<Cable>(entity) else {
        return Vec::new();
    };
    let mut spans = parted(links_of(world, entity, cable, stands));

    if !cable.meets_solids {
        spans.retain(|span| span.from.is_some() || span.to.is_some());
    }

    spans
}

pub fn hangs_from_its_own_place(world: &World, entity: Entity) -> Option<Held> {
    let is_by_itself =
        world.get::<Children>(entity).is_none() && world.get::<Rope>(entity).is_none();

    is_by_itself.then(|| {
        let at = stands_now(world, entity).at;
        let is_in_a_plane = Plane::of_the_world(world).is_some();

        Held {
            by: entity,
            at: if is_in_a_plane { at.with_z(0.0) } else { at },
        }
    })
}

pub fn longest_by_itself(world: &World, entity: Entity) -> f64 {
    let scale = f64::from(stands_now(world, entity).scale());

    world
        .get::<Cable>(entity)
        .and_then(|cable| length_of(cable, None, scale))
        .unwrap_or(METRES_ONE_HANGS_WHOSE_LENGTH_IS_NOT_SAID * scale)
}

pub fn links_of(
    world: &World,
    entity: Entity,
    cable: &Cable,
    stands: impl Fn(Entity) -> Standing,
) -> Vec<Span> {
    let plane = Plane::of_the_world(world);
    let own = stands(entity);
    let scale = f64::from(own.scale());

    let held = |by: Entity| {
        let at = stands(by).at;

        Held {
            by,
            at: if plane.is_some() { at.with_z(0.0) } else { at },
        }
    };
    let link = |from: Held, to: Option<Held>, metres: f64, falls: DVec3| Span {
        from: Some(from),
        to,
        begins: from.at,
        metres,
        falls,
        link: 0,
        of_the_link: [0.0, 1.0],
        metres_before: 0.0,
        ends_the_way: true,
        metres_a_unit: scale,
        parted: cable.parted,
    };
    let loose = |from: Held, metres: Option<f64>| {
        let falls = if plane.is_some_and(Plane::is_seen_from_above) {
            (own.turned.as_dmat3() * DVec3::NEG_Y)
                .with_z(0.0)
                .normalize_or(DVec3::NEG_Y)
        } else {
            DVec3::NEG_Y
        };

        link(
            from,
            None,
            metres.unwrap_or(METRES_ONE_HANGS_WHOSE_LENGTH_IS_NOT_SAID * scale),
            falls,
        )
    };
    let between = |from: Held, to: Held, metres: f64| {
        link(from, Some(to), metres, falls_in(plane, to.at - from.at))
    };

    let rope = world.get::<Rope>(entity);
    let metres = length_of(cable, rope, scale);

    if cable.parted.is_none() && rope.is_some_and(|rope| rope.is_broken) {
        return vec![loose(held(entity), metres)];
    }

    let hang_from_it: Vec<Entity> = rope
        .and_then(|_| joint_of(world, entity))
        .map(|joint| {
            joint
                .holds
                .iter()
                .filter_map(|hold| hold.other.map(|end| end.of))
                .collect()
        })
        .unwrap_or_default();

    if !hang_from_it.is_empty() {
        let from = held(entity);

        return hang_from_it
            .into_iter()
            .map(held)
            .enumerate()
            .map(|(number, to)| {
                let apart = from.at.distance(to.at);
                let metres = match cable.parted {
                    Some(_) => metres.unwrap_or(apart),
                    None => metres.unwrap_or(apart).max(apart),
                };

                Span {
                    link: number,
                    metres_a_unit: 1.0,
                    ..between(from, to, metres)
                }
            })
            .collect();
    }

    let mut is_missing_its_end = false;

    let to = match Id::new(&cable.to) {
        Some(id) => {
            let found = world
                .get_resource::<Known>()
                .and_then(|known| known.found_from(world.get::<Id>(entity), &id));

            match found.filter(|found| world.get::<Standing>(*found).is_some()) {
                Some(found) => Some(held(found)),

                None if cable.parted.is_some() => {
                    is_missing_its_end = true;

                    None
                }

                None => return Vec::new(),
            }
        }

        None => None,
    };
    let mut ends: Vec<Held> = points_of(world, entity)
        .into_iter()
        .take(MOST_POINTS)
        .map(|(point, _)| held(point))
        .collect();

    if ends.is_empty() {
        ends.push(held(entity));
    }

    ends.extend(to);

    if let [only] = ends[..] {
        return vec![loose(only, metres)];
    }

    let way: f64 = ends
        .windows(2)
        .map(|ends| ends[0].at.distance(ends[1].at))
        .sum();
    let longer = match metres {
        _ if is_missing_its_end => 1.0,
        Some(metres) => (metres / way).max(1.0),
        None => LONGER_THAN_ITS_WAY,
    };

    let mut links: Vec<Span> = ends
        .windows(2)
        .map(|ends| {
            let apart = ends[0].at.distance(ends[1].at);
            let metres = if way > 0.0 {
                apart * longer
            } else {
                metres.unwrap_or_default() / (ends.len() - 1) as f64
            };

            between(ends[0], ends[1], metres)
        })
        .collect();

    if is_missing_its_end && let Some(last) = ends.last() {
        let left = metres.map_or(
            METRES_ONE_HANGS_WHOSE_LENGTH_IS_NOT_SAID * scale,
            |metres| metres - way,
        );

        if left > SHORTEST_PIECE {
            links.push(loose(*last, Some(left)));
        }
    }

    let many = links.len();
    let mut before = 0.0;

    for (number, link) in links.iter_mut().enumerate() {
        link.link = number;
        link.metres_before = before;
        link.ends_the_way = number + 1 == many;
        before += link.metres;
    }

    links
}
