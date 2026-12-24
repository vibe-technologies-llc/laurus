use bevy_ecs::entity::Entity;
use glam::{Affine3A, DVec3, Quat, Vec3};
use laurus_asset::Sole;
use laurus_scene::Standing;

use super::holding::Holding;

const TIMES_AS_QUICK_AS_IT_EASES: f32 = 5.0;
const SHARE_OF_THE_TIME_FOR_A_FOOT: f32 = 0.6;
const SETTLED_WITHIN: f32 = 1e-4;
const LEVEL_WITHIN_METRES: f32 = 1e-3;
const LEVEL_WITHIN_DEGREES: f32 = 0.2;
const PLAINLY_NOT_LEVEL_METRES: f32 = 0.02;
const PLAINLY_NOT_LEVEL_DEGREES: f32 = 3.0;
const PUT_ELSEWHERE: f32 = 1.0;
const LEAST_UPRIGHT: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tread {
    pub by: Entity,
    pub joint: usize,
    pub height: f32,
    pub lifted_by: f32,
    pub farthest: f32,
    pub most: f32,
    pub share: f32,
    pub eases_over: f32,
    pub holds: f32,
    pub ball: usize,
    pub ball_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Carriage {
    pub stands: Standing,
    pub hips: Option<usize>,
    pub level_is_at: f32,
    pub is_on_foot: bool,
    pub nearness: f32,
    pub passed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Under {
    pub on: Entity,
    pub at: DVec3,
    pub facing: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Treading {
    pub hips: Option<usize>,
    pub let_down: Vec3,
    pub soles: Vec<Sole>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Settling {
    off: f32,
    speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Contact {
    under: Under,
    at_within: DVec3,
    facing_within: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Foot {
    by: Entity,
    contact: Option<Contact>,
    felt: f32,
    rises: f32,
    off: Settling,
    faces: Vec3,
}

#[derive(Clone, Copy, Debug, Default)]
struct Firmest {
    weighs: f32,
    carried: DVec3,
    slope: Option<Vec3>,
}

#[derive(Clone, Debug)]
pub(super) struct Footing {
    has_stood: bool,
    stays: f32,
    was_on_foot: bool,
    stood: DVec3,
    slope: Vec3,
    lowered: f32,
    hips: Settling,
    feet: Vec<Foot>,
    holding: Holding,
}

struct Felt {
    tread: Tread,
    down: f32,
    under: Option<Under>,
    sole: DVec3,
}

impl Default for Footing {
    fn default() -> Self {
        Self {
            has_stood: false,
            stays: 0.0,
            was_on_foot: false,
            stood: DVec3::ZERO,
            slope: Vec3::Y,
            lowered: 0.0,
            hips: Settling::default(),
            feet: Vec::new(),
            holding: Holding::default(),
        }
    }
}

pub(super) fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn quickness(eases_over: f32) -> Option<f32> {
    (eases_over > 0.0).then_some(TIMES_AS_QUICK_AS_IT_EASES / eases_over)
}

fn moved_toward(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from).clamp(-by, by)
}

fn share_passed(passed: f32, over: f32) -> f32 {
    if over > 0.0 { passed / over } else { 1.0 }
}

impl Settling {
    fn settles(&mut self, passed: f32, eases_over: f32) {
        let Some(quick) = quickness(eases_over) else {
            *self = Self::default();

            return;
        };

        let fades = (-quick * passed).exp();
        let pulled = self.speed + quick * self.off;
        let would_go_past = pulled * self.off <= 0.0;

        let pulled = if would_go_past { 0.0 } else { pulled };

        let off = (self.off + pulled * passed) * fades;

        *self = Self {
            off,
            speed: pulled * fades - quick * off,
        };

        if self.off.abs() < SETTLED_WITHIN && self.speed.abs() < SETTLED_WITHIN * quick {
            *self = Self::default();
        }
    }
}

impl Contact {
    fn of(under: Under, stands: &Standing) -> Self {
        let scale = stands.scale();
        let back = stands.turned.transpose() * (1.0 / (scale * scale));

        Self {
            under,
            at_within: back.as_dmat3() * (under.at - stands.at),
            facing_within: back * under.facing,
        }
    }

    fn now(&self, stands: &Standing) -> Under {
        Under {
            at: stands.at + stands.turned.as_dmat3() * self.at_within,
            facing: stands.toward(self.facing_within),
            ..self.under
        }
    }
}

impl Under {
    fn height_over(&self, at: DVec3) -> f64 {
        let away = at - self.at;
        let facing = self.facing.as_dvec3();

        self.at.y - (away.x * facing.x + away.z * facing.z) / facing.y.max(f64::EPSILON)
    }
}

impl Foot {
    fn new(by: Entity, under: Option<Under>) -> Self {
        Self {
            by,
            contact: None,
            felt: if under.is_some() { 1.0 } else { 0.0 },
            rises: 0.0,
            off: Settling::default(),
            faces: under.map_or(Vec3::Y, |under| under.facing),
        }
    }

    fn turns_toward(&mut self, facing: Vec3, passed: f32, eases_over: f32) {
        let share = quickness(eases_over).map_or(1.0, |quick| 1.0 - (-quick * passed).exp());
        let eased = self.faces.lerp(facing, share).normalize_or(facing);

        self.faces = if eased.angle_between(facing).to_degrees() < LEVEL_WITHIN_DEGREES {
            facing
        } else {
            eased
        };
    }
}

impl Felt {
    fn weighs(&self, felt: f32) -> f32 {
        self.down * self.tread.share * smooth(felt)
    }

    fn height(&self) -> Option<f32> {
        Some((self.under?.at.y - self.sole.y) as f32)
    }

    fn is_not_level(&self, level_is_at: f32, upright: Vec3) -> f32 {
        let Some((under, height)) = self.under.zip(self.height()) else {
            return 0.0;
        };
        let off = ((height - level_is_at).abs() - LEVEL_WITHIN_METRES).max(0.0)
            / PLAINLY_NOT_LEVEL_METRES;
        let leans = (under.facing.angle_between(upright).to_degrees() - LEVEL_WITHIN_DEGREES)
            .max(0.0)
            / PLAINLY_NOT_LEVEL_DEGREES;

        self.down * smooth(off.max(leans))
    }
}

fn leaning(faces: Vec3, most: f32) -> Quat {
    let (axis, angle) = Quat::from_rotation_arc(Vec3::Y, faces).to_axis_angle();

    if angle.to_degrees() < LEVEL_WITHIN_DEGREES {
        Quat::IDENTITY
    } else {
        Quat::from_axis_angle(axis, angle.min(most))
    }
}

impl Footing {
    pub fn steps(
        &mut self,
        carriage: &Carriage,
        treads: &[Tread],
        clip: &[Affine3A],
        ground: impl Fn(DVec3, f64) -> Option<Under>,
        stands_now: impl Fn(Entity) -> Option<Standing>,
    ) -> Option<Treading> {
        let stands = &carriage.stands;
        let scale = stands.scale();

        let back = stands.turned.transpose() * (1.0 / scale);
        let up = back * Vec3::Y;
        let eases_over = treads
            .iter()
            .map(|tread| tread.eases_over)
            .fold(0.0, f32::max);

        if carriage.nearness <= 0.0 || up.y < LEAST_UPRIGHT {
            *self = Self::default();

            return None;
        }

        let is_down = |tread: &Tread| {
            let lifted = (clip[tread.joint].translation.y - tread.height).max(0.0) * scale;

            1.0 - smooth(lifted / tread.lifted_by.max(f32::MIN_POSITIVE))
        };

        let carried: Vec<DVec3> = treads
            .iter()
            .map(|tread| self.how_far_carried(tread.by, &stands_now))
            .collect();

        if carriage.is_on_foot {
            let felt: Vec<Felt> = treads
                .iter()
                .filter_map(|tread| {
                    let down = is_down(tread);
                    let at = Vec3::from(clip[tread.joint].translation).with_y(0.0);
                    let sole = stands.point(at);
                    let farthest = f64::from(tread.farthest);

                    (down * tread.share > 0.0).then(|| Felt {
                        tread: *tread,
                        down,
                        under: ground(sole + DVec3::Y * farthest, farthest * 2.0),
                        sole,
                    })
                })
                .collect();

            if !self.has_stood {
                if felt.iter().all(|felt| felt.under.is_none()) {
                    return None;
                }

                self.has_stood = true;
                self.stays = 1.0;
            }

            self.feel(carriage, &felt, eases_over, stands_now);
        }

        let wanted = f32::from(u8::from(carriage.is_on_foot));

        self.stays = moved_toward(
            self.stays,
            wanted,
            share_passed(carriage.passed, eases_over),
        );
        self.was_on_foot = carriage.is_on_foot;

        if self.stays <= 0.0 {
            self.feet.clear();
            self.holding.lets_go();
            self.lowered = 0.0;
            self.hips = Settling::default();

            return None;
        }

        let whole = carriage.nearness * smooth(self.stays);
        let most_shared = treads.iter().map(|tread| tread.share).fold(0.0, f32::max);
        let let_down = if carriage.hips.is_some() {
            self.lowered + self.hips.off * most_shared
        } else {
            0.0
        };

        let soles: Vec<Sole> = treads
            .iter()
            .zip(carried)
            .map(|(tread, carried)| {
                let kept = self
                    .holding
                    .keeps(stands, tread, clip, carried, carriage.passed);

                let foot = self.feet.iter().find(|foot| foot.by == tread.by);
                let (by, leans, weighs) = foot.map_or((0.0, Quat::IDENTITY, 0.0), |foot| {
                    let weighs = is_down(tread) * tread.share * smooth(foot.felt);

                    (
                        foot.rises * weighs + foot.off.off,
                        leaning(back * foot.faces, tread.most),
                        weighs,
                    )
                });

                Sole {
                    joint: tread.joint,
                    moved: up * ((let_down * (1.0 - weighs) + by) * whole / scale)
                        + back * kept.moved * (whole / scale),
                    turned: Quat::from_axis_angle(up, kept.turned * whole)
                        * Quat::IDENTITY.slerp(leans, weighs * whole),
                }
            })
            .collect();

        let is_as_the_clip_has_it = let_down == 0.0
            && soles
                .iter()
                .all(|sole| sole.moved == Vec3::ZERO && sole.turned == Quat::IDENTITY);

        (!is_as_the_clip_has_it).then(|| Treading {
            hips: carriage.hips,
            let_down: up * (let_down * whole / scale),
            soles,
        })
    }

    fn how_far_carried(
        &self,
        by: Entity,
        stands_now: &impl Fn(Entity) -> Option<Standing>,
    ) -> DVec3 {
        self.feet
            .iter()
            .find(|foot| foot.by == by)
            .and_then(|foot| foot.contact)
            .and_then(|contact| {
                let stands = stands_now(contact.under.on)?;

                Some(contact.now(&stands).at - contact.under.at)
            })
            .unwrap_or(DVec3::ZERO)
    }

    fn feel(
        &mut self,
        carriage: &Carriage,
        all: &[Felt],
        eases_over: f32,
        stands_now: impl Fn(Entity) -> Option<Standing>,
    ) {
        let Carriage {
            stands,
            level_is_at,
            passed,
            ..
        } = *carriage;
        let scale = stands.scale();
        let upright = stands.toward(Vec3::Y);
        let is_back_on_foot = !self.was_on_foot;

        let is_not_level = all
            .iter()
            .map(|felt| felt.is_not_level(level_is_at, upright))
            .fold(0.0, f32::max);

        self.feet
            .retain(|foot| all.iter().any(|felt| felt.tread.by == foot.by));

        let had_feet = !self.feet.is_empty();
        let mut lowered = 0.0_f32;
        let mut firmest = Firmest::default();

        for felt in all {
            let Tread { by, most, .. } = felt.tread;
            let known = self.feet.iter().position(|foot| foot.by == by);

            let mut foot = known.map_or_else(|| Foot::new(by, felt.under), |at| self.feet[at]);

            let found = f32::from(u8::from(felt.under.is_some()));

            foot.felt = moved_toward(foot.felt, found, share_passed(passed, eases_over));
            foot.off
                .settles(passed, eases_over * SHARE_OF_THE_TIME_FOR_A_FOOT);

            if let Some((under, height)) = felt.under.zip(felt.height()) {
                foot.turns_toward(under.facing, passed, eases_over);

                let cosine = (leaning(up_of(&stands, foot.faces), most) * Vec3::Y).y;
                let level = level_is_at * (1.0 - is_not_level);
                let off_level = height - level;
                let off_level = if is_not_level <= 0.0 && off_level.abs() <= LEVEL_WITHIN_METRES {
                    0.0
                } else {
                    off_level
                };

                let rises = off_level + felt.tread.height * scale * (cosine.recip() - 1.0);

                let weighs = felt.weighs(foot.felt);

                match foot.contact {
                    Some(contact) if !is_back_on_foot => {
                        let was = stands_now(contact.under.on)
                            .map_or(contact.under, |stands| contact.now(&stands));
                        let jumped = (was.height_over(under.at) - under.at.y) as f32 * weighs;

                        if jumped.abs() > SETTLED_WITHIN {
                            foot.off.off += jumped;
                        }

                        if weighs > firmest.weighs {
                            firmest = Firmest {
                                weighs,
                                carried: was.at - contact.under.at,
                                slope: Some(under.facing),
                            };
                        }
                    }

                    _ if known.is_some() => foot.off.off += (foot.rises - rises) * weighs,
                    _ => {}
                }

                foot.rises = rises;
                foot.contact = stands_now(under.on).map(|stands| Contact::of(under, &stands));
            } else {
                foot.contact = None;
            }

            lowered = lowered.min(foot.rises * felt.weighs(foot.felt));

            match known {
                Some(at) => self.feet[at] = foot,
                None => self.feet.push(foot),
            }
        }

        self.slope = firmest.slope.unwrap_or(self.slope);
        self.hips.settles(passed, eases_over);

        if is_back_on_foot {
            if had_feet {
                self.hips.off += self.lowered - lowered;
            } else {
                self.hips = Settling::default();
            }
        } else {
            let went = stands.at - self.stood - firmest.carried;
            let rose = went.y as f32 + lowered - self.lowered;
            let up_the_slope = -(went.as_vec3().dot(self.slope.with_y(0.0))) / self.slope.y;

            let stepped = rose - up_the_slope;

            if stepped.abs() > PUT_ELSEWHERE {
                self.hips = Settling::default();
            } else if stepped.abs() > SETTLED_WITHIN {
                self.hips.off -= stepped;
            }
        }

        self.lowered = lowered;
        self.stood = stands.at;
    }
}

fn up_of(stands: &Standing, facing: Vec3) -> Vec3 {
    (stands.turned.transpose() * facing).normalize_or(Vec3::Y)
}
