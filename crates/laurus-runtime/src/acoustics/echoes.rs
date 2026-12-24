use glam::DVec3;
use laurus_audio::{MOST_REFLECTIONS, Mirrored};
use laurus_physics::Hearing;

use super::{Medium, ROOM_REACHES, SHORT_OF_THE_EARS, bands};

const SHARE_NOT_SCATTERED: f32 = 0.6;
const METRES_THAT_ONLY_COLOUR: f64 = 0.7;
const METRES_TO_BE_HEARD_APART: f64 = 1.0;
const OFF_A_FACE_AT_MOST: f64 = 0.25;
const AS_GOOD_AS_LEVEL: f64 = 0.95;
const LEAST_BEFORE_A_FACE: f64 = 0.05;
const ONE_AND_THE_SAME: f64 = 0.5;
const SIDES: [DVec3; MOST_REFLECTIONS] = [
    DVec3::X,
    DVec3::NEG_X,
    DVec3::Y,
    DVec3::NEG_Y,
    DVec3::Z,
    DVec3::NEG_Z,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    at: DVec3,
    facing: DVec3,
}

pub fn faces_around(
    hearing: &Hearing<'_>,
    at: DVec3,
    begins_after: f64,
) -> [Option<Face>; MOST_REFLECTIONS] {
    SIDES.map(|side| {
        hearing
            .first_met(at + side * begins_after, side, ROOM_REACHES)
            .and_then(|stopped| {
                Some(Face {
                    at: stopped.met.at,
                    facing: stopped.met.facing.as_dvec3().try_normalize()?,
                })
            })
    })
}

impl Face {
    fn mirrors(
        &self,
        medium: Medium,
        hearing: &Hearing<'_>,
        from: DVec3,
        ears: DVec3,
    ) -> Option<Mirrored> {
        let before = |at: DVec3| (at - self.at).dot(self.facing);
        let (sound_before, ears_before) = (before(from), before(ears));

        if sound_before.min(ears_before) < LEAST_BEFORE_A_FACE {
            return None;
        }

        let at = from - 2.0 * sound_before * self.facing;
        let way = at - ears;
        let farther_by = way.length() - from.distance(ears);

        let is_heard_apart = ((farther_by / medium.times_as_fast() - METRES_THAT_ONLY_COLOUR)
            / METRES_TO_BE_HEARD_APART)
            .clamp(0.0, 1.0);

        if is_heard_apart <= 0.0 {
            return None;
        }

        let toward = way.try_normalize()?;
        let to_the_face = way.length() * ears_before / (sound_before + ears_before);
        let after_the_body = to_the_face - SHORT_OF_THE_EARS;

        if after_the_body <= 0.0 {
            return None;
        }

        let stopped = hearing.first_met(
            ears + toward * SHORT_OF_THE_EARS,
            toward,
            after_the_body + OFF_A_FACE_AT_MOST,
        )?;
        let is_the_face = (stopped.met.distance - after_the_body).abs() < OFF_A_FACE_AT_MOST
            && stopped.met.facing.as_dvec3().dot(self.facing) > AS_GOOD_AS_LEVEL;
        let comes_from_the_sound = || {
            hearing
                .stopped_between(from, ears + toward * to_the_face, OFF_A_FACE_AT_MOST)
                .is_none()
        };

        (is_the_face && comes_from_the_sound()).then(|| Mirrored {
            at,
            kept: bands(medium.given_back_by(stopped.sounds))
                .scaled(SHARE_NOT_SCATTERED * is_heard_apart as f32),
        })
    }
}

pub fn mirrored(
    medium: Medium,
    hearing: &Hearing<'_>,
    from: DVec3,
    ears: DVec3,
    around_the_ears: &[Option<Face>; MOST_REFLECTIONS],
) -> [Option<Mirrored>; MOST_REFLECTIONS] {
    let around_the_sound = faces_around(hearing, from, 0.0);
    let mut heard = [None; MOST_REFLECTIONS];

    for side in 0..MOST_REFLECTIONS {
        let is_new = |mirrored: &Mirrored| {
            heard
                .iter()
                .flatten()
                .all(|other: &Mirrored| other.at.distance(mirrored.at) > ONE_AND_THE_SAME)
        };

        heard[side] = [around_the_ears[side], around_the_sound[side]]
            .into_iter()
            .flatten()
            .filter_map(|face| face.mirrors(medium, hearing, from, ears))
            .find(is_new);
    }

    heard
}
