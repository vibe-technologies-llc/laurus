mod chains;
#[cfg(test)]
mod tests;
mod trailed;

use std::{collections::VecDeque, mem, sync::Arc};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    query::{With, Without},
    world::World,
};
use glam::{Affine3A, DAffine3, DQuat, DVec3, Quat, Vec3};
use laurus_core::span;
use laurus_physics::{
    Blowing, Bulk, Capsule, Contour, Kin, Led, Nearby, Past, Physics, Plane, Trail, Trailed,
    Trails, apart_at_rest, blown_through_at, kept_apart, leaps, who_walks, winds_laid_out,
};
use laurus_scene::{Between, Clock, Id};
use rayon::prelude::*;

use self::chains::{Chains, Moved, Stood};
pub use self::trailed::Hung;
use super::{GoesOnAlone, HeldAt, Posture, Swing, shown_now, stands_now};
use crate::{
    cloths::{Blows, Eyes, Limb, framed, it_and_all_above},
    game::STEP,
    ragdolls::limbs_of,
    regions::Afar,
    shelter::Sheltered,
};

const LENGTHS_ONE_IS_SEEN_TO_SWING_FROM: f64 = 120.0;
const NEAREST_ONE_IS_LEFT_ALONE_FROM: f64 = 10.0;
const SHARE_NEARER_ONE_LEFT_ALONE_COMES_BACK_AT: f64 = 0.9;
const LONGEST_A_CLIP_IS_LOOKED_AT_IN_PASSING: f32 = 0.25;
const SHARE_OF_A_SCALE_THAT_IS_ROUNDING: f64 = 1e-4;
const METRES_OF_THE_MODEL_A_CHAIN_IS_LONGER_THAN_TO_MEET_SOLIDS: f32 = 0.25;
const METRES_LOOKED_AROUND_A_CHAIN: f64 = 0.5;
const STEPS_A_POSE_IS_AHEAD_OF_WHAT_SWINGS: f64 = 1.0;
const TURNS_ONE_CHAIN_FLUTTERS_APART_FROM_THE_NEXT: f64 = 0.381_966;

#[derive(Clone, Copy, Debug, Default)]
struct Airs {
    blowing: Blowing,
    stream: DVec3,
}

struct AStep {
    number: f64,
    is_limp: bool,
    figure: Option<DAffine3>,
    airs: Airs,
    nearby: Vec<Nearby>,
    is_in_a_plane: bool,
}

struct Swung {
    trail: Option<Trail>,
    was: Vec<Quat>,
    is: Vec<Quat>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Looked {
    at: f32,
    by: f32,
}

struct Swinging {
    chains: Chains,
    limbs: Vec<Limb>,
    lie_as_limbs: Vec<bool>,
    long: f64,
    scale: f64,
    apart: Vec<Vec<f32>>,
    rests: Vec<Vec<DVec3>>,
    near: Vec<Nearby>,
    seed: f64,
    swung: Vec<Swung>,
    waits: Vec<Option<Trailed>>,
    steps: VecDeque<AStep>,
    stood: Vec<Affine3A>,
    figure: DAffine3,
    goes_by: DVec3,
    felt_at: DAffine3,
    shown_at: f64,
    has_felt_a_step: bool,
    is_told_anew: bool,
    is_left_alone: bool,
    was_limp: bool,
    looked: Option<Looked>,
}

#[derive(Default, Component)]
pub struct Swings(Option<Box<Swinging>>);

#[derive(Clone, Copy)]
struct Now {
    at: f64,
    share: f32,
    figure: DAffine3,
    is_limp: bool,
    is_left_alone: bool,
}

#[derive(Clone, Copy)]
struct Within<'a> {
    stood: Stood<'a>,
    figure: DAffine3,
    is_limp: bool,
    airs: Airs,
    nearby: &'a [Nearby],
    is_in_a_plane: bool,
}

struct Way {
    at: DVec3,
    turned: DQuat,
    bones: Vec<Vec3>,
}

#[derive(Clone, Copy)]
struct Seen {
    facing: Quat,
    begins: Quat,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Goes {
    ToRest,
    AStep,
    AsItHung,
}

fn turned(figure: &DAffine3) -> DQuat {
    figure.to_scale_rotation_translation().1.normalize()
}

fn scale_of(figure: &DAffine3) -> f64 {
    figure.matrix3.x_axis.length()
}

fn between(was: &DAffine3, is: &DAffine3, share: f64) -> DAffine3 {
    if was == is {
        return *is;
    }

    let [(size, turned, at), (size_after, turned_after, at_after)] =
        [was, is].map(DAffine3::to_scale_rotation_translation);

    DAffine3::from_scale_rotation_translation(
        size.lerp(size_after, share),
        turned.slerp(turned_after, share).normalize(),
        at.lerp(at_after, share),
    )
}

impl Swing {
    fn trails(&self, scale: f64) -> Trails {
        Trails {
            stiff: f64::from(self.stiff),
            weighs: f64::from(self.weighs),
            slowed: f64::from(self.slowed),
            drag: f64::from(self.drag),
            thick: f64::from(self.thick) * scale,
            most: f64::from(self.most).to_radians(),
        }
    }
}

impl Swung {
    fn still(bones: usize) -> Self {
        Self {
            trail: None,
            was: vec![Quat::IDENTITY; bones],
            is: vec![Quat::IDENTITY; bones],
        }
    }

    fn at_a_share(&self, share: f32) -> impl Iterator<Item = Quat> {
        self.was
            .iter()
            .zip(&self.is)
            .map(move |(was, is)| was.slerp(*is, share))
    }
}

fn of_a_share(bends: Vec<Quat>, share: f32) -> Vec<Quat> {
    if share >= 1.0 {
        return bends;
    }

    bends
        .into_iter()
        .map(|bend| Quat::IDENTITY.slerp(bend, share))
        .collect()
}

impl Seen {
    fn in_the_world(&self, turned: Quat) -> Quat {
        self.facing * turned * self.begins.inverse() * self.facing.inverse()
    }

    fn in_the_model(&self, turned: Quat) -> Quat {
        self.facing.inverse() * turned * self.facing * self.begins
    }
}

impl Airs {
    fn are_still(&self) -> bool {
        self.blowing.is_still() && self.stream == DVec3::ZERO
    }
}

impl Way {
    fn of(chains: &Chains, strand: usize, within: &Within<'_>, begins: &Moved) -> Self {
        let Within { stood, figure, .. } = within;
        let into_the_world = figure.matrix3.as_mat3();
        let since_rest = begins.turned * chains.turned_since_rest(strand, stood);

        Self {
            at: figure.transform_point3(begins.at(chains.begins_at(strand, stood)).as_dvec3()),
            turned: turned(figure) * since_rest.as_dquat(),
            bones: chains
                .alongs(strand, stood, begins)
                .into_iter()
                .map(|along| into_the_world * along)
                .collect(),
        }
    }

    fn led<'a>(
        &'a self,
        limbs: &'a [Capsule],
        apart: &'a [f32],
        within: &Within<'a>,
        (flutters_from, nearby): (f64, &'a [Nearby]),
    ) -> Led<'a> {
        Led {
            seconds: STEP.as_secs_f64(),
            at: self.at,
            turned: self.turned,
            bones: &self.bones,
            limbs,
            apart,
            blowing: within.airs.blowing,
            stream: within.airs.stream,
            flutters_from,
            nearby,
            is_in_a_plane: within.is_in_a_plane,
        }
    }

    fn joints(&self) -> Vec<DVec3> {
        std::iter::once(self.at)
            .chain(self.bones.iter().scan(self.at, |from, along| {
                *from += along.as_dvec3();

                Some(*from)
            }))
            .collect()
    }
}

fn seed_of(world: &World, figure: Entity) -> f64 {
    let Some(id) = world.get::<Id>(figure) else {
        return 0.0;
    };

    let mixed = id
        .to_string()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |mixed, byte| {
            (mixed ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });

    (mixed >> 11) as f64 / (1_u64 << 53) as f64
}

fn limbs_within(limbs: &[Limb], within: &Within<'_>) -> Vec<Capsule> {
    let scale = scale_of(&within.figure);

    limbs
        .iter()
        .map(|limb| {
            let ends = [Vec3::ZERO, limb.reaches].map(|end| {
                within
                    .figure
                    .transform_point3(within.stood.point(limb.joint, end).as_dvec3())
            });

            Capsule::standing(ends, f64::from(limb.round) * scale)
        })
        .collect()
}

impl Swinging {
    fn anew(world: &World, figure: Entity, chains: Chains) -> Self {
        let every_limb = limbs_of(world, figure);

        let lie_as_limbs = (0..chains.strands.len())
            .map(|strand| {
                chains
                    .joints_of(strand)
                    .any(|joint| every_limb.iter().any(|limb| limb.joint == joint))
            })
            .collect();
        let limbs = every_limb
            .into_iter()
            .filter(|limb| !chains.swings(limb.joint))
            .collect();
        let swung = chains
            .strands
            .iter()
            .map(|strand| Swung::still(strand.bones.len()))
            .collect();
        let long = (0..chains.strands.len())
            .map(|strand| chains.how_long(strand))
            .fold(0.0, f32::max);

        Self {
            limbs,
            lie_as_limbs,
            long: f64::from(long),
            scale: 0.0,
            apart: Vec::new(),
            rests: Vec::new(),
            near: Vec::new(),
            seed: seed_of(world, figure),
            swung,
            waits: Vec::new(),
            steps: VecDeque::new(),
            stood: Vec::new(),
            figure: DAffine3::IDENTITY,
            goes_by: DVec3::ZERO,
            felt_at: DAffine3::IDENTITY,
            shown_at: 0.0,
            has_felt_a_step: false,
            is_told_anew: true,
            is_left_alone: false,
            was_limp: false,
            looked: None,
            chains,
        }
    }

    fn follows_the_scale(&mut self, figure: &DAffine3) {
        let scale = scale_of(figure);

        if (scale - self.scale).abs() <= scale * SHARE_OF_A_SCALE_THAT_IS_ROUNDING {
            return;
        }

        let within = Within {
            stood: Stood::still(self.chains.rest()),
            figure: DAffine3::from_scale(DVec3::splat(scale)),
            is_limp: false,
            airs: Airs::default(),
            nearby: &[],
            is_in_a_plane: false,
        };
        let limbs = limbs_within(&self.limbs, &within);
        let ways: Vec<Way> = (0..self.chains.strands.len())
            .map(|strand| Way::of(&self.chains, strand, &within, &Moved::NOWHERE))
            .collect();

        self.apart = ways
            .iter()
            .zip(&self.chains.strands)
            .map(|(way, of)| {
                let thick = self.chains.said[of.said].trails(scale).thick;

                apart_at_rest(way.at, &way.bones, &limbs, thick)
            })
            .collect();
        self.rests = ways.iter().map(Way::joints).collect();
        self.scale = scale;
    }

    fn is_told(&mut self, said: &[&Swing]) {
        let both = || self.chains.said.iter().zip(said);

        if both().all(|(was, is)| was == *is) {
            return;
        }

        if both().any(|(was, is)| was.thick.total_cmp(&is.thick).is_ne()) {
            self.scale = 0.0;
        }

        self.chains.said = said.iter().map(|swing| (*swing).clone()).collect();
        self.is_told_anew = true;
    }

    fn goes(&mut self, within: &Within<'_>, goes: Goes) {
        self.follows_the_scale(&within.figure);

        let limbs = limbs_within(&self.limbs, within);
        let facing = turned(&within.figure).as_quat();
        let mut moved: Vec<Moved> = Vec::new();
        let mut ways: Vec<Option<Way>> = Vec::new();

        for (strand, of) in self.chains.strands.iter().enumerate() {
            let meets = self.meets(strand, within.is_limp);
            let stood = &within.stood;
            let swing = &self.chains.said[of.said];
            let swung = &mut self.swung[strand];
            let begins = self.chains.begins(strand, &moved);

            let is_led = within.is_limp && self.lie_as_limbs[strand];

            if is_led || swing.share <= 0.0 {
                *swung = Swung::still(of.bones.len());
                ways.push(None);

                let turns = vec![begins.turned; of.bones.len()];

                self.chains
                    .moves(strand, stood, &begins, &turns, &mut moved);

                continue;
            }

            let trails = swing.trails(self.scale);
            let way = Way::of(&self.chains, strand, within, &begins);
            let led = way.led(
                &limbs,
                &self.apart[strand],
                within,
                (
                    self.seed + strand as f64 * TURNS_ONE_CHAIN_FLUTTERS_APART_FROM_THE_NEXT,
                    if meets { within.nearby } else { &[] },
                ),
            );

            let seen = Seen {
                facing,
                begins: begins.turned,
            };

            let trail = match goes {
                Goes::ToRest => Trail::settled(&trails, &led),

                Goes::AStep => {
                    let mut trail = swung.trail.take().unwrap_or_else(|| {
                        let turns: Vec<Quat> = self
                            .chains
                            .turns(strand, stood, &begins, swung.is.iter().copied())
                            .into_iter()
                            .map(|turned| seen.in_the_world(turned))
                            .collect();

                        Trail::turned_as(&led, &turns)
                    });

                    trail.goes_on(&trails, &led);
                    trail
                }

                Goes::AsItHung => self
                    .waits
                    .get(strand)
                    .and_then(Option::as_ref)
                    .and_then(|hung| Trail::goes_on_as(&led, hung))
                    .unwrap_or_else(|| Trail::settled(&trails, &led)),
            };

            let turns: Vec<Quat> = trail
                .turns(&way.bones)
                .into_iter()
                .map(|turned| seen.in_the_model(turned))
                .collect();
            let is = self.chains.bends(strand, stood, &begins, &turns);

            *swung = Swung {
                was: if goes == Goes::AStep {
                    mem::take(&mut swung.is)
                } else {
                    is.clone()
                },
                is,
                trail: Some(trail),
            };
            ways.push(Some(way));

            self.chains
                .moves(strand, stood, &begins, &turns, &mut moved);
        }

        if self.are_kept_apart(&ways) {
            self.lays_out(within, goes, &ways);
        }

        self.felt_at = within.figure;
        self.is_told_anew = false;
    }

    fn meets(&self, strand: usize, is_limp: bool) -> bool {
        let swing = &self.chains.said[self.chains.strands[strand].said];

        swing.meets_solids
            && swing.share > 0.0
            && (is_limp
                || self.chains.how_long(strand)
                    > METRES_OF_THE_MODEL_A_CHAIN_IS_LONGER_THAN_TO_MEET_SOLIDS)
    }

    fn are_kept_apart(&mut self, ways: &[Option<Way>]) -> bool {
        let scale = self.scale;
        let chains = &self.chains;

        let mut kin: Vec<Kin<'_>> = self
            .swung
            .iter_mut()
            .zip(ways)
            .zip(&self.rests)
            .zip(&chains.strands)
            .filter_map(|(((swung, way), rests), of)| {
                let swing = &chains.said[of.said];

                Some(Kin {
                    trail: swung.trail.as_mut().filter(|_| swing.apart)?,
                    hangs: swing.trails(scale),
                    bones: &way.as_ref()?.bones,
                    rests,
                })
            })
            .collect();

        if kin.len() < 2 {
            return false;
        }

        kept_apart(&mut kin, STEP.as_secs_f64());

        true
    }

    fn lays_out(&mut self, within: &Within<'_>, goes: Goes, ways: &[Option<Way>]) {
        let facing = turned(&within.figure).as_quat();
        let mut moved: Vec<Moved> = Vec::new();

        for (strand, way) in ways.iter().enumerate() {
            let stood = &within.stood;
            let begins = self.chains.begins(strand, &moved);
            let swung = &mut self.swung[strand];

            let Some((way, trail)) = way.as_ref().zip(swung.trail.as_ref()) else {
                let turns = vec![begins.turned; self.chains.strands[strand].bones.len()];

                self.chains
                    .moves(strand, stood, &begins, &turns, &mut moved);

                continue;
            };

            let seen = Seen {
                facing,
                begins: begins.turned,
            };
            let turns: Vec<Quat> = trail
                .turns(&way.bones)
                .into_iter()
                .map(|turned| seen.in_the_model(turned))
                .collect();

            swung.is = self.chains.bends(strand, stood, &begins, &turns);

            if goes != Goes::AStep {
                swung.was.clone_from(&swung.is);
            }

            self.chains
                .moves(strand, stood, &begins, &turns, &mut moved);
        }
    }

    fn is_at_rest(&self) -> bool {
        !self.is_told_anew
            && self
                .swung
                .iter()
                .all(|swung| swung.trail.as_ref().is_none_or(Trail::is_at_rest))
    }

    fn stays_as_it_is(&mut self) {
        for swung in &mut self.swung {
            swung.was.clone_from(&swung.is);
        }
    }

    fn drops_what_it_did_not_see(&mut self) {
        self.steps.clear();
        self.stays_as_it_is();

        for swung in &mut self.swung {
            swung.trail = None;
        }
    }

    fn hangs_again(&mut self, hung: Hung) {
        self.waits = hung.0;
        self.stood.clear();
    }

    fn begins(&mut self, now: &Now, stands: &[Affine3A]) {
        let within = Within {
            stood: Stood::still(stands),
            figure: now.figure,
            is_limp: now.is_limp,
            airs: Airs::default(),
            nearby: &[],
            is_in_a_plane: false,
        };
        let has_hung = !self.waits.is_empty();

        self.figure = now.figure;
        self.steps.clear();
        self.goes(
            &within,
            if has_hung {
                Goes::AsItHung
            } else {
                Goes::ToRest
            },
        );
        self.waits.clear();
        self.was_limp = now.is_limp;
        self.has_felt_a_step = has_hung;
    }

    fn is_turned_under_what_hangs(&mut self) {
        for trail in self
            .swung
            .iter_mut()
            .filter_map(|swung| swung.trail.as_mut())
        {
            trail.does_not_turn_along();
        }
    }

    fn feels(
        &mut self,
        step: &AStep,
        now: &Now,
        (was, is): (&[Affine3A], &[Affine3A]),
        leapt: Option<&[Affine3A]>,
    ) {
        let passed = now.at - self.shown_at;
        let share = if passed > 0.0 {
            ((step.number - self.shown_at) / passed).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let is_of_another_stance = step.is_limp != now.is_limp;

        let share = if is_of_another_stance { 0.0 } else { share };
        let within = Within {
            stood: leapt.filter(|_| !is_of_another_stance).map_or(
                Stood {
                    was,
                    is,
                    share: if was == is { 1.0 } else { share as f32 },
                },
                Stood::still,
            ),
            figure: step
                .figure
                .unwrap_or_else(|| between(&self.figure, &now.figure, share)),
            is_limp: step.is_limp,
            airs: step.airs,
            nearby: &step.nearby,
            is_in_a_plane: step.is_in_a_plane,
        };

        if mem::replace(&mut self.was_limp, step.is_limp) != step.is_limp {
            self.is_turned_under_what_hangs();
        }

        if !mem::replace(&mut self.has_felt_a_step, true) && !step.airs.are_still() {
            self.goes(&within, Goes::ToRest);

            return;
        }

        let nothing_moves_it = leapt.is_none()
            && was == is
            && within.figure == self.felt_at
            && step.airs.are_still()
            && step.nearby == self.near
            && self.is_at_rest();

        if nothing_moves_it {
            self.stays_as_it_is();
        } else {
            self.goes(&within, Goes::AStep);
            self.near.clone_from(&step.nearby);
        }
    }

    fn is_followed_to(&mut self, now: &Now) {
        let steps = now.at - self.shown_at;

        if steps <= 0.0 || now.figure == self.figure {
            self.goes_by = DVec3::ZERO;

            return;
        }

        let goes_by = (now.figure.translation - self.figure.translation) / steps;
        let turns = turned(&now.figure) * turned(&self.figure).inverse();
        let turns_by = DQuat::IDENTITY.slerp(turns, steps.recip().min(1.0));

        if leaps(goes_by - self.goes_by, turns_by) {
            self.figure = now.figure;
        }

        self.goes_by = goes_by;
    }

    fn follows(
        &mut self,
        now: &Now,
        stands: &[Affine3A],
        as_it_leapt: impl Fn(f64) -> Option<Vec<Affine3A>>,
    ) -> Option<Vec<Affine3A>> {
        let was = mem::take(&mut self.stood);
        let is_new = was.len() != stands.len();
        let is_as_it_was = was == stands && self.is_at_rest();

        if is_new {
            self.begins(now, stands);
        } else if now.is_left_alone || self.is_left_alone {
            self.drops_what_it_did_not_see();
        }

        self.is_left_alone = now.is_left_alone;
        self.is_followed_to(now);

        while let Some(step) = self.steps.pop_front_if(|step| step.number <= now.at) {
            let leapt = as_it_leapt(step.number + STEPS_A_POSE_IS_AHEAD_OF_WHAT_SWINGS);

            self.feels(&step, now, (&was, stands), leapt.as_deref());
        }

        let has_moved = self.swung.iter().any(|swung| swung.was != swung.is);

        self.stood = was;
        self.stood.clear();
        self.stood.extend_from_slice(stands);
        self.figure = now.figure;
        self.shown_at = now.at;

        (is_new || has_moved || !is_as_it_was).then(|| self.shown(now, stands))
    }

    fn shown(&self, now: &Now, stands: &[Affine3A]) -> Vec<Affine3A> {
        let within = Within {
            stood: Stood::still(stands),
            figure: now.figure,
            is_limp: now.is_limp,
            airs: Airs::default(),
            nearby: &[],
            is_in_a_plane: false,
        };
        let limbs = limbs_within(&self.limbs, &within);
        let facing = turned(&now.figure).as_quat();

        self.laid(stands, |strand, begins| {
            let of_it = self.chains.said[self.chains.strands[strand].said].share;
            let swung = &self.swung[strand];
            let bends: Vec<Quat> = swung.at_a_share(now.share).collect();

            let Some(trail) = &swung.trail else {
                return of_a_share(bends, of_it);
            };

            let stood = &within.stood;
            let seen = Seen {
                facing,
                begins: begins.turned,
            };

            let turns: Vec<Quat> = self
                .chains
                .turns(strand, stood, begins, bends.iter().copied())
                .into_iter()
                .map(|turned| seen.in_the_world(turned))
                .collect();
            let way = Way::of(&self.chains, strand, &within, begins);
            let led = way.led(&limbs, &self.apart[strand], &within, (0.0, &[]));

            let bends = trail
                .turned_clear_of_limbs(&led, &turns)
                .map_or(bends, |clear| {
                    let turns: Vec<Quat> = clear
                        .into_iter()
                        .map(|turned| seen.in_the_model(turned))
                        .collect();

                    self.chains.bends(strand, stood, begins, &turns)
                });

            of_a_share(bends, of_it)
        })
    }

    fn laid(
        &self,
        stands: &[Affine3A],
        bends: impl Fn(usize, &Moved) -> Vec<Quat>,
    ) -> Vec<Affine3A> {
        let stood = Stood::still(stands);
        let mut moved: Vec<Moved> = Vec::new();

        for strand in 0..self.chains.strands.len() {
            let begins = self.chains.begins(strand, &moved);
            let turns = self
                .chains
                .turns(strand, &stood, &begins, bends(strand, &begins));

            self.chains
                .moves(strand, &stood, &begins, &turns, &mut moved);
        }

        self.chains.lays(stands, &moved)
    }

    fn looks_on(&mut self, looked_at: Option<f32>) -> Option<f32> {
        let before = self.looked;
        let by = looked_at.zip(before).map(|(at, before)| {
            let by = at - before.at;

            if by < 0.0 { before.by } else { by }
        });

        self.looked = looked_at.map(|at| Looked {
            at,
            by: by.unwrap_or(0.0),
        });

        by.filter(|by| (0.0..=LONGEST_A_CLIP_IS_LOOKED_AT_IN_PASSING).contains(by))
    }

    fn holds_still(
        &mut self,
        figure: DAffine3,
        stands: &[Affine3A],
        passed: Option<f32>,
    ) -> Option<Vec<Affine3A>> {
        let is_as_it_was = self.stood == stands && self.figure == figure && !self.is_told_anew;
        let passed = passed.filter(|passed| *passed > 0.0 && self.stood.len() == stands.len());

        if is_as_it_was && passed.is_none() {
            return None;
        }

        let at =
            self.shown_at + passed.map_or(0.0, |passed| f64::from(passed / STEP.as_secs_f32()));
        let now = Now {
            at,
            share: at.fract() as f32,
            figure,
            is_limp: false,
            is_left_alone: false,
        };

        if passed.is_none() {
            self.stood.clear();
        }

        let steps = (self.shown_at.floor() as u64 + 1)..=(at.floor() as u64);

        self.steps = steps
            .map(|number| AStep {
                number: number as f64,
                is_limp: now.is_limp,
                figure: Some(figure),
                airs: Airs::default(),
                nearby: Vec::new(),
                is_in_a_plane: false,
            })
            .collect();
        self.follows(&now, stands, |_| None)
    }

    fn middle_at(&self, truly: &DAffine3) -> Option<DVec3> {
        let begins = self
            .chains
            .strands
            .first()
            .map(|_| self.chains.begins_at(0, &Stood::still(self.chains.rest())))?;

        Some(truly.transform_point3(begins.as_dvec3()))
    }

    fn catches_the_wind(&self) -> bool {
        self.chains.said.iter().any(|swing| swing.drag > 0.0)
    }
}

impl Swings {
    pub fn hung(&self) -> Option<Hung> {
        let swinging = self.0.as_ref()?;
        let hung: Vec<_> = swinging
            .swung
            .iter()
            .map(|swung| swung.trail.as_ref().map(Trail::trailed))
            .collect();

        hung.iter().any(Option::is_some).then_some(Hung(hung))
    }

    pub fn feels_the_wind(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|swinging| !swinging.is_left_alone && swinging.catches_the_wind())
    }

    pub fn middle_of(&self, world: &World, figure: Entity) -> Option<DVec3> {
        self.0
            .as_ref()?
            .middle_at(&framed(&stands_now(world, figure)))
    }
}

fn what_is_near(world: &World, figure: Entity, truly: &DAffine3) -> Vec<Nearby> {
    let Some((swinging, posture)) = world
        .get::<Swings>(figure)
        .and_then(|swings| swings.0.as_deref())
        .zip(world.get::<Posture>(figure))
    else {
        return Vec::new();
    };

    if posture.settled().len() != swinging.chains.rest().len() {
        return Vec::new();
    }

    let stood = Stood::still(posture.settled());
    let scale = scale_of(truly);
    let is_limp = posture.is_limp();

    let region = (0..swinging.chains.strands.len())
        .filter(|strand| swinging.meets(*strand, is_limp))
        .map(|strand| {
            let swing = &swinging.chains.said[swinging.chains.strands[strand].said];
            let begins = swinging.chains.begins_at(strand, &stood);

            let at = truly.transform_point3(begins.as_dvec3());
            let reaches = f64::from(swinging.chains.how_long(strand) + swing.thick) * scale
                + METRES_LOOKED_AROUND_A_CHAIN;

            [at - reaches, at + reaches]
        })
        .reduce(|[least, most], [low, high]| [least.min(low), most.max(high)]);
    let Some(region) = region else {
        return Vec::new();
    };
    let carrier = who_walks(world, figure).unwrap_or(figure);

    world
        .resource::<Physics>()
        .nearby(region, Past::default(), |owner| {
            it_and_all_above(world, owner).any(|above| above == carrier)
        })
}

pub fn swings_feel_a_step(world: &mut World) {
    let mut figures = world.query_filtered::<(Entity, &Swings), Without<Afar>>();

    let figures: Vec<Entity> = figures
        .iter(world)
        .filter(|(_, swings)| {
            swings
                .0
                .as_ref()
                .is_some_and(|swinging| !swinging.is_left_alone)
        })
        .map(|(entity, _)| entity)
        .collect();

    if figures.is_empty() {
        return;
    }

    let number = (world.resource::<Clock>().steps + 1) as f64;
    let blowing = world.resource::<Blows>().blowing();
    let winds = winds_laid_out(world);
    let is_in_a_plane = Plane::of_the_world(world).is_some();

    for entity in figures {
        let truly = framed(&stands_now(world, entity));
        let is_led_by_steps =
            it_and_all_above(world, entity).any(|above| world.get::<Between>(above).is_some());
        let share_of_the_wind = world
            .get::<Sheltered>(entity)
            .and_then(Sheltered::share_of_the_wind)
            .unwrap_or(1.0);
        let stream = world
            .get::<Swings>(entity)
            .filter(|_| !winds.is_empty())
            .and_then(|swings| swings.0.as_ref()?.middle_at(&truly))
            .map_or(DVec3::ZERO, |at| blown_through_at(world, &winds, at));

        let step = AStep {
            number,
            is_limp: world.get::<Posture>(entity).is_some_and(Posture::is_limp),
            figure: is_led_by_steps.then_some(truly),
            airs: Airs {
                blowing: Blowing {
                    velocity: blowing.velocity * share_of_the_wind,
                    ..blowing
                },
                stream,
            },
            nearby: what_is_near(world, entity, &truly),
            is_in_a_plane,
        };

        if let Some(mut swings) = world.get_mut::<Swings>(entity)
            && let Some(swinging) = &mut swings.0
        {
            swinging.steps.push_back(step);
        }
    }
}

fn said_of_each(world: &mut World) -> EntityHashMap<Vec<Swing>> {
    let mut held = world.query::<(Entity, &Swing, &ChildOf, Option<&Id>)>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one, .., one_id), (other, .., id)| one_id.cmp(id).then_with(|| one.cmp(other)));

    let mut said = EntityHashMap::<Vec<Swing>>::default();

    for (_, swing, above, _) in all {
        said.entry(above.parent()).or_default().push(swing.clone());
    }

    said
}

fn swings_are_there(world: &mut World, held_alone: Option<Entity>) {
    let said = said_of_each(world);
    let mut swinging = world.query_filtered::<Entity, With<Swings>>();

    let no_longer: Vec<Entity> = swinging
        .iter(world)
        .filter(|figure| !said.contains_key(figure) || held_alone == Some(*figure))
        .collect();

    for figure in no_longer {
        let mut figure = world.entity_mut(figure);

        figure.remove::<(Swings, Hung)>();

        if let Some(mut posture) = figure.get_mut::<Posture>()
            && posture.bypass_change_detection().swings(None)
        {
            posture.set_changed();
        }
    }

    for (figure, said) in said {
        if held_alone == Some(figure) {
            continue;
        }

        let Some(rig) = world
            .get::<Posture>(figure)
            .map(|posture| Arc::clone(posture.rig()))
        else {
            continue;
        };
        let said: Vec<&Swing> = said.iter().collect();

        let hung = world.entity_mut(figure).take::<Hung>();

        if let Some(mut swings) = world.get_mut::<Swings>(figure)
            && let Some(swinging) = &mut swings.0
            && swinging.chains.are_said_as(&rig, &said)
        {
            swinging.is_told(&said);

            if let Some(hung) = hung {
                swinging.hangs_again(hung);
            }

            continue;
        }

        let chains = Chains::of(&rig, said.into_iter().cloned().collect());
        let mut swinging = Swinging::anew(world, figure, chains);

        if let Some(hung) = hung {
            swinging.hangs_again(hung);
        }

        world
            .entity_mut(figure)
            .insert(Swings(Some(Box::new(swinging))));
    }
}

fn is_seen_to_swing(world: &World, figure: Entity, eyes: &[Eyes], stands: &DAffine3) -> bool {
    let Some(swinging) = world
        .get::<Swings>(figure)
        .and_then(|swings| swings.0.as_ref())
    else {
        return false;
    };
    let Some(at) = swinging.middle_at(stands) else {
        return false;
    };

    let long = swinging.long * scale_of(stands);
    let farthest = (long * LENGTHS_ONE_IS_SEEN_TO_SWING_FROM).max(NEAREST_ONE_IS_LEFT_ALONE_FROM);
    let farthest = if swinging.is_left_alone {
        farthest * SHARE_NEARER_ONE_LEFT_ALONE_COMES_BACK_AT
    } else {
        farthest
    };
    let around = DVec3::splat(long);

    eyes.is_empty()
        || eyes
            .iter()
            .any(|eyes| !eyes.leave_alone([at - around, at + around], farthest))
}

fn how_each_is_seen(world: &mut World) -> EntityHashMap<Now> {
    let clock = *world.resource::<Clock>();
    let at = clock.steps as f64 - 1.0 + f64::from(clock.share_of_a_step);
    let eyes = Eyes::all_in(world);
    let mut figures = world.query_filtered::<(Entity, &Posture), (With<Swings>, Without<Afar>)>();

    figures
        .iter(world)
        .map(|(entity, posture)| {
            let figure = framed(&shown_now(world, entity));

            let now = Now {
                at,
                share: clock.share_of_a_step,
                figure,
                is_limp: posture.is_limp(),
                is_left_alone: !is_seen_to_swing(world, entity, &eyes, &figure),
            };

            (entity, now)
        })
        .collect()
}

fn how_each_is_looked_at(world: &mut World) -> EntityHashMap<(DAffine3, Option<f32>)> {
    let held = world.resource::<HeldAt>().0.clone();
    let alone = *world.resource::<GoesOnAlone>();
    let mut figures = world.query_filtered::<Entity, With<Swings>>();

    let figures: Vec<Entity> = figures.iter(world).collect();

    figures
        .into_iter()
        .map(|figure| {
            let looked_at = held
                .as_ref()
                .filter(|held| {
                    held.of == figure
                        || world
                            .get::<ChildOf>(held.of)
                            .is_some_and(|above| above.parent() == figure)
                })
                .map(|held| held.seconds);
            let passed = world
                .get_mut::<Swings>(figure)
                .and_then(|mut swings| swings.0.as_mut()?.looks_on(looked_at));
            let passed = if alone.of == Some(figure) {
                Some(alone.passed.as_secs_f32())
            } else {
                passed
            };

            (figure, (framed(&stands_now(world, figure)), passed))
        })
        .collect()
}

fn each_is_swung(
    world: &mut World,
    swings_on: impl Fn(Entity, &mut Swinging, &Posture) -> Option<Vec<Affine3A>> + Sync,
) {
    let mut figures = world.query_filtered::<(Entity, &mut Posture, &mut Swings), Without<Afar>>();

    figures
        .iter_mut(world)
        .collect::<Vec<_>>()
        .into_par_iter()
        .for_each_init(
            || span("swing what hangs"),
            |_, (entity, mut posture, mut swings)| {
                let Some(swinging) = &mut swings.0 else {
                    return;
                };

                if let Some(swung) = swings_on(entity, swinging, &posture)
                    && posture.bypass_change_detection().swings(Some(swung))
                {
                    posture.set_changed();
                }
            },
        );
}

pub(super) fn what_hangs_swings(world: &mut World, is_played: bool, held_alone: Option<Entity>) {
    swings_are_there(world, held_alone);

    if is_played {
        let now = how_each_is_seen(world);

        each_is_swung(world, |entity, swinging, posture| {
            swinging.follows(now.get(&entity)?, posture.settled(), |step| {
                posture.settled_as_it_leapt(step)
            })
        });
    } else {
        let looked_at = how_each_is_looked_at(world);

        each_is_swung(world, |entity, swinging, posture| {
            let (figure, passed) = *looked_at.get(&entity)?;

            swinging.holds_still(figure, posture.settled(), passed)
        });
    }
}

pub(crate) fn stands_as_it_falls(world: &World, figure: Entity) -> Option<Vec<Affine3A>> {
    let settled = world.get::<Posture>(figure)?.settled();
    let swinging = world.get::<Swings>(figure)?.0.as_ref()?;

    let falls = (swinging.stood.len() == settled.len()).then(|| {
        swinging.laid(settled, |strand, _| {
            let swung = &swinging.swung[strand];
            let of_it = swinging.chains.said[swinging.chains.strands[strand].said].share;

            if swinging.lie_as_limbs[strand] {
                of_a_share(swung.is.clone(), of_it)
            } else {
                vec![Quat::IDENTITY; swung.is.len()]
            }
        })
    })?;

    Some(falls)
}

fn bulk_of_a_capsule([from, to]: [DVec3; 2], round: f64) -> Bulk {
    let along = to - from;

    Bulk {
        at: from.midpoint(to),
        turned: DQuat::from_rotation_arc(DVec3::Y, along.normalize_or(DVec3::Y)),
        contour: Contour::Capsule {
            half: along.length() * 0.5,
            round,
        },
    }
}

fn strands_said_by(swinging: &Swinging, said: &Swing) -> Vec<usize> {
    (0..swinging.chains.strands.len())
        .filter(|strand| {
            let of = &swinging.chains.said[swinging.chains.strands[*strand].said];

            of.joint == said.joint && of.to == said.to
        })
        .collect()
}

pub(crate) fn what_swings_of(world: &World, entity: Entity) -> Option<[Vec<Bulk>; 2]> {
    let said = world.get::<Swing>(entity)?;
    let figure = world.get::<ChildOf>(entity)?.parent();
    let stands = world.get::<Posture>(figure)?.stood();
    let swinging = world.get::<Swings>(figure)?.0.as_ref()?;

    let framed = framed(&stands_now(world, figure));
    let within = Within {
        stood: Stood::still(stands),
        figure: framed,
        is_limp: false,
        airs: Airs::default(),
        nearby: &[],
        is_in_a_plane: false,
    };
    let thick = said.trails(scale_of(&framed)).thick;

    let bones = strands_said_by(swinging, said)
        .into_iter()
        .flat_map(|strand| {
            let way = Way::of(&swinging.chains, strand, &within, &Moved::NOWHERE);
            let ends = way.bones.iter().scan(way.at, |from, along| {
                let begins = *from;

                *from += along.as_dvec3();

                Some([begins, *from])
            });

            ends.collect::<Vec<_>>()
        })
        .map(|ends| bulk_of_a_capsule(ends, thick))
        .collect();
    let limbs = limbs_within(&swinging.limbs, &within)
        .into_iter()
        .map(|limb| bulk_of_a_capsule(limb.is, limb.round))
        .collect();

    Some([bones, limbs])
}
