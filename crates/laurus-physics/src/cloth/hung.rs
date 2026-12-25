mod grasped;
mod together;

use std::{mem, num::NonZeroU16, sync::Arc};

use glam::{DAffine3, DVec3, Mat3, Vec2, Vec3};

pub use self::{
    grasped::{Grasp, HeldByHands},
    together::go_on_together,
};
use super::{
    air::{Blowing, Gusts},
    met::{Across, Capsule, Meets, Nearby, Touching},
    upon::{Corners, Felt, MOST_LAYERS_NEAR_IN_A_STEP, Side, Upon},
    weave::{Tether, Thread, Weave},
};
use crate::plane::{Plane, WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE};

const TURNS_A_STEP: usize = 8;
const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);
const KILOGRAMS_OF_A_CUBIC_METRE_OF_AIR: f32 = 1.2;
const SHARE_OF_THE_WIND_ALONG_IT_THAT_PULLS: f32 = 0.04;
const LOSES_A_SECOND: f32 = 0.35;
const FASTEST: f32 = 60.0;
const FASTEST_AIR_FELT: f32 = 25.0;
const GIVES_ALONG_A_THREAD: f32 = 2e-6;
const GIVES_ALONG_A_STRAND: f32 = 1e-7;
const SLACK_THAT_IS_PULLED_OUT: f32 = 0.005;
const TIMES_ITS_WEIGHT_A_TAUT_ONE_IS_PULLED: f32 = 60.0;
const SHARE_OF_A_PULL_THAT_SHAKES_IT_APART: f32 = 0.25;
const SHARE_THAT_STILL_SLIDES: f64 = 0.1;
const GIVES_ACROSS_A_SQUARE: f32 = 2e-3;
const GIVES_WHERE_SILK_FOLDS: f32 = 10.0;
const GIVES_WHERE_CARD_FOLDS: f32 = 1e-4;
const LONGER_THAN_ITS_THREADS: f32 = 1.01;
const METRES_A_STEP_THAT_ARE_A_LEAP: f64 = 2.0;
const METRES_LOOKED_AROUND: f64 = 0.5;
const METRES_ONE_LET_GO_IS_LOOKED_AHEAD_OF: f32 = 2.0;
const METRES_FROM_ITS_ORIGIN_IT_MAY_GO: f32 = 32.0;
const FASTEST_AT_REST: f32 = 0.03;
const METRES_ONE_AT_REST_FLUTTERS: f32 = 0.004;
const STEPS_STILL_BEFORE_IT_RESTS: u32 = 45;
const SHARE_OF_ITS_WEIGHT_ITS_LAY_PULLS_ASIDE: f32 = 0.004;
const RADIANS_OF_ITS_LAY_A_METRE: f32 = 8.0;
const SHORTEST_LENGTH: f32 = 1e-6;
const LIGHTEST_AREA: f32 = 1e-7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wears {
    pub weighs: f32,
    pub stiff: f32,
    pub drag: f32,
    pub thick: f32,
    pub friction: f32,
    pub meets_itself: bool,
    pub meets_cloths: bool,
    pub meets_cables: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holds {
    pub least: Vec3,
    pub most: Vec3,
    pub into_the_holder: DAffine3,
}

#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub seconds: f64,
    pub holders: &'a [DAffine3],
    pub limbs: &'a [Capsule],
    pub nearby: &'a [Nearby],
    pub blowing: Blowing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pinned {
    pub(super) corner: u32,
    by: u32,
    pub(super) within: DVec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Strung<'a> {
    pub at: &'a [DVec3],
    pub metres: f32,
    pub wears: Wears,
    pub holders: &'a [DAffine3],
    pub is_held_at: [bool; 2],
    pub shares: Option<&'a [f32]>,
    pub plane: Option<Plane>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hanging {
    pub from: DVec3,
    pub at: Vec<Vec3>,
    pub speeds: Vec<Vec3>,
    pub still: Option<Still>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Still {
    pub steps: u32,
    pub stood: Vec<Vec3>,
}

pub struct Hung {
    pub(super) weave: Arc<Weave>,
    wears: Wears,
    plane: Option<Plane>,
    scale: f32,
    pub(super) origin: DVec3,
    was: Vec<Vec3>,
    pub(super) at: Vec<Vec3>,
    pub(super) speeds: Vec<Vec3>,
    pub(super) lightness: Vec<f32>,
    pub(super) pins: Vec<Pinned>,
    carried_by: Vec<u32>,
    tethers: Vec<(u32, Tether)>,
    threads: Vec<Thread>,
    holders_were: Vec<DAffine3>,
    holders: Vec<DAffine3>,
    limbs: Vec<Capsule>,
    nearby: Vec<Nearby>,
    stood: Vec<Vec3>,
    still_for: u32,
    rests_as_kept: bool,
    piece: Option<RopePiece>,
    led: Option<Led>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopePiece {
    pub of: u64,
    pub begins: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Led {
    from: Vec<Vec3>,
    to: Vec<Vec3>,
}

struct Turns {
    seconds: f32,
    gives: [f32; 3],
    targets: Vec<[Vec3; 2]>,
    drifts: Vec3,
    touching: Vec<Touching>,
    across: Vec<Across<3>>,
    along: Vec<Across<2>>,
    limbs: Vec<(u32, u32)>,
    folded: Vec<Upon>,
    lies_on_others: bool,
    blows: Vec<Vec3>,
    before: Vec<Vec3>,
}

fn near(at: DVec3, origin: DVec3) -> Vec3 {
    (at - origin).as_vec3()
}

fn whole_metres(at: DVec3) -> DVec3 {
    at.round()
}

fn run_into(nearby: &[Nearby], from: DVec3, goes: DVec3) -> Option<DVec3> {
    nearby
        .iter()
        .filter_map(|solid| solid.is_run_into_along(from, goes))
        .min_by(|(one, _), (other, _)| one.total_cmp(other))
        .map(|(_, facing)| facing)
}

fn is_clear(way: &[DVec3], nearby: &[Nearby]) -> bool {
    way.windows(2)
        .all(|two| run_into(nearby, two[0], two[1] - two[0]).is_none())
}

fn turned_over(way: &[DVec3]) -> Vec<DVec3> {
    let [Some(first), Some(last)] = [way.first(), way.last()] else {
        return Vec::new();
    };

    let along = (last - first).normalize_or(DVec3::X);

    way.iter()
        .map(|at| {
            let on = first + (at - first).project_onto_normalized(along);

            on + (on - at)
        })
        .collect()
}

fn laid_over(way: &[DVec3], nearby: &[Nearby], aside: DVec3) -> Vec<DVec3> {
    let mut laid = Vec::with_capacity(way.len());
    let mut at = way.first().copied().unwrap_or_default();

    laid.push(at);

    for two in way.windows(2) {
        let goes = two[1] - two[0];
        let far = goes.length();

        at += match run_into(nearby, at, goes) {
            None => goes,

            Some(facing) => {
                let slides = goes.reject_from_normalized(facing);
                let slides = if slides.length() > far * SHARE_THAT_STILL_SLIDES {
                    slides
                } else {
                    aside.reject_from_normalized(facing)
                };
                let slides = slides.normalize_or(facing) * far;

                if run_into(nearby, at, slides).is_some() {
                    facing * far
                } else {
                    slides
                }
            }
        };
        laid.push(at);
    }

    laid
}

fn pulled<'a>(
    at: &mut [Vec3],
    lightness: &[f32],
    threads: impl Iterator<Item = &'a Thread>,
    scale: f32,
    gives: f32,
) {
    for Thread {
        between: [one, other],
        length,
    } in threads
    {
        let [one, other] = [*one as usize, *other as usize];

        let [light, lighter] = [lightness[one], lightness[other]];

        let both = light + lighter;

        if both == 0.0 {
            continue;
        }

        let apart = at[other] - at[one];
        let long = apart.length();

        if long < SHORTEST_LENGTH {
            continue;
        }

        let by = apart * ((long - length * scale) / (long * (both + gives)));

        at[one] += by * light;
        at[other] -= by * lighter;
    }
}

fn pulled_all_at_once(
    at: &mut [Vec3],
    lightness: &[f32],
    threads: &[Thread],
    scale: f32,
    gives: f32,
) {
    let ends = |thread: &Thread| thread.between.map(|corner| corner as usize);

    let goes: Vec<(Vec3, f32)> = threads
        .iter()
        .map(|thread| {
            let [one, other] = ends(thread);

            let apart = at[other] - at[one];
            let long = apart.length();

            (apart.normalize_or(Vec3::Y), long - thread.length * scale)
        })
        .collect();

    let mut left: Vec<[f32; 2]> = Vec::with_capacity(threads.len());

    for (number, thread) in threads.iter().enumerate() {
        let [one, other] = ends(thread);

        let whole = lightness[one] + lightness[other] + gives;
        let shared = |number: usize| -lightness[one] * goes[number].0.dot(goes[number - 1].0);

        let (from_before, pulls_before) = match left.last() {
            Some([passes_on, pulls]) => {
                let shared = shared(number);

                (shared * passes_on, shared * pulls)
            }

            None => (0.0, 0.0),
        };
        let own = (whole - from_before).max(f32::MIN_POSITIVE);
        let passes_on = goes
            .get(number + 1)
            .map_or(0.0, |next| -lightness[other] * goes[number].0.dot(next.0));

        left.push([passes_on / own, (goes[number].1 - pulls_before) / own]);
    }

    let mut pulls_after = 0.0;

    for (number, thread) in threads.iter().enumerate().rev() {
        let [one, other] = ends(thread);
        let [passes_on, pulls] = left[number];

        let pulls = pulls - passes_on * pulls_after;
        let by = goes[number].0 * pulls;

        at[one] += by * lightness[one];
        at[other] -= by * lightness[other];
        pulls_after = pulls;
    }
}

impl Wears {
    fn gives_where_it_folds(&self) -> f32 {
        GIVES_WHERE_SILK_FOLDS * (GIVES_WHERE_CARD_FOLDS / GIVES_WHERE_SILK_FOLDS).powf(self.stiff)
    }
}

impl Holds {
    fn has(&self, at: Vec3) -> bool {
        at.cmpge(self.least).all() && at.cmple(self.most).all()
    }
}

impl Hanging {
    #[must_use]
    pub fn as_it_goes_on_otherwise(self) -> Self {
        Self {
            still: None,
            ..self
        }
    }

    pub fn corners(&self) -> impl Iterator<Item = DVec3> {
        self.at.iter().map(|at| self.from + at.as_dvec3())
    }
}

impl Hung {
    pub fn new(
        weave: Arc<Weave>,
        wears: Wears,
        stands: &DAffine3,
        holds: &[Holds],
        holders: &[DAffine3],
    ) -> Self {
        let origin = whole_metres(stands.translation);
        let scale = stands.matrix3.x_axis.length() as f32;

        let at = weave
            .at_rest()
            .iter()
            .map(|corner| near(stands.transform_point3(corner.as_dvec3()), origin))
            .collect();

        let pins = weave
            .at_rest()
            .iter()
            .zip(0_u32..)
            .filter_map(|(rests, corner)| {
                let by = holds
                    .iter()
                    .zip(holders)
                    .position(|(holds, _)| holds.has(*rests))?;

                Some(Pinned {
                    corner,
                    by: by as u32,
                    within: holds[by].into_the_holder.transform_point3(rests.as_dvec3()),
                })
            })
            .collect();

        Self::held((weave, wears, None), (origin, scale), at, pins, holders)
    }

    pub fn strung(strung: &Strung<'_>) -> Option<Self> {
        let strands = u16::try_from(strung.at.len().checked_sub(1)?).ok()?;
        let strands_made = NonZeroU16::new(strands)?;
        let weave = Arc::new(match strung.shares {
            Some(shares) if shares.len() == strung.at.len() => Weave::strand_of(shares),
            _ => Weave::strand(strands_made),
        });

        let origin = whole_metres(*strung.at.first()?);
        let at = strung.at.iter().map(|at| near(*at, origin)).collect();
        let pins = [0, u32::from(strands)]
            .into_iter()
            .zip(strung.is_held_at)
            .filter_map(|(corner, is_held)| is_held.then_some(corner))
            .zip(0..)
            .take(strung.holders.len())
            .map(|(corner, by)| Pinned {
                corner,
                by,
                within: DVec3::ZERO,
            })
            .collect();

        Some(Self::held(
            (weave, strung.wears, strung.plane),
            (origin, strung.metres),
            at,
            pins,
            strung.holders,
        ))
    }

    fn held(
        (weave, wears, plane): (Arc<Weave>, Wears, Option<Plane>),
        (origin, scale): (DVec3, f32),
        mut at: Vec<Vec3>,
        pins: Vec<Pinned>,
        holders: &[DAffine3],
    ) -> Self {
        let measure = weave.measure(scale);
        let mut lightness: Vec<f32> = weave
            .areas
            .iter()
            .map(|own| 1.0 / (own.max(LIGHTEST_AREA) * measure * wears.weighs))
            .collect();

        for pin in &pins {
            lightness[pin.corner as usize] = 0.0;
            at[pin.corner as usize] = near(
                holders[pin.by as usize].transform_point3(pin.within),
                origin,
            );
        }

        let held: Vec<u32> = pins.iter().map(|pin| pin.corner).collect();
        let tethered = weave.tethered(&held);

        let mut held_by = vec![0; at.len()];

        for pin in &pins {
            held_by[pin.corner as usize] = pin.by;
        }

        let carried_by = tethered
            .iter()
            .map(|tether| tether.map_or(0, |tether| held_by[tether.to as usize]))
            .collect();
        let far = |thread: &Thread| {
            thread
                .between
                .iter()
                .filter_map(|corner| tethered[*corner as usize])
                .map(|tether| tether.length)
                .fold(f32::INFINITY, f32::min)
        };

        let mut threads = weave.threads.clone();

        threads.sort_by(|one, other| far(one).total_cmp(&far(other)));

        let tethers = tethered
            .iter()
            .zip(0..)
            .filter_map(|(tether, corner)| Some((corner, (*tether)?)))
            .filter(|(corner, tether)| *corner != tether.to)
            .collect();

        Self {
            speeds: vec![Vec3::ZERO; at.len()],
            was: at.clone(),
            stood: at.clone(),
            at,
            weave,
            wears,
            plane,
            scale,
            origin,
            lightness,
            pins,
            carried_by,
            tethers,
            threads,
            holders_were: holders.to_vec(),
            holders: holders.to_vec(),
            limbs: Vec::new(),
            nearby: Vec::new(),
            still_for: 0,
            rests_as_kept: false,
            piece: None,
            led: None,
        }
    }

    pub fn shares(&self) -> impl Iterator<Item = f64> + '_ {
        self.weave.rest.iter().map(|rest| f64::from(rest.x))
    }

    pub fn goes_on_from(&mut self, whole: &Self, [from, to]: [f64; 2]) {
        let shares: Vec<f64> = whole.shares().collect();
        let sampled = |of: &[Vec3], share: f64| {
            let next = shares
                .partition_point(|one| *one < share)
                .clamp(1, shares.len() - 1);
            let within = (share - shares[next - 1]) / (shares[next] - shares[next - 1]);

            of[next - 1].lerp(of[next], within.clamp(0.0, 1.0) as f32)
        };
        let of_the_whole: Vec<f64> = self
            .shares()
            .map(|share| from + (to - from) * share)
            .collect();

        self.origin = whole.origin;

        for (corner, share) in of_the_whole.into_iter().enumerate() {
            self.at[corner] = sampled(&whole.at, share);
            self.was[corner] = sampled(&whole.was, share);
            self.speeds[corner] = sampled(&whole.speeds, share);
        }

        for pin in &self.pins {
            let held = near(
                self.holders[pin.by as usize].transform_point3(pin.within),
                self.origin,
            );

            self.at[pin.corner as usize] = held;
            self.was[pin.corner as usize] = held;
        }

        self.stood.clone_from(&self.at);
        self.limbs.clone_from(&whole.limbs);
        self.nearby.clone_from(&whole.nearby);
        self.still_for = 0;
    }

    pub fn weave(&self) -> &Arc<Weave> {
        &self.weave
    }

    pub const fn is_at_rest(&self) -> bool {
        self.still_for >= STEPS_STILL_BEFORE_IT_RESTS
    }

    pub const fn is_held(&self) -> bool {
        !self.pins.is_empty()
    }

    pub fn how_it_hangs(&self) -> Hanging {
        Hanging {
            from: self.origin,
            at: self.at.clone(),
            speeds: self.speeds.clone(),
            still: (self.still_for > 0).then(|| Still {
                steps: self.still_for.min(STEPS_STILL_BEFORE_IT_RESTS),
                stood: self.stood.clone(),
            }),
        }
    }

    pub fn hangs_as(&mut self, hanging: &Hanging) -> bool {
        let fits = hanging.at.len() == self.at.len() && hanging.speeds.len() == self.at.len();

        if !fits {
            return false;
        }

        self.origin = hanging.from;
        self.at.clone_from(&hanging.at);
        self.was.clone_from(&self.at);
        self.speeds.clone_from(&hanging.speeds);
        self.still_for = 0;

        if let Some(Still { steps, stood }) = &hanging.still
            && stood.len() == self.at.len()
        {
            self.stood.clone_from(stood);
            self.still_for = *steps;
            self.rests_as_kept = self.is_at_rest();
        }

        true
    }

    pub fn reach(&self) -> [DVec3; 2] {
        let (least, most) = self
            .at
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(least, most), at| {
                (least.min(*at), most.max(*at))
            });

        [least, most].map(|end| self.origin + end.as_dvec3())
    }

    pub fn fastest(&self) -> f32 {
        self.speeds
            .iter()
            .map(|speed| speed.length_squared())
            .fold(0.0, f32::max)
            .sqrt()
    }

    pub fn energy(&self) -> f64 {
        self.at
            .iter()
            .zip(&self.speeds)
            .zip(&self.lightness)
            .filter(|(_, lightness)| **lightness > 0.0)
            .map(|((at, speed), lightness)| {
                let height = self.origin.y + f64::from(at.y);

                (f64::from(speed.length_squared()) * 0.5 - f64::from(GRAVITY.y) * height)
                    / f64::from(*lightness)
            })
            .sum()
    }

    pub fn is_a_piece_of(&mut self, piece: RopePiece) {
        self.piece = Some(piece);
    }

    pub fn goes_on(&mut self, around: &Around<'_>) {
        go_on_together(&mut [(self, *around)]);
    }

    fn stays_as_it_is(&mut self, around: &Around<'_>) {
        if mem::take(&mut self.rests_as_kept) {
            self.holders = around.holders.to_vec();
            self.limbs = around.limbs.to_vec();
            self.nearby = around.nearby.to_vec();
        }

        self.was.clone_from(&self.at);
        self.holders_were.clone_from(&self.holders);
    }

    fn gets_ready(&mut self, around: &Around<'_>) {
        self.leaps_with_its_holders(around.holders);
        self.is_kept_near_its_origin();
        self.was.clone_from(&self.at);
    }

    fn has_gone_on(&mut self, around: &Around<'_>) {
        if !self.at.iter().all(|at| at.is_finite()) {
            self.at.clone_from(&self.was);
            self.speeds.fill(Vec3::ZERO);
        }

        self.holders_were = mem::replace(&mut self.holders, around.holders.to_vec());
        self.limbs = around.limbs.to_vec();
        self.nearby = around.nearby.to_vec();
        self.rests_as_kept = false;

        if self.is_still() {
            self.still_for = self.still_for.saturating_add(1);
        } else {
            self.still_for = 0;
            self.stood.clone_from(&self.at);
        }
    }

    pub fn is_run_through_by_what_came(&self, nearby: &[Nearby]) -> bool {
        let came: Vec<Nearby> = nearby
            .iter()
            .filter(|solid| solid.stands_still())
            .filter(|solid| !self.nearby.iter().any(|was| was.is_the_one(solid)))
            .cloned()
            .collect();

        if came.is_empty() {
            return false;
        }

        let way: Vec<DVec3> = self.how_it_hangs().corners().collect();

        !is_clear(&way, &came)
    }

    pub fn is_laid_along(&mut self, way: impl Fn(f64) -> DVec3) {
        for (at, rest) in self.at.iter_mut().zip(&self.weave.rest) {
            *at = near(way(f64::from(rest.x)), self.origin);
        }

        self.was.clone_from(&self.at);
        self.speeds.fill(Vec3::ZERO);
        self.still_for = 0;
    }

    pub fn is_laid_clear_of(&mut self, nearby: &[Nearby], aside: DVec3) {
        let way: Vec<DVec3> = self.how_it_hangs().corners().collect();

        if !self.weave.is_a_strand() || is_clear(&way, nearby) {
            return;
        }

        let is_held_at_its_end = matches!(
            self.pins[..],
            [pin] if pin.corner as usize + 1 == way.len()
        );
        let laid = if self.pins.len() > 1 {
            turned_over(&way)
        } else if is_held_at_its_end {
            let from_its_hold: Vec<DVec3> = way.iter().rev().copied().collect();

            laid_over(&from_its_hold, nearby, aside)
                .into_iter()
                .rev()
                .collect()
        } else {
            laid_over(&way, nearby, aside)
        };

        for (at, laid) in self.at.iter_mut().zip(laid) {
            *at = near(laid, self.origin);
        }

        self.was.clone_from(&self.at);
        self.still_for = 0;
    }

    pub fn is_as_long_as(&mut self, metres: f32) {
        if self.scale.to_bits() == metres.to_bits() {
            return;
        }

        let heavier = self.weave.measure(self.scale) / self.weave.measure(metres);

        for lightness in &mut self.lightness {
            *lightness *= heavier;
        }

        self.scale = metres;
        self.still_for = 0;
    }

    fn is_still(&self) -> bool {
        self.speeds
            .iter()
            .zip(self.at.iter().zip(&self.stood))
            .all(|(speed, (at, stood))| {
                speed.length_squared() < FASTEST_AT_REST * FASTEST_AT_REST
                    || at.distance_squared(*stood)
                        < METRES_ONE_AT_REST_FLUTTERS * METRES_ONE_AT_REST_FLUTTERS
            })
    }

    fn goes_on_as_before(&self, around: &Around<'_>) -> bool {
        self.is_at_rest()
            && around.blowing.is_still()
            && (self.rests_as_kept
                || self.holders == around.holders
                    && self.limbs == around.limbs
                    && self.nearby == around.nearby)
    }

    pub fn meets_cloths(&self) -> bool {
        self.wears.meets_cloths && !self.weave.is_a_strand()
    }

    pub fn meets_cables(&self) -> bool {
        self.wears.meets_cables && self.weave.is_a_strand()
    }

    fn gives_way(&self) -> bool {
        self.meets_cloths() || self.meets_cables()
    }

    pub fn may_go_as_far_as(&self, holders: &[DAffine3]) -> [DVec3; 2] {
        let pinned = self
            .pins
            .iter()
            .map(|pin| holders[pin.by as usize].transform_point3(pin.within))
            .map(|at| [at, at])
            .reduce(|[least, most], [at, _]| [least.min(at), most.max(at)]);
        let longest = self
            .tethers
            .iter()
            .map(|(_, tether)| tether.length)
            .fold(0.0, f32::max);

        let ([least, most], loose) = pinned.map_or_else(
            || (self.reach(), METRES_ONE_LET_GO_IS_LOOKED_AHEAD_OF),
            |pinned| (pinned, longest * self.scale * LONGER_THAN_ITS_THREADS),
        );
        let around = DVec3::splat(f64::from(loose + self.wears.thick) + METRES_LOOKED_AROUND);

        [least - around, most + around]
    }

    pub fn comes_along_with(&mut self, holders: &[DAffine3]) {
        if self.pins.is_empty() || holders.len() != self.holders.len() {
            return;
        }

        self.is_carried_with(holders);
        self.speeds.fill(Vec3::ZERO);
        self.was.clone_from(&self.at);
        self.holders_were.clone_from(&self.holders);
        self.still_for = 0;
    }

    fn leaps_with_its_holders(&mut self, holders: &[DAffine3]) {
        let has_leapt = self.holders.iter().zip(holders).any(|(was, is)| {
            was.translation.distance(is.translation) > METRES_A_STEP_THAT_ARE_A_LEAP
        });

        if has_leapt {
            self.is_carried_with(holders);
        }
    }

    fn goes_with(&self, corner: usize) -> [(usize, f64); 2] {
        if self.weave.is_a_strand()
            && let [first, last] = self.pins[..]
        {
            let along = f64::from(self.weave.rest[corner].x);

            return [(first.by as usize, 1.0 - along), (last.by as usize, along)];
        }

        let by = self.carried_by[corner] as usize;

        [(by, 1.0), (by, 0.0)]
    }

    fn is_carried_with(&mut self, holders: &[DAffine3]) {
        let to = holders
            .first()
            .map_or(self.origin, |holder| whole_metres(holder.translation));

        for corner in 0..self.at.len() {
            let stood = self.origin + self.at[corner].as_dvec3();
            let went = self.speeds[corner].as_dvec3();

            let [mut at, mut speed] = [DVec3::ZERO; 2];

            for (by, share) in self.goes_with(corner) {
                let by = holders[by] * self.holders[by].inverse();

                at += by.transform_point3(stood) * share;
                speed += by.transform_vector3(went) * share;
            }

            self.at[corner] = near(at, to);
            self.speeds[corner] = speed.as_vec3();
        }

        self.origin = to;
        self.holders = holders.to_vec();
    }

    fn is_kept_near_its_origin(&mut self) {
        let Some(first) = self.at.first().copied() else {
            return;
        };

        if first.abs().max_element() < METRES_FROM_ITS_ORIGIN_IT_MAY_GO {
            return;
        }

        let by = first.round();

        self.origin += by.as_dvec3();

        for at in &mut self.at {
            *at -= by;
        }
    }

    fn steps_through(&self, around: &Around<'_>) -> Turns {
        let seconds_of_a_step = around.seconds as f32;
        let seconds = (around.seconds / TURNS_A_STEP as f64) as f32;
        let gives = |by: f32| by / (seconds * seconds);
        let [threads_give, slants_give, folds_give] = [
            gives(if self.weave.is_a_strand() {
                GIVES_ALONG_A_STRAND
            } else {
                GIVES_ALONG_A_THREAD
            }),
            gives(GIVES_ACROSS_A_SQUARE),
            gives(self.wears.gives_where_it_folds()),
        ];

        let targets: Vec<[Vec3; 2]> = self
            .pins
            .iter()
            .map(|pin| {
                [&self.holders, around.holders].map(|holders: &[DAffine3]| {
                    near(
                        holders[pin.by as usize].transform_point3(pin.within),
                        self.origin,
                    )
                })
            })
            .collect();
        let drifts = if targets.is_empty() {
            Vec3::ZERO
        } else {
            targets.iter().map(|[from, to]| *to - *from).sum::<Vec3>()
                / (targets.len() as f32 * around.seconds as f32)
        };

        let meets = Meets {
            origin: self.origin,
            seconds: around.seconds as f32,
            thick: self.wears.thick,
            is_in_a_plane: self.plane.is_some(),
        };
        let touching = meets.solids(&self.at, &self.speeds, &self.lightness, around.nearby);
        let across = meets.thin_solids(
            (&self.at, &self.speeds),
            &self.weave.triangles,
            self.weave.longest_thread * self.scale,
            around.nearby,
        );
        let along = meets.thin_solids(
            (&self.at, &self.speeds),
            &self.strands_that_give(),
            f32::INFINITY,
            around.nearby,
        );
        let limbs = meets.limbs(&self.at, &self.speeds, &self.lightness, around.limbs);

        let gusts = Gusts::about(self.origin, &around.blowing);
        let at = |corner: u32| self.at[corner as usize];

        let blows: Vec<Vec3> = if self.weave.is_a_strand() {
            let strands = self.weave.strands.iter();

            strands
                .map(|[from, to]| gusts.at(at(*from).midpoint(at(*to))))
                .collect()
        } else {
            let triangles = self.weave.triangles.iter();

            triangles
                .map(|corners| gusts.at(corners.map(at).iter().sum::<Vec3>() / 3.0))
                .collect()
        };

        let folded = if self.wears.meets_itself && !self.weave.is_a_strand() {
            let felt = self.felt(seconds_of_a_step);

            felt.upon_itself(&Corners::of(&felt))
        } else {
            Vec::new()
        };

        Turns {
            seconds,
            gives: [threads_give, slants_give, folds_give],
            targets,
            drifts,
            touching,
            across,
            along,
            limbs,
            folded,
            lies_on_others: false,
            blows,
            before: Vec::new(),
        }
    }

    fn strands_that_give(&self) -> Vec<[u32; 2]> {
        let gives = |corner: &u32| self.lightness[*corner as usize] > 0.0;

        self.weave
            .strands
            .iter()
            .filter(|strand| strand.iter().all(gives))
            .copied()
            .collect()
    }

    fn felt(&self, seconds: f32) -> Felt<'_> {
        Felt {
            at: &self.at,
            speeds: &self.speeds,
            lightness: &self.lightness,
            weave: &self.weave,
            scale: self.scale,
            thick: self.wears.thick,
            seconds,
            farthest_ahead: MOST_LAYERS_NEAR_IN_A_STEP,
        }
    }

    fn side<'a>(&'a mut self, before: &'a [Vec3]) -> Side<'a> {
        let yields = self.gives_way();

        Side {
            at: &mut self.at,
            before,
            lightness: &self.lightness,
            weave: &self.weave,
            yields,
        }
    }

    fn hangs_freely(&mut self, turns: &mut Turns, share: f32) {
        if let Some(Led { from, to }) = &self.led {
            turns.before.clone_from(&self.at);

            for (at, (from, to)) in self.at.iter_mut().zip(from.iter().zip(to)) {
                *at = from.lerp(*to, share);
            }

            return;
        }

        let seconds = turns.seconds;
        let [threads_give, slants_give, folds_give] = turns.gives;

        self.falls_and_is_blown(&turns.blows, turns.drifts, seconds);
        turns.before.clone_from(&self.at);

        for (at, speed) in self.at.iter_mut().zip(&self.speeds) {
            *at += *speed * seconds;
        }

        for (pin, [from, to]) in self.pins.iter().zip(&turns.targets) {
            self.at[pin.corner as usize] = from.lerp(*to, share);
        }

        for (threads, gives) in [
            (&self.weave.folds, folds_give),
            (&self.weave.slants, slants_give),
        ] {
            pulled(
                &mut self.at,
                &self.lightness,
                threads.iter(),
                self.scale,
                gives,
            );
        }

        self.is_pulled_by_its_threads(threads_give, turns);
        self.is_kept_on_its_tethers();

        let friction = self.wears.friction;

        self.side(&turns.before)
            .parts_from_itself(&turns.folded, friction);
    }

    fn metres_as_it_is_pulled(&self, turns: &Turns) -> f32 {
        let meets_nothing =
            turns.touching.is_empty() && turns.along.is_empty() && !turns.lies_on_others;
        let [first, last] = match self.pins[..] {
            [first, last] if meets_nothing => [first, last].map(|pin| pin.corner as usize),
            _ => return self.scale,
        };

        let apart = self.at[first].distance(self.at[last]);
        let slack = self.scale / apart.max(SHORTEST_LENGTH) - 1.0;

        if slack >= SLACK_THAT_IS_PULLED_OUT {
            return self.scale;
        }

        let threads = self.weave.threads.len() as f32;
        let own = apart / threads;

        let by_its_weight =
            -GRAVITY.y * self.wears.weighs * apart * TIMES_ITS_WEIGHT_A_TAUT_ONE_IS_PULLED;
        let without_shaking = SHARE_OF_A_PULL_THAT_SHAKES_IT_APART
            * self.wears.weighs
            * (own / turns.seconds).powi(2);

        let shorter = apart - by_its_weight.min(without_shaking) * GIVES_ALONG_A_STRAND * threads;
        let share = (1.0 - slack / SLACK_THAT_IS_PULLED_OUT).clamp(0.0, 1.0);

        self.scale + (shorter - self.scale) * share * share * (3.0 - 2.0 * share)
    }

    fn is_pulled_by_its_threads(&mut self, gives: f32, turns: &Turns) {
        if self.weave.is_a_strand() {
            let metres = self.metres_as_it_is_pulled(turns);

            pulled_all_at_once(
                &mut self.at,
                &self.lightness,
                &self.weave.threads,
                metres,
                gives,
            );

            return;
        }

        let Self {
            at,
            lightness,
            threads,
            scale,
            ..
        } = self;

        pulled(at, lightness, threads.iter(), *scale, gives);
        pulled(at, lightness, threads.iter().rev(), *scale, gives);
    }

    fn is_kept_out(&mut self, turns: &Turns, around: &Around<'_>, share: f32) {
        self.is_kept_out_across(&turns.before, &turns.across, turns.seconds);
        self.is_kept_out_across(&turns.before, &turns.along, turns.seconds);
        self.is_kept_out_at_corners(&turns.before, &turns.touching, turns.seconds);

        for (corner, limb) in &turns.limbs {
            let corner = *corner as usize;

            self.at[corner] = around.limbs[*limb as usize].kept_out_of(
                self.origin,
                self.at[corner],
                turns.before[corner],
                [share, 1.0 / TURNS_A_STEP as f32],
                &self.wears,
            );
        }

        if self.plane.is_some() {
            let plane = near(DVec3::ZERO, self.origin).z;

            for at in &mut self.at {
                at.z = plane;
            }
        }

        for ((speed, at), before) in self.speeds.iter_mut().zip(&self.at).zip(&turns.before) {
            *speed = (*at - *before) / turns.seconds;
        }
    }

    fn falls_and_is_blown(&mut self, blows: &[Vec3], drifts: Vec3, seconds: f32) {
        let presses =
            0.5 * KILOGRAMS_OF_A_CUBIC_METRE_OF_AIR * self.wears.drag * seconds / self.wears.weighs;

        if presses > 0.0 && self.weave.is_a_strand() {
            self.is_blown_along(blows, presses);
        } else if presses > 0.0 {
            let mut pushed = vec![Vec3::ZERO; self.at.len()];

            for (corners, blows) in self.weave.triangles.iter().zip(blows) {
                let [a, b, c] = corners.map(|corner| corner as usize);

                let faces = (self.at[b] - self.at[a]).cross(self.at[c] - self.at[a]);
                let twice = faces.length();

                if twice < SHORTEST_LENGTH * SHORTEST_LENGTH {
                    continue;
                }

                let faces = faces / twice;
                let own = (self.speeds[a] + self.speeds[b] + self.speeds[c]) / 3.0;
                let passes = (*blows - own).clamp_length_max(FASTEST_AIR_FELT);

                let through = passes.dot(faces);
                let slides = passes - faces * through;

                let taken = |speed: f32| {
                    let of_it = presses * speed;

                    of_it / (1.0 + of_it)
                };
                let push = (faces * (through * taken(through.abs()))
                    + slides * taken(slides.length() * SHARE_OF_THE_WIND_ALONG_IT_THAT_PULLS))
                    * (twice / 6.0);

                for corner in [a, b, c] {
                    pushed[corner] += push;
                }
            }

            for ((speed, push), area) in self.speeds.iter_mut().zip(&pushed).zip(&self.weave.areas)
            {
                *speed += *push / (area.max(LIGHTEST_AREA) * self.scale * self.scale);
            }
        }

        let kept = 1.0 - LOSES_A_SECOND * seconds;
        let (falls, grips) = match self.plane {
            Some(plane) if plane.is_seen_from_above() => (
                Vec3::ZERO,
                self.wears.friction * WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE as f32 * seconds,
            ),

            _ => (GRAVITY, 0.0),
        };

        if falls != Vec3::ZERO && self.wears.meets_itself && self.weave.is_a_strand() {
            self.is_bent_by_its_lay(seconds);
        }

        for (speed, lightness) in self.speeds.iter_mut().zip(&self.lightness) {
            if *lightness == 0.0 {
                continue;
            }

            let own = (*speed + falls * seconds - drifts) * kept;
            let most = if grips > 0.0 {
                (own.length() - grips).clamp(0.0, FASTEST)
            } else {
                FASTEST
            };

            *speed = drifts + own.clamp_length_max(most);
        }
    }

    fn is_bent_by_its_lay(&mut self, seconds: f32) {
        let pulls = -GRAVITY.y * SHARE_OF_ITS_WEIGHT_ITS_LAY_PULLS_ASIDE * seconds;

        for ((speed, rest), lightness) in self
            .speeds
            .iter_mut()
            .zip(&self.weave.rest)
            .zip(&self.lightness)
        {
            if *lightness > 0.0 {
                let turned = Vec2::from_angle(rest.x * self.scale * RADIANS_OF_ITS_LAY_A_METRE);

                *speed += Vec3::new(turned.x, 0.0, turned.y) * pulls;
            }
        }
    }

    fn is_blown_along(&mut self, blows: &[Vec3], presses: f32) {
        let mut pushed = vec![Vec3::ZERO; self.at.len()];

        for ([from, to], blows) in self.weave.strands.iter().zip(blows) {
            let ends = [from, to].map(|corner| *corner as usize);
            let [from, to] = ends;

            let along = self.at[to] - self.at[from];
            let long = along.length();

            if long < SHORTEST_LENGTH {
                continue;
            }

            let own = self.speeds[from].midpoint(self.speeds[to]);
            let passes = (*blows - own).clamp_length_max(FASTEST_AIR_FELT);

            let slides = passes.project_onto_normalized(along / long);
            let through = passes - slides;

            let taken = |speed: f32| {
                let of_it = presses * speed;

                of_it / (1.0 + of_it)
            };
            let push = (through * taken(through.length())
                + slides * taken(slides.length() * SHARE_OF_THE_WIND_ALONG_IT_THAT_PULLS))
                * (long * 0.5);

            for end in ends {
                pushed[end] += push;
            }
        }

        for ((speed, push), share) in self.speeds.iter_mut().zip(&pushed).zip(&self.weave.areas) {
            *speed += *push / (share * self.scale);
        }
    }

    fn is_kept_on_its_tethers(&mut self) {
        for (corner, tether) in &self.tethers {
            let to = self.at[tether.to as usize];
            let from = self.at[*corner as usize] - to;
            let most = tether.length * self.scale * LONGER_THAN_ITS_THREADS;

            if from.length_squared() > most * most {
                self.at[*corner as usize] = to + from * (most / from.length());
            }
        }
    }

    fn is_kept_out_across<const CORNERS: usize>(
        &mut self,
        before: &[Vec3],
        across: &[Across<CORNERS>],
        seconds: f32,
    ) {
        for Across {
            corners,
            shares,
            kept,
        } in across
        {
            let corners = corners.map(|corner| corner as usize);
            let met = |all: &[Vec3]| -> Vec3 {
                corners
                    .iter()
                    .zip(shares)
                    .map(|(corner, share)| all[*corner] * *share)
                    .sum()
            };
            let yields: f32 = corners
                .iter()
                .zip(shares)
                .map(|(corner, share)| share * share * self.lightness[*corner])
                .sum();

            if yields <= 0.0 {
                continue;
            }

            let at = met(&self.at);
            let push = kept.kept_out(at, met(before), seconds, self.wears.friction) - at;

            for (corner, share) in corners.into_iter().zip(shares) {
                self.at[corner] += push * (share * self.lightness[corner] / yields);
            }
        }
    }

    fn is_kept_out_at_corners(&mut self, before: &[Vec3], touching: &[Touching], seconds: f32) {
        for touch in touching {
            let corner = touch.corner as usize;

            self.at[corner] = touch.kept.kept_out(
                self.at[corner],
                before[corner],
                seconds,
                self.wears.friction,
            );
        }
    }

    pub fn shown(
        &self,
        share: f32,
        holders: &[DAffine3],
        limbs: &[Capsule],
        anchor: DVec3,
    ) -> Vec<Vec3> {
        let from_the_anchor = self.origin - anchor;

        let mut shown: Vec<Vec3> = if self.pins.is_empty() || holders.len() != self.holders.len() {
            self.was
                .iter()
                .zip(&self.at)
                .map(|(was, is)| (was.lerp(*is, share).as_dvec3() + from_the_anchor).as_vec3())
                .collect()
        } else {
            let origin = DAffine3::from_translation(self.origin);
            let carries: Vec<[DAffine3; 2]> = holders
                .iter()
                .zip(self.holders_were.iter().zip(&self.holders))
                .map(|(now, (were, are))| {
                    let now = DAffine3::from_translation(-anchor) * *now;

                    [were, are].map(|then| now * then.inverse() * origin)
                })
                .collect();

            self.was
                .iter()
                .zip(&self.at)
                .enumerate()
                .map(|(corner, (was, is))| {
                    self.goes_with(corner)
                        .into_iter()
                        .map(|(by, part)| {
                            let [were, are] = &carries[by];

                            were.transform_point3(was.as_dvec3())
                                .lerp(are.transform_point3(is.as_dvec3()), f64::from(share))
                                * part
                        })
                        .sum::<DVec3>()
                        .as_vec3()
                })
                .collect()
        };

        for limb in limbs {
            limb.pushes_out(anchor, self.wears.thick, &self.lightness, &mut shown);
        }

        shown
    }

    pub fn bent_to(&self, shown: &[Vec3]) -> Vec<[[f32; 4]; 3]> {
        let mut facing = vec![Vec3::ZERO; shown.len()];

        for corners in &self.weave.triangles {
            let [a, b, c] = corners.map(|corner| shown[corner as usize]);

            let faces = (b - a).cross(c - a);

            for corner in corners {
                facing[*corner as usize] += faces;
            }
        }

        let frame = |facing: Vec3, along: Vec3| {
            let along = along
                .reject_from_normalized(facing)
                .try_normalize()
                .unwrap_or_else(|| facing.any_orthonormal_vector());

            Mat3::from_cols(along, facing.cross(along), facing)
        };

        (0..shown.len())
            .map(|corner| {
                let along = self.weave.along[corner] as usize;
                let rests = self.weave.rest[corner];

                let was = frame(self.weave.facing[corner], self.weave.rest[along] - rests);
                let is = frame(
                    facing[corner].normalize_or(self.weave.facing[corner]),
                    shown[along] - shown[corner],
                );

                let turned = is * was.transpose() * self.scale;
                let moved = shown[corner] - turned * rests;
                let [x, y, z] = [turned.row(0), turned.row(1), turned.row(2)];

                [
                    x.extend(moved.x).to_array(),
                    y.extend(moved.y).to_array(),
                    z.extend(moved.z).to_array(),
                ]
            })
            .collect()
    }

    pub fn dresses(&mut self, wears: Wears) {
        if self.wears == wears {
            return;
        }

        let heavier = self.wears.weighs / wears.weighs;

        for lightness in &mut self.lightness {
            *lightness *= heavier;
        }

        self.wears = wears;
        self.still_for = 0;
    }
}
