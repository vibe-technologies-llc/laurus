use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3};
use laurus_navigation::{By, Link, LinkId};
use laurus_physics::Deck;

use super::leading::Led;

const STEPS_A_SHAFT_RESTS_BEFORE_IT_IS_LAID: u64 = 30;
const STAYS_WHERE_IT_WAS_WITHIN: f64 = 1e-3;
const LAID_ANEW_PAST: f64 = 0.05;
const A_SHAFT_GOES_UNDER_THE_GROUND_BY: f64 = 0.5;
const A_SHAFT_STANDS_OVER_ITS_UPPER_FLOOR_BY: f64 = 2.0;

const STANDS_LEVEL_WITHIN: f64 = 0.2;
const SLOW_ENOUGH_TO_STEP_ON: f64 = 0.1;
const FARTHEST_FROM_AN_END: f64 = 2.0;
const ON_ITS_FLOOR_WITHIN: f64 = 0.3;
const KEPT_OFF_THE_RIM: f64 = 0.1;
const KEPT_BETWEEN_RIDERS: f64 = 0.15;
const CLOSE_ENOUGH_TO_BE_IN_THE_WAY: f64 = 0.6;
const THE_SAME_END_WITHIN: f64 = 0.5;

#[derive(Clone, Debug, PartialEq)]
struct Shaft {
    body: Entity,
    laid: Deck,
    felt: DVec2,
    still_for: u64,
}

#[derive(Debug, Default)]
pub struct Shafts {
    of: BTreeMap<Entity, Shaft>,
    said_to_have_none: BTreeSet<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rider {
    pub entity: Entity,
    pub at: DVec2,
    pub place: DVec2,
    pub radius: f64,
    pub gets_off_at: Option<DVec3>,
    pub is_on_deck: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lift {
    pub body: Entity,
    pub deck: Deck,
    pub riders: Vec<Rider>,
}

#[derive(Debug, Default)]
pub struct Lifts {
    of: BTreeMap<LinkId, Lift>,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Shaft {
    fn new(body: Entity, deck: Deck) -> Self {
        Self {
            body,
            laid: deck,
            felt: flat(deck.middle),
            still_for: 0,
        }
    }

    fn follows(&mut self, deck: Deck) {
        let at = flat(deck.middle);

        if at.distance(self.felt) > STAYS_WHERE_IT_WAS_WITHIN {
            self.felt = at;
            self.still_for = 0;

            return;
        }

        self.still_for += 1;

        if self.still_for >= STEPS_A_SHAFT_RESTS_BEFORE_IT_IS_LAID
            && at.distance(flat(self.laid.middle)) > LAID_ANEW_PAST
        {
            self.laid = deck;
        }
    }

    fn corners(&self, [one, other]: [DVec3; 2]) -> [DVec3; 8] {
        let lowest = one.y.min(other.y) - A_SHAFT_GOES_UNDER_THE_GROUND_BY;
        let highest = one.y.max(other.y) + A_SHAFT_STANDS_OVER_ITS_UPPER_FLOOR_BY;
        let [across, along] = self.laid.sides;

        std::array::from_fn(|bits| {
            let signed = |bit: usize| if bits & bit == 0 { -1.0 } else { 1.0 };
            let corner = self.laid.middle + across * signed(1) + along * signed(2);

            corner.with_y(if bits & 4 == 0 { lowest } else { highest })
        })
    }
}

impl Shafts {
    pub fn keeps_those_of(&mut self, is_there: impl Fn(Entity) -> bool) {
        self.of.retain(|crossing, _| is_there(*crossing));
        self.said_to_have_none
            .retain(|crossing| is_there(*crossing));
    }

    pub fn laid_for(
        &mut self,
        crossing: Entity,
        found: Option<(Entity, Option<Deck>)>,
        ends: [DVec3; 2],
    ) -> Option<[DVec3; 8]> {
        let Some((body, deck)) = found else {
            self.of.remove(&crossing);

            if self.said_to_have_none.insert(crossing) {
                tracing::warn!(
                    %crossing,
                    "a crossing by lift has no body that is led below it; nobody is led over it"
                );
            }

            return None;
        };

        if self.of.get(&crossing).is_some_and(|was| was.body != body) {
            self.of.remove(&crossing);
        }

        if let Some(deck) = deck {
            self.of
                .entry(crossing)
                .and_modify(|shaft| shaft.follows(deck))
                .or_insert_with(|| Shaft::new(body, deck));
        }

        self.of.get(&crossing).map(|shaft| shaft.corners(ends))
    }

    pub fn bodies(&self) -> impl Iterator<Item = (LinkId, Entity)> + '_ {
        self.of
            .iter()
            .map(|(crossing, shaft)| (LinkId::Placed(crossing.to_bits()), shaft.body))
    }

    pub fn body_of(&self, crossing: Entity) -> Option<Entity> {
        self.of.get(&crossing).map(|shaft| shaft.body)
    }
}

fn along_a_side(half: f64, radius: f64) -> Vec<f64> {
    let spare = 2.0 * (half - radius - KEPT_OFF_THE_RIM);

    if spare <= 0.0 {
        return vec![0.0];
    }

    let apart = 2.0 * radius + KEPT_BETWEEN_RIDERS;
    let many = (spare / apart).floor();

    if many < 1.0 {
        return vec![0.0];
    }

    (0..=many as u32)
        .map(|nth| spare * (f64::from(nth) / many - 0.5))
        .collect()
}

impl Lift {
    pub fn new(body: Entity, deck: Deck) -> Self {
        Self {
            body,
            deck,
            riders: Vec::new(),
        }
    }

    fn sides(&self) -> [(DVec2, f64); 2] {
        self.deck.sides.map(|side| {
            let side = flat(side);

            (side.normalize_or_zero(), side.length())
        })
    }

    fn within(&self, at: DVec2, radius: f64) -> DVec2 {
        self.sides()
            .into_iter()
            .map(|(toward, half)| {
                let most = (half - radius).max(0.0);

                toward * at.dot(toward).clamp(-most, most)
            })
            .sum()
    }

    pub fn off_its_middle(&self, at: DVec3) -> DVec2 {
        flat(at) - flat(self.deck.middle)
    }

    pub fn at(&self, place: DVec2) -> DVec2 {
        flat(self.deck.middle) + place
    }

    pub fn place_nearest(&self, at: DVec3, radius: f64) -> DVec2 {
        self.within(self.off_its_middle(at), radius + KEPT_OFF_THE_RIM)
    }

    pub fn is_under(&self, feet: DVec3) -> bool {
        let at = self.off_its_middle(feet);
        let is_level = (feet.y - self.deck.middle.y).abs() <= ON_ITS_FLOOR_WITHIN;

        is_level && self.within(at, 0.0).distance(at) <= STAYS_WHERE_IT_WAS_WITHIN
    }

    pub fn is_slow(&self) -> bool {
        self.deck.velocity.length() <= SLOW_ENOUGH_TO_STEP_ON
    }

    pub fn is_level_with(&self, end: DVec3, step: f64) -> bool {
        (self.deck.middle.y - end.y).abs() <= step.min(STANDS_LEVEL_WITHIN)
    }

    pub fn is_in_at(&self, end: DVec3, step: f64) -> bool {
        let beside = self.off_its_middle(end);

        self.is_level_with(end, step)
            && self.is_slow()
            && self.within(beside, 0.0).distance(beside) <= FARTHEST_FROM_AN_END
    }

    fn lets_nobody_off_at(&self, end: DVec3) -> bool {
        !self.riders.iter().any(|rider| {
            rider
                .gets_off_at
                .is_some_and(|at| at.distance(end) < THE_SAME_END_WITHIN)
        })
    }

    pub fn place_for(&self, radius: f64, from: DVec3, before: usize) -> Option<DVec2> {
        if !self.lets_nobody_off_at(from) {
            return None;
        }

        let [(across, half_across), (along, half_along)] = self.sides();
        let enters = self.place_nearest(from, radius);

        let mut free: Vec<DVec2> = along_a_side(half_along, radius)
            .into_iter()
            .flat_map(|far| {
                along_a_side(half_across, radius)
                    .into_iter()
                    .map(move |aside| along * far + across * aside)
            })
            .filter(|place| {
                self.riders
                    .iter()
                    .all(|rider| rider.place.distance(*place) >= rider.radius + radius)
            })
            .collect();

        free.sort_by(|one, other| other.distance(enters).total_cmp(&one.distance(enters)));

        free.first().copied().filter(|_| free.len() > before)
    }

    pub fn is_let_off(&self, entity: Entity, end: DVec3) -> bool {
        let far = |rider: &Rider| (self.at(rider.at).distance(flat(end)), rider.entity);

        let Some(one) = self.riders.iter().find(|rider| rider.entity == entity) else {
            return true;
        };

        !self.riders.iter().any(|other| {
            other.gets_off_at.is_some()
                && other.is_on_deck
                && far(other) < far(one)
                && other.at.distance(one.at)
                    < one.radius + other.radius + CLOSE_ENOUGH_TO_BE_IN_THE_WAY
        })
    }
}

impl Lifts {
    pub fn comes(&mut self, id: LinkId, lift: Lift) {
        self.of.insert(id, lift);
    }

    pub fn of(&self, link: &Link) -> Option<&Lift> {
        self.of.get(&link.id).filter(|_| link.by == By::Lift)
    }

    pub fn takes(&mut self, link: &Link, rider: Rider) {
        if let Some(lift) = self.of.get_mut(&link.id) {
            lift.riders.push(rider);
        }
    }

    pub fn is_ridden_by(&mut self, entity: Entity, led: &Led) {
        let rider = self
            .of
            .get_mut(&led.link.id)
            .and_then(|lift| lift.riders.iter_mut().find(|rider| rider.entity == entity));

        if let Some(rider) = rider {
            rider.gets_off_at = Some(led.link.to);
        }
    }

    pub fn each(&mut self) -> impl Iterator<Item = (LinkId, &mut Lift)> {
        self.of.iter_mut().map(|(id, lift)| (*id, lift))
    }

    pub fn under(&self, feet: DVec3, borne_by: &[Entity]) -> Option<(LinkId, &Lift)> {
        self.of
            .iter()
            .find(|(_, lift)| borne_by.contains(&lift.body) || lift.is_under(feet))
            .map(|(id, lift)| (*id, lift))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADIUS: f64 = 0.25;
    const ITS_DOOR: DVec3 = DVec3::new(0.0, 0.0, 2.0);

    fn a_lift(across: f64, along: f64) -> Lift {
        Lift::new(
            Entity::from_bits(1),
            Deck {
                middle: DVec3::ZERO,
                sides: [DVec3::X * across / 2.0, DVec3::NEG_Z * along / 2.0],
                velocity: DVec3::ZERO,
            },
        )
    }

    fn a_rider(entity: u64, at: DVec2, gets_off_at: Option<DVec3>) -> Rider {
        Rider {
            entity: Entity::from_bits(entity),
            at,
            place: at,
            radius: RADIUS,
            gets_off_at,
            is_on_deck: true,
        }
    }

    #[test]
    fn a_lift_takes_as_many_as_have_room_and_the_farthest_place_first() {
        let mut lift = a_lift(1.0, 1.6);
        let up = Some(DVec3::Y * 3.0);

        let first = lift.place_for(RADIUS, ITS_DOOR, 0).expect("it is empty");

        assert!(first.y < -0.3, "{first}");
        assert!(lift.place_for(RADIUS, ITS_DOOR, 1).is_some());
        assert_eq!(lift.place_for(RADIUS, ITS_DOOR, 2), None);

        lift.riders.push(a_rider(2, first, up));

        let second = lift.place_for(RADIUS, ITS_DOOR, 0).expect("one more");

        assert!(second.y > 0.3, "{second}");

        lift.riders.push(a_rider(3, second, up));

        assert_eq!(lift.place_for(RADIUS, ITS_DOOR, 0), None);
    }

    #[test]
    fn a_lift_however_small_takes_one_and_nobody_while_another_gets_off() {
        let lift = a_lift(0.5, 0.5);

        assert_eq!(lift.place_for(RADIUS, ITS_DOOR, 0), Some(DVec2::ZERO));
        assert_eq!(lift.place_for(RADIUS, ITS_DOOR, 1), None);

        let mut large = a_lift(4.0, 4.0);

        large.riders.push(a_rider(2, DVec2::ZERO, Some(ITS_DOOR)));

        assert_eq!(large.place_for(RADIUS, ITS_DOOR, 0), None);
    }

    #[test]
    fn a_lift_is_in_only_where_it_stands_level_still_and_near() {
        let still = a_lift(2.0, 2.0);

        let raised = |by: f64| Lift {
            deck: Deck {
                middle: DVec3::Y * by,
                ..still.deck
            },
            ..still.clone()
        };
        let goes = Lift {
            deck: Deck {
                velocity: DVec3::Y,
                ..still.deck
            },
            ..still.clone()
        };

        assert!(still.is_in_at(ITS_DOOR, 0.3));
        assert!(raised(0.15).is_in_at(ITS_DOOR, 0.3));
        assert!(!raised(0.15).is_in_at(ITS_DOOR, 0.1));
        assert!(!raised(0.25).is_in_at(ITS_DOOR, 0.3));
        assert!(!goes.is_in_at(ITS_DOOR, 0.3));
        assert!(!still.is_in_at(ITS_DOOR + DVec3::Z * 3.0, 0.3));
    }

    #[test]
    fn who_is_nearest_the_way_out_gets_off_first() {
        let mut lift = a_lift(2.0, 2.0);
        let out = Some(ITS_DOOR);

        lift.riders = vec![
            a_rider(2, DVec2::new(0.0, -0.4), out),
            a_rider(3, DVec2::new(0.0, 0.4), out),
        ];

        let [back, front] = [2, 3].map(Entity::from_bits);

        assert!(lift.is_let_off(front, ITS_DOOR));
        assert!(!lift.is_let_off(back, ITS_DOOR));

        lift.riders[1].at.y = 1.0;

        assert!(lift.is_let_off(back, ITS_DOOR));
    }

    #[test]
    fn another_lift_put_in_the_place_of_one_has_a_shaft_of_its_own() {
        let mut shafts = Shafts::default();
        let [crossing, one, other] = [1, 2, 3].map(Entity::from_bits);
        let ends = [DVec3::ZERO, DVec3::Y * 3.0];

        let deck = a_lift(2.0, 2.0).deck;
        let small = a_lift(1.0, 1.0).deck;

        let was = shafts.laid_for(crossing, Some((one, Some(deck))), ends);
        let now = shafts.laid_for(crossing, Some((other, Some(small))), ends);

        assert!(was.is_some() && now.is_some() && was != now);
        assert_eq!(shafts.body_of(crossing), Some(other));
        assert_eq!(shafts.laid_for(crossing, None, ends), None);
        assert_eq!(shafts.body_of(crossing), None);
    }

    #[test]
    fn a_shaft_is_laid_anew_only_once_its_lift_rests_elsewhere() {
        let deck = a_lift(2.0, 2.0).deck;
        let moved = |x: f64, y: f64| Deck {
            middle: DVec3::new(x, y, 0.0),
            ..deck
        };

        let mut shaft = Shaft::new(Entity::from_bits(1), deck);

        for step in 0..60 {
            shaft.follows(moved(0.0, f64::from(step) * 0.1));
        }

        assert_eq!(shaft.laid, deck);

        for step in 0..60 {
            shaft.follows(moved(f64::from(step) * 0.1, 0.0));
        }

        assert_eq!(shaft.laid, deck);

        for _ in 0..=STEPS_A_SHAFT_RESTS_BEFORE_IT_IS_LAID {
            shaft.follows(moved(5.9, 0.0));
        }

        assert_eq!(shaft.laid, moved(5.9, 0.0));
    }
}
