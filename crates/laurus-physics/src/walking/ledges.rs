use glam::DVec3;

use super::{LEAST_MOVE, Walk, climbing::straight_into};
use crate::around::{Bar, Meeting};

const PAST_THE_FACE_OF_A_LEDGE: f64 = 0.06;
const FELT_FOR_ABOVE_A_LEDGE: f64 = 0.04;
const LIFTED_TO_FEEL_AHEAD: f64 = 0.005;
const STEEPEST_LEAN_OF_A_FACE: f64 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub face: Meeting,
    pub into: DVec3,
    pub above_the_feet: f64,
}

impl Walk<'_> {
    pub fn ledge_ahead(
        &self,
        from: DVec3,
        toward: DVec3,
        farthest: f64,
        highest: f64,
    ) -> Option<Ledge> {
        let off_the_ground = from + DVec3::Y * LIFTED_TO_FEEL_AHEAD;
        let face = self
            .cast(off_the_ground, toward * farthest)
            .filter(|face| {
                !self.is_walkable(face.facing) && face.facing.y > -STEEPEST_LEAN_OF_A_FACE
            })?;
        let into = straight_into(face.facing)?;

        self.top_over(from, toward * face.far.max(0.0), into, highest)
            .map(|above_the_feet| Ledge {
                face,
                into,
                above_the_feet,
            })
    }

    fn top_over(
        &self,
        from: DVec3,
        before_the_face: DVec3,
        into: DVec3,
        highest: f64,
    ) -> Option<f64> {
        let feet = from.y - self.half_its_height;
        let low = from.with_y(feet + self.half_when_low);

        let rise = self.room_for_who_is_low(low, DVec3::Y, highest + FELT_FOR_ABOVE_A_LEDGE);
        let along = before_the_face.length();
        let raised = low + DVec3::Y * rise;

        if along > LEAST_MOVE && self.room_for_who_is_low(raised, before_the_face, along) < along {
            return None;
        }

        let past = self.round + PAST_THE_FACE_OF_A_LEDGE;
        let beside = raised + before_the_face;

        if self.room_for_who_is_low(beside, into, past) < past {
            return None;
        }

        let over = beside + into * past;
        let ground = self.cast_low(over, DVec3::NEG_Y * rise)?;

        let middle = over - DVec3::Y * ground.far;
        let above_the_feet = ground.at.y - feet;

        (above_the_feet > 0.0
            && above_the_feet <= highest
            && !self.is_loose(ground.solid)
            && self.can_be_stood_on(&ground, middle))
        .then_some(above_the_feet)
    }

    fn cast_low(&self, from: DVec3, by: DVec3) -> Option<Meeting> {
        let round = self.round.min(self.half_when_low);

        self.cast_as(&Bar::upright(from, self.half_when_low, round), by)
    }

    fn room_for_who_is_low(&self, from: DVec3, toward: DVec3, farthest: f64) -> f64 {
        self.cast_low(from, toward.normalize_or_zero() * farthest)
            .map_or(farthest, |met| met.far.max(0.0))
    }
}
