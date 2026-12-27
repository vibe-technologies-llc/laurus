use std::collections::{BTreeMap, VecDeque};

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    system::{Query, SystemParam},
};
use glam::DVec3;
use laurus_navigation::{By, End, LinkId, Seen, Shape, Sought};
use laurus_physics::{Body, Deck, Embodied, Physics};
use laurus_scene::{Kind as Unit, Place, Standing, truly_standing};

use super::lifts::Shafts;

pub const WALK: &str = "walk";
pub const DOOR: &str = "door";
pub const CLIMB: &str = "climb";
pub const DROP: &str = "drop";
pub const LEAP: &str = "leap";
pub const VAULT: &str = "vault";
pub const LIFT: &str = "lift";
pub const ROPE: &str = "rope";
pub const PASSAGE: &str = "passage";

const GROUND_IS_BELOW_WITHIN: f64 = 1.0;
const A_DOOR_IS_THICK: f64 = 0.2;
const A_DOOR_GOES_UNDER_THE_GROUND_BY: f64 = 0.5;
const A_DOOR_STANDS_HIGH: f64 = 2.0;
const METRES_BETWEEN_PLACES_FELT_IN_A_DOORWAY: f64 = 0.1;
const RADII_KEPT_FREE_IN_A_DOORWAY: f64 = 1.5;
const MORE_KEPT_FREE_IN_A_DOORWAY: f64 = 0.05;
const CORNERS_OF_THE_FACES_OF_A_BOX: [[usize; 3]; 12] = [
    [0, 2, 1],
    [1, 2, 3],
    [4, 5, 6],
    [5, 7, 6],
    [0, 1, 4],
    [1, 5, 4],
    [2, 6, 3],
    [3, 6, 7],
    [0, 4, 2],
    [2, 4, 6],
    [1, 3, 5],
    [3, 7, 5],
];

laurus_scene::part! {
    "crossing" => Crossing says "Leads walkers sent somewhere from where it stands to its other end, where the ground alone would not." {
        to: [f64; 3] = [0.0, 0.0, -2.0], Unit::Place, "Where its other end is, from its own place, in metres.";
        by: String = WALK.to_owned(), Unit::OneOf(&[WALK, DOOR, CLIMB, DROP, LEAP, VAULT, LIFT, PASSAGE]), "How one gets over it: walk, door, which keeps everyone else from its middle and is told of who comes and waited for, climb, drop, leap, vault or lift: the first led body below this in the tree, which a script moves between two floors with an end beside it on each, and which is waited for, ridden and told of who asks_to_pass, or passage: whoever comes to it is set down at once at its other end, however far off, facing the way it leads on, once nobody stands there.";
        goes_back: bool = true, Unit::Flag, "Whether it is crossed from its other end too, which a drop never is.";
        shut: bool = false, Unit::Flag, "Whether nobody is led over it now.";
        costs: f32 = 0.0, Unit::number(0.0, 10_000.0, "m"), "How much further than it is it counts as when ways are compared, in metres.";
        within: f32 = 1.0, Unit::number(0.05, 10.0, "m"), "How far from each end ground to stand on is looked for, in metres.";
        serves: String = String::new(), Unit::Text, "The layers of the walkers it is for, named with commas between, or everyone where none is named.";
    },
    shown: {
        "" [to as "Other end", by as "Crossed by", goes_back as "Both ways", shut as "Is shut"]
        "Choice" [costs as "Costs more" in 0.0 .. 100.0, within as "Looks within", serves as "Only for"]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed {
    pub sought: Sought,
    pub serves: String,
    pub is_shut: bool,
    pub shaft: Option<[DVec3; 8]>,
}

#[derive(SystemParam)]
pub struct Crossings<'w, 's> {
    placed: Query<'w, 's, (Entity, &'static Crossing)>,
    places: Query<'w, 's, &'static Place>,
    above: Query<'w, 's, &'static ChildOf>,
    below: Query<'w, 's, &'static Children>,
    bodies: Query<'w, 's, (&'static Body, Option<&'static Embodied>)>,
}

pub(super) const fn said(by: By) -> &'static str {
    match by {
        By::Walk => WALK,
        By::Door => DOOR,
        By::Climb => CLIMB,
        By::Drop => DROP,
        By::Leap => LEAP,
        By::Vault => VAULT,
        By::Lift => LIFT,
        By::Rope => ROPE,
        By::Passage => PASSAGE,
    }
}

fn named(by: &str) -> By {
    match by {
        DOOR => By::Door,
        CLIMB => By::Climb,
        DROP => By::Drop,
        LEAP => By::Leap,
        VAULT => By::Vault,
        LIFT => By::Lift,
        PASSAGE => By::Passage,
        _ => By::Walk,
    }
}

fn off_the_side_of([least, most]: [DVec3; 2], leaf: &[DVec3; 8], at: DVec3) -> f64 {
    let from = leaf[0];
    let at = at.with_y(at.y.max(least.y).min(most.y));

    let nearest = [leaf[1], leaf[3], leaf[4]]
        .into_iter()
        .map(|corner| corner - from)
        .map(|side| {
            let share = (at - from).dot(side) / side.length_squared().max(f64::EPSILON);

            side * share.clamp(0.0, 1.0)
        })
        .sum::<DVec3>()
        + from;

    (nearest - at).with_y(0.0).length()
}

fn names(text: &str) -> impl Iterator<Item = &str> {
    text.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

impl Placed {
    fn of(crossing: &Crossing, standing: &Standing, seen: Seen) -> Self {
        let end = |at: DVec3| End {
            at: seen.laid(at),
            across: f64::from(crossing.within),
            below: GROUND_IS_BELOW_WITHIN,
            above: GROUND_IS_BELOW_WITHIN,
        };

        let by = named(&crossing.by);
        let beyond = standing.with(&Place {
            at: crossing.to,
            ..Place::default()
        });

        Self {
            sought: Sought {
                from: end(standing.at),
                to: end(beyond.at),
                by,
                over: 0.0,
                costs: f64::from(crossing.costs),
                goes_back: crossing.goes_back && by != By::Drop,
                in_front_at: None,
            },
            serves: crossing.serves.clone(),
            is_shut: crossing.shut || by == By::Lift,
            shaft: None,
        }
    }

    fn is_ridden_by(&mut self, shaft: Option<[DVec3; 8]>, is_shut: bool) {
        self.is_shut = is_shut || shaft.is_none();
        self.shaft = shaft;
    }

    fn is_somewhere(&self) -> bool {
        let Sought {
            from, to, costs, ..
        } = &self.sought;

        from.at.is_finite()
            && to.at.is_finite()
            && from.across.is_finite()
            && costs.is_finite()
            && *costs >= 0.0
    }

    fn corners_of_the_door(&self) -> Option<[DVec3; 8]> {
        if self.sought.by != By::Door {
            return None;
        }

        let (from, to) = (self.sought.from.at, self.sought.to.at);

        let along = (to - from).with_y(0.0).try_normalize()?;

        let across = DVec3::new(-along.z, 0.0, along.x) * self.sought.from.across;
        let through = along * A_DOOR_IS_THICK / 2.0;
        let lowest = from.midpoint(to) - DVec3::Y * A_DOOR_GOES_UNDER_THE_GROUND_BY;
        let up = DVec3::Y * (A_DOOR_GOES_UNDER_THE_GROUND_BY + A_DOOR_STANDS_HIGH);

        let corner = |bits: usize| {
            let signed = |bit: usize| if bits & bit == 0 { -1.0 } else { 1.0 };
            let raised = if bits & 4 == 0 { 0.0 } else { 1.0 };

            lowest + across * signed(1) + through * signed(2) + up * raised
        };

        Some(std::array::from_fn(corner))
    }

    pub fn wall_between(&self, least: DVec3, most: DVec3) -> Option<Shape> {
        let corners = self.shaft.or_else(|| self.corners_of_the_door())?;
        let lowest = corners.iter().copied().fold(DVec3::INFINITY, DVec3::min);
        let highest = corners
            .iter()
            .copied()
            .fold(DVec3::NEG_INFINITY, DVec3::max);

        let is_met = lowest.cmple(most).all() && highest.cmpge(least).all();

        is_met.then(|| Shape {
            triangles: CORNERS_OF_THE_FACES_OF_A_BOX
                .iter()
                .map(|face| face.map(|corner| corners[corner]))
                .collect(),
            is_filled: true,
            is_loose: self.shaft.is_some(),
            ..Shape::default()
        })
    }

    pub fn is_barred_by(&self, leaf: [DVec3; 8], radius: f64) -> bool {
        if self.sought.by != By::Door {
            return false;
        }

        let least = leaf.into_iter().fold(DVec3::INFINITY, DVec3::min);
        let most = leaf.into_iter().fold(DVec3::NEG_INFINITY, DVec3::max);
        let (from, to) = (self.sought.from.at, self.sought.to.at);
        let kept_free = radius * RADII_KEPT_FREE_IN_A_DOORWAY + MORE_KEPT_FREE_IN_A_DOORWAY;

        let is_level =
            least.y <= from.y.max(to.y) + A_DOOR_STANDS_HIGH && most.y >= from.y.min(to.y);
        let is_near = (least - kept_free)
            .with_y(0.0)
            .cmple(from.max(to).with_y(0.0))
            .all()
            && (most + kept_free)
                .with_y(0.0)
                .cmpge(from.min(to).with_y(0.0))
                .all();
        let parts = (from.distance(to) / METRES_BETWEEN_PLACES_FELT_IN_A_DOORWAY)
            .ceil()
            .max(1.0) as u32;

        is_level
            && is_near
            && (0..=parts)
                .map(|part| from.lerp(to, f64::from(part) / f64::from(parts)))
                .any(|at| off_the_side_of([least, most], &leaf, at) < kept_free)
    }

    pub fn passage_ways(&self) -> impl Iterator<Item = (DVec3, DVec3)> {
        let Sought {
            from,
            to,
            by,
            goes_back,
            ..
        } = self.sought;

        let is_open = by == By::Passage && !self.is_shut;
        let forth = is_open.then_some((from.at, to.at));
        let back = (is_open && goes_back).then_some((to.at, from.at));

        forth.into_iter().chain(back)
    }

    pub fn is_for(&self, layer: &str) -> bool {
        names(&self.serves).next().is_none()
            || names(&self.serves).any(|name| names(layer).any(|other| other == name))
    }
}

pub(super) fn kept_from<'a>(
    placed: &'a BTreeMap<Entity, Placed>,
    layer: &'a str,
) -> impl Iterator<Item = LinkId> + 'a {
    placed
        .iter()
        .filter(|(_, placed)| !placed.is_for(layer))
        .map(|(entity, _)| LinkId::Placed(entity.to_bits()))
}

pub(super) fn placed_as(id: LinkId) -> Option<Entity> {
    match id {
        LinkId::Placed(bits) => Entity::try_from_bits(bits),
        LinkId::Laid { .. } | LinkId::Hung { .. } => None,
    }
}

impl Crossings<'_, '_> {
    fn lift_below(&self, crossing: Entity, physics: &Physics) -> Option<(Entity, Option<Deck>)> {
        let mut to_see = VecDeque::from([crossing]);

        while let Some(entity) = to_see.pop_front() {
            let below = self.below.get(entity).ok();

            for one in below.into_iter().flatten().copied() {
                if let Ok((body, embodied)) = self.bodies.get(one)
                    && body.is_led()
                {
                    return Some((one, embodied.and_then(|body| physics.deck_of(body))));
                }

                to_see.push_back(one);
            }
        }

        None
    }

    pub(super) fn now(
        &self,
        seen: Seen,
        physics: &Physics,
        shafts: &mut Shafts,
    ) -> BTreeMap<Entity, Placed> {
        shafts.keeps_those_of(|entity| {
            self.placed
                .get(entity)
                .is_ok_and(|(_, crossing)| crossing.by == LIFT)
        });

        self.placed
            .iter()
            .map(|(entity, crossing)| {
                let standing = truly_standing(
                    entity,
                    |of| self.places.get(of).ok().cloned(),
                    |of| self.above.get(of).ok().map(ChildOf::parent),
                );
                let mut placed = Placed::of(crossing, &standing, seen);

                if placed.sought.by == By::Lift && seen == Seen::InDepth {
                    let ends = [placed.sought.from.at, placed.sought.to.at];
                    let shaft = shafts.laid_for(entity, self.lift_below(entity, physics), ends);

                    placed.is_ridden_by(shaft, crossing.shut);
                }

                (entity, placed)
            })
            .filter(|(_, placed)| placed.is_somewhere())
            .collect()
    }
}
