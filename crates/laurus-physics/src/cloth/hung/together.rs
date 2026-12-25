use glam::{DVec3, Vec3};

use super::{Around, Hung, Led, RopePiece, TURNS_A_STEP, Turns, near};
use crate::cloth::{
    crossed::{Crossing, Strand, Turned, near_one_another},
    met::Nearby,
    upon::{Corners, Felt, Upon},
};

const METRES_OTHERS_ARE_LOOKED_FOR: f64 = 0.125;
const METRES_A_ROPE_SEES_A_CLOTH_AHEAD: f32 = 0.5;
const MOST_TIMES_THEY_ARE_PARTED_IN_A_TURN: usize = 4;
const METRES_PUSHED_THAT_ARE_LOOKED_AT_AGAIN: f32 = 0.005;

struct Laid {
    over: usize,
    under: usize,
    from: Vec3,
    friction: f32,
    upon: Vec<Upon>,
}

type Together<'a, 'b> = [(&'a mut Hung, Around<'b>)];

fn laid_over_one_another(all: &Together<'_, '_>) -> Vec<Laid> {
    let mut laid = Vec::new();

    for (over, (one, around)) in all.iter().enumerate() {
        let is_met =
            |other: &Hung| !other.weave.is_a_strand() && one.may_meet(other) && !one.is_led();
        let is_another = |under: usize| under != over && is_met(all[under].0);

        if !(0..all.len()).any(is_another) {
            continue;
        }

        let seconds = around.seconds as f32;
        let felt = one.felt(seconds);
        let corners = Corners::of(&felt);

        for (under, (other, _)) in all
            .iter()
            .enumerate()
            .filter(|(under, _)| is_another(*under))
        {
            let from = near(other.origin, one.origin);
            let felt = if one.weave.is_a_strand() {
                Felt {
                    thick: felt.thick + other.wears.thick,
                    farthest_ahead: METRES_A_ROPE_SEES_A_CLOTH_AHEAD,
                    ..felt
                }
            } else {
                felt
            };

            let upon = felt.upon_another(&corners, &other.felt(seconds), from);

            if !upon.is_empty() {
                laid.push(Laid {
                    over,
                    under,
                    from,
                    friction: one.grips(other),
                    upon,
                });
            }
        }
    }

    laid
}

fn part_from_one_another(all: &mut Together<'_, '_>, turns: &[Turns], laid: &[Laid]) {
    for Laid {
        over,
        under,
        from,
        friction,
        upon,
    } in laid
    {
        let Ok([(one, _), (other, _)]) = all.get_disjoint_mut([*over, *under]) else {
            continue;
        };

        let mut below = other.side(&turns[*under].before);

        one.side(&turns[*over].before)
            .parts_from(&mut below, *from, upon, *friction);
    }
}

fn strands_cross(all: &Together<'_, '_>) -> Vec<Crossing> {
    let ropes = || all.iter().filter(|(hung, _)| hung.weave.is_a_strand());
    let any_meets = ropes().any(|(hung, _)| hung.wears.meets_itself || hung.meets_cables());

    let Some((first, around)) = all.first().filter(|_| any_meets) else {
        return Vec::new();
    };

    let origin = first.origin;
    let seconds = around.seconds as f32;

    let [least, most] = ropes()
        .map(|(hung, _)| hung.may_be_in(seconds).map(|end| near(end, origin)))
        .fold(
            [Vec3::INFINITY, Vec3::NEG_INFINITY],
            |[least, most], [low, high]| [least.min(low), most.max(high)],
        );

    let strands: Vec<Strand> = all
        .iter()
        .zip(0..)
        .filter(|((hung, _), _)| hung.weave.is_a_strand() || hung.meets_cloths())
        .flat_map(|((hung, _), of)| hung.strands_about(of, origin))
        .filter(|strand| {
            let [from, to] = strand.at;

            !strand.is_of_a_cloth
                || from.min(to).cmple(most).all() && from.max(to).cmpge(least).all()
        })
        .collect();

    near_one_another(&strands, seconds, |one, other| {
        let [one, other] = [one.of, other.of].map(|of| &*all[of as usize].0);

        one.may_meet(other)
    })
}

fn ends_among(at: &[Vec3], [from, to]: [u32; 2], aside: Vec3) -> [Vec3; 2] {
    [at[from as usize] + aside, at[to as usize] + aside]
}

fn stand_apart(
    all: &mut Together<'_, '_>,
    turns: &[Turns],
    crossings: &[Crossing],
    origin: DVec3,
    share: f32,
) -> f32 {
    let mut farthest = 0.0_f32;

    for crossing in crossings {
        let of = [crossing.of[0] as usize, crossing.of[1] as usize];
        let one = &*all[of[0]].0;
        let other = &*all[of[1]].0;

        let is_one_rope = of[0] == of[1] || one.is_the_same_rope(other);
        let [own, its] = crossing.ends;

        let turned = Turned {
            before: [
                ends_among(&turns[of[0]].before, own, near(one.origin, origin)),
                ends_among(&turns[of[1]].before, its, near(other.origin, origin)),
            ],
            now: [
                ends_among(&one.at, own, near(one.origin, origin)),
                ends_among(&other.at, its, near(other.origin, origin)),
            ],
            lightness: [
                one.lightness_of(own, is_one_rope),
                other.lightness_of(its, is_one_rope),
            ],
        };

        let Some(pushes) = crossing.pushes(&turned, share) else {
            continue;
        };

        for (one, pushed) in pushes.into_iter().enumerate() {
            for (corner, push) in crossing.ends[one].into_iter().zip(pushed) {
                all[of[one]].0.at[corner as usize] += push;
                farthest = farthest.max(push.length());
            }
        }
    }

    farthest
}

pub fn go_on_together(all: &mut Together<'_, '_>) {
    if all
        .iter()
        .all(|(hung, around)| hung.goes_on_as_before(around))
    {
        for (hung, around) in all {
            hung.stays_as_it_is(around);
        }

        return;
    }

    let mut turns = Vec::with_capacity(all.len());

    for (hung, around) in all.iter_mut() {
        hung.gets_ready(around);
        turns.push(hung.steps_through(around));
    }

    let laid = laid_over_one_another(all);
    let crossings = strands_cross(all);
    let origin = all.first().map_or(DVec3::ZERO, |(hung, _)| hung.origin);

    let lie_on_others = crossings
        .iter()
        .flat_map(|crossing| crossing.of)
        .map(|of| of as usize)
        .chain(laid.iter().flat_map(|laid| [laid.over, laid.under]));

    for one in lie_on_others {
        turns[one].lies_on_others = true;
    }

    for turn in 0..TURNS_A_STEP {
        let share = (turn + 1) as f32 / TURNS_A_STEP as f32;

        for ((hung, _), turns) in all.iter_mut().zip(&mut turns) {
            hung.hangs_freely(turns, share);
        }

        part_from_one_another(all, &turns, &laid);

        for _ in 0..MOST_TIMES_THEY_ARE_PARTED_IN_A_TURN {
            let pushed = stand_apart(all, &turns, &crossings, origin, share);

            if pushed < METRES_PUSHED_THAT_ARE_LOOKED_AT_AGAIN {
                break;
            }
        }

        for ((hung, around), turns) in all.iter_mut().zip(&turns) {
            hung.is_kept_out(turns, around, share);
        }
    }

    for (hung, around) in all {
        hung.has_gone_on(around);
    }
}

impl Hung {
    fn lightness_of(&self, [from, to]: [u32; 2], is_one_rope: bool) -> [f32; 2] {
        if is_one_rope || self.gives_way() {
            [self.lightness[from as usize], self.lightness[to as usize]]
        } else {
            [0.0; 2]
        }
    }

    fn is_led(&self) -> bool {
        self.led.is_some()
    }

    fn grips(&self, other: &Self) -> f32 {
        if self.weave.is_a_strand() {
            (self.wears.friction * other.wears.friction).sqrt()
        } else {
            self.wears.friction
        }
    }

    fn is_the_same_rope(&self, other: &Self) -> bool {
        self.piece
            .zip(other.piece)
            .is_some_and(|(one, other)| one.of == other.of)
    }

    pub fn asks_to_meet(&self) -> bool {
        self.gives_way() || self.weave.is_a_strand() && self.wears.meets_itself
    }

    pub fn may_meet(&self, other: &Self) -> bool {
        match [self, other].map(|one| one.weave.is_a_strand()) {
            [true, true] if std::ptr::eq(self, other) || self.is_the_same_rope(other) => {
                self.wears.meets_itself
            }

            [true, true] => self.meets_cables() || other.meets_cables(),
            [false, false] => self.meets_cloths() || other.meets_cloths(),
            [true, false] => self.meets_cables() && other.meets_cloths(),
            [false, true] => self.meets_cloths() && other.meets_cables(),
        }
    }

    fn may_be_in(&self, seconds: f32) -> [DVec3; 2] {
        let [least, most] = self.reach();
        let around = DVec3::splat(
            f64::from(self.wears.thick + self.fastest() * seconds) + METRES_OTHERS_ARE_LOOKED_FOR,
        );

        [least - around, most + around]
    }

    pub fn where_it_meets_others(&self, seconds: f64) -> [DVec3; 2] {
        if self.weave.is_a_strand() {
            self.may_be_in(seconds as f32)
        } else {
            let [least, most] = self.reach();
            let around = DVec3::splat(METRES_OTHERS_ARE_LOOKED_FOR);

            [least - around, most + around]
        }
    }

    pub const fn half_as_thick(&self) -> f64 {
        self.wears.thick as f64
    }

    pub fn lies_as_solids(&self, [least, most]: [DVec3; 2], thicker: f64) -> Vec<Nearby> {
        let corners: Vec<DVec3> = self.how_it_hangs().corners().collect();
        let round = self.half_as_thick() + thicker;

        self.weave
            .strands
            .iter()
            .map(|strand| strand.map(|corner| corners[corner as usize]))
            .filter(|[from, to]| {
                from.min(*to).cmple(most + round).all() && from.max(*to).cmpge(least - round).all()
            })
            .map(|ends| Nearby::of_a_strand(ends, round, self.wears.friction))
            .collect()
    }

    fn strands_about(&self, of: u32, origin: DVec3) -> impl Iterator<Item = Strand> {
        let from = near(self.origin, origin);
        let is_a_strand = self.weave.is_a_strand();
        let piece = self.piece.unwrap_or(RopePiece {
            of: u64::MAX - u64::from(of),
            begins: 0.0,
        });
        let threads = self.weave.threads.iter().chain(&self.weave.slants);

        threads.map(move |thread| {
            let ends = thread.between.map(|corner| corner as usize);

            Strand {
                of,
                ends: thread.between,
                at: ends.map(|corner| self.at[corner] + from),
                speeds: ends.map(|corner| self.speeds[corner]),
                thick: self.wears.thick,
                friction: self.wears.friction,
                is_of_a_cloth: !is_a_strand,
                rope: piece.of,
                along: ends.map(|corner| piece.begins + self.weave.rest[corner].x * self.scale),
            }
        })
    }

    #[must_use]
    pub fn as_it_lies(&self) -> Self {
        let mut lies = Self {
            weave: self.weave.clone(),
            plane: self.plane,
            at: self.at.clone(),
            was: self.at.clone(),
            stood: self.at.clone(),
            speeds: vec![Vec3::ZERO; self.at.len()],
            lightness: vec![0.0; self.at.len()],
            pins: Vec::new(),
            carried_by: Vec::new(),
            tethers: Vec::new(),
            threads: Vec::new(),
            holders_were: Vec::new(),
            holders: Vec::new(),
            limbs: Vec::new(),
            nearby: Vec::new(),
            wears: self.wears,
            scale: self.scale,
            origin: self.origin,
            still_for: 0,
            rests_as_kept: false,
            piece: self.piece,
            led: None,
        };

        lies.is_led_from(self.at.clone(), self.at.clone());
        lies
    }

    pub(super) fn is_led_from(&mut self, from: Vec<Vec3>, to: Vec<Vec3>) {
        self.lightness.fill(0.0);
        self.led = Some(Led { from, to });
    }
}
