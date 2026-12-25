mod choosing;
mod stepping;

use std::{
    cmp::Ordering,
    collections::BTreeSet,
    hash::{DefaultHasher, Hash, Hasher},
    mem,
    ops::Range,
    sync::{Arc, OnceLock},
    time::Duration,
};

use bevy_ecs::{
    change_detection::{DetectChangesMut, Mut},
    component::Component,
    entity::Entity,
};
use glam::{Affine3A, Quat, Vec3};
use laurus_asset::{Above, Carried, Clip, Gone, Playing, Rig, WornByAPiece};
use laurus_render::Pose;

pub(super) use self::stepping::Foreseen;
use self::{
    choosing::{Choice, clip_after},
    stepping::{Awaits, Meanwhile, Passed},
};
use super::{
    condition::{Heeded, Values},
    footing::{Footing, Treading},
    graph::{Below, Moment, Steering, Taken, WITHIN, written},
    in_step::{Steps, Synced, in_step, steps_of},
    inertia::{Inertia, Nudges, Posed},
    joint_said,
    lying::{Lying, Rising, risen},
    matched::{Matched, Matching, Paced, Reason},
    midway::{Midway, Played},
    parts::{ACROSS, ALONG, Motion, State, Way},
    space::Laid,
};
use crate::game::STEP;

pub(super) const MOST_BLENDED: usize = 4;
const MOST_KEPT: usize = 8;
pub(super) const SECONDS_THAT_ARE_ROUNDING: f32 = 1e-4;
pub(super) const SECONDS_AN_END_IS_MISSED_BY_IN_ROUNDING: f32 = 1e-5;
const NO_SHORTER_WHEN_ROUNDED: f32 = 1.0 + 4.0 * f32::EPSILON;
const MOST_OF_A_FRAME_THAT_IS_ROUNDING: f32 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Passage {
    pub clip: String,
    pub from: f32,
    pub by: f32,
    pub lasts: f32,
    pub loops: bool,
    pub has_just_begun: bool,
    pub over: f32,
    pub left: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Went {
    from: f32,
    by: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Layer {
    clip: String,
    state: String,
    spread: Vec<(usize, f32)>,
    synced: Option<Synced>,
    lasts: f32,
    seconds: f32,
    pace: f32,
    loops: bool,
    share: f32,
    fades_over: f32,
    point: Option<[f32; 2]>,
    went: Went,
    matched: Option<Matched>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Easing {
    Sudden,
    Fades(f32),
    Inertia(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Switched {
    Before { passed: f32 },
    After { passed: f32 },
    Within { passed: f32, left: f32 },
    AsItEnds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Looks {
    AsItBegins,
    AsAStepEnds,
    AtWhatEndsAlone,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LaidOver {
    pub playing: Vec<Playing>,
    pub joint: Option<usize>,
    pub adds: bool,
    pub from: Option<usize>,
    pub share: f32,
    pub nudges: Nudges,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Weighs {
    pub morph: usize,
    pub weight: f32,
    pub share: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Bend {
    Points {
        joint: usize,
        toward: Vec3,
        share: f32,
    },
    Sees {
        by: Entity,
        joint: usize,
        along: Vec<usize>,
        ahead: Vec3,
        at: Vec3,
        most: f32,
        share: f32,
        eases_by: f32,
    },
    Reaches {
        joint: usize,
        at: Vec3,
        turned: Option<Quat>,
        share: f32,
        toward: Option<Vec3>,
    },
    Opens {
        joint: usize,
        by: f32,
    },
}

impl Bend {
    pub(super) fn comes(&self) -> u8 {
        match self {
            Self::Points { .. } => 0,
            Self::Sees { .. } => 1,
            Self::Reaches { .. } => 2,
            Self::Opens { .. } => 3,
        }
    }
}

#[derive(Debug)]
pub(super) struct Trodden {
    pub clip: Vec<Affine3A>,
    pub treading: Option<Treading>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Passing<'a> {
    By(Duration),
    Still { at: Option<(Option<&'a str>, f32)> },
}

#[derive(Debug, Default)]
pub(super) struct Followed {
    pub went: Gone,
    pub fired: Vec<Entity>,
}

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    samples: Vec<(usize, [f32; 2])>,
    is_flat: bool,
    marked: u64,
    laid: Laid,
    steps: Option<Steps>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Matches {
    pub clip: String,
    pub seconds: f32,
    pub why: Reason,
}

struct Wanted<'a> {
    clip: &'a str,
    state: String,
    plays: &'a str,
    pace: f32,
    loops: bool,
    at: Option<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Timed {
    pub clip: usize,
    pub seconds: f64,
    pub pace: f64,
    pub loops: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Within {
    pub middle: Vec3,
    pub radius: f32,
}

impl Within {
    fn of(stands: &[Affine3A]) -> Self {
        let at = |stand: &Affine3A| Vec3::from(stand.translation);
        let (least, most) = stands
            .iter()
            .map(at)
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(least, most), at| {
                (least.min(at), most.max(at))
            });

        let middle = (least + most) / 2.0;

        let radius = stands
            .iter()
            .map(|stand| at(stand).distance_squared(middle))
            .fold(0.0, f32::max)
            .sqrt();

        Self { middle, radius }
    }
}

#[derive(Debug, Default, Component)]
#[component(summary_tick)]
pub struct Posture {
    file: String,
    rig: Arc<Rig>,
    moves: Arc<Rig>,
    layers: Vec<Layer>,
    over: Vec<LaidOver>,
    seen: Vec<(Entity, Quat)>,
    passed_over: BTreeSet<String>,
    left_at: f32,
    left_in: String,
    carries: Option<Carried>,
    stands: Vec<Affine3A>,
    swung: Option<Vec<Affine3A>>,
    poses: Vec<Pose>,
    set: Vec<Weighs>,
    weights: Vec<f32>,
    has_weighed: Vec<bool>,
    dials: Vec<f32>,
    worn: Vec<WornByAPiece>,
    is_trodden: bool,
    inertia: Option<Inertia>,
    nudges: Nudges,
    stashed: Gone,
    faded: Option<Gone>,
    since_taken_up: f32,
    heeded: Heeded,
    kept: Vec<Kept>,
    point: Option<[f32; 2]>,
    switch: Option<Way>,
    resumed: Option<Midway>,
    lying: Lying,
    pub(super) footing: Footing,
    pub(super) passages: Vec<Passage>,
    matchings: Vec<Arc<Matching>>,
    turn_to_choose: u64,
    ran_ahead: Gone,
    went_by_choice: Option<Gone>,
    obeyed: Motion,
    followed_at: Option<f64>,
    awaits: Awaits,
    has_just_gone_over: bool,
    foreseen: Option<Foreseen>,
    meanwhile: Option<Meanwhile>,
    passed: Passed,
    within: OnceLock<Within>,
    widest_limb: OnceLock<f32>,
}

fn way_between(from: f32, to: f32) -> f32 {
    let by = to - from;

    match (from + by).total_cmp(&to) {
        Ordering::Less => by.next_up(),
        Ordering::Equal => by,
        Ordering::Greater => by.next_down(),
    }
}

fn missed_by_in_rounding(lasts: f32, each_frame: f32) -> f32 {
    let frames = lasts / each_frame;
    let rounded_each_frame = lasts * f32::EPSILON / 2.0;

    (frames * rounded_each_frame)
        .min(each_frame * MOST_OF_A_FRAME_THAT_IS_ROUNDING)
        .max(SECONDS_AN_END_IS_MISSED_BY_IN_ROUNDING)
}

fn all_the_way_round(seconds: f32, by: f32, lasts: f32, is_backwards: bool) -> f32 {
    let to = seconds + by;
    let end = (to / lasts).round() * lasts;

    let is_short_by = if is_backwards { to - end } else { end - to };
    let is_missed_in_rounding =
        is_short_by > 0.0 && is_short_by < missed_by_in_rounding(lasts, by.abs());

    if is_missed_in_rounding {
        way_between(seconds, end)
    } else {
        by
    }
}

fn gone_on(seconds: f32, by: f32, lasts: f32, (loops, is_backwards): (bool, bool)) -> (f32, bool) {
    let on = seconds + by;

    if loops && lasts > 0.0 {
        let within = on.rem_euclid(lasts).min(lasts);
        let is_at_an_end = within == 0.0 || within == lasts;

        return match (is_at_an_end, is_backwards) {
            (true, true) => (lasts, false),
            (true, false) => (0.0, false),
            (false, _) => (within, false),
        };
    }

    let has_ended = (by > 0.0 && on >= lasts) || (by < 0.0 && on <= 0.0);

    (on.clamp(0.0, lasts), has_ended)
}

fn is_to_be_followed(motion: &Motion) -> bool {
    motion.plays && !motion.loops && motion.pace != 0.0 && !motion.next.is_empty()
}

fn marked_by(below: &Below<'_>) -> u64 {
    let mut hasher = DefaultHasher::new();

    for mark in &below.marks {
        mark.clip.hash(&mut hasher);
        mark.seconds.to_bits().hash(&mut hasher);
        mark.tells.hash(&mut hasher);
    }

    hasher.finish()
}

fn marks_of<'a>(below: &Below<'a>, clip: &str) -> Vec<(&'a str, f32)> {
    below
        .marks
        .iter()
        .filter(|mark| !mark.clip.is_empty() && mark.clip == clip)
        .map(|mark| (mark.tells.as_str(), mark.seconds))
        .collect()
}

fn shares_of(layers: &[Layer]) -> Vec<(&Layer, f32)> {
    let mut left = 1.0;

    layers
        .iter()
        .enumerate()
        .rev()
        .map(|(depth, layer)| {
            let share = if depth == 0 { left } else { layer.share * left };

            left -= share;

            (layer, share)
        })
        .collect()
}

fn all_above(over: &[LaidOver]) -> Vec<Above<'_>> {
    over.iter()
        .map(|over| Above {
            playing: &over.playing,
            below: over.joint,
            adds: over.adds,
            from: over.from,
            share: over.share,
            nudged: &over.nudges.joints,
            weighs_besides: &over.nudges.weights,
        })
        .collect()
}

fn playing_of(moves: &Rig, layers: &[Layer]) -> Vec<Playing> {
    shares_of(layers)
        .into_iter()
        .flat_map(|(layer, share)| {
            layer
                .spread
                .iter()
                .enumerate()
                .map(move |(at, (clip, of_it))| Playing {
                    clip: *clip,
                    seconds: layer.in_a_clip(moves, at, layer.seconds),
                    share: share * of_it,
                })
        })
        .collect()
}

fn is_fading(layers: &[Layer]) -> bool {
    layers.len() > 1
        && layers
            .last()
            .is_some_and(|top| top.share < 1.0 && top.fades_over > 0.0)
}

impl Easing {
    fn of(way: &Way) -> Self {
        if way.over <= 0.0 {
            Self::Sudden
        } else if way.fades {
            Self::Fades(way.over)
        } else {
            Self::Inertia(way.over)
        }
    }
}

impl Easing {
    fn settled_within(self, most: f32) -> Self {
        match self {
            Self::Sudden => self,
            Self::Fades(over) => Self::Fades(over.min(most)),
            Self::Inertia(over) => Self::Inertia(over.min(most)),
        }
    }
}

impl Passage {
    pub fn comes_by(&self, moment: f32) -> bool {
        if moment > self.lasts {
            return false;
        }

        if self.has_just_begun && moment.total_cmp(&self.from).is_eq() {
            return true;
        }

        let to = self.from + self.by;
        let goes_round = self.loops && self.lasts > 0.0;

        if self.by < 0.0 {
            if moment < self.from {
                moment >= to
            } else {
                goes_round && moment - self.lasts >= to
            }
        } else if moment > self.from {
            moment <= to
        } else {
            goes_round && self.by > 0.0 && moment + self.lasts <= to
        }
    }

    fn past(&self, moment: f32) -> f32 {
        let gone = if self.by < 0.0 {
            moment - (self.from + self.by)
        } else {
            self.from + self.by - moment
        };
        let gone = if self.loops && self.lasts > 0.0 {
            gone.rem_euclid(self.lasts)
        } else {
            gone
        };

        if self.by == 0.0 {
            self.left
        } else {
            (gone / self.by.abs()).clamp(0.0, 1.0) * self.over + self.left
        }
    }
}

impl Layer {
    fn of_one(rig: &Rig, clip: usize, seconds: f32) -> Self {
        let Clip {
            name,
            seconds: lasts,
            ..
        } = &rig.clips[clip];

        Self {
            clip: name.clone(),
            state: String::new(),
            spread: vec![(clip, 1.0)],
            synced: None,
            lasts: *lasts,
            seconds: seconds.clamp(0.0, *lasts),
            pace: 1.0,
            loops: false,
            share: 1.0,
            fades_over: 0.0,
            point: None,
            went: Went {
                from: seconds,
                by: 0.0,
            },
            matched: None,
        }
    }

    fn played(&self) -> Played {
        Played {
            clip: self.clip.clone(),
            state: self.state.clone(),
            seconds: self.seconds,
            pace: self.pace,
            loops: self.loops,
            share: self.share,
            fades_over: self.fades_over,
            point: self.point,
            chosen: None,
        }
    }

    fn is(&self, clip: &str, state: &str) -> bool {
        self.clip == clip && self.state == state
    }

    fn along(&self, rig: &Rig, at: usize, seconds: f32) -> f32 {
        match &self.synced {
            Some(synced) => synced.along(at, seconds),
            None if self.lasts > 0.0 => seconds / self.lasts * rig.clips[self.spread[at].0].seconds,
            None => 0.0,
        }
    }

    fn in_a_clip(&self, rig: &Rig, at: usize, seconds: f32) -> f32 {
        match &self.synced {
            Some(synced) => synced.in_a_clip(at, seconds),
            None => self.along(rig, at, seconds),
        }
    }

    fn seconds_for(&self, rig: &Rig, at: usize, seconds: f32) -> f32 {
        let lasts = rig.clips[self.spread[at].0].seconds;

        match &self.synced {
            Some(synced) => synced.seconds_for(at, seconds),
            None if lasts > 0.0 => seconds / lasts * self.lasts,
            None => 0.0,
        }
    }

    fn foremost(&self) -> Option<usize> {
        self.spread
            .iter()
            .enumerate()
            .max_by(|(_, one), (_, other)| one.1.total_cmp(&other.1))
            .map(|(at, _)| at)
    }

    fn where_it_was(&self, was: &Self, seconds: f32) -> f32 {
        if was.lasts == self.lasts && was.synced == self.synced {
            return seconds;
        }

        match (&was.synced, &self.synced) {
            (Some(was), Some(is)) => is.seconds_at(was.phase_at(seconds)),
            _ if was.lasts > 0.0 => seconds * self.lasts / was.lasts,
            _ => seconds,
        }
    }

    fn goes(&mut self, passed: f32) -> bool {
        self.goes_by(self.pace * passed)
    }

    fn goes_by(&mut self, by: f32) -> bool {
        let how = (self.loops, self.pace < 0.0);
        let by = if self.loops && self.lasts > 0.0 && by != 0.0 {
            all_the_way_round(self.seconds, by, self.lasts, self.pace < 0.0)
        } else {
            by
        };

        let (seconds, has_ended) = gone_on(self.seconds, by, self.lasts, how);

        self.went = Went {
            from: self.seconds,
            by: if self.loops {
                by
            } else {
                seconds - self.seconds
            },
        };
        self.seconds = seconds;

        has_ended
    }

    fn fades_on(&mut self, seconds: f32) {
        self.share = self.share_after(seconds);
    }

    fn share_after(&self, seconds: f32) -> f32 {
        if self.fades_over > 0.0 {
            (self.share + seconds / self.fades_over).clamp(0.0, 1.0)
        } else {
            self.share
        }
    }

    fn has_come_round(&self) -> bool {
        let to = self.went.from + self.went.by;

        self.loops
            && self.lasts > 0.0
            && ((self.went.by > 0.0 && to >= self.lasts) || (self.went.by < 0.0 && to <= 0.0))
    }

    fn rests_at_its_end(&self) -> bool {
        !self.loops
            && ((self.pace > 0.0 && self.seconds >= self.lasts)
                || (self.pace < 0.0 && self.seconds <= 0.0))
    }

    fn stands_at_its_beginning(&mut self) {
        self.went = Went {
            from: self.seconds,
            by: 0.0,
        };
    }

    fn cut_short_by(&self, passed: f32, left: f32) -> Self {
        if self.matched.is_some() {
            return self.clone();
        }

        let by = self.pace * (passed - left);
        let by = if self.loops {
            by
        } else {
            by.clamp(-self.went.from, self.lasts - self.went.from)
        };

        let mut cut = self.clone();

        cut.went.by = if self.went.by == 0.0 { 0.0 } else { by };

        let to = cut.went.from + cut.went.by;
        let is_at_its_end = (to - self.lasts).abs() < SECONDS_THAT_ARE_ROUNDING;

        cut.seconds = if is_at_its_end {
            self.lasts
        } else {
            gone_on(
                cut.went.from,
                cut.went.by,
                self.lasts,
                (self.loops, self.pace < 0.0),
            )
            .0
        };
        cut
    }

    fn left_over(&self, passed: f32) -> f32 {
        let to = self.went.from + self.went.by;
        let past = if self.loops {
            if self.pace < 0.0 {
                -to
            } else {
                to - self.lasts
            }
        } else {
            self.pace * passed - self.went.by
        };

        if self.pace == 0.0 {
            0.0
        } else {
            (past.abs() / self.pace.abs()).clamp(0.0, passed)
        }
    }

    fn passage(&self, rig: &Rig, has_just_begun: bool, over: f32) -> Option<Passage> {
        let at = self.foremost()?;
        let clip = &rig.clips[self.spread[at].0];
        let from = self.along(rig, at, self.went.from);

        let by = way_between(from, self.along(rig, at, self.went.from + self.went.by));

        Some(Passage {
            clip: clip.name.clone(),
            from: self.in_a_clip(rig, at, self.went.from),
            by,
            lasts: clip.seconds,
            loops: self.loops,
            has_just_begun,
            over,
            left: 0.0,
        })
    }
}

impl Posture {
    pub(crate) fn of(file: &str, rig: &Arc<Rig>) -> Self {
        Self {
            file: file.to_owned(),
            rig: Arc::clone(rig),
            moves: Arc::clone(rig),
            dials: rig.dials_at_rest(),
            worn: rig.worn_at_rest(),
            ..Self::default()
        }
    }

    pub fn is_of(&self, file: &str, rig: &Arc<Rig>) -> bool {
        self.file == file && Arc::ptr_eq(&self.rig, rig)
    }

    pub(super) fn plays_clips_of(&mut self, moves: &Arc<Rig>) {
        if Arc::ptr_eq(&self.moves, moves) {
            return;
        }

        let are_numbered_alike = self.moves.clips.len() == moves.clips.len()
            && self
                .moves
                .clips
                .iter()
                .zip(&moves.clips)
                .all(|(was, is)| was.name == is.name);

        if !are_numbered_alike {
            self.layers.clear();
        }

        self.moves = Arc::clone(moves);
        self.kept.clear();
    }

    pub(super) fn plays_its_own_clips(&mut self) {
        let own = Arc::clone(&self.rig);

        self.plays_clips_of(&own);
    }

    pub(crate) fn rig(&self) -> &Arc<Rig> {
        &self.rig
    }

    pub(crate) fn stood(&self) -> &[Affine3A] {
        self.swung.as_deref().unwrap_or(&self.stands)
    }

    pub(crate) fn settled(&self) -> &[Affine3A] {
        &self.stands
    }

    pub(super) fn swings(&mut self, swung: Option<Vec<Affine3A>>) -> bool {
        if self.swung == swung {
            return false;
        }

        self.swung = swung;
        self.within.take();
        self.poses = self.poses_of(self.stood());
        true
    }

    fn poses_of(&self, stands: &[Affine3A]) -> Vec<Pose> {
        if !self.rig.pieces.is_empty() {
            return Vec::new();
        }

        (0..self.rig.skins.len())
            .map(|skin| Pose::of(self.rig.bends(skin, stands)))
            .collect()
    }

    fn is_posed_unless_it_swings(&mut self) {
        if self.swung.is_none() {
            self.within.take();
            self.poses = self.poses_of(&self.stands);
        }
    }

    pub(crate) fn joints_within(&self) -> Within {
        *self.within.get_or_init(|| Within::of(self.stood()))
    }

    pub(crate) fn widest_limb(&self) -> Option<f32> {
        self.widest_limb.get().copied()
    }

    pub(crate) fn keeps_its_widest_limb(&self, reaches: f32) {
        let _ = self.widest_limb.set(reaches);
    }

    pub(crate) fn forgets_its_widest_limb(&mut self) {
        self.widest_limb.take();
    }

    pub(crate) fn is_limp(&self) -> bool {
        matches!(self.lying, Lying::Limp(_))
    }

    pub(crate) fn lies_as(&mut self, stands: Vec<Affine3A>) {
        self.lying = Lying::Limp(stands);
    }

    pub(crate) fn rises_over(&mut self, over: f32) {
        let from = match mem::take(&mut self.lying) {
            Lying::Limp(from) | Lying::Rising(Rising { from, .. }) => from,
            Lying::Standing => self.stands.clone(),
        };

        self.lying = if over > 0.0 {
            Lying::Rising(Rising {
                from,
                seconds: 0.0,
                over,
            })
        } else {
            Lying::Standing
        };
        self.stands.clear();
    }

    pub(super) fn rises_on(&mut self, passed: f32) {
        let was_rising = matches!(self.lying, Lying::Rising(_));

        self.lying.goes_on(passed);

        if was_rising && self.lying == Lying::Standing {
            self.stands.clear();
        }
    }

    pub(super) const fn moves(&self) -> &Arc<Rig> {
        &self.moves
    }

    pub(super) fn own(&self) -> (&str, &Arc<Rig>) {
        (&self.file, &self.rig)
    }

    pub(super) fn clips_of_a_graph(&self) -> Vec<&str> {
        self.layers
            .iter()
            .filter(|layer| !layer.state.is_empty())
            .flat_map(|layer| &layer.spread)
            .map(|(clip, _)| self.moves.clips[*clip].name.as_str())
            .collect()
    }

    pub fn state(&self) -> Option<&str> {
        self.layers
            .last()
            .map(|top| top.state.as_str())
            .filter(|state| !state.is_empty())
    }

    pub fn is_eased(&self) -> bool {
        self.inertia.is_some()
    }

    pub const fn point(&self) -> Option<[f32; 2]> {
        self.point
    }

    pub fn switching(&self) -> Option<(&Way, f32)> {
        let way = self.switch.as_ref()?;
        let share = if way.over > 0.0 {
            self.since_taken_up / way.over
        } else {
            1.0
        };

        (share < 1.0).then_some((way, share))
    }

    pub fn midway(&self, fading_over: f32) -> Option<Midway> {
        let rising = match &self.lying {
            Lying::Rising(rising) => Some(rising.clone()),
            Lying::Standing | Lying::Limp(_) => None,
        };
        let is_one_under_way = self.layers.last().is_some_and(|top| {
            self.inertia.is_some()
                || self.layers.len() > 1
                || top.share < 1.0
                || self.switching().is_some()
                || self.since_taken_up < fading_over
        });

        let is_under_way = is_one_under_way || rising.is_some();

        is_under_way.then(|| Midway {
            played: self
                .layers
                .iter()
                .map(|layer| Played {
                    chosen: self.clip_chosen(layer).map(str::to_owned),
                    ..layer.played()
                })
                .collect(),
            since: self.since_taken_up,
            inertia: self.inertia.clone(),
            switch: self.switch.clone(),
            rising,
        })
    }

    pub(super) fn resumes(&mut self, mut midway: Midway) {
        if let Some(rising) = midway
            .rising
            .take()
            .filter(|rising| rising.from.len() == self.rig.joints.len())
        {
            self.lying = Lying::Rising(rising);
            self.stands.clear();
        }

        self.resumed = (!midway.played.is_empty()).then_some(midway);
    }

    fn picks_up(&mut self, midway: Midway, motion: &Motion, below: &Below<'_>) {
        let steering = Steering {
            below,
            along: motion.along,
            across: motion.across,
        };

        let layers: Vec<Layer> = midway
            .played
            .into_iter()
            .take(MOST_BLENDED)
            .map(|played| {
                let path = below.path(&played.clip, &played.state);
                let is_plain = played.state.is_empty();

                let wanted = Wanted {
                    clip: &played.clip,
                    state: if is_plain {
                        String::new()
                    } else {
                        written(&path)
                    },
                    plays: if is_plain {
                        &played.clip
                    } else {
                        path.last().map_or("", |leaf| &leaf.plays)
                    },
                    pace: played.pace,
                    loops: played.loops,
                    at: played.point,
                };

                let chosen = played
                    .chosen
                    .as_deref()
                    .and_then(|clip| self.chosen_at(wanted.plays, clip, played.seconds));

                let mut layer = match chosen {
                    Some(chosen) => self.layer_of(wanted, &chosen),
                    None => self.layer_for(wanted, played.seconds, &steering, below),
                };

                layer.share = played.share;
                layer.fades_over = played.fades_over;
                layer
            })
            .collect();

        if layers.is_empty() {
            return;
        }

        let joints = self.moves.joints.len();

        self.layers = layers;
        self.since_taken_up = midway.since;
        self.inertia = midway
            .inertia
            .filter(|inertia| inertia.eases() == joints)
            .map(|inertia| inertia.of_a_model_with(self.moves.morphs.len()));
        self.nudges = self
            .inertia
            .as_ref()
            .map_or_else(Nudges::default, Inertia::nudges);

        let since = self.inertia.as_ref().map_or(0.0, Inertia::since);

        if let Some(matched) = self.layers.last_mut().and_then(|top| top.matched.as_mut()) {
            matched.since = since;
        }

        self.switch = midway.switch;
        self.left_at = motion.seconds;
        self.left_in.clone_from(&motion.state);
    }

    pub fn shares(&self) -> Vec<(&str, f32)> {
        self.playing()
            .into_iter()
            .map(|playing| (self.moves.clips[playing.clip].name.as_str(), playing.share))
            .collect()
    }

    fn kept(&mut self, samples: Vec<(usize, [f32; 2])>, is_flat: bool, below: &Below<'_>) -> usize {
        let marked = marked_by(below);

        if let Some(at) = self.kept.iter().position(|kept| {
            kept.samples == samples && kept.is_flat == is_flat && kept.marked == marked
        }) {
            return at;
        }

        let places: Vec<[f32; 2]> = samples.iter().map(|(_, at)| *at).collect();
        let clips: Vec<(f32, Vec<(&str, f32)>)> = samples
            .iter()
            .map(|(clip, _)| {
                let clip = &self.moves.clips[*clip];

                (clip.seconds, marks_of(below, &clip.name))
            })
            .collect();

        let kept = Kept {
            laid: Laid::of(&places, is_flat),
            steps: steps_of(&clips),
            samples,
            is_flat,
            marked,
        };

        if self.kept.len() >= MOST_KEPT {
            self.kept.remove(0);
        }

        self.kept.push(kept);
        self.kept.len() - 1
    }

    fn spread(
        &mut self,
        plays: &str,
        (loops, at): (bool, Option<[f32; 2]>),
        steering: &Steering<'_>,
        below: &Below<'_>,
    ) -> (Vec<(usize, f32)>, Option<Synced>) {
        let samples: Vec<(usize, [f32; 2])> = below
            .gaits_of(plays)
            .filter_map(|gait| Some((self.moves.clip_named(&gait.clip)?, [gait.x, gait.y])))
            .collect();

        if samples.is_empty() {
            let alone = self.moves.clip_named(plays).map(|clip| (clip, 1.0));

            self.point = None;

            return (alone.into_iter().collect(), None);
        }

        let space = below.space(plays);
        let is_flat = space.is_some_and(|space| space.y.is_empty());
        let point = at.unwrap_or_else(|| {
            [
                steering.number(space.map_or(ALONG, |space| &space.x)),
                steering.number(space.map_or(ACROSS, |space| &space.y)),
            ]
        });

        let at = self.kept(samples, is_flat, below);
        let kept = &self.kept[at];

        self.point = Some(point);

        let shares = kept.laid.shares(point);
        let spread = shares
            .iter()
            .map(|(sample, share)| (kept.samples[*sample].0, *share))
            .collect();
        let synced = kept
            .steps
            .as_ref()
            .filter(|_| loops)
            .and_then(|steps| Synced::of(steps, &shares, 0));

        (spread, synced)
    }

    fn layer_for(
        &mut self,
        wanted: Wanted<'_>,
        seconds: f32,
        steering: &Steering<'_>,
        below: &Below<'_>,
    ) -> Layer {
        let (spread, synced) =
            self.spread(wanted.plays, (wanted.loops, wanted.at), steering, below);

        let lasts = synced.as_ref().map_or_else(
            || {
                spread
                    .iter()
                    .map(|(clip, share)| self.moves.clips[*clip].seconds * share)
                    .sum()
            },
            Synced::lasts,
        );

        if !wanted.plays.is_empty() && spread.is_empty() {
            let there_are: Vec<&str> = self
                .moves
                .clips
                .iter()
                .map(|clip| clip.name.as_str())
                .collect();

            tracing::warn!(clip = wanted.plays, ?there_are, "a model has no such clip");
        }

        Layer {
            clip: wanted.clip.to_owned(),
            state: wanted.state,
            spread,
            synced,
            lasts,
            seconds,
            pace: wanted.pace,
            loops: wanted.loops,
            share: 1.0,
            fades_over: 0.0,
            point: self.point,
            went: Went::default(),
            matched: None,
        }
    }

    fn takes_up(&mut self, motion: &mut Motion, mut layer: Layer) {
        let begins_anew =
            !self.layers.is_empty() && motion.seconds.total_cmp(&self.left_at).is_eq();

        if begins_anew {
            motion.seconds = if motion.pace < 0.0 { layer.lasts } else { 0.0 };
            layer.seconds = motion.seconds;
        }

        let is_sudden = self.layers.is_empty() || motion.blends_over <= 0.0;

        layer.share = if is_sudden { 1.0 } else { 0.0 };
        self.since_taken_up = 0.0;
        self.layers.push(layer);

        let past_the_most = self.layers.len().saturating_sub(MOST_BLENDED);

        self.layers.drain(..past_the_most);
    }

    fn advances(&mut self, passed: f32, plays: bool) -> bool {
        let under = self.layers.len().saturating_sub(1);

        for layer in &mut self.layers[..under] {
            layer.goes(passed);
        }

        if let Some(inertia) = &mut self.inertia {
            inertia.goes_on(passed);
        }

        self.since_taken_up += passed;

        match self.layers.last_mut() {
            Some(top) if plays && !top.spread.is_empty() => top.goes(passed),

            Some(top) => {
                top.went = Went {
                    from: top.seconds,
                    by: 0.0,
                };

                false
            }

            None => false,
        }
    }

    fn fades_in(&mut self, passed: f32, of_the_top: f32) {
        let under = self.layers.len().saturating_sub(1);

        if let Some(carried) = &self.carries
            && is_fading(&self.layers)
        {
            self.faded = Some(self.went_fading(&self.layers, carried, passed, of_the_top));
        }

        let Some(top) = self.layers.last_mut() else {
            return;
        };

        if top.fades_over > 0.0 {
            top.fades_on(of_the_top);
        } else {
            top.share = 1.0;
        }

        for layer in &mut self.layers[..under] {
            layer.fades_on(passed);
        }

        let hides_all_below = self.layers.iter().rposition(|layer| layer.share >= 1.0);

        self.layers.drain(..hides_all_below.unwrap_or(0));
    }

    fn goes_on_plainly(&mut self, motion: &mut Motion, passed: f32, below: &Below<'_>) {
        if self.layers.last().is_some_and(|top| top.matched.is_some()) {
            motion.state.clear();
        }

        let steering = Steering {
            below,
            along: motion.along,
            across: motion.across,
        };
        let wanted = Wanted {
            clip: &motion.clip,
            state: String::new(),
            plays: &motion.clip,
            pace: motion.pace,
            loops: motion.loops,
            at: None,
        };

        let mut layer = self.layer_for(wanted, motion.seconds, &steering, below);

        self.switch = None;

        let has_just_begun = self
            .layers
            .last()
            .is_none_or(|last| !last.is(&motion.clip, ""));

        layer.fades_over = motion.blends_over;

        if has_just_begun {
            self.takes_up(motion, layer);
        } else if let Some(top) = self.layers.last_mut() {
            let goes_on_untouched = motion.seconds.total_cmp(&self.left_at).is_eq();

            if goes_on_untouched {
                layer.seconds = layer.where_it_was(top, motion.seconds);
            }

            layer.share = top.share;
            *top = layer;
        }

        let plays = motion.plays && self.layers.last().is_some_and(|top| !top.spread.is_empty());
        let has_ended = self.advances(passed, plays);

        self.passages.clear();

        let Some(top) = self.layers.last() else {
            return;
        };

        if plays {
            self.passages
                .extend(top.passage(&self.moves, has_just_begun, passed));
            motion.plays = !has_ended;

            if has_ended && !motion.next.is_empty() {
                motion.clip = mem::take(&mut motion.next);
                motion.loops = true;
                motion.plays = true;
            }
        }

        motion.seconds = top.seconds;

        let settles_within = self.settles_within(below);

        if let Some(top) = self.layers.last_mut() {
            top.fades_over = motion.blends_over.min(settles_within);
        }

        self.fades_in(passed, passed);
        self.left_at = motion.seconds;
    }

    fn seconds_to_a_landing(&self, layer: &Layer, below: &Below<'_>) -> f32 {
        let [(clip, _)] = layer.spread[..] else {
            return f32::INFINITY;
        };

        if layer.pace <= 0.0 {
            return f32::INFINITY;
        }

        let clip = &self.moves.clips[clip];

        below
            .landings
            .iter()
            .filter(|landing| !landing.joint.is_empty() && landing.is_of(&clip.name))
            .map(|landing| landing.stretch(clip, &below.marks).1 - layer.seconds)
            .filter(|left| *left >= 0.0)
            .min_by(f32::total_cmp)
            .map_or(f32::INFINITY, |left| left / layer.pace)
    }

    fn settles_within(&self, below: &Below<'_>) -> f32 {
        self.layers.last().map_or(f32::INFINITY, |top| {
            self.since_taken_up + self.seconds_to_a_landing(top, below)
        })
    }

    fn is_playing(&self, clip: usize) -> bool {
        self.layers
            .iter()
            .any(|layer| layer.spread.iter().any(|(played, _)| *played == clip))
    }

    fn what_climbs(&self, motion: &Motion, below: &Below<'_>, is_taken_up: bool) -> Vec<usize> {
        let begins = is_taken_up || motion.seconds == 0.0;

        let went_on = self
            .carries
            .iter()
            .flat_map(|carried| carried.climbs.iter().copied())
            .filter(|clip| self.is_playing(*clip));
        let asked = below
            .landings
            .iter()
            .filter(|landing| landing.climbs)
            .filter_map(|landing| {
                self.moves.clip_named(if landing.clip.is_empty() {
                    &motion.clip
                } else {
                    &landing.clip
                })
            })
            .filter(|clip| begins || !self.is_playing(*clip));

        let climbs: BTreeSet<usize> = went_on.chain(asked).collect();

        climbs.into_iter().collect()
    }

    pub(super) const fn is_yet_to_follow(&self) -> bool {
        self.followed_at.is_none()
    }

    pub(super) const fn is_followed_at(&mut self, shown_at: f64) {
        self.followed_at = Some(shown_at);
    }

    pub(super) fn carried_through(
        &self,
        motion: &Motion,
        clip: usize,
        climbs: bool,
    ) -> Option<Carried> {
        let climbs = if self.is_playing(clip) {
            self.carries
                .as_ref()
                .is_some_and(|carried| carried.climbs.contains(&clip))
        } else {
            climbs
        };
        let joint = joint_said(&self.rig, &motion.carries)?;

        Some(Carried::from_its_start(joint).climbing(climbs.then_some(clip).into_iter().collect()))
    }

    pub(super) fn timed_at(&self, motion: &Motion, shown_at: f64) -> Option<Timed> {
        let steps_of = |seconds: f64, pace: f64, since: f64| {
            seconds + pace * (shown_at - since) * STEP.as_secs_f64()
        };
        let pace = |pace: f32| if motion.plays { f64::from(pace) } else { 0.0 };

        let top = self.layers.last()?;

        if top.clip != motion.clip {
            return None;
        }

        let [(clip, _)] = top.spread[..] else {
            return None;
        };

        if top.matched.is_some() {
            return None;
        }

        let is_plain = top.state.is_empty();
        let paced = pace(if is_plain { motion.pace } else { top.pace });

        Some(Timed {
            clip,
            seconds: steps_of(f64::from(motion.seconds), paced, self.followed_at?),
            pace: paced,
            loops: if is_plain { motion.loops } else { top.loops },
        })
    }

    fn wanted<'a>(clip: &'a str, path: &[&'a State], pace: f32) -> Wanted<'a> {
        let leaf = path.last();

        Wanted {
            clip,
            state: written(path),
            plays: leaf.map_or(clip, |leaf| &leaf.plays),
            pace: pace * leaf.map_or(1.0, |leaf| leaf.pace),
            loops: leaf.is_none_or(|leaf| leaf.loops),
            at: None,
        }
    }

    fn at_its_start(layer: &mut Layer) {
        layer.seconds = if layer.pace < 0.0 { layer.lasts } else { 0.0 };
    }

    fn in_step_with_the_top(&self, layer: &mut Layer, below: &Below<'_>) {
        let Some(top) = self.layers.last() else {
            return;
        };
        let (Some(was), Some(is)) = (top.foremost(), layer.foremost()) else {
            return;
        };

        let [was_clip, is_clip] = [
            &self.moves.clips[top.spread[was].0],
            &self.moves.clips[layer.spread[is].0],
        ];
        let seconds = top.in_a_clip(&self.moves, was, top.seconds);

        let steps = steps_of(&[
            (was_clip.seconds, marks_of(below, &was_clip.name)),
            (is_clip.seconds, marks_of(below, &is_clip.name)),
        ]);
        let there = match steps {
            Some(steps) => in_step(&steps, (0, seconds), 1),
            None if was_clip.seconds > 0.0 => seconds / was_clip.seconds * is_clip.seconds,
            None => 0.0,
        };

        layer.seconds = layer.seconds_for(&self.moves, is, there);
    }

    fn pose_of(&self, layers: &[Layer], nudges: &Nudges) -> Posed {
        let playing = playing_of(&self.moves, layers);

        let mut posed = Posed {
            joints: self.moves.posed(&playing, self.carries.as_ref()),
            weights: self.moves.weights_under(&playing, &[]),
        };

        posed.nudged(nudges);
        posed
    }

    fn eases_into(&mut self, mut layer: Layer, easing: Easing, switched: Switched, then: f32) {
        match easing {
            Easing::Fades(over) => {
                layer.share = 0.0;
                layer.fades_over = over;
                self.layers.push(layer);

                let past_the_most = self.layers.len().saturating_sub(MOST_BLENDED);

                self.layers.drain(..past_the_most);
            }

            Easing::Sudden | Easing::Inertia(_) => {
                let target = self.pose_of(std::slice::from_ref(&layer), &Nudges::default());

                self.inertia = match easing {
                    Easing::Inertia(over) => {
                        let (was, then_was, apart) = self.where_it_was(switched);

                        Inertia::between(&was, &then_was, &target, apart, over)
                    }

                    _ => None,
                };

                if let Some(carried) = &self.carries {
                    let went = match switched {
                        Switched::Before { .. } => Gone::default(),
                        Switched::After { .. } => self.went_of(&self.layers, carried),

                        Switched::AsItEnds => self
                            .faded
                            .unwrap_or_else(|| self.went_of(&self.layers, carried)),

                        Switched::Within { passed, left } => {
                            let cut = self.layers_cut_short(passed, left);

                            if is_fading(&cut) {
                                self.went_fading(
                                    &cut,
                                    carried,
                                    passed - left,
                                    self.lasted_of_the_top(passed, left),
                                )
                            } else {
                                self.went_of(&cut, carried)
                            }
                        }
                    };

                    self.faded = None;

                    self.stashed = self.stashed.then(went);
                }

                layer.share = 1.0;
                self.layers = vec![layer];
            }
        }

        self.since_taken_up = 0.0;

        if then > 0.0 {
            if let Some(top) = self.layers.last_mut() {
                top.goes(then);
            }

            if let Some(inertia) = &mut self.inertia {
                inertia.goes_on(then);
            }

            self.since_taken_up = then;
        }
    }

    fn layers_cut_short(&self, passed: f32, left: f32) -> Vec<Layer> {
        self.layers
            .iter()
            .map(|layer| layer.cut_short_by(passed, left))
            .collect()
    }

    fn lasted_of_the_top(&self, passed: f32, left: f32) -> f32 {
        (self.since_taken_up - left).clamp(0.0, passed - left)
    }

    fn layers_faded_till(&self, passed: f32, left: f32) -> Vec<Layer> {
        let mut cut = self.layers_cut_short(passed, left);

        if let Some((top, under)) = cut.split_last_mut() {
            top.fades_on(self.lasted_of_the_top(passed, left));

            for layer in under {
                layer.fades_on(passed - left);
            }
        }

        cut
    }

    fn where_it_was(&self, switched: Switched) -> (Posed, Posed, f32) {
        let nudges_before = |by: f32| {
            self.inertia
                .clone()
                .map_or_else(Nudges::default, |mut inertia| {
                    inertia.stands_at((inertia.since() - by).max(0.0));
                    inertia.nudges()
                })
        };
        let nudges_after = |by: f32| {
            self.inertia
                .clone()
                .map_or_else(Nudges::default, |mut inertia| {
                    inertia.goes_on(by);
                    inertia.nudges()
                })
        };

        match switched {
            Switched::Before { passed } => {
                let mut going_on = self.layers.clone();

                for layer in &mut going_on {
                    layer.goes(passed);
                    layer.fades_on(passed);
                }

                (
                    self.pose_of(&self.layers, &self.nudges),
                    self.pose_of(&going_on, &nudges_after(passed)),
                    -passed,
                )
            }

            Switched::After { passed } => {
                let mut before = self.layers.clone();

                for layer in &mut before {
                    layer.seconds = layer.went.from;
                }

                (
                    self.pose_of(&self.layers, &nudges_after(0.0)),
                    self.pose_of(&before, &self.nudges),
                    passed,
                )
            }

            Switched::Within { passed, left } => {
                self.a_step_before(self.layers_faded_till(passed, left), &nudges_before, left)
            }

            Switched::AsItEnds => self.a_step_before(self.layers.clone(), &nudges_before, 0.0),
        }
    }

    fn a_step_before(
        &self,
        then: Vec<Layer>,
        nudges_before: &impl Fn(f32) -> Nudges,
        left: f32,
    ) -> (Posed, Posed, f32) {
        let a_step = STEP.as_secs_f32();
        let mut before = then.clone();

        for layer in &mut before {
            layer.goes(-a_step);
            layer.fades_on(-a_step);
        }

        (
            self.pose_of(&then, &nudges_before(left)),
            self.pose_of(&before, &nudges_before(left + a_step)),
            a_step,
        )
    }

    fn goes_on_by_a_graph(
        &mut self,
        motion: &mut Motion,
        passed: f32,
        looks: Looks,
        below: &Below<'_>,
        choice: &Choice<'_>,
    ) -> Vec<Entity> {
        let graph = motion.clip.clone();
        let state_written = motion.state.clone();
        let steering = Steering {
            below,
            along: motion.along,
            across: motion.across,
        };
        let mut heeded = mem::take(&mut self.heeded);
        let mut fired = Vec::new();

        let mut path = below.path(&graph, &state_written);
        let mut easing = None;
        let mut in_step = false;
        let mut switched_by = None;
        let a_step = STEP.as_secs_f32();

        let open = below.way_out(&graph, &path, &steering, Moment::Begun, &mut heeded);
        let is_one_overlooked = looks == Looks::AtWhatEndsAlone && open.is_some();

        if let Some(taken) = open.filter(|_| looks == Looks::AsItBegins) {
            path = taken.path;
            easing = Some(Easing::of(taken.way));
            in_step = taken.way.in_step;
            switched_by = Some(taken.way.clone());
            fired.extend(taken.fired);
        }

        let state = written(&path);
        let is_on_top = self.layers.last().is_some_and(|top| top.is(&graph, &state));
        let clip_written = clip_after(&state_written, &state);
        let is_sent_to = clip_written.filter(|_| state_written != self.left_in);

        if is_on_top {
            let wanted = Self::wanted(&graph, &path, motion.pace);

            self.goes_on_as(wanted, &steering, below);

            if let Some(clip) = is_sent_to {
                self.is_sent_to(clip, motion);
            }
        } else {
            let is_where_it_was = !state.is_empty() && state_written == state;
            let came_back = self.layers.is_empty() && (is_where_it_was || clip_written.is_some());
            let is_untouched = motion.seconds.total_cmp(&self.left_at).is_eq();
            let wanted = Self::wanted(&graph, &path, motion.pace);

            let named = clip_written
                .filter(|_| came_back || is_sent_to.is_some())
                .map(|clip| {
                    let begins = is_untouched && !came_back;

                    (clip, if begins { 0.0 } else { motion.seconds })
                });
            let mut layer = self.taken_up(wanted, named, motion.seconds, a_step, &steering, choice);

            if !came_back && layer.matched.is_none() {
                Self::at_its_start(&mut layer);
            }

            if in_step && layer.matched.is_none() {
                self.in_step_with_the_top(&mut layer, below);
            }

            let easing = easing.unwrap_or(if self.layers.is_empty() {
                Easing::Sudden
            } else {
                Easing::Inertia(motion.blends_over)
            });

            let easing = easing.settled_within(self.seconds_to_a_landing(&layer, below));

            self.switch = switched_by;
            self.eases_into(layer, easing, Switched::Before { passed: a_step }, 0.0);
            self.has_just_gone_over = true;
        }

        let plays = motion.plays;
        let is_matched = self.is_matched();
        let rested = is_on_top && self.layers.last().is_some_and(Layer::rests_at_its_end);

        let has_ended = if is_matched {
            self.goes_on_by_choice(motion, choice, passed, !is_on_top);

            false
        } else {
            let has_ended = self.advances(passed, plays);
            let passage = self
                .layers
                .last()
                .filter(|_| plays)
                .and_then(|top| top.passage(&self.moves, !is_on_top, passed));

            self.passages.clear();
            self.passages.extend(passage);

            has_ended
        };

        let come_by: Vec<(&str, f32)> = self
            .passages
            .iter()
            .flat_map(|passage| {
                below
                    .marks
                    .iter()
                    .filter(|mark| {
                        (mark.clip.is_empty() || mark.clip == passage.clip)
                            && passage.comes_by(mark.seconds)
                    })
                    .map(|mark| (mark.tells.as_str(), passage.past(mark.seconds)))
            })
            .collect();
        let names: Vec<&str> = come_by.iter().map(|(name, _)| *name).collect();
        let ended = !is_matched
            && self.layers.last().is_some_and(|top| {
                let rests = has_ended || top.rests_at_its_end();

                top.has_come_round() || (rests && (!rested || looks == Looks::AsItBegins))
            });

        let moved = Moment::Moved {
            ended,
            come_by: &names,
        };

        if let Some(taken) = below.way_out(&graph, &path, &steering, moved, &mut heeded) {
            let left = self.left_over_after(taken.way, has_ended, &come_by, passed);

            fired.extend(&taken.fired);
            self.goes_over(
                &taken,
                motion,
                Switched::Within { passed, left },
                &steering,
                choice,
            );
            path = taken.path;
        }

        self.fades_in(passed, passed.min(self.since_taken_up));

        if looks == Looks::AsAStepEnds {
            let is_at_its_end = Moment::Moved {
                ended: !self.is_matched()
                    && self.layers.last().is_some_and(Layer::rests_at_its_end),
                come_by: &[],
            };
            let open = [Moment::Begun, is_at_its_end]
                .into_iter()
                .find_map(|moment| below.way_out(&graph, &path, &steering, moment, &mut heeded));

            self.has_just_gone_over = open.is_some();

            if let Some(taken) = open {
                fired.extend(&taken.fired);
                self.goes_over(&taken, motion, Switched::AsItEnds, &steering, choice);
                path = taken.path;
            }
        }

        let state = written(&path);

        self.knows_what_it_awaits(
            &graph,
            (&path, &state),
            below,
            &mut heeded,
            is_one_overlooked,
        );
        self.heeded = heeded;

        let state = self
            .layers
            .last()
            .and_then(|top| self.clip_chosen(top))
            .map_or_else(
                || state.clone(),
                |clip| {
                    if state.is_empty() {
                        clip.to_owned()
                    } else {
                        format!("{state}{WITHIN}{clip}")
                    }
                },
            );

        if let Some(top) = self.layers.last() {
            motion.seconds = top.seconds;
        }

        motion.state.clone_from(&state);
        self.left_in = state;
        self.left_at = motion.seconds;

        fired
    }

    fn goes_over(
        &mut self,
        taken: &Taken<'_>,
        motion: &Motion,
        switched: Switched,
        steering: &Steering<'_>,
        choice: &Choice<'_>,
    ) {
        let wanted = Self::wanted(&motion.clip, &taken.path, motion.pace);
        let a_step = STEP.as_secs_f32();

        let mut layer = self.taken_up(wanted, None, 0.0, a_step, steering, choice);

        let is_matched = layer.matched.is_some();

        if !is_matched {
            Self::at_its_start(&mut layer);

            if taken.way.in_step {
                self.in_step_with_the_top(&mut layer, choice.below);
            }
        }

        let left = match switched {
            Switched::Within { left, .. } if !is_matched => left,
            _ => 0.0,
        };
        let easing =
            Easing::of(taken.way).settled_within(self.seconds_to_a_landing(&layer, choice.below));

        layer.stands_at_its_beginning();
        self.switch = Some(taken.way.clone());
        self.eases_into(
            layer,
            easing,
            switched,
            if motion.plays { left } else { 0.0 },
        );
        self.has_just_gone_over = true;

        let begun = self
            .layers
            .last()
            .filter(|top| motion.plays && top.matched.is_none())
            .and_then(|top| top.passage(&self.moves, true, left));

        self.passages.extend(begun);
    }

    fn left_over_after(
        &self,
        way: &Way,
        has_ended: bool,
        come_by: &[(&str, f32)],
        passed: f32,
    ) -> f32 {
        let Some(top) = self.layers.last() else {
            return 0.0;
        };

        if !way.marked.is_empty() {
            let mark = come_by.iter().find(|(name, _)| *name == way.marked);

            return mark.map_or(0.0, |(_, left_over)| *left_over);
        }

        if has_ended || top.has_come_round() {
            top.left_over(passed)
        } else {
            passed
        }
    }

    fn holds_still(&mut self, motion: &Motion, at: Option<(Option<&str>, f32)>, below: &Below<'_>) {
        let steering = Steering {
            below,
            along: motion.along,
            across: motion.across,
        };
        let seconds = at.map_or(motion.seconds, |(_, seconds)| seconds);

        let held = if let Some((Some(clip), seconds)) = at {
            let wanted = Wanted {
                clip,
                state: String::new(),
                plays: clip,
                pace: motion.pace,
                loops: motion.loops,
                at: None,
            };

            self.held_at(wanted, None, seconds, &steering, below)
        } else if below.is_a_graph(&motion.clip) {
            let path = below.path(&motion.clip, &motion.state);
            let clip = clip_after(&motion.state, &written(&path));

            self.held_at(
                Self::wanted(&motion.clip, &path, motion.pace),
                clip,
                seconds,
                &steering,
                below,
            )
        } else {
            let wanted = Wanted {
                clip: &motion.clip,
                state: String::new(),
                plays: &motion.clip,
                pace: motion.pace,
                loops: motion.loops,
                at: None,
            };

            self.held_at(wanted, Some(&motion.state), seconds, &steering, below)
        };

        self.passages.clear();
        self.inertia = None;
        self.switch = None;
        self.layers = vec![held];
        self.since_taken_up = at.map_or(0.0, |(_, seconds)| seconds);
        self.left_at = motion.seconds;
        self.left_in.clone_from(&motion.state);
    }

    pub(super) fn shows_alone(&mut self, clip: Option<&str>, seconds: f32) {
        let before = mem::take(&mut self.layers);
        let was_moved = self.carries.is_some() || !self.nudges.is_empty();

        self.plays_its_own_clips();
        self.passages.clear();
        self.stashed = Gone::default();
        self.carries = None;
        self.inertia = None;
        self.switch = None;
        self.nudges = Nudges::default();

        self.layers.extend(
            clip.and_then(|clip| self.moves.clip_named(clip))
                .map(|clip| Layer::of_one(&self.moves, clip, seconds)),
        );
        self.is_to_stand_anew(self.layers != before || was_moved);
    }

    pub(super) fn follows(
        &mut self,
        motion: Option<Mut<'_, Motion>>,
        passing: Passing<'_>,
        below: &Below<'_>,
        paced: Paced<'_>,
    ) -> Followed {
        let meanwhile = self.meanwhile.take();

        if meanwhile.is_none() {
            self.goes_on_from_a_frame();
        }

        let Some(mut motion) = motion else {
            let is_to_stand_anew = !self.layers.is_empty() || !self.nudges.is_empty();

            self.goes_on_from_a_frame();
            self.carries = None;
            self.inertia = None;
            self.nudges = Nudges::default();
            self.layers.clear();
            self.is_to_stand_anew(is_to_stand_anew);

            return Followed::default();
        };

        let passing = match (passing, &meanwhile) {
            (Passing::By(passed), Some(meanwhile)) if paced.shown_at.is_some() => {
                Passing::By(passed.saturating_sub(meanwhile.passed))
            }

            _ => passing,
        };
        let looks = self.looks_in_a_frame(&motion, passing, &paced, meanwhile.is_some());

        let (moved, followed, is_moved) = self.goes_through(&motion, passing, looks, below, paced);

        self.has_obeyed(&moved);
        motion.set_if_neq(moved);
        self.is_to_stand_anew(is_moved || meanwhile.is_some());

        match meanwhile {
            Some(meanwhile) => Followed {
                went: meanwhile.went.then(followed.went),
                ..followed
            },

            None => followed,
        }
    }

    fn has_obeyed(&mut self, motion: &Motion) {
        self.obeyed.seconds = motion.seconds;

        if self.obeyed != *motion {
            self.obeyed = motion.clone();
        }
    }

    fn goes_through(
        &mut self,
        motion: &Motion,
        passing: Passing<'_>,
        looks: Looks,
        below: &Below<'_>,
        paced: Paced<'_>,
    ) -> (Motion, Followed, bool) {
        let Passing::By(passed) = passing else {
            return self.goes_on(motion, passing, looks, below, paced);
        };
        let is_followed_by_another = is_to_be_followed(motion)
            && !below.is_a_graph(&motion.clip)
            && below.repertoire(&motion.clip).is_none();

        if !is_followed_by_another {
            return self.goes_on(motion, passing, looks, below, paced);
        }

        let mut whole = (motion.clone(), Followed::default(), false);
        let mut left = passed;

        if !self.is_playing_plainly(motion) {
            self.goes_on_by_a_part(&mut whole, (Duration::ZERO, left), looks, below, paced);
        }

        if let Some(until_its_end) = self.until_its_end(&whole.0).filter(|end| *end <= left) {
            left = left.saturating_sub(until_its_end);
            self.goes_on_by_a_part(&mut whole, (until_its_end, left), looks, below, paced);
        }

        self.goes_on_by_a_part(&mut whole, (left, Duration::ZERO), looks, below, paced);

        whole
    }

    fn goes_on_by_a_part(
        &mut self,
        (motion, followed, is_moved): &mut (Motion, Followed, bool),
        (passed, left): (Duration, Duration),
        looks: Looks,
        below: &Below<'_>,
        paced: Paced<'_>,
    ) {
        let part = paced.of_a_part(passed, left);
        let (moved, went_on, has_moved) =
            self.goes_on(motion, Passing::By(passed), looks, below, part);

        self.followed_at = self
            .followed_at
            .map(|followed_at| part.shown_at.unwrap_or(followed_at).max(followed_at));
        *motion = moved;
        *is_moved |= has_moved;
        followed.went = followed.went.then(went_on.went);
        followed.fired.extend(went_on.fired);
    }

    fn is_playing_plainly(&self, motion: &Motion) -> bool {
        self.layers.last().is_some_and(|top| {
            top.is(&motion.clip, "") && motion.seconds.total_cmp(&self.left_at).is_eq()
        })
    }

    pub(super) fn until_its_end(&self, motion: &Motion) -> Option<Duration> {
        let top = self
            .layers
            .last()
            .filter(|top| is_to_be_followed(motion) && top.is(&motion.clip, ""))?;
        let left = if motion.pace > 0.0 {
            top.lasts - motion.seconds
        } else {
            motion.seconds
        };

        Duration::try_from_secs_f32(left.max(0.0) / motion.pace.abs() * NO_SHORTER_WHEN_ROUNDED)
            .ok()
    }

    fn goes_on(
        &mut self,
        motion: &Motion,
        passing: Passing<'_>,
        looks: Looks,
        below: &Below<'_>,
        paced: Paced<'_>,
    ) -> (Motion, Followed, bool) {
        let before = self.layers.clone();
        let had_nudges = !self.nudges.is_empty();
        let inertia_before = self.inertia.clone().filter(|_| self.swung.is_some());
        let since_before = self.since_taken_up;
        let shown_at = paced.shown_at;
        let passages = if self.passages.is_empty() {
            Vec::new()
        } else {
            mem::take(&mut self.passages)
        };

        self.stashed = Gone::default();
        self.faded = None;

        let mut is_taken_up = self.layers.is_empty();

        if let Passing::By(_) = passing
            && let Some(midway) = self.resumed.take()
        {
            self.picks_up(midway, motion, below);
            is_taken_up = true;
        }

        let carries = Some(&motion.carries)
            .filter(|joint| !joint.is_empty())
            .and_then(|joint| self.rig.joint_named(joint));
        let moves_it = carries.is_some();
        let climbs = self.what_climbs(motion, below, is_taken_up);

        let carries = self
            .held_back(carries)
            .map(|carried| carried.climbing(climbs));
        let carried_before = mem::replace(&mut self.carries, carries);
        let mut moved = motion.clone();

        let fired = match passing {
            Passing::By(passed)
                if below.is_a_graph(&moved.clip) || below.repertoire(&moved.clip).is_some() =>
            {
                let choice = Choice {
                    below,
                    paced,
                    moves_it,
                };

                self.goes_on_by_a_graph(&mut moved, passed.as_secs_f32(), looks, below, &choice)
            }

            Passing::By(passed) => {
                self.goes_on_plainly(&mut moved, passed.as_secs_f32(), below);

                Vec::new()
            }

            Passing::Still { at } => {
                self.holds_still(&moved, at, below);

                Vec::new()
            }
        };

        if self.inertia.as_ref().is_some_and(Inertia::is_over) {
            self.inertia = None;
        }

        self.nudges = self
            .inertia
            .as_ref()
            .map_or_else(Nudges::default, Inertia::nudges);

        if !passages.is_empty() {
            self.passages.splice(..0, passages);
        }

        let is_moved = self.layers != before
            || carried_before != self.carries
            || had_nudges
            || !self.nudges.is_empty();

        if let (Passing::By(passed), Some(to)) = (passing, shown_at) {
            self.remembers_its_steps(
                before,
                inertia_before,
                since_before + passed.as_secs_f32(),
                to,
            );
        }

        let went_by_choice = self.went_by_choice.take();
        let went = match (passing, &self.carries) {
            (Passing::By(_), Some(carried)) if moves_it => {
                went_by_choice.unwrap_or_else(|| self.went(carried))
            }

            _ => Gone::default(),
        };

        (moved, Followed { went, fired }, is_moved)
    }

    fn is_to_stand_anew(&mut self, is_to: bool) {
        if is_to {
            self.stands.clear();
        }
    }

    pub(super) fn playing(&self) -> Vec<Playing> {
        playing_of(&self.moves, &self.layers)
    }

    pub(super) const fn nudges(&self) -> &Nudges {
        &self.nudges
    }

    pub(super) fn fades_by(&self, over: f32) -> f32 {
        if over <= 0.0 {
            return 1.0;
        }

        let Some(top) = self.layers.last() else {
            return 0.0;
        };

        let left = if top.loops || top.pace == 0.0 {
            f32::INFINITY
        } else if top.pace > 0.0 {
            (top.lasts - top.seconds) / top.pace
        } else {
            top.seconds / -top.pace
        };

        (self.since_taken_up / over)
            .min(left / over)
            .clamp(0.0, 1.0)
    }

    fn went_of(&self, layers: &[Layer], carried: &Carried) -> Gone {
        let gone =
            |clip: usize, seconds: f32| self.moves.gone(carried, clip, seconds).unwrap_or_default();

        let of_a_clip = |layer: &Layer, at: usize| {
            let clip = layer.spread[at].0;
            let lasts = self.moves.clips[clip].seconds;
            let from = layer.in_a_clip(&self.moves, at, layer.went.from);
            let to = from + layer.along(&self.moves, at, layer.went.from + layer.went.by)
                - layer.along(&self.moves, at, layer.went.from);

            let before = gone(clip, from).back();

            if layer.loops && lasts > 0.0 {
                let rounds = (to / lasts).floor();

                before
                    .then(
                        gone(clip, lasts)
                            .then(gone(clip, 0.0).back())
                            .rounds(rounds as i32),
                    )
                    .then(gone(clip, to - rounds * lasts))
            } else {
                before.then(gone(clip, to))
            }
        };

        shares_of(layers)
            .into_iter()
            .flat_map(|(layer, share)| {
                layer
                    .spread
                    .iter()
                    .enumerate()
                    .map(move |(at, (_, of_it))| (of_a_clip(layer, at), share * of_it))
            })
            .fold(Gone::default(), |whole, (gone, share)| Gone {
                along: whole.along + gone.along * share,
                turned: whole.turned + gone.turned * share,
            })
    }

    fn went_fading(
        &self,
        layers: &[Layer],
        carried: &Carried,
        passed: f32,
        of_the_top: f32,
    ) -> Gone {
        let began = |depth: usize| {
            if depth + 1 == layers.len() {
                passed - of_the_top
            } else {
                0.0
            }
        };
        let share_of_its_own = |depth: usize, moment: f32| {
            if depth == 0 {
                1.0
            } else {
                layers[depth].share_after((moment - began(depth)).max(0.0))
            }
        };
        let shared_at = |depth: usize, moment: f32| {
            (depth + 1..layers.len())
                .map(|above| 1.0 - share_of_its_own(above, moment))
                .product::<f32>()
                * share_of_its_own(depth, moment)
        };
        let is_full_at: Vec<f32> = layers
            .iter()
            .enumerate()
            .skip(1)
            .map(|(depth, layer)| began(depth) + (1.0 - layer.share) * layer.fades_over)
            .collect();
        let mut whole = Gone::default();

        for (depth, layer) in layers.iter().enumerate() {
            if layer.went.by == 0.0 || layer.pace == 0.0 {
                continue;
            }

            let from = began(depth);
            let lasts = (layer.went.by / layer.pace).abs().min(passed - from);

            let to = from + lasts;

            let mut piece = layer.clone();
            let mut kinks: Vec<f32> = is_full_at
                .iter()
                .map(|full| full.clamp(from, to))
                .chain([from, to])
                .collect();

            kinks.sort_by(f32::total_cmp);

            for between in kinks.windows(2) {
                let [one, other] = [between[0], between[1]];

                let pieces = ((other - one) / STEP.as_secs_f32()).ceil() as u32;
                let each = (other - one) / pieces.max(1) as f32;

                for number in 0..pieces {
                    let begins = one + each * number as f32;
                    let weight = shared_at(depth, begins + each / 2.0);

                    let stood = layer.went.from + layer.went.by * ((begins - from) / lasts);

                    piece.went = Went {
                        from: if layer.loops && layer.lasts > 0.0 {
                            stood.rem_euclid(layer.lasts)
                        } else {
                            stood
                        },
                        by: layer.went.by * (each / lasts),
                    };

                    let gone = self.went_of(std::slice::from_ref(&piece), carried);

                    whole.along += gone.along * weight;
                    whole.turned += gone.turned * weight;
                }
            }
        }

        whole
    }

    fn went(&self, carried: &Carried) -> Gone {
        let now = self
            .faded
            .unwrap_or_else(|| self.went_of(&self.layers, carried));

        Gone {
            along: self.stashed.along + now.along,
            turned: self.stashed.turned + now.turned,
        }
    }

    pub(super) fn as_the_clips_have_it(&self, over: &[LaidOver]) -> Vec<Affine3A> {
        self.moves.stands_nudged(
            &self.playing(),
            &self.nudges.joints,
            &all_above(over),
            self.carries.as_ref(),
        )
    }

    pub(super) fn weighs(&mut self, over: &[LaidOver], set: Vec<Weighs>) -> bool {
        let is_as_it_was = !self.stands.is_empty() && self.over == over && self.set == set;

        if is_as_it_was {
            return false;
        }

        let is_turned = self.is_turned(over) | self.is_worn_otherwise(over);

        if self.rig.morphs.is_empty() {
            return is_turned;
        }

        let mut weights =
            self.moves
                .weights_nudged(&self.playing(), &self.nudges.weights, &all_above(over));

        for Weighs {
            morph,
            weight,
            share,
        } in &set
        {
            weights[*morph] += (weight - weights[*morph]) * share;
        }

        let is_changed = self.weights != weights;

        self.has_weighed.resize(weights.len(), false);

        for (has_weighed, weight) in self.has_weighed.iter_mut().zip(&weights) {
            *has_weighed |= *weight != 0.0;
        }

        self.set = set;
        self.weights = weights;
        is_changed || is_turned
    }

    fn is_turned(&mut self, over: &[LaidOver]) -> bool {
        if self.dials.is_empty() {
            return false;
        }

        let said = self.moves.dials_under(&self.playing(), &all_above(over));
        let is_turned = self.dials != said;

        self.dials = said;
        is_turned
    }

    fn is_worn_otherwise(&mut self, over: &[LaidOver]) -> bool {
        if self.worn.is_empty() {
            return false;
        }

        let worn = self.moves.worn_under(&self.playing(), &all_above(over));
        let is_worn_otherwise = self.worn != worn;

        self.worn = worn;
        is_worn_otherwise
    }

    pub(super) fn stands(
        &mut self,
        over: Vec<LaidOver>,
        trodden: Option<Trodden>,
        bends: &[Bend],
    ) -> bool {
        if let Lying::Limp(lies) = &self.lying {
            if self.stands == *lies {
                return false;
            }

            self.stands.clone_from(lies);
            self.is_posed_unless_it_swings();

            return true;
        }

        let was_trodden = self.is_trodden;

        self.is_trodden = trodden
            .as_ref()
            .is_some_and(|trodden| trodden.treading.is_some());

        let is_rising = matches!(self.lying, Lying::Rising(_));
        let is_bent = !bends.is_empty()
            || !self.seen.is_empty()
            || was_trodden
            || self.is_trodden
            || is_rising;

        if !self.stands.is_empty() && self.over == over && !is_bent {
            return false;
        }

        let (mut stands, treading) = match trodden {
            Some(trodden) => (trodden.clip, trodden.treading),
            None => (self.as_the_clips_have_it(&over), None),
        };

        if let Some(Treading {
            hips,
            let_down,
            soles,
        }) = treading
        {
            self.rig.treads(&mut stands, hips, let_down, &soles);
        }

        self.seen = bends
            .iter()
            .filter_map(|bend| self.bent(bend, &mut stands))
            .collect();
        self.over = over;

        if let Lying::Rising(Rising {
            from,
            seconds,
            over,
        }) = &self.lying
        {
            stands = risen(&self.rig, from, &stands, seconds / over);
        }

        if self.stands == stands {
            return false;
        }

        self.stands = stands;
        self.is_posed_unless_it_swings();

        true
    }

    fn bent(&self, bend: &Bend, stands: &mut [Affine3A]) -> Option<(Entity, Quat)> {
        match *bend {
            Bend::Points {
                joint,
                toward,
                share,
            } => {
                self.rig.points(stands, joint, toward, share);

                None
            }

            Bend::Opens { joint, by } => {
                self.rig.opens(stands, joint, by);

                None
            }

            Bend::Reaches {
                joint,
                at,
                turned,
                share,
                toward,
            } => {
                self.rig.reaches(stands, joint, at, turned, share, toward);

                None
            }

            Bend::Sees {
                by,
                joint,
                ref along,
                ahead,
                at,
                most,
                share,
                eases_by,
            } => {
                let wanted = self
                    .rig
                    .turn_to_see_along(stands, joint, along, ahead, at, most)?;
                let wanted = Quat::IDENTITY.slerp(wanted, share);

                let turned = self
                    .seen
                    .iter()
                    .find(|(seen, _)| *seen == by)
                    .map_or(wanted, |(_, before)| before.slerp(wanted, eases_by));

                self.rig.turns_along(stands, joint, along, turned);

                Some((by, turned))
            }
        }
    }

    pub(super) fn passes_over(&mut self, joint: &str) {
        if !self.passed_over.contains(joint) {
            tracing::warn!(
                joint,
                "a gaze is shared with a joint its seeing one does not hang from"
            );

            self.passed_over.insert(joint.to_owned());
        }
    }

    pub fn worn(&self) -> &[WornByAPiece] {
        &self.worn
    }

    pub fn dials(&self) -> &[f32] {
        &self.dials
    }

    pub fn weights(&self) -> &[f32] {
        &self.weights
    }

    pub fn has_ever_weighed(&self, morphs: Range<usize>) -> bool {
        self.has_weighed
            .get(morphs)
            .is_some_and(|weighed| weighed.contains(&true))
    }

    pub fn pose(&self, skin: u32) -> Option<&Pose> {
        self.poses.get(skin as usize)
    }

    pub fn joint(&self, joint: u32) -> Option<&Affine3A> {
        self.stood().get(joint as usize)
    }

    pub(super) fn joint_named(&self, name: &str) -> Option<&Affine3A> {
        self.stood().get(self.rig.joint_named(name)?)
    }
}
