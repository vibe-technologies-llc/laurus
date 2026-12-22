use glam::DVec3;
use rapier3d_f64::prelude::{ColliderHandle, Pose, Ray, SharedShape};

use super::{KEPT_FROM_WHAT_IS_MET, LEAST_MOVE, Landed, Walk};
use crate::{
    around::{Bar, Meeting, Treads},
    form::vector,
    physics::{is_a_platform, is_climbed},
    still::each_triangle_of,
    walking::climbing::{HIGHER_THAN_A_STEP, Held, Hold, SHARE_OF_A_PACE_CLIMBED},
};

const FELT_UNDER_THE_FEET: f64 = 0.03;
const LEAST_LEFT_TO_CLIMB: f64 = 0.05;
const PAST_THE_END_OF_ONE: f64 = 1e-3;
const MOST_ONE_OVER_ANOTHER: usize = 64;

pub struct Front {
    pub solid: ColliderHandle,
    pub shape: SharedShape,
    pub pose: Pose,
}

#[derive(Default)]
pub struct Fronts(Vec<Front>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reached {
    solid: ColliderHandle,
    top: f64,
    foot: f64,
}

impl Front {
    fn holds(&self, at: DVec3) -> bool {
        self.shape.contains_point(&self.pose, vector(at))
    }

    fn left_after(&self, from: DVec3, toward: DVec3) -> Option<f64> {
        self.shape.cast_ray(
            &self.pose,
            &Ray::new(vector(from), vector(toward)),
            f64::INFINITY,
            false,
        )
    }
}

impl Fronts {
    pub fn of(all: impl IntoIterator<Item = Front>) -> Self {
        Self(all.into_iter().collect())
    }

    pub fn tops_under(&self, feet: DVec3) -> Vec<([DVec3; 3], ColliderHandle)> {
        let mut tops = Vec::new();

        for front in &self.0 {
            let highest = front.shape.compute_aabb(&front.pose).maxs.y;
            let goes_on = self
                .0
                .iter()
                .any(|other| other.holds(feet.with_y(highest + PAST_THE_END_OF_ONE)));

            if !goes_on {
                each_triangle_of(&*front.shape.0, front.pose, |corners| {
                    tops.push((corners, front.solid));
                });
            }
        }

        tops
    }

    fn end_of(&self, from: DVec3, toward: DVec3) -> f64 {
        let mut at = from;

        for _ in 0..MOST_ONE_OVER_ANOTHER {
            let further = at + toward * PAST_THE_END_OF_ONE;
            let Some(far) = self
                .0
                .iter()
                .filter(|front| front.holds(further))
                .filter_map(|front| front.left_after(further, toward))
                .reduce(f64::max)
            else {
                break;
            };

            at = further + toward * far;
        }

        at.y
    }

    fn reached(&self, feet: DVec3, up_to: f64) -> Option<Reached> {
        let from = feet + DVec3::Y * up_to;
        let down = Ray::new(vector(from), vector(DVec3::NEG_Y));

        let (far, solid) = self
            .0
            .iter()
            .filter_map(|front| {
                let far =
                    front
                        .shape
                        .cast_ray(&front.pose, &down, up_to + FELT_UNDER_THE_FEET, true)?;

                Some((far, front.solid))
            })
            .min_by(|(one, _), (other, _)| one.total_cmp(other))?;
        let met = from - DVec3::Y * far;

        Some(Reached {
            solid,
            top: self.end_of(met, DVec3::Y),
            foot: self.end_of(met, DVec3::NEG_Y),
        })
    }
}

impl Walk<'_> {
    pub fn is_passed_through(&self, solid: ColliderHandle) -> bool {
        self.queries.colliders.get(solid).is_some_and(|solid| {
            is_a_platform(solid.user_data) || solid.is_sensor() && is_climbed(solid.user_data)
        })
    }

    fn feet_of(&self, middle: DVec3) -> DVec3 {
        middle - DVec3::Y * self.half_its_height
    }

    pub fn held_in_front(
        &self,
        at: DVec3,
        wanted: DVec3,
        ground: Option<ColliderHandle>,
    ) -> Option<Hold> {
        let is_up_or_down = wanted.y != 0.0 && wanted.y.abs() >= wanted.x.abs();

        if !is_up_or_down {
            return None;
        }

        let feet = self.feet_of(at);
        let reached = self.fronts.reached(feet, self.half_its_height)?;

        let is_climbed = if wanted.y > 0.0 {
            reached.top > feet.y + LEAST_LEFT_TO_CLIMB
        } else {
            reached.foot < feet.y - LEAST_LEFT_TO_CLIMB
                && ground.is_some_and(|ground| self.is_passed_through(ground))
        };

        is_climbed.then_some(Hold {
            held: Held::ALadderInFront,
            solid: reached.solid,
            into: DVec3::NEG_Z,
            facing: DVec3::Z,
        })
    }

    fn stepped_off(&mut self, from: DVec3, aside: DVec3) -> Option<Landed> {
        let up = self.step.min(HIGHER_THAN_A_STEP);
        let raised = from + DVec3::Y * up;

        if !self.has_room(raised) {
            return None;
        }

        self.around.treads(
            &Treads {
                from: Bar::upright(raised, self.half_its_height, self.round),
                stands_on: None,
                drops: false,
            },
            |_| 0.0,
        );

        let landed = self.landed(raised + aside, up + FELT_UNDER_THE_FEET);
        let is_stood = self.cast(raised, aside).is_none()
            && landed
                .ground
                .is_some_and(|hit| self.can_be_stood_on(&hit, landed.at));

        self.around.passes_every_platform();

        is_stood.then_some(landed)
    }

    pub fn climbs_in_front(
        &mut self,
        from: DVec3,
        hold: &Hold,
        wanted: DVec3,
        seconds: f64,
    ) -> (Landed, Option<Hold>) {
        let aside = DVec3::X * wanted.x * SHARE_OF_A_PACE_CLIMBED * seconds;
        let rises = hold.speed(wanted) * seconds;

        if wanted.y == 0.0
            && wanted.x != 0.0
            && let Some(landed) = self.stepped_off(from, aside)
        {
            return (landed, None);
        }

        let reaches = self.half_its_height;
        let feet = self.feet_of(from);

        let Some(reached) = self.fronts.reached(feet, reaches) else {
            return (
                Landed {
                    at: from,
                    ground: None,
                },
                None,
            );
        };

        let left = reached.top + KEPT_FROM_WHAT_IS_MET - feet.y;
        let gets_over = rises > 0.0 && rises >= left;
        let before = self.met.len();

        let (at, _) = self.slid(
            from,
            aside + DVec3::Y * if gets_over { left } else { rises },
            true,
        );

        if gets_over && at.y - from.y >= left - LEAST_MOVE {
            let top = Meeting {
                solid: reached.solid,
                far: 0.0,
                facing: DVec3::Y,
                at: at.with_y(reached.top),
            };

            return (
                Landed {
                    at,
                    ground: Some(top),
                },
                None,
            );
        }

        if rises < 0.0
            && let Some(ground) = self.ground_among(before, at)
        {
            return (
                Landed {
                    at,
                    ground: Some(ground),
                },
                None,
            );
        }

        let still_there = self
            .fronts
            .reached(self.feet_of(at), reaches)
            .map(|reached| Hold {
                solid: reached.solid,
                ..*hold
            });

        (Landed { at, ground: None }, still_there)
    }
}
