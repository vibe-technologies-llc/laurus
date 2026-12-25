mod bending;
mod kept;

use std::{mem, sync::Arc};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    hierarchy::{ChildOf, Children},
    query::{Or, With},
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_asset::{Clip, Rig};
use laurus_physics::{Seating, Ushered, Walker, Walking, WentThrough, who_walks};
use laurus_scene::{Between, Clock, Id, Known, Part, Place, Standing};
use laurus_script::{Allowance, Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

pub use self::kept::LandsAgain;
use self::{
    bending::{Measured, Way, drawn_out, faces, the_short_way},
    kept::{Goes, Under},
};
use super::{
    LedByAnAct, Rigs, SECONDS_A_CLIP_PLAYED_OVER_FADES, marks_of_its_clips,
    parts::{BODY, Landing, Mark, Motion, NOTHING},
    posture::{Posture, Timed},
    shown_at, stands_now,
};
use crate::{game::STEP, net::Net, verbs::tells_it_and_all_above};

const LANDED: &str = "landed";
const CUT_SHORT: &str = "landing cut short";
const TOO_FAR: &str = "cannot land";
const STEPS_ASTRAY: f64 = 1.5;
const METRES_OFF_THE_PLACE_AT_MOST: f64 = 0.01;
const RADIANS_OFF_THE_PLACE_AT_MOST: f32 = 0.02;
const METRES_HELD_UP_AT_MOST: f64 = 0.25;
const METRES_MOVED_BY_ANOTHER: f64 = 1e-3;
const METRES_DRAWN_OUT_AT_MOST: f64 = 0.25;
const STEPS_THE_CLIP_GOES_ON_BY_WHILE_A_LOADED_LANDING_WAITS: f64 = 4.0;
const LEAST_SHARE_DRAWN_OUT: f64 = 0.01;
const SECONDS_ALIKE: f32 = 1e-6;

pub const VERBS: &[Verb] = &[
    Verb {
        name: "land",
        takes: &[
            ("entity", Takes::Entity),
            ("clip", Takes::Text),
            ("to", Takes::VectorOrEntity),
        ],
        gives: Gives::Entity,
        refuses: &[Refuses::Gone, Refuses::Without, Refuses::TooMany],
        says: "Plays a clip of the entity's model once, bent so that its body stands at a place, or where and as another entity stands, as the clip ends; gives the child whose landing says how, which leaves with the clip. Its script is told landed, landing cut short or cannot land.",
        example: "let guard = make();\n\nguard.motion = #{ carries: \"hips\" };\nland(guard, \"sit\", find(\"lamp\"));",
        does: land,
    },
    Verb {
        name: "land",
        takes: &[
            ("entity", Takes::Entity),
            ("clip", Takes::Text),
            ("to", Takes::VectorOrEntity),
            ("joint", Takes::Text),
        ],
        gives: Gives::Entity,
        refuses: &[Refuses::Gone, Refuses::Without, Refuses::TooMany],
        says: "Plays a clip of the entity's model once, bent so that a joint of it is at a place, or where another entity stands, as the clip ends; gives the child whose landing says how, which leaves with the clip.",
        example: "let guard = make();\n\nguard.motion = #{ carries: \"hips\" };\n\nlet climbs = land(guard, \"climb\", vec(0, 1.5, -1), \"left hand\");\n\nclimbs.landing.climbs = true;\nclimbs.landing.through = true;",
        does: land,
    },
];

#[derive(Clone, Debug, PartialEq)]
struct Awaited {
    by: Entity,
    share: f64,
    lands: Standing,
    before: Place,
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Lands {
    under: Under,
    base: Standing,
    measured: Option<Measured>,
    held_to: Option<(Entity, Standing)>,
    by: Option<Entity>,
    left_at: Option<Place>,
    goes_to: Option<Standing>,
    awaited: Option<Awaited>,
    is_of_a_save: bool,
}

#[derive(Clone, Copy, Debug, Component)]
pub struct EasedByALanding;

#[derive(Clone, Copy, Debug, Component)]
pub struct CarriesItsWalker;

#[derive(Clone, Copy, Debug, Component)]
pub struct LeftOff {
    went_until: f64,
    walks: bool,
}

#[derive(Clone, Debug)]
struct Stretch {
    by: Entity,
    landing: Landing,
    begins: f32,
    ends: f32,
}

struct Led<'a> {
    way: Way<'a>,
    body: Entity,
    above: Option<Entity>,
    stretches: &'a [Stretch],
    timed: Timed,
    lasts: f32,
}

enum Ending {
    Goes,
    IsOver,
    CutShort(Option<Entity>, &'static str),
}

struct Took {
    goes_on: Vec3,
    lands: Lands,
    to: Standing,
    ending: Ending,
}

impl Landing {
    pub(super) fn is_of(&self, clip: &str) -> bool {
        self.clip.is_empty() || self.clip == clip
    }

    pub(super) fn stretch(&self, clip: &Clip, marks: &[&Mark]) -> (f32, f32) {
        let marked = |word: &str| {
            marks
                .iter()
                .find(|mark| {
                    !word.is_empty()
                        && mark.tells == word
                        && (mark.clip.is_empty() || mark.clip == clip.name)
                })
                .map(|mark| mark.seconds)
        };

        let begins = marked(&self.begins_at).unwrap_or(self.begins);
        let ends = marked(&self.ends_at).or(self.ends).unwrap_or(clip.seconds);

        (
            begins.clamp(0.0, clip.seconds),
            ends.clamp(0.0, clip.seconds),
        )
    }
}

impl Stretch {
    fn place(&self, world: &World, above: Option<Entity>, share: f32) -> Option<Standing> {
        let said = Place {
            at: self.landing.to,
            bearing: self.landing.bearing,
            ..Place::default()
        };

        let measured_from = if self.landing.at.is_empty() {
            Standing::default()
        } else {
            shown_at(world, self.measured_from(world)?, share)
        };
        let within = above.map_or_else(Standing::default, |above| shown_at(world, above, share));

        let place = within.place_of(&measured_from.with(&said));

        DVec3::from(place.at)
            .is_finite()
            .then(|| Standing::default().with(&place))
    }

    fn measured_from(&self, world: &World) -> Option<Entity> {
        let named = Id::new(&self.landing.at)?;

        world
            .resource::<Known>()
            .found_from(world.get::<Id>(self.by), &named)
    }
}

fn below(above: &Standing, stands: &Standing) -> Standing {
    Standing::default().with(&above.place_of(stands))
}

fn on_top_of(above: &Standing, stands: &Standing) -> Standing {
    above.with(&Standing::default().place_of(stands))
}

fn put(place: &Place, stands: &Standing) -> Place {
    let at = stands.at.to_array();

    if place.pitch == 0.0 && place.roll == 0.0 {
        Place {
            at,
            bearing: -faces(stands).to_degrees(),
            ..place.clone()
        }
    } else {
        Place {
            at,
            ..place
                .clone()
                .turned_to(stands.turned * (1.0 / stands.scale().max(f32::MIN_POSITIVE)))
        }
    }
}

pub(super) fn is_led(world: &World, model: Entity) -> bool {
    world
        .get::<Lands>(model)
        .is_some_and(|lands| lands.under.goes != Goes::NoMore)
}

pub(super) fn has_gone_already(world: &mut World, model: Entity, shown_at: f64) -> bool {
    let left_off = world.get::<LeftOff>(model).copied();

    if left_off.is_some_and(|left_off| shown_at >= left_off.went_until) {
        world.entity_mut(model).remove::<LeftOff>();
    }

    let is_placed_by_the_host = is_joined(world) && who_is_carried(world, model) != model;

    left_off.is_some() || is_led(world, model) || is_placed_by_the_host
}

fn is_landed(world: &World, model: Entity) -> bool {
    let (Some(motion), Some(children)) = (world.get::<Motion>(model), world.get::<Children>(model))
    else {
        return false;
    };
    let played = world
        .get::<Posture>(model)
        .map_or_else(Vec::new, Posture::clips_of_a_graph);

    children
        .iter()
        .filter_map(|child| world.get::<Landing>(*child))
        .any(|landing| {
            if played.is_empty() {
                landing.is_of(&motion.clip)
            } else {
                played.iter().any(|clip| landing.is_of(clip))
            }
        })
}

pub(super) fn who_is_carried(world: &World, model: Entity) -> Entity {
    is_landed(world, model)
        .then(|| who_walks(world, model))
        .flatten()
        .unwrap_or(model)
}

pub(super) fn lets_its_walker_stand(world: &mut World, model: Entity) {
    if world.get::<CarriesItsWalker>(model).is_none() {
        return;
    }

    world.entity_mut(model).remove::<CarriesItsWalker>();

    let walking = who_walks(world, model).and_then(|walker| world.get_mut::<Walking>(walker));

    if let Some(mut walking) = walking {
        walking.wanted = Vec3::ZERO;
    }
}

impl Lands {
    fn at_first(clip: &str, stands: &Standing, seconds: f32) -> Self {
        Self {
            under: Under {
                clip: clip.to_owned(),
                seconds,
                from: seconds,
                base: Place::default(),
                goes: Goes::Plainly,
                is_off_its_way: false,
            },
            base: *stands,
            measured: None,
            held_to: None,
            by: None,
            left_at: None,
            goes_to: None,
            awaited: None,
            is_of_a_save: false,
        }
    }

    fn of_a_save(under: Under, place: &Place) -> Self {
        let base = Standing::default().with(&Place {
            scale: place.scale,
            ..under.base.clone()
        });

        Self {
            under,
            is_of_a_save: true,
            ..Self::at_first("", &base, 0.0)
        }
    }

    fn no_more(clip: &str, seconds: f32) -> Self {
        let mut lands = Self::at_first(clip, &Standing::default(), seconds);

        lands.under.goes = Goes::NoMore;
        lands
    }

    pub fn again(&self) -> Under {
        Under {
            base: Standing::default().place_of(&self.base),
            ..self.under.clone()
        }
    }

    fn is_waited_for(&self, went: f64, pace: f64) -> bool {
        let at_most = STEPS_THE_CLIP_GOES_ON_BY_WHILE_A_LOADED_LANDING_WAITS * STEP.as_secs_f64();

        self.is_of_a_save && went > 0.0 && went <= at_most * pace
    }

    fn goes_on_from(&mut self, base: Standing, seconds: f32, goes: Goes) {
        self.base = base;
        self.under.from = seconds;
        self.under.goes = goes;
        self.measured = None;
        self.held_to = None;
    }

    fn holds_to(&mut self, world: &World, led: &Led<'_>, stretch: &Stretch, share: f32) {
        if stretch.landing.at.is_empty() {
            return;
        }

        self.held_to = stretch
            .place(world, led.above, share)
            .map(|place| (stretch.by, below(&place, &self.base)));
    }

    fn base_now(&self, world: &World, led: &Led<'_>) -> Standing {
        let Some((by, held)) = &self.held_to else {
            return self.base;
        };

        led.stretches
            .iter()
            .find(|stretch| stretch.by == *by)
            .and_then(|stretch| stretch.place(world, led.above, 1.0))
            .map_or(self.base, |place| on_top_of(&place, held))
    }
}

impl Led<'_> {
    fn next_after(&self, seconds: f32) -> Option<&Stretch> {
        self.stretches
            .iter()
            .find(|stretch| stretch.ends > seconds + SECONDS_ALIKE)
    }

    fn last_before(&self, seconds: f32) -> Option<&Stretch> {
        self.stretches
            .iter()
            .rfind(|stretch| stretch.ends <= seconds + SECONDS_ALIKE)
    }

    fn lands_at(
        &self,
        world: &World,
        lands: &Lands,
        stretch: &Stretch,
        share: f32,
    ) -> Option<(Standing, Standing)> {
        let place = stretch.place(world, self.above, share)?;
        let as_the_clip_goes = self.way.from(&lands.base, lands.under.from, stretch.ends);

        let landed =
            self.way
                .body_landed(&stretch.landing, (&as_the_clip_goes, stretch.ends), &place)?;

        Some((as_the_clip_goes, landed))
    }

    fn walked_by_the_next_step(&self, stood: &Standing, now: f64) -> Standing {
        let lasts = f64::from(self.lasts);
        let to = now + self.timed.pace * STEP.as_secs_f64();

        let there = self.way.from(stood, now as f32, to.min(lasts) as f32);

        if self.timed.loops && to > lasts {
            self.way.from(&there, 0.0, (to - lasts) as f32)
        } else {
            there
        }
    }

    fn is_too_far(&self, lands: &Lands, stretch: &Stretch, landed: &Standing) -> bool {
        let farthest = lands.measured.as_ref().map_or(0.0, |measured| {
            measured.farthest(self.timed.pace as f32, stretch.landing.most)
        });

        landed.at.distance(lands.base.at) > f64::from(farthest) + METRES_MOVED_BY_ANOTHER
    }

    fn goes_a_step(&self, world: &World, mut lands: Lands, before: &Place, now: f64) -> Took {
        let by = self.timed.pace * STEP.as_secs_f64();
        let stood = Standing::default().with(before);
        let is_a_walker = world.get::<Walker>(self.body).is_some();

        let mut from = now;
        let mut to = now + by;
        let mut at = now as f32;
        let mut landed = None;

        if !self.timed.loops {
            to = to.min(f64::from(self.lasts));
        }

        lands.base = lands.base_now(world, self);
        lands.awaited = None;

        let is_taken_up = mem::take(&mut lands.is_of_a_save) && lands.under.goes == Goes::Bends;

        if lands.under.goes == Goes::Plainly {
            at = at.max(lands.under.from);
        } else if is_taken_up {
            at = at.min(lands.under.seconds);
        }

        let is_held_anew = lands.under.goes == Goes::Plainly && lands.held_to.is_none();

        if is_held_anew
            && let Some(stretch) = self
                .last_before(at)
                .filter(|stretch| !stretch.landing.at.is_empty())
        {
            lands.base = self.way.from(&lands.base, lands.under.from, at);
            lands.under.from = at;
            lands.holds_to(world, self, stretch, 0.0);
            lands.base = lands.base_now(world, self);
        }

        let mut goes_to = loop {
            let next = self.next_after(at);
            let until = to as f32;

            if lands.under.goes == Goes::Bends {
                let Some(stretch) = next else {
                    lands.goes_on_from(stood, at, Goes::Plainly);

                    continue;
                };

                if lands
                    .measured
                    .as_ref()
                    .is_none_or(|measured| !measured.is_of(lands.under.from, stretch.ends))
                {
                    lands.measured = Some(self.way.measured(
                        &lands.base,
                        lands.under.from,
                        stretch.ends,
                    ));
                }

                lands.by = Some(stretch.by);

                let ends_within = stretch.ends <= until + SECONDS_ALIKE;
                let stands_at = if is_taken_up {
                    from.min(f64::from(lands.under.seconds))
                } else {
                    from
                };

                let share = if ends_within && by > 0.0 {
                    ((f64::from(stretch.ends) - stands_at) / by).clamp(0.0, 1.0)
                } else {
                    1.0
                };

                let Some((as_the_clip_goes, place)) =
                    self.lands_at(world, &lands, stretch, share as f32)
                else {
                    return Took {
                        goes_on: Vec3::ZERO,
                        ending: Ending::CutShort(Some(stretch.by), CUT_SHORT),
                        to: stood,
                        lands,
                    };
                };

                if self.is_too_far(&lands, stretch, &place) {
                    return Took {
                        goes_on: Vec3::ZERO,
                        ending: Ending::CutShort(Some(stretch.by), TOO_FAR),
                        to: stood,
                        lands,
                    };
                }

                if ends_within {
                    landed = Some((stretch, share, place));
                    at = stretch.ends;
                    lands.goes_on_from(place, at, Goes::Plainly);
                    lands.holds_to(world, self, stretch, share as f32);
                    lands.base = lands.base_now(world, self);

                    continue;
                }

                let Some(measured) = &lands.measured else {
                    break stood;
                };

                break self
                    .way
                    .bent(measured, &lands.base, (&as_the_clip_goes, &place), until);
            }

            if let Some(stretch) = next
                && stretch.begins.max(at) < until
            {
                let begins = stretch.begins.max(at);
                let base = self.way.from(&lands.base, lands.under.from, begins);

                at = begins;
                lands.goes_on_from(base, begins, Goes::Bends);

                continue;
            }

            let comes_round = self.timed.loops && to >= f64::from(self.lasts);

            if comes_round {
                let base = self.way.from(&lands.base, lands.under.from, self.lasts);

                from -= f64::from(self.lasts);
                to -= f64::from(self.lasts);
                at = 0.0;
                lands.base = base;
                lands.under.from = 0.0;

                if let Some((by, _)) = lands.held_to
                    && let Some(stretch) = self.stretches.iter().find(|stretch| stretch.by == by)
                {
                    lands.holds_to(world, self, stretch, 1.0);
                }

                continue;
            }

            break self.way.from(&lands.base, lands.under.from, until);
        };

        lands.under.seconds = to as f32;

        let is_the_last = is_a_walker && self.next_after(to as f32).is_none();
        let came_early = mem::take(&mut lands.under.is_off_its_way);

        if let Some((stretch, share, place)) = landed {
            if share >= 0.5 || (came_early && share >= LEAST_SHARE_DRAWN_OUT) {
                let drawn = drawn_out(&stood, &place, share);

                if drawn.at.distance(goes_to.at) <= METRES_DRAWN_OUT_AT_MOST {
                    goes_to = drawn;
                    lands.under.is_off_its_way = share < 1.0;
                }
            }

            lands.awaited = Some(Awaited {
                by: stretch.by,
                share,
                lands: place,
                before: before.clone(),
            });
        } else if let Some(early) = self.comes_early(world, &lands, to, by) {
            goes_to = early;
            lands.under.is_off_its_way = true;
        }

        lands.goes_to = Some(goes_to);

        let ending = if is_the_last && lands.under.goes == Goes::Plainly {
            Ending::IsOver
        } else {
            Ending::Goes
        };

        let next = (to + by).min(f64::from(self.lasts)) as f32;
        let goes_on = self.way.from(&goes_to, to as f32, next).at - goes_to.at;

        Took {
            goes_on: (goes_on / STEP.as_secs_f64()).as_vec3(),
            lands,
            to: goes_to,
            ending,
        }
    }

    fn comes_early(&self, world: &World, lands: &Lands, to: f64, by: f64) -> Option<Standing> {
        let stretch = self
            .next_after(to as f32)
            .filter(|_| lands.under.goes == Goes::Bends && by > 0.0)?;
        let share = (f64::from(stretch.ends) - to) / by;

        if share >= 0.5 {
            return None;
        }

        let (_, place) = self.lands_at(world, lands, stretch, 1.0 + share as f32)?;
        let after = (to + by).min(f64::from(self.lasts)) as f32;

        let beyond = self.way.from(&place, stretch.ends, after);

        Some(drawn_out(&beyond, &place, 1.0 - share))
    }
}

fn is_joined(world: &World) -> bool {
    world.get_resource::<Net>().is_some_and(Net::is_joined)
}

fn is_told(world: &mut World, by: Option<Entity>, model: Entity, word: &str) {
    let by = by
        .filter(|by| world.get_entity(*by).is_ok())
        .unwrap_or(model);

    tells_it_and_all_above(world, by, word);
}

fn landings_below(world: &mut World) -> EntityHashMap<Vec<(Entity, Landing)>> {
    let mut held = world.query::<(Entity, &Landing, &ChildOf)>();
    let mut landings = EntityHashMap::<Vec<(Entity, Landing)>>::default();

    for (entity, landing, above) in held.iter(world) {
        landings
            .entry(above.parent())
            .or_default()
            .push((entity, landing.clone()));
    }

    landings
}

fn stretches_of(
    world: &World,
    model: Entity,
    clip: &Clip,
    landings: &[(Entity, Landing)],
) -> Vec<Stretch> {
    let rigs = world.resource::<Rigs>();
    let of_its_clips = world.get::<Posture>(model).map_or(&[][..], |posture| {
        marks_of_its_clips(rigs, posture, world.get::<Motion>(model))
    });

    let marks: Vec<&Mark> = world
        .get::<Children>(model)
        .into_iter()
        .flat_map(|children| children.iter())
        .filter_map(|child| world.get::<Mark>(*child))
        .chain(of_its_clips)
        .collect();

    let mut stretches: Vec<(Option<&Id>, Stretch)> = landings
        .iter()
        .filter(|(_, landing)| landing.is_of(&clip.name))
        .filter_map(|(by, landing)| {
            let (begins, ends) = landing.stretch(clip, &marks);

            (ends > begins).then(|| {
                let stretch = Stretch {
                    by: *by,
                    landing: landing.clone(),
                    begins,
                    ends,
                };

                (world.get::<Id>(*by), stretch)
            })
        })
        .collect();

    stretches.sort_by(|(one_id, one), (id, other)| {
        one.ends
            .total_cmp(&other.ends)
            .then_with(|| one_id.cmp(id))
            .then_with(|| one.by.cmp(&other.by))
    });

    stretches.into_iter().map(|(_, stretch)| stretch).collect()
}

fn cannot_be_led(world: &World, model: Entity, body: Entity) -> bool {
    let is_seated = world
        .get::<ChildOf>(body)
        .is_some_and(|above| world.get::<Seating>(above.parent()).is_some());
    let is_limp = world
        .get::<Posture>(model)
        .is_some_and(|posture| posture.is_limp());

    is_seated || is_limp || world.get::<LedByAnAct>(model).is_some()
}

fn is_moved_by_another(world: &World, body: Entity, lands: &Lands) -> bool {
    let (Some(left_at), Some(place)) = (&lands.left_at, world.get::<Place>(body)) else {
        return false;
    };

    DVec3::from(left_at.at).distance(DVec3::from(place.at)) > METRES_MOVED_BY_ANOTHER
}

fn is_let_go(world: &mut World, model: Entity, word: Option<&str>) {
    let Some(lands) = world.entity_mut(model).take::<Lands>() else {
        return;
    };

    if lands.under.goes == Goes::Bends
        && let Some(word) = word
    {
        is_told(world, lands.by, model, word);
    }
}

fn walks_on(world: &mut World, model: Entity, led: &Led<'_>, before: &Place, now: f64) {
    let is_alone = world
        .get::<Posture>(model)
        .is_some_and(Posture::plays_one_clip_alone);
    let is_carried = led.way.carried.is_some() && world.get::<Walker>(led.body).is_some();

    if !(is_alone && is_carried) {
        return;
    }

    let stood = Standing::default().with(before);
    let to = led.walked_by_the_next_step(&stood, now);

    let along = ((to.at - stood.at) / STEP.as_secs_f64()).as_vec3();
    let within = led
        .above
        .map_or_else(Standing::default, |above| stands_now(world, above));

    if let Some(mut walking) = world.get_mut::<Walking>(led.body) {
        walking.wanted = within.turned * along.with_y(0.0);
    }

    if to.turned != stood.turned
        && let Some(mut place) = world.get_mut::<Place>(led.body)
    {
        let turned = put(before, &to);

        place.bearing = turned.bearing;
        place.pitch = turned.pitch;
        place.roll = turned.roll;
    }

    if led.body != model {
        world.entity_mut(model).insert(CarriesItsWalker);
    }

    let went_until = world.resource::<Clock>().steps as f64 + 2.0;

    world.entity_mut(model).insert(LeftOff {
        went_until,
        walks: true,
    });
}

pub(super) fn walks_by_the_step(world: &World, model: Entity) -> bool {
    let is_forward_alone = world
        .get::<Posture>(model)
        .is_some_and(|posture| posture.plays_one_clip_alone() && posture.goes_forward());

    is_forward_alone && is_landed(world, model)
}

fn walks_no_farther(world: &mut World, model: Entity) {
    let now = world.resource::<Clock>().steps as f64;
    let is_walked_before = world
        .get::<LeftOff>(model)
        .is_some_and(|left_off| left_off.walks && left_off.went_until < now + 2.0);

    if !is_walked_before {
        return;
    }

    if !world
        .get::<Posture>(model)
        .is_some_and(Posture::plays_one_clip_alone)
    {
        world.entity_mut(model).remove::<LeftOff>();

        return;
    }

    if let Some(mut left_off) = world.get_mut::<LeftOff>(model) {
        left_off.walks = false;
    }

    let walking = who_walks(world, model).and_then(|walker| world.get_mut::<Walking>(walker));

    if let Some(mut walking) = walking {
        walking.wanted = Vec3::ZERO;
    }
}

fn clips_that_are_over_take_their_landings(world: &mut World) {
    let mut held = world.query::<(Entity, &Landing, &ChildOf)>();

    let over: Vec<Entity> = held
        .iter(world)
        .filter(|(_, landing, above)| {
            landing.leaves
                && world
                    .get::<Motion>(above.parent())
                    .is_none_or(|motion| motion.clip != landing.clip || !motion.plays)
        })
        .map(|(entity, ..)| entity)
        .collect();

    for entity in over {
        world.entity_mut(entity).despawn();
    }
}

fn is_taken_up_again(world: &mut World) {
    let mut kept = world.query_filtered::<Entity, With<LandsAgain>>();

    let kept: Vec<Entity> = kept.iter(world).collect();

    for entity in kept {
        let Some(LandsAgain { under, stood_free }) = world.entity_mut(entity).take::<LandsAgain>()
        else {
            continue;
        };

        if let Some(stood_free) = stood_free {
            world.entity_mut(entity).insert(WentThrough { stood_free });
        }

        let body = who_walks(world, entity).unwrap_or(entity);

        if let Some(under) = under
            && let Some(place) = world.get::<Place>(body)
        {
            let lands = Lands::of_a_save(under, place);

            world.entity_mut(entity).insert(lands);
        }
    }
}

fn is_there_any(world: &mut World) -> bool {
    type Any = Or<(
        With<Landing>,
        With<Lands>,
        With<LandsAgain>,
        With<Ushered>,
        With<EasedByALanding>,
        With<LeftOff>,
    )>;

    world
        .query_filtered::<(), Any>()
        .iter(world)
        .next()
        .is_some()
}

struct Leads {
    model: Entity,
    body: Entity,
    took: Took,
}

fn takes_a_step(world: &mut World, model: Entity, landings: &[(Entity, Landing)]) -> Option<Leads> {
    let body = who_walks(world, model).unwrap_or(model);
    let lands = world.get::<Lands>(model).cloned();

    let Some(motion) = world.get::<Motion>(model).cloned() else {
        is_let_go(world, model, Some(CUT_SHORT));

        return None;
    };

    if cannot_be_led(world, model, body)
        || lands
            .as_ref()
            .is_some_and(|lands| is_moved_by_another(world, body, lands))
    {
        is_let_go(world, model, Some(CUT_SHORT));

        return None;
    }

    let shown_at = world.resource::<Clock>().steps as f64 + 1.0;
    let Some(posture) = world.get::<Posture>(model) else {
        return stays(world, model, body, lands?);
    };
    let rig: Arc<Rig> = Arc::clone(posture.moves());

    let Some(timed) = posture.timed_at(&motion, shown_at) else {
        let is_yet_to_follow = lands.is_some() && posture.is_yet_to_follow();

        if is_yet_to_follow {
            return stays(world, model, body, lands?);
        }

        is_let_go(world, model, Some(CUT_SHORT));

        return None;
    };

    let clip = &rig.clips[timed.clip];
    let stretches = stretches_of(world, model, clip, landings);
    let carried = posture.carried_through(
        &motion,
        timed.clip,
        stretches.iter().any(|stretch| stretch.landing.climbs),
    );
    let lasts = f64::from(clip.seconds);

    let is_played = motion.plays && timed.pace > 0.0 && lasts > timed.pace * STEP.as_secs_f64();
    let is_the_clip = lands
        .as_ref()
        .is_none_or(|lands| lands.under.clip == clip.name);

    let is_to_settle = !is_played
        && lands
            .as_ref()
            .is_some_and(|lands| lands.under.goes == Goes::Plainly && lands.under.is_off_its_way);

    if !(is_played || is_to_settle) || !is_the_clip || stretches.is_empty() {
        is_let_go(world, model, Some(CUT_SHORT));

        if !is_played || stretches.is_empty() {
            return None;
        }
    }

    let now = if let Some(lands) = lands.as_ref().filter(|_| is_to_settle) {
        f64::from(lands.under.seconds)
    } else if timed.loops {
        timed.seconds.rem_euclid(lasts)
    } else {
        timed.seconds.clamp(0.0, lasts)
    };
    let before = world.get::<Place>(body)?.clone();
    let stood = Standing::default().with(&before);

    let model_stands = stands_now(world, model);
    let timed = Timed {
        pace: if is_to_settle { 0.0 } else { timed.pace },
        ..timed
    };

    let led = Led {
        way: Way {
            rig: &rig,
            clip: timed.clip,
            carried,
            hangs: if body == model {
                Standing::default()
            } else {
                below(&stands_now(world, body), &model_stands)
            },
        },
        body,
        above: world.get::<ChildOf>(body).map(ChildOf::parent),
        stretches: &stretches,
        timed,
        lasts: clip.seconds,
    };

    let astray = STEPS_ASTRAY * timed.pace * STEP.as_secs_f64();
    let mut lands = lands.filter(|_| is_the_clip);

    if let Some(held) = &mut lands {
        let went = now - f64::from(held.under.seconds);
        let is_astray = went.abs().min((went.abs() - lasts).abs()) > astray;

        if held.under.goes == Goes::NoMore {
            let begins_anew = went < -astray;

            if !begins_anew {
                held.under.seconds = now as f32;

                let held = held.clone();

                world.entity_mut(model).insert(held);
                walks_on(world, model, &led, &before, now);

                return None;
            }

            lands = None;
        } else if is_astray && !is_to_settle && !held.is_waited_for(went, timed.pace) {
            held.goes_on_from(stood, now as f32, Goes::Plainly);
        }
    }

    let next = led.next_after(now as f32);
    let is_reached =
        next.is_some_and(|next| f64::from(next.begins) < now + timed.pace * STEP.as_secs_f64());

    let lands = match lands {
        Some(lands) => lands,
        None if is_reached => Lands::at_first(&clip.name, &stood, now as f32),

        None => {
            walks_on(world, model, &led, &before, now);

            return None;
        }
    };

    Some(Leads {
        model,
        body,
        took: led.goes_a_step(world, lands, &before, now),
    })
}

fn stays(world: &World, model: Entity, body: Entity, mut lands: Lands) -> Option<Leads> {
    let stood = Standing::default().with(world.get::<Place>(body)?);

    lands.goes_to = Some(stood);

    Some(Leads {
        model,
        body,
        took: Took {
            goes_on: Vec3::ZERO,
            ending: if lands.under.goes == Goes::NoMore {
                return None;
            } else {
                Ending::Goes
            },
            to: stood,
            lands,
        },
    })
}

fn is_led_on(world: &mut World, leads: Leads, through: bool) {
    let Leads { model, body, took } = leads;

    let Some(place) = world.get::<Place>(body).cloned() else {
        return;
    };
    let above = world.get::<ChildOf>(body).map(ChildOf::parent);
    let goes_to = put(&place, &took.to);

    if matches!(took.ending, Ending::IsOver) && body != model {
        world.entity_mut(model).insert(CarriesItsWalker);
    }

    if world.get::<Walker>(body).is_some() {
        let within = above.map_or_else(Standing::default, |above| stands_now(world, above));

        world.entity_mut(body).insert(Ushered {
            to: within.with(&goes_to).at,
            through,
            leaves_at: matches!(took.ending, Ending::IsOver)
                .then(|| within.turned * took.goes_on.with_y(0.0)),
        });

        if let Some(mut place) = world.get_mut::<Place>(body) {
            place.bearing = goes_to.bearing;
            place.pitch = goes_to.pitch;
            place.roll = goes_to.roll;
        }
    } else {
        if world.get::<Between>(body).is_none() {
            world
                .entity_mut(body)
                .insert((Between { before: place }, EasedByALanding));
        }

        world.entity_mut(body).insert(goes_to);
    }

    let mut lands = took.lands;

    lands.left_at = None;

    if matches!(took.ending, Ending::IsOver) && lands.awaited.is_none() {
        let went_until = world.resource::<Clock>().steps as f64 + 2.0;

        world.entity_mut(model).remove::<Lands>().insert(LeftOff {
            went_until,
            walks: true,
        });
    } else {
        world.entity_mut(model).insert(lands);
    }
}

pub fn landings_are_led(world: &mut World) {
    if !is_there_any(world) {
        return;
    }

    is_taken_up_again(world);

    if !is_joined(world) {
        clips_that_are_over_take_their_landings(world);
    }

    let landings = landings_below(world);
    let mut led = world.query_filtered::<Entity, Or<(With<Lands>, With<LeftOff>)>>();
    let mut ushered = world.query_filtered::<Entity, With<Ushered>>();
    let mut eased = world.query_filtered::<Entity, With<EasedByALanding>>();

    let mut models: Vec<Entity> = led.iter(world).chain(landings.keys().copied()).collect();
    let were_ushered: Vec<Entity> = ushered.iter(world).collect();
    let were_eased: Vec<Entity> = eased.iter(world).collect();
    let mut bodies = Vec::new();

    models.sort_unstable();
    models.dedup();

    if is_joined(world) {
        for model in models.drain(..) {
            world.entity_mut(model).remove::<Lands>();
        }
    }

    for model in models {
        let below = landings.get(&model).map_or(&[][..], Vec::as_slice);

        let Some(leads) = takes_a_step(world, model, below) else {
            walks_no_farther(world, model);

            continue;
        };

        if bodies.contains(&leads.body) {
            continue;
        }

        if let Ending::CutShort(by, word) = leads.took.ending {
            let lands =
                Lands::no_more(&leads.took.lands.under.clip, leads.took.lands.under.seconds);

            world.entity_mut(model).insert(lands);
            is_told(world, by, model, word);

            continue;
        }

        let through = below
            .iter()
            .find(|(by, _)| Some(*by) == leads.took.lands.by)
            .is_some_and(|(_, landing)| landing.through);

        bodies.push(leads.body);
        is_led_on(world, leads, through);
    }

    for body in were_ushered {
        if !bodies.contains(&body) {
            world.entity_mut(body).remove::<Ushered>();
        }
    }

    for body in were_eased {
        if !bodies.contains(&body) {
            let mut body = world.entity_mut(body);

            body.remove::<EasedByALanding>();

            if !body.contains::<LedByAnAct>() {
                body.remove::<Between>();
            }
        }
    }
}

fn has_come_to(awaited: &Awaited, now: &Place) -> bool {
    let shown = Standing::default().with_one_between(&awaited.before, now, awaited.share as f32);

    shown.at.distance(awaited.lands.at) <= METRES_OFF_THE_PLACE_AT_MOST
        && the_short_way(faces(&shown) - faces(&awaited.lands)).abs()
            <= RADIANS_OFF_THE_PLACE_AT_MOST
}

pub fn landings_are_felt(world: &mut World) {
    let mut led = world.query::<(Entity, &Lands)>();

    let led: Vec<(Entity, Lands)> = led
        .iter(world)
        .filter(|(_, lands)| lands.goes_to.is_some())
        .map(|(model, lands)| (model, lands.clone()))
        .collect();

    for (model, lands) in led {
        let body = who_walks(world, model).unwrap_or(model);
        let Some(now) = world.get::<Place>(body).cloned() else {
            continue;
        };

        let is_held_up = lands.goes_to.is_some_and(|goes_to| {
            goes_to.at.distance(DVec3::from(now.at)) > METRES_HELD_UP_AT_MOST
        });
        let missed = lands
            .awaited
            .as_ref()
            .is_some_and(|awaited| !has_come_to(awaited, &now));

        if let Some(awaited) = &lands.awaited {
            let word = if missed { CUT_SHORT } else { LANDED };

            is_told(world, Some(awaited.by), model, word);
        }

        if missed || is_held_up {
            if !missed && lands.under.goes == Goes::Bends {
                is_told(world, lands.by, model, CUT_SHORT);
            }

            world
                .entity_mut(model)
                .insert(Lands::no_more(&lands.under.clip, lands.under.seconds));
        } else if let Some(mut lands) = world.get_mut::<Lands>(model) {
            lands.left_at = Some(now);
            lands.awaited = None;
        }
    }
}

fn land(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let clip = call.text(1)?.to_owned();
    let joint = if call.count() > 3 {
        call.text(3)?.to_owned()
    } else {
        String::new()
    };

    let landing = match call.said(2) {
        Said::Vector(to) if to.is_finite() => Landing {
            to: to.to_array(),
            faces: NOTHING.to_owned(),
            ..Landing::default()
        },

        Said::Entity(at) => {
            world.get_entity(*at).map_err(|_| Refusal::Gone)?;

            let at = world
                .get::<Id>(*at)
                .ok_or(Refusal::Without { part: "id" })?;

            Landing {
                at: at.to_string(),
                faces: BODY.to_owned(),
                ..Landing::default()
            }
        }

        _ => return Err(call.refusal(2, Takes::VectorOrEntity)),
    };

    world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    if world.get::<Motion>(entity).is_none() {
        return Err(Refusal::Without { part: Motion::NAME });
    }

    world.resource_mut::<Allowance>().makes(1)?;

    if let Some(mut motion) = world.get_mut::<Motion>(entity) {
        motion.clip.clone_from(&clip);
        motion.seconds = 0.0;
        motion.plays = true;
        motion.loops = false;
        motion.blends_over = motion.blends_over.max(SECONDS_A_CLIP_PLAYED_OVER_FADES);
    }

    a_script_wrote(
        world,
        entity,
        Motion::NAME,
        &["clip", "seconds", "plays", "loops", "blends_over"],
    );

    let landing = world
        .spawn((
            Landing {
                clip,
                joint,
                leaves: true,
                ..landing
            },
            ChildOf(entity),
        ))
        .id();

    Ok(Said::Entity(landing))
}
