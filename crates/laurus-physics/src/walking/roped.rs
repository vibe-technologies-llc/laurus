use std::collections::BTreeMap;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    resource::Resource,
    world::Mut,
};
use glam::{DVec3, Vec3};
use rapier3d_f64::prelude::RigidBodyHandle;

use super::{
    Gone, Walking,
    climbing::{LEAST_SHARE_OF_A_WISH, REACH_OF_A_HAND, SHARE_OF_A_PACE_CLIMBED},
    fronts::Fronts,
    nimble::Nimble,
    steeped::{Steeped, Urge},
};
use crate::{
    form::vector,
    impact::gives_way,
    parts::Walker,
    physics::{Physics, wide},
};

pub const METRES_UNDER_ITS_END_ONE_STOPS: f64 = 0.3;
const SHARE_OF_THE_HEIGHT_THE_HANDS_ARE_AT: f64 = 0.95;
const METRES_BETWEEN_THE_BODY_AND_THE_ROPE: f64 = 0.05;
const METRES_A_SECOND_DRAWN_TO_A_ROPE: f64 = 2.0;
const METRES_A_SECOND_SQUARED_OF_A_PUMP: f64 = 2.0;
const DEGREES_PUMPED_TO_AT_MOST: f64 = 60.0;
const DEGREES_SWUNG_TO_AT_MOST: f64 = 75.0;
const SHARE_OF_ITS_SPEED_THE_AIR_TAKES_A_SECOND: f64 = 0.25;
const TIMES_ONES_WEIGHT_THE_END_IS_PULLED_BY_AT_MOST: f64 = 5.0;
const METRES_A_SECOND_LEAPT_ALONG_A_WISH: f64 = 1.5;
const LEAST_METRES_A_SECOND_COME_AT_A_ROPE: f64 = 0.5;
const METRES_ASIDE_THAT_ARE_UPON_IT: f64 = 0.05;
const SLACK_THAT_IS_STILL_TAUT: f64 = 1e-3;
const METRES_ASIDE_OF_ONE_AT_REST: f64 = 1e-3;
const METRES_A_SECOND_OF_ONE_AT_REST: f64 = 2e-3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dangle {
    pub from: DVec3,
    pub metres: f64,
    pub borne_by: Option<Entity>,
    pub way: Vec<(f64, DVec3)>,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Dangles(pub BTreeMap<Entity, Dangle>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnARope {
    pub rope: Entity,
    pub metres: f64,
    pub climbs: f64,
    pub into: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffARope {
    pub rope: Entity,
    pub into: DVec3,
    pub has_turned_away: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Ropes<'a> {
    pub all: &'a Dangles,
    pub held_by: &'a EntityHashMap<Entity>,
    pub walker: Entity,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Pulled {
    pub impulse: DVec3,
    pub at: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct Pivot {
    at: DVec3,
    goes: DVec3,
    gives_way: f64,
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    pivot: Pivot,
    hands: DVec3,
    goes: DVec3,
    metres: f64,
    lengthens: f64,
    weighs: f64,
    is_left_to_itself: bool,
}

#[derive(Clone, Copy, Debug)]
struct Swung {
    hands: DVec3,
    goes: DVec3,
    pulls: DVec3,
}

fn nearest_on([from, to]: [DVec3; 2], at: DVec3) -> (f64, DVec3) {
    let goes = to - from;
    let share = ((at - from).dot(goes) / goes.length_squared()).clamp(0.0, 1.0);
    let share = if share.is_finite() { share } else { 0.0 };

    (share, from + goes * share)
}

impl Dangle {
    pub fn nearest_to(&self, at: DVec3) -> Option<(f64, DVec3)> {
        self.way
            .windows(2)
            .map(|two| {
                let [(begins, from), (ends, to)] = [two[0], two[1]];

                let (share, nearest) = nearest_on([from, to], at);

                (begins + (ends - begins) * share, nearest)
            })
            .min_by(|(_, one), (_, other)| one.distance(at).total_cmp(&other.distance(at)))
    }
}

impl<'a> Ropes<'a> {
    fn free(&self, rope: Entity) -> Option<&'a Dangle> {
        self.all.0.get(&rope).filter(|_| {
            self.held_by
                .get(&rope)
                .is_none_or(|holder| *holder == self.walker)
        })
    }
}

fn above_the_feet(walker: &Walker) -> DVec3 {
    DVec3::Y * walker.height(walker.is_low) * SHARE_OF_THE_HEIGHT_THE_HANDS_ARE_AT
}

pub fn hands_on_a_rope(walker: &Walker, feet: DVec3, into: DVec3, is_in_a_plane: bool) -> DVec3 {
    let before_the_body = if is_in_a_plane {
        0.0
    } else {
        f64::from(walker.width) / 2.0 + METRES_BETWEEN_THE_BODY_AND_THE_ROPE
    };

    feet + above_the_feet(walker) + into * before_the_body
}

pub fn reach_to_a_rope(walker: &Walker) -> f64 {
    f64::from(walker.width) / 2.0 + REACH_OF_A_HAND
}

fn height_reached_by(metres: f64, degrees: f64) -> f64 {
    metres * (1.0 - degrees.to_radians().cos())
}

impl Swing {
    fn height_at(&self, hands: DVec3) -> f64 {
        hands.y - (self.pivot.at.y - self.metres)
    }

    fn fastest_at(&self, hands: DVec3, goes: DVec3) -> f64 {
        if self.weighs <= 0.0 {
            return f64::INFINITY;
        }

        let left = height_reached_by(self.metres, DEGREES_SWUNG_TO_AT_MOST) - self.height_at(hands);
        let highest = (2.0 * self.weighs * left.max(0.0)).sqrt();

        if !self.is_left_to_itself {
            return highest;
        }

        let fallen = 2.0 * self.weighs * (self.hands.y - hands.y);
        let as_far_as_it_fell = (goes.length_squared() + fallen).max(0.0).sqrt();

        highest.min(as_far_as_it_fell)
    }

    fn goes_on(&self, urged: DVec3, seconds: f64) -> Swung {
        let hangs = self.hands - self.pivot.at;
        let longest = self
            .metres
            .max(hangs.length() - METRES_A_SECOND_DRAWN_TO_A_ROPE * seconds);

        let hands = self.hands + urged * seconds;
        let reaches = hands - self.pivot.at;

        if reaches.length() <= longest {
            return Swung {
                hands,
                goes: urged,
                pulls: DVec3::ZERO,
            };
        }

        let out = reaches.normalize_or(DVec3::NEG_Y);
        let hands = self.pivot.at + out * longest;
        let was_taut = hangs.length() >= longest - SLACK_THAT_IS_STILL_TAUT;

        let relative = urged - self.pivot.goes;
        let was_out = if was_taut {
            hangs.normalize_or(out)
        } else {
            out
        };

        let outward = relative.dot(was_out);

        let along = relative - was_out * outward;
        let speed = along.length().min(self.fastest_at(hands, self.goes));

        let along = along.reject_from_normalized(out).normalize_or_zero() * speed;

        let held_back = (outward - self.lengthens).max(0.0);
        let pulls = out * (held_back / (1.0 + self.pivot.gives_way));
        let pivot_goes = self.pivot.goes + pulls * self.pivot.gives_way;

        Swung {
            hands,
            goes: pivot_goes + along + out * outward.min(self.lengthens),
            pulls,
        }
    }

    fn is_at_rest(&self) -> bool {
        let hangs = self.hands - self.pivot.at;

        self.is_left_to_itself
            && self.goes.length() < METRES_A_SECOND_OF_ONE_AT_REST
            && hangs.with_y(0.0).length() < METRES_ASIDE_OF_ONE_AT_REST
            && (hangs.y + self.metres).abs() < SLACK_THAT_IS_STILL_TAUT
    }
}

impl Walking {
    pub fn on_a_rope(&self) -> Option<OnARope> {
        self.seems.map_or(self.rope, |seems| seems.rope)
    }

    #[must_use]
    pub fn seeming_on(self, rope: Option<OnARope>) -> Self {
        Self {
            seems: self.seems.map(|seems| super::Seeming { rope, ..seems }),
            ..self
        }
    }

    #[must_use]
    pub fn put_right_on(self, rope: Option<OnARope>) -> Self {
        Self { rope, ..self }
    }

    pub fn lets_ropes_be(&mut self) {
        self.lets_ropes_be = true;
    }

    pub fn goes_past_ropes(&mut self) {
        self.goes_past_ropes = true;
    }

    pub const fn is_letting_ropes_be(&self) -> bool {
        self.lets_ropes_be
    }

    pub(super) fn is_off_the_rope(&mut self) {
        self.off_a_rope = self.rope.take().map(|on| OffARope {
            rope: on.rope,
            into: on.into,
            has_turned_away: false,
        });
    }

    pub(super) fn turns_from_the_rope_it_left(&mut self) {
        let wanted = self.wanted.as_dvec3();

        if self.stands || self.swims || self.holds.is_some() {
            self.off_a_rope = None;
        } else if let Some(off) = &mut self.off_a_rope {
            off.has_turned_away |= wanted.dot(off.into) < 0.0;
        }
    }

    pub(super) fn keeps_the_speed_of_a_swing(&self, wanted: DVec3) -> Option<DVec3> {
        self.off_a_rope?;

        let goes = self.goes.with_y(0.0);
        let toward = wanted.normalize_or(goes.normalize_or_zero());

        Some(toward * goes.dot(toward).max(wanted.length()))
    }

    fn climbs_a_rope_at(&self) -> f64 {
        let up = f64::from(self.wanted.y);
        let least = f64::from(self.wanted.length()) * LEAST_SHARE_OF_A_WISH;

        if up.abs() < least {
            0.0
        } else {
            up * SHARE_OF_A_PACE_CLIMBED
        }
    }

    fn leaps_off_the_rope(&mut self, up: f64) {
        let along = self.wanted.as_dvec3().with_y(0.0).normalize_or_zero();

        self.is_off_the_rope();

        if self.wanted.y >= 0.0 {
            self.goes += along * METRES_A_SECOND_LEAPT_ALONG_A_WISH + DVec3::Y * up;
        }
    }

    fn pumps(&self, swing: &Swing) -> DVec3 {
        let push = self.wanted.as_dvec3().with_y(0.0).clamp_length_max(1.0)
            * METRES_A_SECOND_SQUARED_OF_A_PUMP;
        let goes = swing.goes - swing.pivot.goes;

        let has = goes.length_squared() / 2.0 + swing.weighs * swing.height_at(swing.hands);
        let most = swing.weighs * height_reached_by(swing.metres, DEGREES_PUMPED_TO_AT_MOST);

        if has >= most && goes.dot(push) > 0.0 {
            DVec3::ZERO
        } else {
            push
        }
    }

    pub(super) fn finds_a_rope(
        &mut self,
        ropes: &Ropes<'_>,
        walker: &Walker,
        feet: DVec3,
        is_in_a_plane: bool,
    ) {
        let is_carried = self.nimble.is_vaulting() || self.nimble.wall().is_some();

        if ropes.all.0.is_empty()
            || self.lets_ropes_be
            || self.goes_past_ropes
            || self.holds.is_some()
            || is_carried
            || walker.crouches
        {
            return;
        }

        let hands = feet + above_the_feet(walker);
        let reach = reach_to_a_rope(walker);

        let nearest = ropes
            .all
            .0
            .keys()
            .filter(|rope| {
                self.off_a_rope
                    .is_none_or(|off| off.rope != **rope || off.has_turned_away)
            })
            .filter_map(|rope| Some((*rope, ropes.free(*rope)?)))
            .filter(|(_, dangle)| dangle.metres > METRES_UNDER_ITS_END_ONE_STOPS)
            .filter_map(|(rope, dangle)| {
                let (metres, at) = dangle.nearest_to(hands)?;

                Some((rope, metres, at - hands))
            })
            .filter(|(.., away)| away.length() <= reach)
            .filter_map(|(rope, metres, away)| {
                Some((rope, metres, away, self.goes_at_a_rope(away)?))
            })
            .min_by(|(.., one, _), (.., other, _)| one.length().total_cmp(&other.length()));

        let Some((rope, metres, _, into)) = nearest else {
            return;
        };
        let into = if is_in_a_plane {
            DVec3::X * into.x.signum()
        } else {
            into
        };

        self.rope = Some(OnARope {
            rope,
            metres: metres.max(METRES_UNDER_ITS_END_ONE_STOPS),
            climbs: 0.0,
            into,
        });
        self.off_a_rope = None;
        self.nimble = Nimble::default();
        self.ground = None;
        self.stands = false;
        self.swims = false;
        self.is_on_a_platform = false;
    }

    fn goes_at_a_rope(&self, away: DVec3) -> Option<DVec3> {
        let is_in_the_air = !self.stands && !self.swims;
        let wish = self.wanted.as_dvec3();

        let course = if wish != DVec3::ZERO {
            wish.with_y(0.0)
        } else if is_in_the_air
            && self.goes.with_y(0.0).length() >= LEAST_METRES_A_SECOND_COME_AT_A_ROPE
        {
            self.goes.with_y(0.0)
        } else {
            DVec3::ZERO
        };

        let aside = away.with_y(0.0);

        if aside.length() <= METRES_ASIDE_THAT_ARE_UPON_IT {
            let is_asked_for = wish.y > 0.0 || is_in_the_air && course != DVec3::ZERO;

            return is_asked_for.then(|| course.normalize_or(DVec3::X));
        }

        let toward = aside.normalize();
        let is_toward_it =
            course != DVec3::ZERO && course.dot(toward) >= course.length() * LEAST_SHARE_OF_A_WISH;

        (is_toward_it || wish.y > 0.0 && course == DVec3::ZERO).then_some(toward)
    }
}

impl Physics {
    fn pivot_of(&self, dangle: &Dangle, bearer: Option<RigidBodyHandle>, walker: &Walker) -> Pivot {
        let body = bearer.and_then(|bearer| self.world.bodies.get(bearer));
        let at = vector(dangle.from);

        let gives_way = [DVec3::X, DVec3::Y, DVec3::Z]
            .into_iter()
            .map(|along| gives_way(body, at, vector(along)))
            .fold(0.0, f64::max);

        Pivot {
            at: dangle.from,
            goes: body.map_or(DVec3::ZERO, |body| wide(body.velocity_at_point(at))),
            gives_way: gives_way * f64::from(walker.kilograms),
        }
    }

    pub(super) fn is_pulled_down(
        &mut self,
        bearer: Option<RigidBodyHandle>,
        pulled: &Pulled,
        most: f64,
    ) {
        let body = bearer
            .and_then(|bearer| self.world.bodies.get_mut(bearer))
            .filter(|body| body.is_dynamic());

        if let Some(body) = body {
            body.apply_impulse_at_point(
                vector(pulled.impulse.clamp_length_max(most)),
                vector(pulled.at),
                true,
            );
        }
    }

    pub(super) fn gone_on_a_rope(
        &self,
        walking: &mut Walking,
        (walker, body): (&mut Mut<'_, Walker>, RigidBodyHandle),
        (ropes, bearer): (&Ropes<'_>, Option<RigidBodyHandle>),
        stood: DVec3,
        seconds: f64,
        steeped: &Steeped,
    ) -> Option<(Gone, Pulled)> {
        let on = walking.rope?;

        walking.seems = None;

        let leaps = f64::from(std::mem::take(&mut walking.leaps));

        if leaps > 0.0 {
            walking.leaps_off_the_rope(leaps);

            return None;
        }

        let climbs = walking.climbs_a_rope_at();
        let highest = METRES_UNDER_ITS_END_ONE_STOPS.min(on.metres);

        let metres = (on.metres - climbs * seconds).max(highest);

        let Some(dangle) = ropes.free(on.rope).filter(|rope| metres <= rope.metres) else {
            walking.is_off_the_rope();

            return None;
        };

        let mut walk = self.walk_of(walker, body);

        walk.fronts = Fronts::default();
        walk.looks_around(
            stood,
            (walking.goes.length() + METRES_A_SECOND_DRAWN_TO_A_ROPE) * seconds
                + f64::from(walker.width),
            None,
            [0.0; 2],
        );

        let is_low = walker.crouches
            || walker.is_low && !walk.has_room(stood + DVec3::Y * walk.half_its_height);

        if walker.is_low != is_low {
            walker.is_low = is_low;
        }

        walk.stands_as_tall_as(walker);

        let is_in_a_plane = self.plane.is_some();
        let hands = hands_on_a_rope(walker, stood, on.into, is_in_a_plane);
        let falls = self.world.gravity.y * f64::from(walker.gravity) * (1.0 - steeped.lifts);
        let pivot = self.pivot_of(dangle, bearer, walker);

        let is_left_to_itself = walking.wanted == Vec3::ZERO
            && steeped.carried == DVec3::ZERO
            && pivot.goes == DVec3::ZERO
            && pivot.gives_way == 0.0;
        let swing = Swing {
            pivot,
            hands,
            goes: walking.goes,
            metres,
            lengthens: (metres - on.metres) / seconds,
            weighs: -falls,
            is_left_to_itself,
        };

        if swing.is_at_rest() {
            walking.goes = DVec3::ZERO;
            walking.rope = Some(OnARope { climbs: 0.0, ..on });

            let gone = Gone {
                now: stood,
                met: Vec::new(),
                pushes_at: DVec3::ZERO,
            };
            let pulled = Pulled {
                impulse: DVec3::ZERO,
                at: pivot.at,
            };

            return Some((gone, pulled));
        }

        let urge = Urge {
            toward: steeped.carried + walking.pumps(&swing) + DVec3::Y * falls,
            held: steeped.held + SHARE_OF_ITS_SPEED_THE_AIR_TAKES_A_SECOND,
        };
        let swung = swing.goes_on(urge.moves(walking.goes, seconds), seconds);

        let to_the_middle = DVec3::Y * walk.half_its_height;
        let from = walk.freed(stood + to_the_middle);
        let to = stood + (swung.hands - hands) + to_the_middle;

        self.treads(walking, &mut walk, from, seconds);

        let (at, _) = walk.slid(from, to - from, true);
        let now = at - to_the_middle;
        let ground = walk.ground_among(0, at);
        let met = std::mem::take(&mut walk.met);

        walking.goes = swung.goes;
        walking.is_stopped_by(&met);

        let hands = hands_on_a_rope(walker, now, on.into, is_in_a_plane);
        let could_not_follow = climbs > 0.0;

        let metres = if could_not_follow {
            metres.max(hands.distance(pivot.at).min(on.metres))
        } else {
            metres
        };

        walking.rope = Some(OnARope {
            metres,
            climbs: (on.metres - metres) / seconds,
            ..on
        });

        let wanted = walking.wanted.as_dvec3();
        let steps_away = climbs == 0.0
            && wanted.dot(on.into) <= -wanted.length() * LEAST_SHARE_OF_A_WISH
            && wanted != DVec3::ZERO;

        if let Some(ground) = ground.filter(|_| climbs < 0.0 || steps_away) {
            walking.rope = None;
            walking.stands = true;
            walking.ground = Some(ground.solid);
            walking.goes.y = 0.0;
        }

        let gone = Gone {
            now,
            met,
            pushes_at: swung.goes,
        };
        let pulled = Pulled {
            impulse: swung.pulls * f64::from(walker.kilograms),
            at: pivot.at,
        };

        Some((gone, pulled))
    }
}

pub(super) fn hardest_pull(walker: &Walker, gravity: f64, seconds: f64) -> f64 {
    f64::from(walker.kilograms) * gravity * seconds * TIMES_ONES_WEIGHT_THE_END_IS_PULLED_BY_AT_MOST
}
