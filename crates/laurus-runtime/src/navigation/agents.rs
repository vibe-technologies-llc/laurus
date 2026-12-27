use std::{collections::BTreeMap, iter};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::Without,
    resource::Resource,
    system::{Commands, Query, Res, ResMut},
    world::World,
};
use glam::{DVec2, DVec3, Vec3};
use laurus_core::span;
use laurus_navigation::{
    Able, By, Crowd, DROPPED_AT_MOST, Grip, Hanging, Link, LinkId, MOST_SEARCHED, Mesh, Mover,
    Oncoming, Seen, Stood, TileAt, Toll, Tolls, Way,
};
use laurus_physics::{Dangles, Doing, Embodied, Moving, Physics, Walker, Walking};
use laurus_scene::{Between, Clock, Id, Kind as Unit, Place};
use rayon::prelude::*;

use super::{
    asides::{Aside, Ground, Standing, ahead_of, stands_at_its_end},
    comers::{Meets, comers_near, kept_off_what_is_never_walked, kept_on_the_ground},
    crossings::placed_as,
    leading::{Goes, Leads, Led},
    lifts::{Lift, Lifts, Rider},
    passage::{Stander, Standers, faces},
    passing::{Does, Passer, Passes, made_room},
    queues::{Line, Queues, Upon, waits, waits_clear_of},
    resting::grip_of,
    riding::{Ride, Rides},
    roping::{Ropes, Roping, comes_near, is_leapt_at},
    tiles::{Kind, Lineage, Navigation},
    yielding::{Comes, Turns, everyone_takes_turns},
};
use crate::verbs::{tells, tells_it_and_all_above};

const ARRIVED: &str = "arrived";
const FALLS_SHORT: &str = "falls_short";
const ASKS_TO_PASS: &str = "asks_to_pass";
const METRES_DOWN: Unit = Unit::number(0.0, DROPPED_AT_MOST, "m");
const SPEED: Unit = Unit::number(0.0, 100.0, "m/s");
const METRES: Unit = Unit::number(0.01, 1000.0, "m");
const MOST_PLANNED_IN_A_STEP: usize = 16;
const STEPS_BEFORE_A_WAY_SHORT_OF_IT_IS_SOUGHT_AGAIN: u64 = 60;
const STEPS_BEFORE_KINDS_ARE_HEEDED_AGAIN: u64 = 30;
const STEPS_JUDGED_OVER: u64 = 30;
const SHARE_OF_THE_PACE_THAT_IS_NOT_STUCK: f64 = 0.2;
const METRES_AMONG_WHO_TAKE_TURNS: f64 = 5.0;
const CORNER_REACHED_WITHIN: f64 = 0.3;
const SLOWS_WITHIN_SECONDS: f64 = 0.4;
const DEGREES_TURNED_IN_A_SECOND: f64 = 360.0;
const LEAST_SPEED_TURNED_TO: f64 = 0.1;
const A_LINK_BEGINS_WITHIN: f64 = 0.2;
const A_LINK_IS_SOUGHT_WITHIN: f64 = 4.0;
const STEPS_A_LINK_THAT_FAILED_IS_KEPT_FROM: u64 = 20 * 60;
const STEPS_BETWEEN_ASKING_TO_PASS: u64 = 60;
const STEPS_A_DOOR_IS_WAITED_FOR: u64 = 10 * 60;
const STEPS_A_LIFT_IS_WAITED_FOR: u64 = 30 * 60;
const SHARE_OF_A_WIDTH_THAT_PASSES_A_DOOR: f64 = 0.8;
const STEPS_BEFORE_IT_SAYS_IT_FALLS_SHORT: u64 = 3 * 60;
const OFF_A_LADDER_WITHIN: f64 = 0.6;
const METRES_OF_GROUND_FELT_BEHIND_ONE_WHO_BACKS_OFF: f64 = 0.3;
const SHARE_OF_A_REACH_ONE_STANDS_OFF: f64 = 0.6;
const STEPS_A_ROPE_LEAPT_AT_HANGS_STILL: u64 = 30;
const STEPS_A_ROPE_IS_WAITED_FOR: u64 = 10 * 60;
const STEPS_ONE_HANGS_WITHOUT_A_LINK: u64 = 3 * 60;
const LETS_GO_OF_A_ROPE: f32 = 0.01;
const RUN_UPS: [f64; 5] = [1.5, 1.2, 0.9, 0.6, 0.3];

laurus_scene::part! {
    "navigates" => Navigates says "Lets a walker be sent somewhere and led there around what stands in its way." {
        to: Option<[f64; 3]> = None, Unit::Place, "Where the walker is sent, or nowhere while it stands.";
        speed: f32 = 1.4, Unit::number(0.0, 100.0, "m/s"), "How fast it goes, in metres a second.";
        radius: Option<f32> = None, METRES, "How far it keeps from the others of a crowd, or half its walker's width.";
        within: f32 = 0.25, METRES, "How near the place it was sent counts as arrived, in metres.";
        arrived: bool = false, Unit::Flag, "Whether it has come where it was sent, which a save keeps.";
        falls_short: bool = false, Unit::Flag, "Whether it has gone as far as it can and nothing leads it on to where it was sent.";
        stood_at: Option<[f64; 3]> = None, Unit::Place, "Where it stood before it stepped aside for one who passes, to go back to; nowhere while it has not.";
        climbs: bool = true, Unit::Flag, "Whether it is led up and down ladders, and ropes that are climbed where it leaps too.";
        drops: f32 = 0.0, METRES_DOWN, "How far down it is led off an edge, in metres; 0 never is.";
        leaps: f32 = 0.0, SPEED, "How fast up it leaps over a gap it is led across, in metres a second; 0 never leaps.";
        runs: f32 = 4.0, SPEED, "How fast it runs at the most to leap a gap or vault a wall, in metres a second.";
        costs: String = String::new(), Unit::Text, "What a metre of each kind of ground costs it, a kind a line, as road: 0.5, mud: 4 or lawn: never, which it never walks. What is not said costs 1. A line for rope says the same of what it is led up ropes for.";
    },
    shown: {
        "" [to as "Sent to", speed in 0.0 .. 10.0, within as "Arrives within" in 0.0 .. 5.0, radius as "Keeps away" in 0.0 .. 5.0]
        "Off the ground" [climbs as "Climbs ladders", drops as "Drops up to", leaps as "Leaps up at" in 0.0 .. 10.0, runs as "Runs up at" in 0.0 .. 12.0]
        "Ground" [costs as "Costs of kinds"]
        "Now" folded [arrived as "Has arrived", falls_short as "Falls short", stood_at as "Stood at"]
    }
}

#[derive(Clone, Debug, Default)]
struct Heading {
    goal: Option<DVec3>,
    way: Option<Way>,
    next: usize,
    laid: Vec<(TileAt, Option<u64>)>,
    planned_at: u64,
    planned_by: Option<(Tolls, Toll)>,
    kinds_laid: u64,
    velocity: DVec2,
    judged_at: u64,
    judged_from: DVec3,
    is_stuck: bool,
    led: Option<Led>,
    kept_from: Vec<(LinkId, u64)>,
    asks_since: Option<u64>,
    has_seen_the_lift_in: bool,
    is_short_since: Option<u64>,
    steps_to: Option<DVec3>,
    held_up_since: Option<u64>,
    turns: Turns,
    rope_is_near_since: Option<u64>,
    hangs_since: Option<u64>,
}

#[derive(Debug, Default, Resource)]
pub struct Headings {
    of: BTreeMap<Entity, Heading>,
    queues: Queues,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Follows {
    Stands,
    Goes(DVec2),
    Seeks(Link),
    Arrives,
    FallsShort,
}

struct Agent {
    entity: Entity,
    id: Option<Id>,
    kind: Kind,
    feet: DVec3,
    goal: Option<DVec3>,
    speed: f64,
    radius: f64,
    height: f64,
    width: f64,
    step: f64,
    within: f64,
    able: Able,
    walking: Walking,
    goes: DVec3,
    has_arrived: bool,
    stood_at: Option<DVec3>,
    borne_by: Vec<Entity>,
}

type Agents<'a> = (
    Entity,
    Option<&'a Id>,
    &'a mut Walker,
    &'a mut Navigates,
    &'a mut Walking,
    &'a mut Place,
    Option<&'a ChildOf>,
);
type Others<'a> = (
    Entity,
    &'a Walker,
    &'a Place,
    Option<&'a Moving>,
    Option<&'a Walking>,
);

impl Headings {
    pub(super) fn ways(&self) -> impl Iterator<Item = Vec<DVec3>> + '_ {
        self.of.values().filter_map(|heading| {
            let way = heading.goal.and(heading.way.as_ref())?;

            Some(way.points.get(heading.next.saturating_sub(1)..)?.to_vec())
        })
    }

    pub(super) fn crosses_by(&self, entity: Entity) -> Option<By> {
        Some(self.of.get(&entity)?.led?.link.by)
    }
}

impl Agent {
    fn grip(&self) -> Grip {
        grip_of([self.width / 2.0, self.height])
    }
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Heading {
    fn needs_a_way(&self, navigation: &Navigation, agent: &Agent, step: u64) -> bool {
        let kind = &agent.kind;

        if self.led.is_some() || self.turns.is_yielding() {
            return false;
        }

        let Some(mesh) = navigation.mesh_of(kind) else {
            return false;
        };
        let Some(way) = &self.way else {
            return true;
        };

        let heeds_kinds_again = !agent.able.tolls.is_empty()
            && step >= self.planned_at + STEPS_BEFORE_KINDS_ARE_HEEDED_AGAIN
            && (self.kinds_laid != navigation.kinds_laid(kind)
                || mesh.is_never_walked(&agent.able, agent.feet));

        self.is_stuck
            || heeds_kinds_again
            || self.planned_by.as_ref().is_none_or(|(tolls, ropes)| {
                *tolls != agent.able.tolls || *ropes != agent.able.ropes
            })
            || self
                .laid
                .iter()
                .any(|(tile, laid)| mesh.laid_as(*tile) != *laid)
            || (!way.reaches
                && step >= self.planned_at + STEPS_BEFORE_A_WAY_SHORT_OF_IT_IS_SOUGHT_AGAIN)
    }

    fn goes_over(&self, agent: &Agent) -> Vec<DVec3> {
        if let Some(led) = &self.led {
            return vec![agent.feet, led.link.to];
        }

        if let Some(back) = self.turns.goes_back_over() {
            return iter::once(agent.feet).chain(back.iter().copied()).collect();
        }

        self.left_of_its_way(agent).map_or_else(
            || vec![agent.feet],
            |(points, stops_short_by)| ahead_of(agent.feet, points, agent.speed, stops_short_by),
        )
    }

    fn left_of_its_way(&self, agent: &Agent) -> Option<(&[DVec3], f64)> {
        let way = self.way.as_ref()?;
        let passage = way
            .crossed
            .iter()
            .find(|crossed| crossed.link.by == By::Passage);

        let ends = passage.map_or(way.points.len(), |crossed| crossed.begins + 1);
        let stops_short_by = if way.reaches && passage.is_none() {
            agent.within
        } else {
            0.0
        };

        Some((way.points.get(self.next..ends)?, stops_short_by))
    }

    fn ends_near(&self, agent: &Agent) -> Option<DVec3> {
        let is_on_its_last_stretch = self.led.is_none()
            && self
                .way
                .as_ref()
                .is_some_and(|way| way.reaches && way.crossed.is_empty());
        let (points, stops_short_by) = self
            .left_of_its_way(agent)
            .filter(|_| is_on_its_last_stretch)?;

        stands_at_its_end(agent.feet, points, agent.speed, stops_short_by)
    }

    fn walks_on_to(&self) -> Option<DVec3> {
        let way = self.way.as_ref()?;

        match way.crossed.first() {
            Some(crossed) => Some(crossed.link.from),
            None => way.points.last().copied(),
        }
    }

    fn takes(&mut self, way: Option<Way>, navigation: &Navigation, agent: &Agent, step: u64) {
        let kind = &agent.kind;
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
        self.planned_by = Some((agent.able.tolls.clone(), agent.able.ropes));
        self.kinds_laid = navigation.kinds_laid(kind);
        self.is_stuck = false;
    }

    fn seeks(&self) -> Option<Link> {
        let way = self.way.as_ref()?;

        way.crossed
            .first()
            .filter(|crossed| crossed.begins <= self.next)
            .map(|crossed| crossed.link)
    }

    fn follows(&mut self, agent: &Agent) -> Follows {
        let Some(way) = &self.way else {
            return Follows::Stands;
        };
        let last = way.points.len().saturating_sub(1);
        let ends = |way: &Way| {
            if way.reaches {
                Follows::Arrives
            } else {
                Follows::FallsShort
            }
        };

        while self.next < last {
            if let Some(link) = self.seeks() {
                return Follows::Seeks(link);
            }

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
            return ends(way);
        };
        let left = flat(*toward) - flat(agent.feet);
        let is_the_end = self.next >= last;

        if is_the_end
            && left.length() <= agent.within
            && (toward.y - agent.feet.y).abs() < agent.height
        {
            return ends(way);
        }

        let pace = if is_the_end {
            agent.speed.min(left.length() / SLOWS_WITHIN_SECONDS)
        } else {
            agent.speed
        };

        Follows::Goes(left.normalize_or_zero() * pace)
    }

    fn is_across(&mut self) {
        self.led = None;
        self.asks_since = None;
        self.rope_is_near_since = None;

        if let Some(way) = &mut self.way
            && !way.crossed.is_empty()
        {
            let crossed = way.crossed.remove(0);

            self.next = (crossed.begins + 2).min(way.points.len().saturating_sub(1));
        }
    }

    fn keeps_from(&mut self, link: LinkId, step: u64) {
        self.led = None;
        self.asks_since = None;
        self.way = None;
        self.kept_from.retain(|(id, _)| *id != link);
        self.kept_from
            .push((link, step + STEPS_A_LINK_THAT_FAILED_IS_KEPT_FROM));
    }

    fn judge(&mut self, feet: DVec3, [tries, speed]: [f64; 2], step: u64, seconds: f64) {
        if step < self.judged_at + STEPS_JUDGED_OVER {
            return;
        }

        let over = (step - self.judged_at) as f64 * seconds;
        let gone = flat(feet).distance(flat(self.judged_from));

        self.is_stuck = tries > speed * SHARE_OF_THE_PACE_THAT_IS_NOT_STUCK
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

fn way_of(mesh: &Mesh, able: &Able, from: DVec3, to: DVec3) -> Option<Way> {
    mesh.way_toward(able, from, to, MOST_SEARCHED).ok()
}

fn off_a_ladder(mesh: &Mesh, agent: &Agent) -> Option<Link> {
    let hangs = matches!(agent.walking.does(), Doing::Climbing | Doing::InTheAir);
    let goal = agent.goal.filter(|_| hangs && agent.able.climbs)?;
    let link = mesh.climb_beside(agent.feet, OFF_A_LADDER_WITHIN)?;

    Some(toward_the_better_end(mesh, agent, link, goal))
}

fn toward_the_better_end(mesh: &Mesh, agent: &Agent, link: Link, goal: DVec3) -> Link {
    let back = Link {
        from: link.to,
        to: link.from,
        ..link
    };
    let costs = |link: &Link| {
        way_of(mesh, &agent.able, link.to, goal).map_or((true, f64::INFINITY), |way| {
            let climbs = (link.to.y - agent.feet.y).abs();

            (!way.reaches, way.costs() + climbs)
        })
    };

    let (up, down) = (costs(&link), costs(&back));

    let is_better_down = down.0.cmp(&up.0).then(down.1.total_cmp(&up.1)).is_lt();

    if is_better_down { back } else { link }
}

fn placed_rope(link: &Link) -> Option<Entity> {
    match link.id {
        LinkId::Hung { rope, .. } => Entity::try_from_bits(rope),
        LinkId::Laid { .. } | LinkId::Placed(_) => None,
    }
}

fn takes_it_from(mesh: &Mesh, link: &Link, hanging: &Hanging, agent: &Agent) -> Option<DVec2> {
    let toward = hanging.aside(link.to).normalize_or_zero();
    let before = agent.grip().reach * SHARE_OF_A_REACH_ONE_STANDS_OFF;

    let is_right_under = hanging.aside(link.from).length() < before;
    let from = hanging.from.with_y(link.from.y) - DVec3::new(toward.x, 0.0, toward.y) * before;

    (is_right_under && mesh.stands_of(&agent.able, from)).then(|| flat(from))
}

fn off_a_rope(mesh: &Mesh, agent: &Agent) -> Option<Link> {
    let rope = agent.walking.on_a_rope()?.rope;
    let goal = agent.goal.filter(|_| !agent.has_arrived)?;

    let costs = |link: &Link| {
        let left = (link.to.y - agent.feet.y).abs();

        way_of(mesh, &agent.able, link.to, goal).map_or((true, f64::INFINITY), |way| {
            (!way.reaches, way.costs() + left)
        })
    };

    mesh.links_of_the_rope(rope.to_bits())
        .filter(|link| link.rises() > 0.0)
        .flat_map(|link| {
            let back = Link {
                from: link.to,
                to: link.from,
                ..*link
            };

            [*link, back]
        })
        .filter(|link| agent.able.crosses(link))
        .map(|link| (costs(&link), link))
        .min_by(|((short, one), _), ((other_short, other), _)| {
            short.cmp(other_short).then(one.total_cmp(other))
        })
        .map(|(_, link)| link)
}

fn runs_up_from(mesh: &Mesh, able: &Able, link: &Link) -> Option<DVec3> {
    if !Led::needs_a_run_up(link) {
        return None;
    }

    let toward = link.along().normalize_or_zero();

    RUN_UPS
        .into_iter()
        .map(|far| link.from - DVec3::new(toward.x, 0.0, toward.y) * far)
        .find(|back| {
            [*back, back.midpoint(link.from)]
                .iter()
                .all(|at| mesh.stands_of(able, *at))
        })
}

fn meets<'a>(agent: &'a Agent, physics: &'a Physics) -> Meets<'a> {
    Meets {
        physics,
        passes: agent.kind.passes(),
        borne_by: &agent.borne_by,
        feet: agent.feet,
        height: agent.height,
        step: agent.step,
    }
}

fn aboard_a_lift(mesh: &Mesh, agent: &Agent, lifts: &Lifts) -> Option<Led> {
    let goal = agent.goal.filter(|_| !agent.has_arrived)?;
    let (id, lift) = lifts.under(agent.feet, &agent.borne_by)?;
    let link = mesh.links().find(|link| link.id == id)?;

    let place = lift.place_nearest(agent.feet, agent.radius);

    Some(Led::by_lift(
        toward_the_better_end(mesh, agent, *link, goal),
        Ride::is_aboard_at(place),
    ))
}

fn lifts_now(
    agents: &[Agent],
    of: &BTreeMap<Entity, Heading>,
    others: &Query<'_, '_, Others<'_>, Without<Navigates>>,
    (navigation, physics): (&Navigation, &Physics),
    bodies: &Query<'_, '_, &Embodied>,
) -> Lifts {
    let mut lifts = Lifts::default();

    for (id, body) in navigation.shafts().bodies() {
        if let Some(deck) = bodies.get(body).ok().and_then(|body| physics.deck_of(body)) {
            lifts.comes(id, Lift::new(body, deck));
        }
    }

    for (id, lift) in lifts.each() {
        let mut riders: Vec<Rider> = agents
            .iter()
            .filter_map(|agent| {
                let led = of
                    .get(&agent.entity)
                    .and_then(|heading| heading.led)
                    .filter(|led| led.link.id == id);
                let ride = led.and_then(|led| led.ride);

                let is_on_deck = agent.borne_by.contains(&lift.body) || lift.is_under(agent.feet);

                (is_on_deck || ride.is_some()).then(|| Rider {
                    entity: agent.entity,
                    at: lift.off_its_middle(agent.feet),
                    place: ride.map_or_else(|| lift.off_its_middle(agent.feet), |ride| ride.place),
                    radius: agent.radius,
                    gets_off_at: led.map(|led| led.link.to),
                    is_on_deck,
                })
            })
            .collect();

        riders.extend(
            others
                .iter()
                .filter(|(.., place, _, walking)| {
                    let is_borne =
                        walking.and_then(|walking| physics.bears(walking)) == Some(lift.body);

                    is_borne || lift.is_under(DVec3::from(place.at))
                })
                .map(|(entity, walker, place, ..)| {
                    let at = lift.off_its_middle(DVec3::from(place.at));

                    Rider {
                        entity,
                        at,
                        place: at,
                        radius: f64::from(walker.width / 2.0),
                        gets_off_at: None,
                        is_on_deck: true,
                    }
                }),
        );
        riders.sort_by_key(|rider| rider.entity);

        lift.riders = riders;
    }

    lifts
}

struct Steps<'a> {
    navigation: &'a Navigation,
    physics: &'a Physics,
    step: u64,
    seconds: f64,
    dangles: Option<&'a Dangles>,
    held_by: &'a BTreeMap<Entity, Entity>,
}

struct Wish {
    wanted: DVec2,
    climbs: f64,
    leaps: f32,
    is_steered: bool,
    waits: bool,
    is_by_a_shaft: bool,
    arrives: bool,
    falls_short: bool,
    asks_to_pass: Option<LinkId>,
    sets_down: Option<Link>,
}

impl Wish {
    const NOTHING: Self = Self {
        wanted: DVec2::ZERO,
        climbs: 0.0,
        leaps: 0.0,
        is_steered: true,
        waits: false,
        is_by_a_shaft: false,
        arrives: false,
        falls_short: false,
        asks_to_pass: None,
        sets_down: None,
    };

    fn going(wanted: DVec2) -> Self {
        Self {
            wanted,
            ..Self::NOTHING
        }
    }
}

impl Heading {
    fn is_led_on(
        &mut self,
        agent: &Agent,
        steps: &Steps<'_>,
        (queues, lifts, standers): (&mut Queues, &mut Lifts, &mut Standers),
        is_walker: &dyn Fn(Entity) -> bool,
    ) -> Wish {
        if let Some(wish) = self.is_led_by_lift(agent, steps, lifts) {
            return wish;
        }

        if let Some(wish) = self.is_led_by_rope(agent, steps) {
            return wish;
        }

        if self.led.is_none()
            && let Some(back) = self.turns.goes_back(agent.feet, agent.speed)
        {
            return Wish::going(back);
        }

        if let Some(led) = &mut self.led {
            let leads = Leads {
                able: &agent.able,
                speed: agent.speed,
                step: agent.step,
            };

            match led.goes(agent.feet, &agent.walking, &leads, steps.seconds) {
                Goes::On {
                    wanted,
                    climbs,
                    leaps,
                } => {
                    return Wish {
                        climbs,
                        leaps,
                        is_steered: false,
                        ..Wish::going(wanted)
                    };
                }

                Goes::Across => self.is_across(),
                Goes::Back => self.led = None,

                Goes::Astray => {
                    let link = led.link.id;

                    self.keeps_from(link, steps.step);

                    return Wish::NOTHING;
                }
            }
        }

        match self.follows(agent) {
            Follows::Stands => Wish::NOTHING,
            Follows::Goes(wanted) => Wish::going(wanted),

            Follows::Seeks(link) => {
                self.comes_to(&link, agent, steps, (queues, lifts, standers), is_walker)
            }

            Follows::Arrives => Wish {
                arrives: true,
                ..Wish::NOTHING
            },

            Follows::FallsShort => {
                let since = *self.is_short_since.get_or_insert(steps.step);
                let is_all_there_is = agent
                    .goal
                    .is_some_and(|goal| steps.navigation.has_seen_to(&agent.kind, goal));

                Wish {
                    falls_short: is_all_there_is
                        || steps.step >= since + STEPS_BEFORE_IT_SAYS_IT_FALLS_SHORT,
                    ..Wish::NOTHING
                }
            }
        }
    }

    fn comes_to(
        &mut self,
        link: &Link,
        agent: &Agent,
        steps: &Steps<'_>,
        (queues, lifts, standers): (&mut Queues, &mut Lifts, &mut Standers),
        is_walker: &dyn Fn(Entity) -> bool,
    ) -> Wish {
        let left = flat(link.from) - flat(agent.feet);

        if left.length() > A_LINK_IS_SOUGHT_WITHIN {
            return Wish::going(left.normalize_or_zero() * agent.speed);
        }

        let Some(mesh) = steps
            .navigation
            .mesh_of(&agent.kind)
            .filter(|mesh| mesh.has_the_link(link))
        else {
            self.way = None;

            return Wish::NOTHING;
        };

        if link.by == By::Lift {
            return self.comes_to_a_lift(link, agent, steps, (queues, lifts));
        }

        if let Some(place) = queues.place_of(agent.entity, link, agent.height) {
            let backs = waits(link, place, agent.feet, agent.speed);
            let wanted = if steps.navigation.seen() == Seen::FromTheSide {
                kept_off_an_edge(mesh, link, agent, backs)
            } else {
                backs
            };

            return Wish {
                waits: true,
                ..Wish::going(wanted)
            };
        }

        let is_at_it = left.length() <= A_LINK_BEGINS_WITHIN && agent.walking.stands;

        if !is_at_it {
            let pace = agent.speed.min(left.length() / SLOWS_WITHIN_SECONDS);

            return Wish::going(left.normalize_or_zero() * pace);
        }

        if link.by == By::Door
            && !lets_pass(
                (steps.physics, steps.navigation.seen()),
                link,
                agent,
                is_walker,
            )
        {
            return self.waits_to_pass(link, steps.step);
        }

        if link.by == By::Passage {
            return self.comes_to_a_passage(link, agent, steps, (queues, standers));
        }

        if let Some(hanging) = link.hangs {
            if !self.finds_the_rope_near(link, &hanging, agent, steps) {
                return self.waits_for_the_rope(link, steps.step);
            }

            queues.is_begun_by_one_from(link, agent.feet);
            self.asks_since = None;
            self.led = Some(Led::by_rope(
                *link,
                Roping::begins(takes_it_from(mesh, link, &hanging, agent)),
            ));

            return Wish {
                is_steered: false,
                ..Wish::NOTHING
            };
        }

        queues.is_begun_by_one_from(link, agent.feet);
        self.led = Some(Led::over(*link, runs_up_from(mesh, &agent.able, link)));

        Wish {
            is_steered: false,
            ..Wish::NOTHING
        }
    }

    fn comes_to_a_passage(
        &mut self,
        link: &Link,
        agent: &Agent,
        steps: &Steps<'_>,
        (queues, standers): (&mut Queues, &mut Standers),
    ) -> Wish {
        if standers.is_taken(agent.entity, link.to, agent.radius, agent.height) {
            return self.waits_to_be_set_down(link, steps.step);
        }

        queues.is_begun_by_one_from(link, agent.feet);
        standers.moves(agent.entity, link.to);
        self.is_across();
        self.turns = Turns::default();
        self.velocity = DVec2::ZERO;
        self.judged_at = steps.step;
        self.judged_from = link.to;

        Wish {
            is_steered: false,
            sets_down: Some(*link),
            ..Wish::NOTHING
        }
    }

    fn waits_to_be_set_down(&mut self, link: &Link, step: u64) -> Wish {
        let since = *self.asks_since.get_or_insert(step);

        if step >= since + STEPS_A_DOOR_IS_WAITED_FOR {
            self.keeps_from(link.id, step);
        }

        Wish {
            waits: true,
            ..Wish::NOTHING
        }
    }

    fn is_led_by_rope(&mut self, agent: &Agent, steps: &Steps<'_>) -> Option<Wish> {
        let Some(mut led) = self.led else {
            return self.hangs_without_a_link(agent, steps.step);
        };
        let hanging = led.link.hangs?;
        let roping = led.roping.as_mut()?;
        let link = led.link.id;

        let ropes = Ropes {
            feet: agent.feet,
            walking: &agent.walking,
            able: &agent.able,
            speed: agent.speed,
            step: agent.step,
            grip: agent.grip(),
        };
        let went = roping.goes(&mut led.link, &hanging, &ropes, steps.seconds);

        self.led = Some(led);

        match went {
            Goes::On {
                wanted,
                climbs,
                leaps,
            } => Some(Wish {
                climbs,
                leaps,
                is_steered: false,
                ..Wish::going(wanted)
            }),

            Goes::Across => {
                self.is_across();

                None
            }

            Goes::Back | Goes::Astray => {
                self.keeps_from(link, steps.step);

                Some(Wish::NOTHING)
            }
        }
    }

    fn hangs_without_a_link(&mut self, agent: &Agent, step: u64) -> Option<Wish> {
        if agent.walking.on_a_rope().is_none() {
            self.hangs_since = None;

            return None;
        }

        let since = *self.hangs_since.get_or_insert(step);
        let leaps = if step >= since + STEPS_ONE_HANGS_WITHOUT_A_LINK {
            LETS_GO_OF_A_ROPE
        } else {
            0.0
        };

        Some(Wish {
            climbs: if leaps > 0.0 { -1.0 } else { 0.0 },
            leaps,
            is_steered: false,
            ..Wish::NOTHING
        })
    }

    fn finds_the_rope_near(
        &mut self,
        link: &Link,
        hanging: &Hanging,
        agent: &Agent,
        steps: &Steps<'_>,
    ) -> bool {
        let Some(rope) = placed_rope(link) else {
            return false;
        };
        let is_free = steps
            .held_by
            .get(&rope)
            .is_none_or(|holder| *holder == agent.entity);

        let is_near = is_free
            && steps
                .dangles
                .and_then(|dangles| dangles.0.get(&rope))
                .is_some_and(|dangle| comes_near(hanging, dangle, agent.feet, &agent.grip()));

        if !is_near {
            self.rope_is_near_since = None;

            return false;
        }

        let since = *self.rope_is_near_since.get_or_insert(steps.step);

        !is_leapt_at(link, hanging, &agent.grip())
            || steps.step >= since + STEPS_A_ROPE_LEAPT_AT_HANGS_STILL
    }

    fn waits_for_the_rope(&mut self, link: &Link, step: u64) -> Wish {
        let since = *self.asks_since.get_or_insert(step);

        if step >= since + STEPS_A_ROPE_IS_WAITED_FOR {
            self.keeps_from(link.id, step);
        }

        Wish {
            waits: true,
            ..Wish::NOTHING
        }
    }

    fn is_led_by_lift(&mut self, agent: &Agent, steps: &Steps<'_>, lifts: &Lifts) -> Option<Wish> {
        let led = self.led.as_mut()?;
        let link = led.link;
        let ride = led.ride.as_mut()?;

        let lift = lifts.of(&link);
        let rides = Rides {
            entity: agent.entity,
            lift,
            feet: agent.feet,
            stands: agent.walking.stands,
            is_borne: lift.is_some_and(|lift| agent.borne_by.contains(&lift.body)),
            radius: agent.radius,
            speed: agent.speed,
            step: agent.step,
        };

        let went = ride.goes(&link, &rides, steps.seconds);

        match went {
            Goes::On { wanted, .. } => {
                let is_stuck_there = ride.is_given_up() && wanted == DVec2::ZERO;
                let is_to_be_sent_on = ride.is_ridden()
                    && lift.is_some_and(|lift| {
                        let is_first = lift
                            .riders
                            .iter()
                            .find(|rider| rider.gets_off_at.is_some())
                            .is_some_and(|rider| rider.entity == agent.entity);

                        is_first && lift.is_slow() && !lift.is_level_with(link.to, agent.step)
                    });
                let asks = is_to_be_sent_on.then(|| self.asks_once_a_second(&link, steps.step));

                Some(Wish {
                    is_steered: false,
                    falls_short: is_stuck_there,
                    asks_to_pass: asks.flatten(),
                    ..Wish::going(wanted)
                })
            }

            Goes::Across => {
                self.is_across();

                None
            }

            Goes::Back => {
                self.led = None;
                self.asks_since = None;

                None
            }

            Goes::Astray => {
                self.keeps_from(link.id, steps.step);

                Some(Wish::NOTHING)
            }
        }
    }

    fn comes_to_a_lift(
        &mut self,
        link: &Link,
        agent: &Agent,
        steps: &Steps<'_>,
        (queues, lifts): (&Queues, &mut Lifts),
    ) -> Wish {
        let Some(lift) = lifts.of(link) else {
            self.way = None;

            return Wish::NOTHING;
        };

        let is_in = lift.is_in_at(link.from, agent.step);
        let is_level = lift.is_level_with(link.from, agent.step);
        let before = queues.before(agent.entity, link);

        if is_in && !self.has_seen_the_lift_in {
            self.asks_since = None;
        }

        self.has_seen_the_lift_in = is_in;

        let Some(place) = lift
            .place_for(agent.radius, link.from, before)
            .filter(|_| is_in)
        else {
            let shaft = lift.at(DVec2::ZERO);
            let asks = self.asks_once_a_second(link, steps.step);

            if steps.step >= self.asks_since.unwrap_or(steps.step) + STEPS_A_LIFT_IS_WAITED_FOR {
                self.keeps_from(link.id, steps.step);

                return Wish::NOTHING;
            }

            return Wish {
                waits: true,
                is_by_a_shaft: true,
                asks_to_pass: asks.filter(|_| !is_level && before == 0),
                ..Wish::going(waits_clear_of(shaft, link, before, agent.feet, agent.speed))
            };
        };

        let left = flat(link.from) - flat(agent.feet);

        if left.length() > A_LINK_BEGINS_WITHIN || !agent.walking.stands {
            let pace = agent.speed.min(left.length() / SLOWS_WITHIN_SECONDS);

            return Wish {
                is_by_a_shaft: true,
                ..Wish::going(left.normalize_or_zero() * pace)
            };
        }

        let at = lift.off_its_middle(agent.feet);

        lifts.takes(
            link,
            Rider {
                entity: agent.entity,
                at,
                place,
                radius: agent.radius,
                gets_off_at: Some(link.to),
                is_on_deck: false,
            },
        );
        self.asks_since = None;
        self.led = Some(Led::by_lift(*link, Ride::boards(place)));

        Wish {
            is_steered: false,
            ..Wish::NOTHING
        }
    }

    fn asks_once_a_second(&mut self, link: &Link, step: u64) -> Option<LinkId> {
        let since = *self.asks_since.get_or_insert(step);

        (step - since)
            .is_multiple_of(STEPS_BETWEEN_ASKING_TO_PASS)
            .then_some(link.id)
    }

    fn waits_to_pass(&mut self, link: &Link, step: u64) -> Wish {
        let since = *self.asks_since.get_or_insert(step);

        if step >= since + STEPS_A_DOOR_IS_WAITED_FOR {
            self.keeps_from(link.id, step);

            return Wish::NOTHING;
        }

        Wish {
            asks_to_pass: self.asks_once_a_second(link, step),
            ..Wish::NOTHING
        }
    }
}

fn kept_off_an_edge(mesh: &Mesh, link: &Link, agent: &Agent, backs: DVec2) -> DVec2 {
    let toward = backs.normalize_or_zero() * METRES_OF_GROUND_FELT_BEHIND_ONE_WHO_BACKS_OFF;

    let goes_away = toward.dot(flat(agent.feet) - flat(link.from)) >= 0.0;
    let is_ground = mesh.stands_of(
        &agent.able,
        agent.feet + DVec3::new(toward.x, 0.0, toward.y),
    );

    if goes_away && !is_ground {
        DVec2::ZERO
    } else {
        backs
    }
}

fn is_drawn_from_where_it_stands(world: &mut World, entity: Entity) {
    let stands = world.get::<Place>(entity).cloned();

    if let Some(mut between) = world.get_mut::<Between>(entity)
        && let Some(stands) = stands
    {
        between.before = stands;
    }
}

fn lets_nobody_by_any_more(world: &mut World, entity: Entity) {
    if let Some(mut walker) = world.get_mut::<Walker>(entity) {
        walker.lets_by = false;
    }
}

fn lets_pass(
    (physics, seen): (&Physics, Seen),
    link: &Link,
    agent: &Agent,
    is_walker: &dyn Fn(Entity) -> bool,
) -> bool {
    let up = DVec3::Y * agent.height / 2.0;
    let [from, to] = [link.from, link.to].map(|end| seen.stood_up(end + up));

    let along = to - from;
    let across = agent.width * SHARE_OF_A_WIDTH_THAT_PASSES_A_DOOR;

    physics.room_past(from, along.as_vec3(), [along.length(), across], is_walker) >= along.length()
}

fn take_turns(
    found: &mut [Agent],
    of: &mut BTreeMap<Entity, Heading>,
    others: &Query<'_, '_, Others<'_>, Without<Navigates>>,
    navigation: &Navigation,
    step: u64,
) {
    let is_sent_on = |agent: &Agent| agent.goal.is_some() && !agent.has_arrived;

    let (comes, mut turns): (Vec<Option<Comes<'_>>>, Vec<&mut Turns>) = found
        .iter()
        .zip(of.values_mut())
        .map(|(agent, heading)| {
            let is_walking =
                is_sent_on(agent) && heading.led.is_none() && agent.walking.on_a_rope().is_none();
            let waits_for_a_link = heading.seeks().is_some_and(|link| {
                flat(link.from).distance(flat(agent.feet)) <= A_LINK_IS_SOUGHT_WITHIN
            });
            let mesh = navigation.mesh_of(&agent.kind).filter(|_| is_walking);

            let comes = mesh.map(|mesh| Comes {
                entity: agent.entity,
                id: agent.id.as_ref(),
                feet: agent.feet,
                goes: flat(agent.goes).length(),
                radius: agent.radius,
                height: agent.height,
                able: &agent.able,
                mesh,
                way: heading.way.as_ref(),
                next: heading.next,
                planned_at: heading.planned_at,
                waits_for_a_link,
            });

            (comes, &mut heading.turns)
        })
        .unzip();

    let stood = || {
        let by_nobody: BTreeMap<Entity, Stood> = others
            .iter()
            .map(|(entity, walker, place, ..)| {
                let stood = Stood {
                    at: navigation.seen().laid(DVec3::from(place.at)),
                    radius: f64::from(walker.width / 2.0),
                };

                (entity, stood)
            })
            .collect();

        found
            .iter()
            .filter(|agent| !is_sent_on(agent))
            .map(|agent| Stood {
                at: agent.feet,
                radius: agent.radius,
            })
            .chain(by_nobody.into_values())
            .collect()
    };

    everyone_takes_turns(&comes, &mut turns, stood, step);

    for (agent, heading) in found.iter_mut().zip(of.values_mut()) {
        if std::mem::take(&mut heading.turns.seeks_a_way) {
            heading.way = None;
        }

        agent.able.keeps_off.extend(heading.turns.keeps_off());
    }
}

pub fn agents_go(
    mut commands: Commands<'_, '_>,
    (clock, navigation, physics, dangles): (
        Res<'_, Clock>,
        Res<'_, Navigation>,
        Res<'_, Physics>,
        Option<Res<'_, Dangles>>,
    ),
    mut headings: ResMut<'_, Headings>,
    mut agents: Query<'_, '_, Agents<'_>>,
    others: Query<'_, '_, Others<'_>, Without<Navigates>>,
    (lineage, bodies): (Lineage<'_, '_>, Query<'_, '_, &Embodied>),
) {
    let held_by: BTreeMap<Entity, Entity> = agents
        .iter()
        .map(|(entity, _, _, _, walking, ..)| (entity, Some(walking)))
        .chain(others.iter().map(|(entity, .., walking)| (entity, walking)))
        .filter_map(|(entity, walking)| Some((walking?.on_a_rope()?.rope, entity)))
        .collect();
    let steps = Steps {
        dangles: dangles.as_deref(),
        held_by: &held_by,
        navigation: &navigation,
        physics: &physics,
        step: clock.steps,
        seconds: f64::from(clock.seconds()),
    };
    let Steps { step, seconds, .. } = steps;
    let seen = navigation.seen();
    let Headings { of, queues } = &mut *headings;

    for (entity, _) in of.extract_if(.., |entity, _| !agents.contains(*entity)) {
        commands.queue(move |world: &mut World| lets_nobody_by_any_more(world, entity));
    }

    let mut found: Vec<Agent> = agents
        .iter()
        .map(|(entity, id, walker, navigates, walking, place, parent)| {
            let kind = navigation.kind_of(walker, navigates);
            let able = navigation.able(&kind, walker, navigates);

            Agent {
                entity,
                id: id.cloned(),
                feet: seen.laid(lineage.feet_of(entity, place, parent)),
                goal: navigates.to.map(|to| seen.laid(DVec3::from(to))),
                speed: f64::from(navigates.speed),
                radius: f64::from(navigates.radius.unwrap_or(walker.width / 2.0)),
                height: f64::from(walker.height),
                width: f64::from(walker.width),
                step: f64::from(walker.step),
                within: f64::from(navigates.within),
                able: Able {
                    ropes: if walking.is_letting_ropes_be() {
                        Toll::Never
                    } else {
                        able.ropes
                    },
                    ..able
                },
                kind,
                goes: seen.laid(walking.goes()),
                walking: *walking,
                has_arrived: navigates.arrived,
                stood_at: navigates.stood_at.map(|at| seen.laid(DVec3::from(at))),
                borne_by: physics
                    .bears(walking)
                    .into_iter()
                    .chain(lineage.all_above(parent))
                    .collect(),
            }
        })
        .collect();

    found.sort_by_key(|agent| agent.entity);

    let mut stopped = Vec::new();

    for agent in &mut found {
        let heading = of.entry(agent.entity).or_insert_with(|| Heading {
            goal: agent.goal.filter(|_| agent.has_arrived),
            ..Heading::default()
        });

        if heading.goal != agent.goal {
            if agent.goal.is_none() {
                stopped.push(agent.entity);
            }

            *heading = Heading {
                goal: agent.goal,
                judged_at: step,
                judged_from: agent.feet,
                led: heading
                    .led
                    .filter(|led| agent.goal.is_some() && led.ride.is_none()),
                ..Heading::default()
            };

            if let Ok((.., mut navigates, _, _, _)) = agents.get_mut(agent.entity) {
                navigates.arrived = false;
                navigates.falls_short = false;
                navigates.stood_at = None;
            }

            agent.has_arrived = false;
            agent.stood_at = None;
        }

        heading.kept_from.retain(|(_, until)| step < *until);
        agent
            .able
            .keeps_from
            .extend(heading.kept_from.iter().map(|(link, _)| *link));

        if heading.led.is_none()
            && !agent.walking.stands
            && let Some(link) = navigation
                .mesh_of(&agent.kind)
                .and_then(|mesh| off_a_ladder(mesh, agent))
        {
            heading.led = Some(Led::over(link, None));
            heading.way = None;
        }

        if heading.led.is_none()
            && let Some(link) = navigation
                .mesh_of(&agent.kind)
                .and_then(|mesh| off_a_rope(mesh, agent))
        {
            heading.led = Some(Led::by_rope(link, Roping::is_on_it()));
            heading.way = None;
        }
    }

    let mut lifts = lifts_now(&found, of, &others, (&navigation, &physics), &bodies);

    for agent in &found {
        let heading = of.entry(agent.entity).or_default();

        if heading.led.is_none()
            && let Some(led) = navigation
                .mesh_of(&agent.kind)
                .and_then(|mesh| aboard_a_lift(mesh, agent, &lifts))
        {
            heading.led = Some(led);
            heading.way = None;
            lifts.is_ridden_by(agent.entity, &led);
        }
    }

    if seen != Seen::FromTheSide {
        take_turns(&mut found, of, &others, &navigation, step);
    }

    let asked: Vec<&Agent> = found
        .iter()
        .filter(|agent| {
            agent.goal.is_some() && of[&agent.entity].needs_a_way(&navigation, agent, step)
        })
        .take(MOST_PLANNED_IN_A_STEP)
        .collect();
    let ways: Vec<(Entity, Option<Way>)> = asked
        .par_iter()
        .map_init(
            || span("find ways"),
            |_, agent| {
                let way = navigation
                    .mesh_of(&agent.kind)
                    .and_then(|mesh| way_of(mesh, &agent.able, agent.feet, agent.goal?));

                (agent.entity, way)
            },
        )
        .collect();

    for (entity, way) in ways {
        if let Some(agent) = found.iter().find(|agent| agent.entity == entity) {
            of.entry(entity)
                .or_default()
                .takes(way, &navigation, agent, step);
        }
    }

    let seek: BTreeMap<Entity, Line> = found
        .iter()
        .filter_map(|agent| {
            let heading = of
                .get(&agent.entity)
                .filter(|heading| heading.led.is_none() && !heading.turns.is_yielding())?;
            let link = heading.seeks().filter(|_| agent.goal.is_some())?;
            let is_near = flat(agent.feet).distance(flat(link.from)) <= A_LINK_IS_SOUGHT_WITHIN;

            is_near.then_some((agent.entity, Line::of(&link)))
        })
        .collect();

    queues.are_now(
        &seek,
        found.iter().filter_map(|agent| {
            let led = of.get(&agent.entity)?.led?;
            let upon = Upon {
                from: led.link.from,
                feet: agent.feet,
            };

            Some((Line::of(&led.link), upon))
        }),
        step,
    );

    let mut standers = Standers::default();

    for (entity, walker, place, ..) in &others {
        let stander = Stander {
            feet: seen.laid(DVec3::from(place.at)),
            radius: f64::from(walker.width / 2.0),
            height: f64::from(walker.height),
        };

        standers.stands(entity, stander);
    }

    for agent in &found {
        let stander = Stander {
            feet: agent.feet,
            radius: agent.radius,
            height: agent.height,
        };

        standers.stands(agent.entity, stander);
    }

    let is_walker = |entity: Entity| {
        others.contains(entity)
            || found
                .binary_search_by_key(&entity, |agent| agent.entity)
                .is_ok()
    };
    let mut movers = Vec::new();
    let mut wishes = Vec::new();

    for agent in &found {
        let heading = of.entry(agent.entity).or_default();
        let is_led = agent.goal.is_some() && !agent.has_arrived;

        let wish = if is_led {
            heading.is_led_on(
                agent,
                &steps,
                (queues, &mut lifts, &mut standers),
                &is_walker,
            )
        } else {
            Wish::NOTHING
        };
        let gives_way = is_led && !wish.arrives && wish.is_steered;

        movers.push(Mover {
            at: agent.feet,
            velocity: if wish.is_steered {
                heading.velocity
            } else {
                flat(agent.goes)
            },
            wanted: wish.wanted,
            radius: agent.radius,
            height: agent.height,
            fastest: agent.speed,
            gives_way,
        });
        wishes.push((is_led && !wish.arrives, wish));
    }

    for agent in &mut found {
        let link = of
            .get(&agent.entity)
            .and_then(|heading| heading.led.map(|led| led.link).or_else(|| heading.seeks()));
        let lift = link.and_then(|link| lifts.of(&link));

        agent.borne_by.extend(lift.map(|lift| lift.body));
    }

    let mut others: Vec<_> = others.iter().collect();

    others.sort_by_key(|(entity, ..)| *entity);

    let nobody_leads: Vec<Entity> = others.iter().map(|(entity, ..)| *entity).collect();

    let mut ground = Ground::default();

    for (agent, (is_led, _)) in found.iter().zip(&wishes) {
        let room = [agent.radius, agent.height];

        if !is_led {
            ground.is_stood_on(agent.entity, agent.feet, room);

            continue;
        }

        let heading = &of[&agent.entity];

        if seen == Seen::FromTheSide {
            if let Some(end) = heading.ends_near(agent) {
                ground.is_gone_over(agent.entity, vec![end], room);
            }

            continue;
        }

        let link = match &heading.led {
            Some(led) => Some(led.link),
            None => heading.seeks().filter(|_| seek.contains_key(&agent.entity)),
        };

        ground.is_gone_over(agent.entity, heading.goes_over(agent), room);

        for end in link.iter().flat_map(|link| [link.from, link.to]) {
            ground.is_gone_over(agent.entity, vec![end], room);
        }
    }

    for (entity, walker, place, ..) in &others {
        let room = [walker.width / 2.0, walker.height].map(f64::from);

        ground.is_stood_on(*entity, seen.laid(DVec3::from(place.at)), room);
    }

    let near: Vec<DVec3> = found
        .iter()
        .filter(|agent| agent.goal.is_some())
        .map(|agent| agent.feet)
        .collect();
    let comers = comers_near(&physics, seen, &near);

    for comer in &comers {
        ground.is_come_over_by(*comer);
    }

    let mut asides: BTreeMap<Entity, Aside> = BTreeMap::new();

    for (agent, mover) in found.iter().zip(&mut movers) {
        let stands_there = agent.has_arrived && agent.goal.is_some() && agent.walking.stands;
        let Some(mesh) = navigation.mesh_of(&agent.kind).filter(|_| stands_there) else {
            continue;
        };
        let one = Standing {
            entity: agent.entity,
            feet: agent.feet,
            radius: agent.radius,
            height: agent.height,
            mesh,
            able: &agent.able,
            seen,
            meets: meets(agent, &physics),
        };
        let begins = || agent.walking.wanted == Vec3::ZERO && ground.asks_to_step_aside(&one);

        let Some(stood_at) = agent.stood_at.or_else(|| begins().then_some(agent.feet)) else {
            continue;
        };
        let heading = of.entry(agent.entity).or_default();

        let aside = ground.steps_aside(&one, stood_at, heading.steps_to);

        heading.steps_to = None;

        if let Aside::StepsTo(to) = aside {
            let left = flat(to) - flat(agent.feet);

            heading.steps_to = Some(to);
            mover.wanted =
                left.normalize_or_zero() * agent.speed.min(left.length() / SLOWS_WITHIN_SECONDS);
            mover.gives_way = true;
            ground.is_stood_on(agent.entity, to, [agent.radius, agent.height]);
        }

        if let Ok((_, _, _, mut navigates, _, place, _)) = agents.get_mut(agent.entity) {
            let stood_at = seen.told(stood_at, place.at[2]);

            navigates.stood_at = (aside != Aside::IsBack).then_some(stood_at.to_array());
        }

        asides.insert(agent.entity, aside);
    }

    movers.extend(others.into_iter().map(|(_, walker, place, moving, _)| {
        let goes = moving.map_or(Vec3::ZERO, |moving| moving.velocity);
        let velocity = flat(seen.laid(goes.as_dvec3()));

        Mover {
            at: seen.laid(DVec3::from(place.at)),
            velocity,
            wanted: velocity,
            radius: f64::from(walker.width / 2.0),
            height: f64::from(walker.height),
            fastest: velocity.length(),
            gives_way: false,
        }
    }));

    let passes = if seen == Seen::FromTheSide {
        let passers: Vec<Passer> = found
            .iter()
            .zip(&wishes)
            .zip(&movers)
            .map(|((agent, (is_led, wish)), mover)| {
                let heading = &of[&agent.entity];
                let until = heading.steps_to.or_else(|| heading.walks_on_to());

                let does = if *is_led && !wish.is_steered {
                    Does::IsOnALink
                } else if let Some(until) = until.filter(|_| !wish.waits && mover.wanted.x != 0.0) {
                    Does::Walks {
                        wants: mover.wanted.x,
                        until: until.x,
                    }
                } else if *is_led {
                    Does::Waits {
                        wants: mover.wanted.x,
                    }
                } else {
                    Does::Stands
                };

                Passer {
                    entity: agent.entity,
                    at: agent.feet,
                    goes: agent.goes.x,
                    radius: agent.radius,
                    height: agent.height,
                    does,
                    held_up_since: heading.held_up_since,
                }
            })
            .chain(
                movers[found.len()..]
                    .iter()
                    .zip(nobody_leads)
                    .map(|(mover, entity)| Passer {
                        entity,
                        at: mover.at,
                        goes: mover.velocity.x,
                        radius: mover.radius,
                        height: mover.height,
                        does: Does::IsLedByNobodyHere,
                        held_up_since: None,
                    }),
            )
            .collect();

        made_room(&passers, step)
    } else {
        vec![Passes::default(); found.len()]
    };
    let mut tries: Vec<Option<f64>> = vec![None; found.len()];
    let steered: Vec<DVec2> = if seen == Seen::FromTheSide {
        passes.iter().map(|passes| DVec2::X * passes.goes).collect()
    } else {
        let come_at: Vec<Vec<Oncoming>> = found
            .iter()
            .zip(&movers)
            .map(|(agent, mover)| {
                if mover.gives_way && !comers.is_empty() {
                    meets(agent, &physics).heeded(&comers)
                } else {
                    Vec::new()
                }
            })
            .collect();

        let take_turns: Vec<DVec3> = found
            .iter()
            .filter(|agent| of[&agent.entity].turns.is_by_a_strait())
            .map(|agent| agent.feet)
            .collect();
        let is_among_who_take_turns = |feet: DVec3| {
            take_turns
                .iter()
                .any(|other| other.distance_squared(feet) < METRES_AMONG_WHO_TAKE_TURNS.powi(2))
        };

        let mut steered = Crowd::default().steered_past(&movers, &come_at, seconds);

        for ((((agent, come_at), (_, wish)), steered), tries) in found
            .iter()
            .zip(&come_at)
            .zip(&wishes)
            .zip(&mut steered)
            .zip(&mut tries)
        {
            let Some(mesh) = navigation.mesh_of(&agent.kind) else {
                continue;
            };

            if !come_at.is_empty() || wish.is_by_a_shaft || is_among_who_take_turns(agent.feet) {
                *tries = Some(steered.length());
                *steered = kept_on_the_ground(mesh, agent.feet, agent.radius, *steered);
            }

            *steered = kept_off_what_is_never_walked(mesh, &agent.able, agent.feet, *steered);
        }

        steered
    };

    for ((((agent, (is_led, wish)), steered), passes), tries) in
        found.iter().zip(wishes).zip(steered).zip(passes).zip(tries)
    {
        let entity = agent.entity;
        let heading = of.entry(entity).or_default();
        let Ok((_, _, mut walker, mut navigates, mut walking, mut place, parent)) =
            agents.get_mut(entity)
        else {
            continue;
        };

        heading.held_up_since = passes.held_up_since;

        if walker.lets_by != passes.lets_by {
            walker.lets_by = passes.lets_by;
        }

        if stopped.contains(&entity) || wish.arrives {
            walking.wanted = Vec3::ZERO;
        }

        if wish.arrives {
            navigates.arrived = true;
            commands.queue(move |world: &mut World| tells_it_and_all_above(world, entity, ARRIVED));
        }

        if wish.falls_short && !navigates.falls_short {
            navigates.falls_short = true;
            commands
                .queue(move |world: &mut World| tells_it_and_all_above(world, entity, FALLS_SHORT));
        }

        if let Some(asked) = wish.asks_to_pass.and_then(placed_as) {
            let lift = navigation.shafts().body_of(asked);

            commands.queue(move |world: &mut World| {
                for one in iter::once(asked).chain(lift) {
                    tells(world, one, ASKS_TO_PASS, entity);
                }
            });
        }

        let takes_ropes = heading.led.is_some_and(|led| led.takes_ropes());

        if (is_led && !takes_ropes) || asides.contains_key(&entity) {
            walking.goes_past_ropes();
        }

        if let Some(aside) = asides.get(&entity) {
            heading.velocity = match aside {
                Aside::StepsTo(_) => steered,
                Aside::Stays | Aside::IsBack => DVec2::ZERO,
            };
            walking.wanted = seen.toward(heading.velocity).as_vec3();

            continue;
        }

        if !is_led {
            heading.velocity = DVec2::ZERO;

            continue;
        }

        let velocity = if wish.is_steered {
            steered
        } else {
            wish.wanted
        };

        if wish.wanted != DVec2::ZERO {
            heading.is_short_since = None;

            if navigates.falls_short {
                navigates.falls_short = false;
            }
        }

        heading.velocity = velocity;

        if let Some(link) = wish.sets_down {
            walking.is_set_down();
            place.at = lineage.placed_at(parent, seen.told(link.to, place.at[2]));

            if seen == Seen::InDepth
                && let Some(bearing) = faces(&link)
            {
                place.bearing = bearing;
            }

            commands.queue(move |world: &mut World| is_drawn_from_where_it_stands(world, entity));

            continue;
        }

        if wish.is_steered {
            let tries = tries.unwrap_or(velocity.length());

            heading.judge(agent.feet, [tries, agent.speed], step, seconds);
        } else {
            heading.judged_at = step;
            heading.judged_from = agent.feet;
        }

        walking.wanted = seen.toward(velocity).as_vec3() + Vec3::Y * wish.climbs as f32;

        if wish.leaps > 0.0 {
            walking.leaps = wish.leaps;
        }

        if seen != Seen::InDepth {
            continue;
        }

        let faces = match &heading.led {
            Some(led) if velocity != DVec2::ZERO && led.ride.is_none() => led.faces(),
            _ => velocity,
        };
        let bearing = turned_toward(place.bearing, faces, seconds);

        if bearing != place.bearing {
            place.bearing = bearing;
        }
    }
}
