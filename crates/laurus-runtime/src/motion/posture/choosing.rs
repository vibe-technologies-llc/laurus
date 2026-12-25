use std::sync::Arc;

use glam::{Vec2, Vec3};
use laurus_asset::Carried;

use super::{Easing, Layer, Matches, Posture, Switched, Wanted, Went};
use crate::motion::{
    Below, Gone, Motion, Repertoire,
    graph::{Steering, WITHIN},
    inertia::{Inertia, Nudges},
    matched::{Asking, Body, Chosen, Matched, Matching, Paced, Reason, swept_along},
};

#[derive(Clone, Copy)]
pub(super) struct Choice<'a> {
    pub below: &'a Below<'a>,
    pub paced: Paced<'a>,
    pub moves_it: bool,
}

pub(super) fn clip_after<'a>(written: &'a str, state: &str) -> Option<&'a str> {
    let clip = if state.is_empty() {
        written
    } else {
        written.strip_prefix(state)?.strip_prefix(WITHIN)?
    };

    (!clip.is_empty()).then_some(clip)
}

fn asked_of(wishes: [f32; 2], goes: Vec3) -> Body {
    Body {
        goes: Vec2::new(goes.x, goes.z),
        wishes: Vec2::from_array(wishes),
        ..Body::default()
    }
}

impl Posture {
    pub(in crate::motion) fn knows(&mut self, matchings: Vec<Arc<Matching>>) {
        self.matchings = matchings;
    }

    pub(in crate::motion) fn known(&self) -> &[Arc<Matching>] {
        &self.matchings
    }

    pub(in crate::motion) const fn chooses_at(&mut self, turn: u64) {
        self.turn_to_choose = turn;
    }

    pub fn matches(&self) -> Option<Matches> {
        let top = self.layers.last()?;

        Some(Matches {
            clip: self.clip_chosen(top)?.to_owned(),
            seconds: top.seconds,
            why: top.matched?.why,
        })
    }

    #[cfg(test)]
    pub(in crate::motion) fn truth(&self) -> Option<(String, f32)> {
        let top = self.layers.last()?;

        Some((self.clip_chosen(top)?.to_owned(), top.matched?.seconds))
    }

    pub(super) fn held_back(&self, carries: Option<usize>) -> Option<Carried> {
        self.matchings.first().map_or_else(
            || carries.map(Carried::from_its_start),
            |matching| Some(carries.map_or(matching.held.clone(), Carried::from_rest)),
        )
    }

    pub(super) fn is_matched(&self) -> bool {
        self.layers.last().is_some_and(|top| top.matched.is_some())
    }

    pub(super) fn clip_chosen(&self, layer: &Layer) -> Option<&str> {
        layer.matched?;

        layer
            .spread
            .first()
            .map(|(clip, _)| self.moves.clips[*clip].name.as_str())
    }

    fn matching(&self, name: &str) -> Option<&Arc<Matching>> {
        self.matchings.iter().find(|matching| matching.name == name)
    }

    pub(super) fn chosen_at(&self, plays: &str, clip: &str, seconds: f32) -> Option<Chosen> {
        let matching = self.matching(plays)?;
        let clip = self.moves.clip_named(clip)?;

        matching.moments.holds(clip).then(|| Chosen {
            clip,
            seconds: seconds.clamp(0.0, self.moves.clips[clip].seconds),
            why: Reason::default(),
        })
    }

    pub(super) fn layer_of(&self, wanted: Wanted<'_>, chosen: &Chosen) -> Layer {
        let goes_round = self
            .matching(wanted.plays)
            .is_some_and(|matching| matching.moments.goes_round(chosen.clip));

        Layer {
            clip: wanted.clip.to_owned(),
            state: wanted.state,
            spread: vec![(chosen.clip, 1.0)],
            synced: None,
            lasts: self.moves.clips[chosen.clip].seconds,
            seconds: chosen.seconds,
            pace: wanted.pace,
            loops: goes_round,
            share: 1.0,
            fades_over: 0.0,
            point: None,
            went: Went {
                from: chosen.seconds,
                by: 0.0,
            },
            matched: Some(Matched {
                seconds: chosen.seconds,
                pace: 1.0,
                why: chosen.why,
                ..Matched::default()
            }),
        }
    }

    pub(super) fn held_at(
        &mut self,
        wanted: Wanted<'_>,
        clip: Option<&str>,
        seconds: f32,
        steering: &Steering<'_>,
        below: &Below<'_>,
    ) -> Layer {
        let named = clip.and_then(|clip| self.chosen_at(wanted.plays, clip, seconds));
        let first = || {
            let first = self.matching(wanted.plays)?.moments.first()?;

            Some(Chosen {
                clip: first,
                seconds: seconds.clamp(0.0, self.moves.clips[first].seconds),
                why: Reason::default(),
            })
        };

        match named.or_else(first) {
            Some(chosen) => {
                self.point = None;
                self.layer_of(wanted, &chosen)
            }

            None => self.layer_for(wanted, seconds, steering, below),
        }
    }

    pub(super) fn goes_on_as(
        &mut self,
        wanted: Wanted<'_>,
        steering: &Steering<'_>,
        below: &Below<'_>,
    ) {
        let holds_what_plays = self.matching(wanted.plays).is_some_and(|matching| {
            self.layers
                .last()
                .and_then(|top| top.matched.and(top.spread.first()))
                .is_some_and(|(clip, _)| matching.moments.holds(*clip))
        });

        if holds_what_plays && let Some(top) = self.layers.last_mut() {
            top.pace = wanted.pace;

            return;
        }

        let mut layer = self.layer_for(wanted, 0.0, steering, below);

        if let Some(top) = self.layers.last_mut() {
            layer.seconds = layer.where_it_was(top, top.seconds);
            layer.share = top.share;
            layer.fades_over = top.fades_over;
            *top = layer;
        }
    }

    pub(super) fn is_sent_to(&mut self, clip: &str, motion: &Motion) {
        let Some(top) = self.layers.last().filter(|top| top.matched.is_some()) else {
            return;
        };

        if self.clip_chosen(top) == Some(clip) {
            return;
        }

        let leaf = self
            .matchings
            .iter()
            .find(|matching| {
                top.spread
                    .first()
                    .is_some_and(|(clip, _)| matching.moments.holds(*clip))
            })
            .map(|matching| matching.name.clone());

        let is_untouched = motion.seconds.total_cmp(&self.left_at).is_eq();
        let seconds = if is_untouched { 0.0 } else { motion.seconds };

        let wanted = Wanted {
            clip: &top.clip.clone(),
            state: top.state.clone(),
            plays: leaf.as_deref().unwrap_or_default(),
            pace: top.pace,
            loops: true,
            at: None,
        };

        if let Some(chosen) = self.chosen_at(wanted.plays, clip, seconds) {
            let layer = self.layer_of(wanted, &chosen);

            self.eases_into(
                layer,
                Easing::Inertia(motion.blends_over),
                Switched::Before { passed: 0.0 },
                0.0,
            );
        }
    }

    fn body_as_shown(
        &self,
        matching: &Matching,
        body: &Body,
        passed: f32,
    ) -> Option<(Vec<[Vec3; 2]>, Vec3)> {
        if self.layers.is_empty() {
            return None;
        }

        let stands = |layers: &[Layer]| {
            self.moves.stands_nudged(
                &super::playing_of(&self.moves, layers),
                &self.nudges.joints,
                &[],
                Some(&matching.held),
            )
        };
        let mut later = self.layers.clone();

        for layer in &mut later {
            layer.goes(passed);
        }

        let [now, then] = [stands(&self.layers), stands(&later)];
        let goes = Vec3::new(body.goes.x, 0.0, body.goes.y);

        let seen = |joint: usize| {
            let [now, then] = [&now, &then].map(|stands| Vec3::from(stands[joint].translation));

            let within = if passed > 0.0 {
                (then - now) / passed
            } else {
                Vec3::ZERO
            };

            [now, within + swept_along(goes, body.turns, now)]
        };

        Some((
            matching.feet().iter().copied().map(seen).collect(),
            seen(matching.held.joint)[1],
        ))
    }

    pub(super) fn taken_up(
        &mut self,
        wanted: Wanted<'_>,
        named: Option<(&str, f32)>,
        seconds: f32,
        passed: f32,
        steering: &Steering<'_>,
        choice: &Choice<'_>,
    ) -> Layer {
        let (Some(matching), Some(repertoire)) = (
            self.matching(wanted.plays).cloned(),
            choice.below.repertoire(wanted.plays),
        ) else {
            return self.layer_for(wanted, seconds, steering, choice.below);
        };

        self.point = None;

        if let Some(chosen) =
            named.and_then(|(clip, seconds)| self.chosen_at(wanted.plays, clip, seconds))
        {
            return self.layer_of(wanted, &chosen);
        }

        let told = choice
            .paced
            .strides
            .last()
            .or(choice.paced.stride_before)
            .and_then(|stride| stride.body);
        let asked = asked_of([steering.across, steering.along], Vec3::ZERO);

        let body = told.unwrap_or(asked);

        let asking = Asking {
            matching: &matching,
            repertoire,
            body,
            is_led: told.is_some(),
        };
        let seen = self.body_as_shown(&matching, &body, passed);
        let (feet, hips) = match &seen {
            Some((feet, hips)) => (Some(&feet[..]), *hips),
            None => (None, Vec3::ZERO),
        };

        match asking.enters(feet, hips) {
            Some(chosen) => {
                let mut layer = self.layer_of(wanted, &chosen);

                if let Some(matched) = &mut layer.matched {
                    matched.wished = Some(body.wishes);
                }

                layer
            }

            None => self.layer_for(wanted, seconds, steering, choice.below),
        }
    }

    fn chosen_now(&self) -> Option<(usize, f32)> {
        let top = self.layers.last()?;
        let (clip, _) = top.spread.first()?;

        Some((*clip, top.seconds))
    }

    fn shown_ahead_of(&self, matched: &Matched) -> f32 {
        self.layers.last().map_or(0.0, |top| {
            let ahead = top.seconds - matched.seconds;

            if ahead < 0.0 {
                ahead + top.lasts
            } else {
                ahead
            }
        })
    }

    fn stands_still(&mut self) {
        for layer in &mut self.layers {
            layer.went = Went {
                from: layer.seconds,
                by: 0.0,
            };
        }
    }

    fn goes_back_to(&mut self, matched: &Matched) {
        if let Some(top) = self.layers.last_mut() {
            top.seconds = matched.seconds;
        }

        if let Some(inertia) = &mut self.inertia {
            inertia.stands_at(matched.since);
        }
    }

    fn eases_on(&mut self, by: f32) {
        if let Some(inertia) = &mut self.inertia {
            inertia.goes_on(by);
        }
    }

    fn went_by_the_top(&self, carried: &Carried) -> Gone {
        self.went_of(&self.layers[self.layers.len().saturating_sub(1)..], carried)
    }

    fn chooses(
        &mut self,
        asking: &Asking<'_>,
        number: Option<u64>,
        each: f32,
        matched: &mut Matched,
    ) -> bool {
        let Some((clip, seconds)) = self.chosen_now() else {
            return false;
        };

        let is_its_turn = number.map_or(matched.sought >= asking.repertoire.every, |number| {
            asking.is_its_turn(number, self.turn_to_choose)
        });
        let chooses = is_its_turn
            || asking.is_sudden(matched.wished)
            || asking.matching.moments.is_over_soon(clip, seconds);

        if !chooses {
            matched.wished.get_or_insert(asking.body.wishes);

            return false;
        }

        matched.wished = Some(asking.body.wishes);
        matched.sought = 0.0;

        match asking.leaves(clip, seconds) {
            Ok(chosen) => {
                matched.why = chosen.why;
                self.leaps_to(&chosen, asking.repertoire, each);

                true
            }

            Err(why) => {
                matched.why.chosen = why.chosen;

                false
            }
        }
    }

    pub(super) fn goes_on_by_choice(
        &mut self,
        motion: &Motion,
        choice: &Choice<'_>,
        passed: f32,
        mut has_just_begun: bool,
    ) {
        let Choice {
            below,
            paced,
            moves_it,
        } = *choice;

        self.passages.clear();
        self.since_taken_up += passed;

        if !motion.plays {
            self.stands_still();

            return;
        }

        let Some((matching, mut matched)) = self.layers.last().and_then(|top| {
            let (clip, _) = top.spread.first()?;
            let matching = self
                .matchings
                .iter()
                .find(|matching| matching.moments.holds(*clip))?;

            Some((Arc::clone(matching), top.matched?))
        }) else {
            return;
        };
        let Some(repertoire) = below.repertoire(&matching.name) else {
            return;
        };

        let carried = self.carries.clone().filter(|_| moves_it);
        let pace = self.layers.last().map_or(1.0, |top| top.pace.max(0.0));
        let under = self.layers.len() - 1;
        let mut went = self.ran_ahead.back();
        let mut from_shown = if has_just_begun {
            0.0
        } else {
            self.shown_ahead_of(&matched)
        };

        for layer in &mut self.layers[..under] {
            layer.goes(passed);
        }

        self.goes_back_to(&matched);

        for (at, stride) in paced.strides.iter().enumerate() {
            let left = (paced.strides.len() - 1 - at) as f32 * paced.each + paced.ahead;

            self.nudges = self
                .inertia
                .as_ref()
                .map_or_else(Nudges::default, Inertia::nudges);
            self.plays_on(pace * matched.pace * paced.each);
            self.eases_on(paced.each);
            self.passes(from_shown, has_just_begun, paced.each, left);

            if let Some(carried) = &carried {
                went = went.then(self.went_by_the_top(carried));
            }

            matched.sought += paced.each;

            let body = stride.body.unwrap_or_else(|| {
                let moments = &matching.moments;
                let goes = self
                    .chosen_now()
                    .and_then(|(clip, seconds)| moments.moment_at(clip, seconds))
                    .map_or(Vec3::ZERO, |moment| moments.speed_at(moment));

                asked_of([motion.across, motion.along], goes)
            });
            let asking = Asking {
                matching: &matching,
                repertoire,
                body,
                is_led: stride.body.is_some(),
            };

            from_shown = 0.0;
            has_just_begun = self.chooses(&asking, stride.number, paced.each, &mut matched);

            if has_just_begun {
                self.since_taken_up = left;
            }

            if let Some((clip, seconds)) = self.chosen_now() {
                matched.pace = asking.pace_at(clip, seconds);
            }
        }

        matched.seconds = self.layers.last().map_or(0.0, |top| top.seconds);
        matched.since = self.inertia.as_ref().map_or(0.0, Inertia::since);

        self.plays_on(pace * matched.pace * paced.ahead);
        self.eases_on(paced.ahead);
        self.passes(from_shown, has_just_begun, paced.ahead, 0.0);

        if let Some(carried) = &carried {
            self.ran_ahead = self.went_by_the_top(carried);
            self.went_by_choice = Some(went.then(self.ran_ahead));
        }

        if let Some(top) = self.layers.last_mut() {
            top.matched = Some(matched);
        }
    }

    fn plays_on(&mut self, by: f32) {
        if let Some(top) = self.layers.last_mut() {
            top.goes_by(by);
        }
    }

    fn passes(&mut self, from_shown: f32, has_just_begun: bool, over: f32, left: f32) {
        let Some(top) = self.layers.last() else {
            return;
        };

        let Some(mut passage) = top.passage(&self.moves, has_just_begun, over) else {
            return;
        };

        passage.from += from_shown;
        passage.by -= from_shown;
        passage.left = left;

        if passage.loops && passage.lasts > 0.0 && passage.from >= passage.lasts {
            passage.from -= passage.lasts;
        }

        if passage.by > 0.0 || has_just_begun {
            self.passages.push(passage);
        }
    }

    fn leaps_to(&mut self, chosen: &Chosen, repertoire: &Repertoire, each: f32) {
        let Some(top) = self.layers.last() else {
            return;
        };
        let (clip, state) = (top.clip.clone(), top.state.clone());

        let wanted = Wanted {
            clip: &clip,
            state,
            plays: &repertoire.name,
            pace: top.pace,
            loops: true,
            at: None,
        };
        let layer = self.layer_of(wanted, chosen);
        let easing = if repertoire.over > 0.0 {
            Easing::Inertia(repertoire.over)
        } else {
            Easing::Sudden
        };

        self.eases_into(layer, easing, Switched::After { passed: each }, 0.0);
        self.stashed = Gone::default();
        self.switch = None;
    }
}
