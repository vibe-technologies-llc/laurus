use std::sync::Arc;

use glam::{DAffine3, DVec3, Mat3, Vec3};

use super::{
    air::{Blowing, Gusts},
    met::{Across, Capsule, Meets, Nearby, Touching},
    upon::{Corners, Felt, Side, Upon},
    weave::{Tether, Thread, Weave},
};

const TURNS_A_STEP: usize = 8;
const GRAVITY: Vec3 = Vec3::new(0.0, -9.81, 0.0);
const KILOGRAMS_OF_A_CUBIC_METRE_OF_AIR: f32 = 1.2;
const SHARE_OF_THE_WIND_ALONG_IT_THAT_PULLS: f32 = 0.04;
const LOSES_A_SECOND: f32 = 0.35;
const FASTEST: f32 = 60.0;
const FASTEST_AIR_FELT: f32 = 25.0;
const GIVES_ALONG_A_THREAD: f32 = 2e-6;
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

#[derive(Clone, Debug, PartialEq)]
pub struct Hanging {
    pub from: DVec3,
    pub at: Vec<Vec3>,
    pub speeds: Vec<Vec3>,
}

pub struct Hung {
    pub(super) weave: Arc<Weave>,
    wears: Wears,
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
}

struct Turns {
    seconds: f32,
    gives: [f32; 3],
    targets: Vec<[Vec3; 2]>,
    drifts: Vec3,
    touching: Vec<Touching>,
    across: Vec<Across>,
    limbs: Vec<(u32, u32)>,
    folded: Vec<Upon>,
    blows: Vec<Vec3>,
    before: Vec<Vec3>,
}

struct Laid {
    over: usize,
    under: usize,
    from: Vec3,
    upon: Vec<Upon>,
}

fn laid_over_one_another(cloths: &[(&mut Hung, Around<'_>)]) -> Vec<Laid> {
    let mut laid = Vec::new();

    for (over, (one, around)) in cloths.iter().enumerate() {
        let is_met =
            |other: usize| other != over && (one.meets_cloths() || cloths[other].0.meets_cloths());

        if !(0..cloths.len()).any(is_met) {
            continue;
        }

        let seconds = around.seconds as f32;
        let felt = one.felt(seconds);
        let corners = Corners::of(&felt);

        for (under, (other, _)) in cloths
            .iter()
            .enumerate()
            .filter(|(other, _)| is_met(*other))
        {
            let from = near(other.origin, one.origin);
            let upon = felt.upon_another(&corners, &other.felt(seconds), from);

            if !upon.is_empty() {
                laid.push(Laid {
                    over,
                    under,
                    from,
                    upon,
                });
            }
        }
    }

    laid
}

fn part_from_one_another(cloths: &mut [(&mut Hung, Around<'_>)], turns: &[Turns], laid: &[Laid]) {
    for Laid {
        over,
        under,
        from,
        upon,
    } in laid
    {
        let Ok([(one, _), (other, _)]) = cloths.get_disjoint_mut([*over, *under]) else {
            continue;
        };

        let friction = one.wears.friction;
        let mut below = other.side(&turns[*under].before);

        one.side(&turns[*over].before)
            .parts_from(&mut below, *from, upon, friction);
    }
}

pub fn go_on_together(cloths: &mut [(&mut Hung, Around<'_>)]) {
    if cloths
        .iter()
        .all(|(hung, around)| hung.goes_on_as_before(around))
    {
        for (hung, _) in cloths {
            hung.stays_as_it_is();
        }

        return;
    }

    let mut turns = Vec::with_capacity(cloths.len());

    for (hung, around) in cloths.iter_mut() {
        hung.gets_ready(around);
        turns.push(hung.steps_through(around));
    }

    let laid = laid_over_one_another(cloths);

    for turn in 0..TURNS_A_STEP {
        let share = (turn + 1) as f32 / TURNS_A_STEP as f32;

        for ((hung, _), turns) in cloths.iter_mut().zip(&mut turns) {
            hung.hangs_freely(turns, share);
        }

        part_from_one_another(cloths, &turns, &laid);

        for ((hung, around), turns) in cloths.iter_mut().zip(&turns) {
            hung.is_kept_out(turns, around, share);
        }
    }

    for (hung, around) in cloths {
        hung.has_gone_on(around);
    }
}

fn near(at: DVec3, origin: DVec3) -> Vec3 {
    (at - origin).as_vec3()
}

fn whole_metres(at: DVec3) -> DVec3 {
    at.round()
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
        let area = scale * scale;

        let mut at: Vec<Vec3> = weave
            .at_rest()
            .iter()
            .map(|corner| near(stands.transform_point3(corner.as_dvec3()), origin))
            .collect();
        let mut lightness: Vec<f32> = weave
            .areas
            .iter()
            .map(|own| 1.0 / (own.max(LIGHTEST_AREA) * area * wears.weighs))
            .collect();

        let pins: Vec<Pinned> = weave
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
        }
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

    pub fn goes_on(&mut self, around: &Around<'_>) {
        go_on_together(&mut [(self, *around)]);
    }

    fn stays_as_it_is(&mut self) {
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

        self.holders_were = std::mem::replace(&mut self.holders, around.holders.to_vec());
        self.limbs = around.limbs.to_vec();
        self.nearby = around.nearby.to_vec();

        if self.is_still() {
            self.still_for = self.still_for.saturating_add(1);
        } else {
            self.still_for = 0;
            self.stood.clone_from(&self.at);
        }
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
            && self.holders == around.holders
            && self.limbs == around.limbs
            && self.nearby == around.nearby
    }

    pub fn meets_cloths(&self) -> bool {
        self.wears.meets_cloths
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

    fn is_carried_with(&mut self, holders: &[DAffine3]) {
        let to = holders
            .first()
            .map_or(self.origin, |holder| whole_metres(holder.translation));

        for (corner, by) in self.carried_by.iter().enumerate() {
            let by = holders[*by as usize] * self.holders[*by as usize].inverse();
            let at = by.transform_point3(self.origin + self.at[corner].as_dvec3());

            self.at[corner] = near(at, to);
            self.speeds[corner] = by
                .transform_vector3(self.speeds[corner].as_dvec3())
                .as_vec3();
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
            gives(GIVES_ALONG_A_THREAD),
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
        };
        let touching = meets.solids(&self.at, &self.speeds, &self.lightness, around.nearby);
        let across = meets.thin_solids(
            (&self.at, &self.speeds),
            &self.weave.triangles,
            self.weave.longest_thread * self.scale,
            around.nearby,
        );
        let limbs = meets.limbs(&self.at, &self.speeds, &self.lightness, around.limbs);

        let gusts = Gusts::about(self.origin, &around.blowing);
        let blows: Vec<Vec3> = self
            .weave
            .triangles
            .iter()
            .map(|corners| {
                gusts.at(corners
                    .map(|corner| self.at[corner as usize])
                    .iter()
                    .sum::<Vec3>()
                    / 3.0)
            })
            .collect();

        let folded = if self.wears.meets_itself {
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
            limbs,
            folded,
            blows,
            before: Vec::new(),
        }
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
        }
    }

    fn side<'a>(&'a mut self, before: &'a [Vec3]) -> Side<'a> {
        Side {
            at: &mut self.at,
            before,
            lightness: &self.lightness,
            weave: &self.weave,
            yields: self.wears.meets_cloths,
        }
    }

    fn hangs_freely(&mut self, turns: &mut Turns, share: f32) {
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
            (&self.threads, threads_give),
        ] {
            pulled(
                &mut self.at,
                &self.lightness,
                threads.iter(),
                self.scale,
                gives,
            );
        }

        pulled(
            &mut self.at,
            &self.lightness,
            self.threads.iter().rev(),
            self.scale,
            threads_give,
        );
        self.is_kept_on_its_tethers();

        let friction = self.wears.friction;

        self.side(&turns.before)
            .parts_from_itself(&turns.folded, friction);
    }

    fn is_kept_out(&mut self, turns: &Turns, around: &Around<'_>, share: f32) {
        self.is_kept_out_across(&turns.before, &turns.across, turns.seconds);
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

        for ((speed, at), before) in self.speeds.iter_mut().zip(&self.at).zip(&turns.before) {
            *speed = (*at - *before) / turns.seconds;
        }
    }

    fn falls_and_is_blown(&mut self, blows: &[Vec3], drifts: Vec3, seconds: f32) {
        let presses =
            0.5 * KILOGRAMS_OF_A_CUBIC_METRE_OF_AIR * self.wears.drag * seconds / self.wears.weighs;

        if presses > 0.0 {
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

        for (speed, lightness) in self.speeds.iter_mut().zip(&self.lightness) {
            if *lightness == 0.0 {
                continue;
            }

            let own = (*speed + GRAVITY * seconds - drifts) * kept;

            *speed = drifts + own.clamp_length_max(FASTEST);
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

    fn is_kept_out_across(&mut self, before: &[Vec3], across: &[Across], seconds: f32) {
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
                .zip(&self.carried_by)
                .map(|((was, is), by)| {
                    let [were, are] = &carries[*by as usize];

                    were.transform_point3(was.as_dvec3())
                        .lerp(are.transform_point3(is.as_dvec3()), f64::from(share))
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
