use std::{
    collections::BTreeSet,
    f32::consts::PI,
    hash::{DefaultHasher, Hash, Hasher},
    mem,
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    resource::Resource,
    world::World,
};
use glam::{Vec2, Vec3};
use laurus_asset::{
    Ahead, Carried, Drawn, Likeness, MOMENTS_AHEAD, Moments, Rig, SECONDS_AHEAD, Sought, Weights,
};
use laurus_physics::{Walker, Walking, who_walks};
use laurus_scene::{Clock, Id};

use super::{
    Below,
    parts::{Foot, Mark, NEVER, RATHER, Repertoire, SELDOM},
    stands_now,
};
use crate::game::STEP;

const SECONDS_A_TURN_IS_TOLD_BY: f32 = 0.08;
const SECONDS_TO_COME_TO_PACE_BY_ONES_CLIPS: f32 = 0.3;
const SECONDS_A_TURN_GOES_ON: f32 = 0.5;
const SECONDS_TO_FACE_THE_WAY: f32 = 0.15;
const SECONDS_TO_FACE_THE_WAY_BY_ONES_CLIPS: f32 = 0.35;
const SECONDS_BETWEEN_THOSE_LOOKED_AHEAD_TO: f32 = 0.1;
const MOST_TURNED_AHEAD: f32 = 2.9;
const FACES_THE_WAY_WITHIN: f32 = 1.4;
const A_JUMP_AND_NO_TURN: f32 = 0.3;
const LEAST_PACE_WITH_A_WAY: f32 = 0.2;
const LEAST_PACE_KEPT_UP_WITH: f32 = 0.3;
const A_SUDDEN_CHANGE: f32 = 0.35;
const THE_SAME_MOMENT_WITHIN: f32 = 0.15;
const A_STRIDE_ROUNDED: f32 = 1e-3;
const COSTS_OF_WHAT_IS_RATHER_ENTERED: f32 = -0.25;
const COSTS_OF_WHAT_IS_SELDOM_ENTERED: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Body {
    pub goes: Vec2,
    pub wishes: Vec2,
    pub turns: f32,
    pub wish_turns: f32,
    pub gathers: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stride {
    pub number: Option<u64>,
    pub body: Option<Body>,
}

pub(super) const ALONE: Stride = Stride {
    number: None,
    body: None,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Paced<'a> {
    pub strides: &'a [Stride],
    pub stride_before: Option<&'a Stride>,
    pub each: f32,
    pub ahead: f32,
    pub shown_at: Option<f64>,
}

impl Paced<'_> {
    pub fn of_a_part(self, passed: Duration, left: Duration) -> Self {
        let steps_of = |seconds: Duration| seconds.as_secs_f64() / STEP.as_secs_f64();

        if left.is_zero() {
            let strides_within = if self.each > 0.0 {
                ((passed.as_secs_f32() - self.ahead) / self.each + A_STRIDE_ROUNDED) as usize
            } else {
                0
            };
            let before = self.strides.len().saturating_sub(strides_within);

            return Self {
                strides: &self.strides[before..],
                stride_before: self.strides[..before].last().or(self.stride_before),
                ahead: self.ahead.min(passed.as_secs_f32()),
                ..self
            };
        }

        Self {
            strides: &[],
            ahead: 0.0,
            shown_at: self.shown_at.map(|shown_at| shown_at - steps_of(left)),
            ..self
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub(super) struct Strides {
    taken: Vec<Stride>,
    faced: Option<f32>,
    wished: Option<f32>,
    body: Body,
}

#[derive(Debug)]
pub(super) struct Matching {
    pub name: String,
    pub held: Carried,
    pub moments: Moments,
    feet: Vec<usize>,
    said: u64,
    moves: Arc<Rig>,
}

#[derive(Debug, Default, Resource)]
pub struct Matchings(Vec<Arc<Matching>>);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reason {
    pub chosen: Likeness,
    pub left: Option<Likeness>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Matched {
    pub seconds: f32,
    pub since: f32,
    pub pace: f32,
    pub sought: f32,
    pub wished: Option<Vec2>,
    pub why: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chosen {
    pub clip: usize,
    pub seconds: f32,
    pub why: Reason,
}

pub(super) struct Asking<'a> {
    pub matching: &'a Matching,
    pub repertoire: &'a Repertoire,
    pub body: Body,
    pub is_led: bool,
}

pub(super) fn names_in(said: &str) -> impl Iterator<Item = &str> {
    said.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

fn the_short_way(angle: f32) -> f32 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}

fn share_eased(passed: f32, over: f32) -> f32 {
    1.0 - (-passed / over.max(f32::MIN_POSITIVE)).exp()
}

fn turned_since(before: Option<f32>, now: f32) -> f32 {
    before
        .map(|before| the_short_way(now - before))
        .filter(|by| by.abs() < A_JUMP_AND_NO_TURN)
        .unwrap_or_default()
}

fn heading(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}

fn turned(way: Vec2, by: f32) -> Vec2 {
    let (sine, cosine) = by.sin_cos();

    Vec2::new(way.x * cosine + way.y * sine, way.y * cosine - way.x * sine)
}

impl Strides {
    pub fn taken(&mut self) -> Vec<Stride> {
        mem::take(&mut self.taken)
    }

    pub fn so_far(&self) -> &[Stride] {
        &self.taken
    }

    fn takes(&mut self, number: u64, seen: Option<Going>) {
        let body = seen.map(|seen| {
            let share = share_eased(STEP.as_secs_f32(), SECONDS_A_TURN_IS_TOLD_BY);
            let a_second = STEP.as_secs_f32().recip();
            let wishes_for = (seen.wishes.length() >= LEAST_PACE_WITH_A_WAY)
                .then(|| seen.faces + heading(seen.wishes));

            let turns = turned_since(self.faced, seen.faces) * a_second;
            let wish_turns =
                wishes_for.map_or(0.0, |now| turned_since(self.wished, now)) * a_second;

            self.faced = Some(seen.faces);
            self.wished = wishes_for;
            self.body = Body {
                goes: seen.goes,
                wishes: seen.wishes,
                turns: self.body.turns + (turns - self.body.turns) * share,
                wish_turns: self.body.wish_turns + (wish_turns - self.body.wish_turns) * share,
                gathers: seen.gathers,
            };

            self.body
        });

        self.taken.push(Stride {
            number: Some(number),
            body,
        });
    }
}

struct Going {
    goes: Vec2,
    wishes: Vec2,
    faces: f32,
    gathers: f32,
}

fn how_it_goes(world: &World, entity: Entity) -> Option<Going> {
    let walker = who_walks(world, entity)?;
    let walking = world.get::<Walking>(walker)?;
    let stands = stands_now(world, entity);

    let back = stands.turned.transpose() * (1.0 / stands.scale().max(f32::MIN_POSITIVE));
    let ahead = stands.turned * Vec3::Z;
    let along = |way: Vec3| {
        let way = back * way.with_y(0.0);

        Vec2::new(way.x, way.z)
    };

    Some(Going {
        goes: along(walking.goes().as_vec3()),
        wishes: along(walking.wanted),
        faces: ahead.x.atan2(ahead.z),
        gathers: world.get::<Walker>(walker)?.gathers,
    })
}

pub fn strides_are_taken(world: &mut World) {
    let mut held = world.query::<(&Repertoire, &ChildOf)>();

    let of_each: BTreeSet<Entity> = held.iter(world).map(|(_, above)| above.parent()).collect();

    if of_each.is_empty() {
        return;
    }

    let number = world.resource::<Clock>().steps;

    for entity in of_each {
        let seen = how_it_goes(world, entity);
        let Ok(mut there) = world.get_entity_mut(entity) else {
            continue;
        };

        if let Some(mut strides) = there.get_mut::<Strides>() {
            strides.takes(number, seen);
        } else {
            let mut strides = Strides::default();

            strides.takes(number, seen);
            there.insert(strides);
        }
    }
}

pub(super) fn strides_of_each(world: &mut World) -> EntityHashMap<Vec<Stride>> {
    let mut all = world.query::<(Entity, &mut Strides)>();

    all.iter_mut(world)
        .map(|(entity, mut strides)| (entity, strides.taken()))
        .collect()
}

pub(super) fn turn_to_choose(id: Option<&Id>) -> u64 {
    let mut hasher = DefaultHasher::new();

    id.map(Id::as_str).hash(&mut hasher);
    hasher.finish()
}

fn said_by(repertoire: &Repertoire, marks: &[&Mark], feet: &[&Foot]) -> u64 {
    let mut hasher = DefaultHasher::new();

    (
        &repertoire.name,
        &repertoire.clips,
        &repertoire.feet,
        &repertoire.root,
    )
        .hash(&mut hasher);

    for mark in marks.iter().filter(|mark| mark.lasts > 0.0) {
        (&mark.clip, &mark.entered).hash(&mut hasher);
        mark.seconds.to_bits().hash(&mut hasher);
        mark.lasts.to_bits().hash(&mut hasher);
    }

    if repertoire.feet.is_empty() {
        for foot in feet {
            foot.joint.hash(&mut hasher);
        }
    }

    hasher.finish()
}

fn costs_of(mark: &Mark) -> Option<f32> {
    match mark.entered.as_str() {
        RATHER => Some(COSTS_OF_WHAT_IS_RATHER_ENTERED),
        SELDOM => Some(COSTS_OF_WHAT_IS_SELDOM_ENTERED),
        NEVER => Some(f32::INFINITY),
        _ => None,
    }
}

fn first_that_moves(moves: &Rig) -> usize {
    moves
        .clips
        .iter()
        .flat_map(|clip| &clip.tracks)
        .map(|track| track.joint as usize)
        .min()
        .unwrap_or_default()
}

fn feet_named(repertoire: &Repertoire, feet: &[&Foot], moves: &Rig) -> Vec<usize> {
    let named = |name: &str| moves.joint_named(name);

    if repertoire.feet.is_empty() {
        feet.iter().filter_map(|foot| named(&foot.joint)).collect()
    } else {
        names_in(&repertoire.feet).filter_map(named).collect()
    }
}

impl Matching {
    fn of(
        said: u64,
        moves: &Arc<Rig>,
        repertoire: &Repertoire,
        marks: &[&Mark],
        feet: &[&Foot],
    ) -> Self {
        let clips: Vec<usize> = if names_in(&repertoire.clips).next().is_none() {
            (0..moves.clips.len()).collect()
        } else {
            names_in(&repertoire.clips)
                .filter_map(|name| {
                    let clip = moves.clip_named(name);

                    if clip.is_none() {
                        tracing::warn!(
                            repertoire = repertoire.name,
                            clip = name,
                            "a repertoire names a clip the model does not have"
                        );
                    }

                    clip
                })
                .collect()
        };
        let feet = feet_named(repertoire, feet, moves);

        let root = Some(repertoire.root.as_str())
            .filter(|root| !root.is_empty())
            .and_then(|root| moves.joint_named(root))
            .or_else(|| moves.what_legs_hang_from(&feet))
            .unwrap_or_else(|| first_that_moves(moves));
        let drawn = marks
            .iter()
            .filter(|mark| mark.lasts > 0.0)
            .filter_map(|mark| Some((mark, costs_of(mark)?)))
            .flat_map(|(mark, costs)| {
                clips
                    .iter()
                    .copied()
                    .filter(|clip| mark.clip.is_empty() || moves.clips[*clip].name == mark.clip)
                    .map(move |clip| Drawn {
                        clip,
                        from: mark.seconds,
                        lasts: mark.lasts,
                        costs,
                    })
            })
            .collect();

        let sought = Sought {
            clips,
            feet: feet.clone(),
            root,
            drawn,
        };

        Self {
            name: repertoire.name.clone(),
            held: Carried::from_rest(root),
            moments: Moments::of(moves, &sought),
            feet,
            said,
            moves: Arc::clone(moves),
        }
    }

    fn is_of(&self, said: u64, moves: &Arc<Rig>) -> bool {
        self.said == said && Arc::ptr_eq(&self.moves, moves)
    }

    pub fn feet(&self) -> &[usize] {
        &self.feet
    }
}

impl Matchings {
    pub(super) fn known(
        &mut self,
        had: &[Arc<Matching>],
        moves: &Arc<Rig>,
        repertoire: &Repertoire,
        marks: &[&Mark],
        feet: &[&Foot],
    ) -> Arc<Matching> {
        let said = said_by(repertoire, marks, feet);

        if let Some(held) = had
            .iter()
            .chain(&self.0)
            .find(|matching| matching.is_of(said, moves))
        {
            return Arc::clone(held);
        }

        let made = Arc::new(Matching::of(said, moves, repertoire, marks, feet));

        self.0.retain(|matching| Arc::strong_count(matching) > 1);
        self.0.push(Arc::clone(&made));

        made
    }
}

impl Asking<'_> {
    fn faces_its_way(&self) -> bool {
        let wishes = self.body.wishes;

        if self.is_led {
            wishes.length() >= LEAST_PACE_WITH_A_WAY && heading(wishes).abs() < FACES_THE_WAY_WITHIN
        } else {
            wishes.y >= 0.0 && wishes.length() >= LEAST_PACE_WITH_A_WAY
        }
    }

    fn ahead(&self) -> [Ahead; MOMENTS_AHEAD] {
        let Body {
            goes,
            wishes,
            turns,
            wish_turns,
            gathers,
        } = self.body;
        let (to_pace, to_face) = if self.is_led {
            (gathers, SECONDS_TO_FACE_THE_WAY)
        } else {
            (
                SECONDS_TO_COME_TO_PACE_BY_ONES_CLIPS,
                SECONDS_TO_FACE_THE_WAY_BY_ONES_CLIPS,
            )
        };

        let passed = SECONDS_BETWEEN_THOSE_LOOKED_AHEAD_TO;
        let faces_its_way = self.faces_its_way();
        let first_heading = heading(wishes);

        let mut velocity = goes;
        let mut at = Vec2::ZERO;
        let mut faces = 0.0;
        let mut since = 0.0;

        SECONDS_AHEAD.map(|seconds| {
            while since < seconds - passed / 2.0 {
                let turned_by = wish_turns * (since + passed / 2.0);
                let wanted = turned(wishes, turned_by);
                let next = velocity + (wanted - velocity) * share_eased(passed, to_pace);

                at += (velocity + next) * passed / 2.0;
                velocity = next;
                since += passed;

                faces = if faces_its_way {
                    faces + (first_heading + turned_by - faces) * share_eased(passed, to_face)
                } else {
                    turns * SECONDS_A_TURN_GOES_ON * share_eased(since, SECONDS_A_TURN_GOES_ON)
                };
            }

            Ahead {
                at,
                turned: faces.clamp(-MOST_TURNED_AHEAD, MOST_TURNED_AHEAD),
            }
        })
    }

    fn weights(&self) -> Weights {
        let Repertoire {
            way,
            faces,
            hips,
            stance,
            steps,
            ..
        } = self.repertoire;

        Weights {
            way: *way,
            faces: *faces,
            hips: *hips,
            feet: *stance,
            steps: *steps,
        }
    }

    pub fn enters(&self, stands: Option<&[[Vec3; 2]]>, hips: Vec3) -> Option<Chosen> {
        let moments = &self.matching.moments;
        let mut weights = self.weights();

        if stands.is_none() {
            weights = Weights {
                hips: 0.0,
                feet: 0.0,
                steps: 0.0,
                ..weights
            };
        }

        let weights = moments.weighed(&weights);
        let body = moments.body_of(hips, stands.unwrap_or_default());

        let asked = moments.asks(&self.ahead(), &body);
        let found = moments.nearest(&asked, &weights, f32::INFINITY)?;
        let (clip, seconds) = moments.clip_at(found.moment)?;

        Some(Chosen {
            clip,
            seconds,
            why: Reason {
                chosen: moments.likeness(found.moment, &asked, &weights),
                left: None,
            },
        })
    }

    pub fn leaves(&self, clip: usize, seconds: f32) -> Result<Chosen, Reason> {
        let moments = &self.matching.moments;
        let weights = moments.weighed(&self.weights());

        let Some(now) = moments.moment_at(clip, seconds) else {
            return self.enters(None, Vec3::ZERO).ok_or_else(Reason::default);
        };
        let asked = moments.asks(&self.ahead(), &moments.body_going(now, self.body.goes));

        let stays = {
            let mut likeness = moments.likeness(now, &asked, &weights);

            if likeness.drawn == f32::INFINITY {
                likeness.drawn = 0.0;
            }

            likeness
        };

        let why = Reason {
            chosen: stays,
            left: None,
        };
        let least = if moments.is_over_soon(clip, seconds) {
            f32::INFINITY
        } else {
            stays.whole() - self.repertoire.stays
        };

        let found = moments.nearest(&asked, &weights, least).ok_or(why)?;
        let (to, at) = moments.clip_at(found.moment).ok_or(why)?;

        let is_the_same = to == clip && (at - seconds).abs() < THE_SAME_MOMENT_WITHIN;

        if is_the_same && least.is_finite() {
            return Err(why);
        }

        Ok(Chosen {
            clip: to,
            seconds: at,
            why: Reason {
                chosen: moments.likeness(found.moment, &asked, &weights),
                left: Some(stays),
            },
        })
    }

    pub fn is_sudden(&self, wished: Option<Vec2>) -> bool {
        wished.is_some_and(|wished| self.body.wishes.distance(wished) > A_SUDDEN_CHANGE)
    }

    pub fn is_its_turn(&self, number: u64, offset: u64) -> bool {
        let steps = (self.repertoire.every / STEP.as_secs_f32())
            .round()
            .max(1.0) as u64;

        (number + offset % steps).is_multiple_of(steps)
    }

    pub fn pace_at(&self, clip: usize, seconds: f32) -> f32 {
        let moments = &self.matching.moments;
        let Some(moment) = moments.moment_at(clip, seconds) else {
            return 1.0;
        };

        let clip_goes = moments.speed_at(moment).with_y(0.0).length();
        let goes = if self.is_led {
            self.body.goes.length()
        } else {
            self.body.wishes.length()
        };

        if clip_goes < LEAST_PACE_KEPT_UP_WITH || goes < LEAST_PACE_KEPT_UP_WITH {
            1.0
        } else {
            let gives = self.repertoire.gives;

            (goes / clip_goes).clamp(1.0 - gives, 1.0 + gives)
        }
    }
}

impl Below<'_> {
    pub fn repertoire(&self, name: &str) -> Option<&Repertoire> {
        self.repertoires
            .iter()
            .copied()
            .find(|repertoire| !name.is_empty() && repertoire.name == name)
    }
}

pub(super) fn swept_along(goes: Vec3, turns: f32, at: Vec3) -> Vec3 {
    goes + Vec3::new(at.z, 0.0, -at.x) * turns
}
