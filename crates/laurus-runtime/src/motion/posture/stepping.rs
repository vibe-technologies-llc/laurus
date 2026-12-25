use std::{cell::OnceCell, time::Duration};

use bevy_ecs::{entity::Entity, world::World};
use glam::Affine3A;
use laurus_asset::{Between, Gone, Rig};

use super::{
    Layer, Looks, Paced, Passing, Posture, SECONDS_THAT_ARE_ROUNDING, all_above, playing_of,
};
use crate::{
    game::STEP,
    motion::{
        ACROSS, ALONG, Below, Clause, Condition, Heeded, Motion, State, Value, Values, Walked,
        how_it_walks,
        inertia::{Inertia, Nudges},
    },
};

const SHARE_OF_A_STEP_KEYS_THAT_LEAP_LIE_WITHIN: f32 = 0.9;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Awaits {
    state: String,
    parts: [usize; 3],
    values: Vec<(String, Entity)>,
    open: Vec<Condition>,
    at_its_end: Vec<Condition>,
    marks: Vec<(String, f32)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Meanwhile {
    pub passed: Duration,
    pub went: Gone,
    pub strides: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::motion) struct Foreseen {
    pub values: Vec<(Entity, Value)>,
    pub walked: Option<Walked>,
    pub steered: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
struct AtAStep {
    number: f64,
    layers: Vec<Layer>,
    nudges: Nudges,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Passed {
    steps: Vec<AtAStep>,
    has_leapt: bool,
}

impl Awaits {
    fn hears(&mut self, condition: &Condition, below: &Below<'_>) {
        for clause in condition.clauses() {
            let (Clause::Is { name, .. } | Clause::Compares { name, .. }) = clause;
            let is_known = self.values.iter().any(|(known, _)| known == name);
            let value = below.values.iter().find(|(_, value)| value.name == *name);

            if let Some((entity, _)) = value.filter(|_| !is_known) {
                self.values.push((name.clone(), *entity));
            }
        }
    }
}

struct Heard<'a> {
    world: &'a World,
    whose: Entity,
    values: &'a [(String, Entity)],
    motion: &'a Motion,
    walked: OnceCell<Option<Walked>>,
}

impl Heard<'_> {
    fn value(&self, name: &str) -> Option<&Value> {
        let (_, entity) = self.values.iter().find(|(known, _)| known == name)?;

        self.world.get::<Value>(*entity)
    }

    fn own(&self, name: &str) -> Option<f32> {
        match name {
            ALONG => Some(self.motion.along),
            ACROSS => Some(self.motion.across),
            _ => None,
        }
    }

    fn walked(&self) -> Option<Walked> {
        *self
            .walked
            .get_or_init(|| how_it_walks(self.world, self.whose))
    }
}

impl Values for Heard<'_> {
    fn number(&self, name: &str) -> f32 {
        self.value(name)
            .map(Value::as_a_number)
            .or_else(|| self.own(name))
            .or_else(|| self.walked()?.number(name))
            .unwrap_or_default()
    }

    fn is_set(&self, name: &str) -> bool {
        self.value(name)
            .map(Value::as_a_flag)
            .or_else(|| self.own(name).map(|own| own != 0.0))
            .or_else(|| self.walked()?.is_set(name))
            .unwrap_or_default()
    }
}

fn leaps_between(rig: &Rig, clip: usize, from: f32, to: f32) -> bool {
    let within = STEP.as_secs_f32() * SHARE_OF_A_STEP_KEYS_THAT_LEAP_LIE_WITHIN;

    rig.clips[clip].tracks.iter().any(|track| {
        let next = track.seconds.partition_point(|key| *key <= from);

        (next.max(1)..track.seconds.len())
            .take_while(|key| track.seconds[key - 1] <= to)
            .any(|key| {
                let [began, ends] = [track.seconds[key - 1], track.seconds[key]];

                (track.between == Between::Held && ends <= to) || ends - began < within
            })
    })
}

impl Layer {
    fn leaps(&self, rig: &Rig) -> bool {
        if self.went.by == 0.0 {
            return false;
        }

        self.all_but_comes_round()
            || self.spread.iter().enumerate().any(|(at, (clip, _))| {
                let [one, other] =
                    [self.went.from, self.seconds].map(|seconds| self.in_a_clip(rig, at, seconds));

                leaps_between(
                    rig,
                    *clip,
                    one.min(other) - SECONDS_THAT_ARE_ROUNDING,
                    one.max(other) + SECONDS_THAT_ARE_ROUNDING,
                )
            })
    }

    fn all_but_comes_round(&self) -> bool {
        let to = self.went.from + self.went.by;

        self.loops
            && self.lasts > 0.0
            && ((self.went.by > 0.0 && to >= self.lasts - SECONDS_THAT_ARE_ROUNDING)
                || (self.went.by < 0.0 && to < SECONDS_THAT_ARE_ROUNDING))
    }

    fn comes_to_an_end_within(&self, seconds: f32) -> bool {
        let to = self.seconds + self.pace * seconds;

        !self.rests_at_its_end()
            && ((self.pace > 0.0 && to >= self.lasts - SECONDS_THAT_ARE_ROUNDING)
                || (self.pace < 0.0 && to <= SECONDS_THAT_ARE_ROUNDING))
    }

    fn comes_by_one_of(&self, marks: &[(String, f32)], rig: &Rig, seconds: f32) -> bool {
        let mut going_on = self.clone();

        going_on.goes(seconds);

        going_on.passage(rig, true, seconds).is_some_and(|passage| {
            marks.iter().any(|(clip, moment)| {
                (clip.is_empty() || *clip == passage.clip) && passage.comes_by(*moment)
            })
        })
    }
}

impl Posture {
    pub(in crate::motion) fn is_led_through(&self, motion: &Motion) -> bool {
        self.followed_at.is_some()
            && !self.is_limp()
            && self
                .layers
                .last()
                .is_some_and(|top| top.clip == motion.clip && !top.state.is_empty())
    }

    pub(in crate::motion) fn plays_one_clip_alone(&self) -> bool {
        matches!(&self.layers[..], [alone] if alone.spread.len() == 1 && alone.matched.is_none())
    }

    pub(in crate::motion) fn goes_forward(&self) -> bool {
        self.layers.last().is_some_and(|top| top.pace > 0.0)
    }

    pub(in crate::motion) fn rests(&self) -> bool {
        self.layers.last().is_some_and(Layer::rests_at_its_end)
    }

    pub(in crate::motion) const fn obeyed(&self) -> &Motion {
        &self.obeyed
    }

    pub(in crate::motion) fn is_sent_elsewhere(&self, motion: &Motion) -> bool {
        self.followed_at.is_some()
            && !self.is_limp()
            && !self.layers.is_empty()
            && motion.clips_of == self.obeyed.clips_of
            && (motion.clip != self.obeyed.clip || motion.state != self.obeyed.state)
    }

    pub(in crate::motion) fn is_followed_by_another_before(
        &self,
        motion: &Motion,
        step: f64,
    ) -> bool {
        self.followed_at.is_some()
            && !self.is_limp()
            && self
                .until_its_end(motion)
                .is_some_and(|until_its_end| until_its_end <= self.until(step))
    }

    pub(in crate::motion) fn looks_as_it_is_sent(&self, motion: &Motion) -> Looks {
        if self.is_led_through(motion) {
            Looks::AtWhatEndsAlone
        } else {
            Looks::AsItBegins
        }
    }

    pub(in crate::motion) fn awaits_something(&self, motion: &Motion) -> bool {
        let Awaits {
            open,
            at_its_end,
            marks,
            ..
        } = &self.awaits;

        !(open.is_empty() && at_its_end.is_empty() && marks.is_empty())
            && self.is_led_through(motion)
    }

    pub(in crate::motion) fn has_a_way_open(
        &self,
        world: &World,
        whose: Entity,
        motion: &Motion,
    ) -> bool {
        let heard = Heard {
            world,
            whose,
            values: &self.awaits.values,
            motion,
            walked: OnceCell::new(),
        };
        let rests = !self.is_matched() && self.rests();
        let at_its_end = self.awaits.at_its_end.iter().filter(|_| rests);

        self.awaits
            .open
            .iter()
            .chain(at_its_end)
            .any(|condition| condition.holds(&heard))
            || (self.is_matched() && !self.awaits.marks.is_empty())
    }

    pub(in crate::motion) fn comes_by_something_before(&self, motion: &Motion, step: f64) -> bool {
        let Some(top) = self
            .layers
            .last()
            .filter(|top| motion.plays && top.matched.is_none())
        else {
            return false;
        };

        let seconds = self.until(step).as_secs_f32();

        (!self.awaits.at_its_end.is_empty() && top.comes_to_an_end_within(seconds))
            || (!self.awaits.marks.is_empty()
                && top.comes_by_one_of(&self.awaits.marks, &self.moves, seconds))
    }

    pub(in crate::motion) const fn is_yet_to_be_looked_at(&self) -> bool {
        self.has_just_gone_over
    }

    pub(in crate::motion) const fn is_marked_before_a_step(&self) -> bool {
        self.has_just_gone_over || self.foreseen.is_some()
    }

    pub(in crate::motion) fn foresees(&mut self, foreseen: Foreseen) {
        self.foreseen = Some(foreseen);
    }

    pub(in crate::motion) const fn what_was_foreseen(&mut self) -> Option<Foreseen> {
        self.foreseen.take()
    }

    pub(in crate::motion) const fn has_been_looked_at(&mut self) {
        self.has_just_gone_over = false;
    }

    pub(in crate::motion) fn stands_at_or_after(&self, step: f64) -> f64 {
        self.followed_at
            .map_or(step, |followed_at| followed_at.max(step))
    }

    pub(in crate::motion) fn until(&self, step: f64) -> Duration {
        let steps = self
            .followed_at
            .map_or(0.0, |followed_at| (step - followed_at).max(0.0));

        STEP.mul_f64(steps)
    }

    pub(in crate::motion) fn strides_gone(&self) -> usize {
        self.meanwhile
            .as_ref()
            .map_or(0, |meanwhile| meanwhile.strides)
    }

    pub(in crate::motion) fn is_let_be(&mut self) {
        self.goes_on_from_a_frame();
        self.meanwhile = None;
        self.followed_at = None;
    }

    pub(super) fn goes_on_from_a_frame(&mut self) {
        self.passages.clear();
        self.passed.steps.clear();
        self.passed.has_leapt = false;
    }

    pub(super) fn looks_in_a_frame(
        &self,
        motion: &Motion,
        passing: Passing<'_>,
        paced: &Paced<'_>,
        is_part_of_one: bool,
    ) -> Looks {
        let is_a_stretch_of_time =
            matches!(passing, Passing::By(passed) if !passed.is_zero()) || is_part_of_one;

        if is_a_stretch_of_time && paced.shown_at.is_some() && self.is_led_through(motion) {
            Looks::AtWhatEndsAlone
        } else {
            Looks::AsItBegins
        }
    }

    pub(in crate::motion) fn goes_to_a_step(
        &mut self,
        motion: &Motion,
        [along, across]: [f32; 2],
        passed: Duration,
        looks: Looks,
        below: &Below<'_>,
        paced: Paced<'_>,
    ) -> (Motion, Vec<Entity>) {
        let steered = Motion {
            along,
            across,
            ..motion.clone()
        };
        let to = paced.shown_at.unwrap_or_default();
        let mut meanwhile = self.meanwhile.take().unwrap_or_else(|| {
            self.goes_on_from_a_frame();

            Meanwhile::default()
        });

        let strides = paced.strides.len();
        let (moved, followed, _) =
            self.goes_through(&steered, Passing::By(passed), looks, below, paced);

        meanwhile.passed += passed;
        meanwhile.went = meanwhile.went.then(followed.went);
        meanwhile.strides += strides;
        self.meanwhile = Some(meanwhile);
        self.followed_at = self.followed_at.map(|followed_at| followed_at.max(to));

        let moved = Motion {
            along: motion.along,
            across: motion.across,
            ..moved
        };

        self.has_obeyed(&moved);

        (moved, followed.fired)
    }

    pub(super) fn knows_what_it_awaits(
        &mut self,
        graph: &str,
        (path, state): (&[&State], &str),
        below: &Below<'_>,
        heeded: &mut Heeded,
        is_one_overlooked: bool,
    ) {
        let parts = [below.ways.len(), below.values.len(), below.marks.len()];

        if self.awaits.state == state && self.awaits.parts == parts && !is_one_overlooked {
            return;
        }

        let mut awaits = Awaits {
            state: state.to_owned(),
            parts,
            ..Awaits::default()
        };

        for (_, way) in below.ways_out(graph, path) {
            let Some(condition) = heeded.of(&way.when) else {
                continue;
            };

            awaits.hears(condition, below);

            if !way.marked.is_empty() {
                let marks = below.marks.iter().filter(|mark| mark.tells == way.marked);

                awaits
                    .marks
                    .extend(marks.map(|mark| (mark.clip.clone(), mark.seconds)));
            } else if way.ended {
                awaits.at_its_end.push(condition.clone());
            } else {
                awaits.open.push(condition.clone());
            }
        }

        self.awaits = awaits;
    }

    pub(super) fn remembers_its_steps(
        &mut self,
        before: Vec<Layer>,
        inertia: Option<Inertia>,
        since_if_it_went_on: f32,
        to: f64,
    ) {
        let Some(from) = self.followed_at.filter(|_| self.swung.is_some()) else {
            return;
        };

        let began_ago = (self.since_taken_up + SECONDS_THAT_ARE_ROUNDING < since_if_it_went_on)
            .then_some(self.since_taken_up);
        let a_step = STEP.as_secs_f64();
        let is_stopped =
            began_ago.is_none() && self.layers.last().is_some_and(|top| top.went.by == 0.0);

        self.passed.has_leapt |=
            began_ago.is_some() || self.layers.iter().any(|layer| layer.leaps(&self.moves));

        for number in (from.floor() as u64 + 1)..=(to.floor() as u64) {
            let number = number as f64;
            let left = ((to - number) * a_step) as f32;
            let has_begun = began_ago.is_some_and(|ago| left <= ago + SECONDS_THAT_ARE_ROUNDING);

            let (mut layers, mut inertia, by) = if has_begun {
                (self.layers.clone(), self.inertia.clone(), -left)
            } else {
                let by = ((number - from) * a_step) as f32;

                (before.clone(), inertia.clone(), by)
            };

            let top = layers.len().saturating_sub(1);

            for (depth, layer) in layers.iter_mut().enumerate() {
                if !(is_stopped && depth == top) {
                    layer.goes(by + SECONDS_THAT_ARE_ROUNDING);
                }

                if layer.fades_over > 0.0 && layer.share < 1.0 {
                    layer.share = (layer.share + by / layer.fades_over).clamp(0.0, 1.0);
                }
            }

            if let Some(inertia) = &mut inertia {
                inertia.stands_at((inertia.since() + by).max(0.0));
            }

            self.passed.steps.push(AtAStep {
                number,
                layers,
                nudges: inertia
                    .as_ref()
                    .map_or_else(Nudges::default, Inertia::nudges),
            });
        }
    }

    pub(in crate::motion) fn settled_as_it_leapt(&self, step: f64) -> Option<Vec<Affine3A>> {
        if !self.passed.has_leapt || self.is_limp() {
            return None;
        }

        let then = self
            .passed
            .steps
            .iter()
            .find(|then| (then.number - step).abs() < 0.5)?;

        let shown = self.as_the_clips_have_it(&self.over);
        let stood = self.moves.stands_nudged(
            &playing_of(&self.moves, &then.layers),
            &then.nudges.joints,
            &all_above(&self.over),
            self.carries.as_ref(),
        );

        if shown == self.stands || shown.len() != self.stands.len() {
            return Some(stood);
        }

        let as_it_is_bent = stood
            .iter()
            .zip(shown.iter().zip(&self.stands))
            .map(|(stood, (shown, bent))| *stood * (shown.inverse() * *bent))
            .collect();

        Some(as_it_is_bent)
    }
}
