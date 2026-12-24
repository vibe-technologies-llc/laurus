use std::f32::consts::PI;

use glam::Vec3;
use laurus_platform::Motion;

const A_DEGREE: f32 = PI / 180.0;

const TREMBLES_ARE_SMOOTHED_OVER: f32 = 0.025;
const FASTEST_BELIEVED: f32 = 100.0;
const HARDEST_PULL_BELIEVED: f32 = 100.0;
const LIES_WITHIN: f32 = 0.6 * A_DEGREE;
const LIES_WITHIN_G: f32 = 0.05;
const LIES_AFTER: f32 = 1.0;
const LIES_BEYOND_DOUBT_AFTER: f32 = 10.0;
const IS_HELD_STILL_WITHIN: f32 = 4.0 * A_DEGREE;
const IS_HELD_STILL_WITHIN_G: f32 = 0.1;
const IS_HELD_STILL_AFTER: f32 = 3.0;
const MOST_DRIFT: f32 = 15.0 * A_DEGREE;
const DRIFT_MOVES_ON_BY: f32 = 0.5 * A_DEGREE;
const DRIFT_IS_CARRIED_OVER_BY_HOLDING: f32 = 0.5;

const UNHEARD_BEFORE_IT_LAY: f32 = 2.0 * A_DEGREE;
const HEARD_WHOLE_BEFORE_IT_LAY: f32 = 4.0 * A_DEGREE;

const EASED_WHOLLY_UNDER: f32 = 2.0 * A_DEGREE;
const EASED_NO_MORE_FROM: f32 = 8.0 * A_DEGREE;
const EASED_OVER: f32 = 0.06;

const FALLS_FREELY_UNDER: f32 = 0.8;
const IS_SHAKEN_OVER: f32 = 1.2;
const LEVELLED_OVER: f32 = 1.0;
const ON_ITS_EDGE_UNDER: f32 = 0.1;
const OFF_ITS_EDGE_FROM: f32 = 0.35;

#[derive(Clone, Copy, Debug)]
struct Resting {
    turning_within: f32,
    gravity_within: f32,
    spans: Option<Spans>,
}

#[derive(Clone, Copy, Debug)]
struct Spans {
    turning: [Vec3; 2],
    gravity: [Vec3; 2],
    turned: Vec3,
    lasts: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Steady {
    up: Vec3,
    has_been_levelled: bool,
    drift: Vec3,
    has_lain: bool,
    smoothed: Option<[Vec3; 2]>,
    lies: Resting,
    is_held_still: Resting,
    owed: Vec3,
}

fn easing(seconds: f32, over: f32) -> f32 {
    1.0 - (-seconds / over).exp()
}

fn from_none_to_whole(from: f32, to: f32, given: f32) -> f32 {
    let share = ((given - from) / (to - from)).clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn widened([least, most]: [Vec3; 2], by: Vec3) -> [Vec3; 2] {
    [least.min(by), most.max(by)]
}

fn is_within([least, most]: [Vec3; 2], within: f32) -> bool {
    (most - least).max_element() <= within
}

impl Resting {
    const fn within(turning_within: f32, gravity_within: f32) -> Self {
        Self {
            turning_within,
            gravity_within,
            spans: None,
        }
    }

    fn hears(&mut self, turning: Vec3, gravity: Vec3, seconds: f32) -> Spans {
        let alone = Spans {
            turning: [turning; 2],
            gravity: [gravity; 2],
            turned: turning * seconds,
            lasts: seconds,
        };

        let spans = self
            .spans
            .map(|spans| Spans {
                turning: widened(spans.turning, turning),
                gravity: widened(spans.gravity, gravity),
                turned: spans.turned + alone.turned,
                lasts: spans.lasts + seconds,
            })
            .filter(|spans| {
                is_within(spans.turning, self.turning_within)
                    && is_within(spans.gravity, self.gravity_within)
            })
            .unwrap_or(alone);

        self.spans = Some(spans);

        spans
    }

    fn begins_anew(&mut self) {
        self.spans = None;
    }
}

impl Spans {
    fn on_the_whole(&self) -> Vec3 {
        self.turned / self.lasts.max(f32::EPSILON)
    }
}

impl Default for Steady {
    fn default() -> Self {
        Self {
            up: Vec3::Y,
            has_been_levelled: false,
            drift: Vec3::ZERO,
            has_lain: false,
            smoothed: None,
            lies: Resting::within(LIES_WITHIN, LIES_WITHIN_G),
            is_held_still: Resting::within(IS_HELD_STILL_WITHIN, IS_HELD_STILL_WITHIN_G),
            owed: Vec3::ZERO,
        }
    }
}

impl Steady {
    pub fn turns(&mut self, motion: &Motion) -> [f32; 2] {
        let seconds = motion.lasts.min(Motion::LONGEST).as_secs_f32();
        let turning = Vec3::from(motion.radians_a_second);
        let gravity = Vec3::from(motion.gravity);

        let is_believed = [
            (turning, FASTEST_BELIEVED),
            (gravity, HARDEST_PULL_BELIEVED),
        ]
        .iter()
        .all(|(told, most)| told.is_finite() && told.abs().max_element() <= *most);

        if !is_believed {
            return [0.0; 2];
        }

        self.learns_its_drift(turning, gravity, seconds);

        let turning = self.but_for_its_drift(turning);

        self.is_levelled(turning, gravity, seconds);

        let turned = self.eased(turning, seconds);

        [-turned.dot(self.up), -turned.dot(self.level_right())].map(f32::to_degrees)
    }

    fn learns_its_drift(&mut self, turning: Vec3, gravity: Vec3, seconds: f32) {
        let by = easing(seconds, TREMBLES_ARE_SMOOTHED_OVER);
        let [turning, gravity] = self.smoothed.map_or([turning, gravity], |[was, pulled]| {
            [was.lerp(turning, by), pulled.lerp(gravity, by)]
        });

        self.smoothed = Some([turning, gravity]);

        let lies = self.lies.hears(turning, gravity, seconds);
        let is_held_still = self.is_held_still.hears(turning, gravity, seconds);
        let moves_on_by = if self.has_lain {
            DRIFT_MOVES_ON_BY
        } else {
            UNHEARD_BEFORE_IT_LAY
        };
        let is_near = |drift: Vec3| drift.distance(self.drift) <= moves_on_by;

        let lay = lies.on_the_whole();
        let is_believed = !self.has_lain || is_near(lay) || lies.lasts >= LIES_BEYOND_DOUBT_AFTER;
        let was_held = is_held_still.on_the_whole();

        if lies.lasts >= LIES_AFTER && is_believed && lay.length() <= MOST_DRIFT {
            self.drift = lay;
            self.has_lain = true;
            self.lies.begins_anew();
            self.is_held_still.begins_anew();
        } else if is_held_still.lasts >= IS_HELD_STILL_AFTER {
            if is_near(was_held) {
                self.drift = self.drift.lerp(was_held, DRIFT_IS_CARRIED_OVER_BY_HOLDING);
            }

            self.is_held_still.begins_anew();
        }
    }

    fn but_for_its_drift(&self, turning: Vec3) -> Vec3 {
        let turning = turning - self.drift;

        if self.has_lain {
            turning
        } else {
            turning
                * from_none_to_whole(
                    UNHEARD_BEFORE_IT_LAY,
                    HEARD_WHOLE_BEFORE_IT_LAY,
                    turning.length(),
                )
        }
    }

    fn is_levelled(&mut self, turning: Vec3, gravity: Vec3, seconds: f32) {
        let stays_up = self.up - turning.cross(self.up) * seconds;
        let pulls_by = gravity.length();
        let tells_what_is_up = (FALLS_FREELY_UNDER..=IS_SHAKEN_OVER).contains(&pulls_by);

        self.up = if !tells_what_is_up {
            if self.has_been_levelled {
                stays_up.normalize_or(self.up)
            } else {
                self.up
            }
        } else if self.has_been_levelled {
            stays_up
                .lerp(-gravity / pulls_by, easing(seconds, LEVELLED_OVER))
                .normalize_or(self.up)
        } else {
            self.has_been_levelled = true;

            -gravity / pulls_by
        };
    }

    fn level_right(&self) -> Vec3 {
        let level = Vec3::X - self.up * self.up.x;
        let lies_along = level.length();

        level.normalize_or_zero()
            * from_none_to_whole(ON_ITS_EDGE_UNDER, OFF_ITS_EDGE_FROM, lies_along)
    }

    fn eased(&mut self, turning: Vec3, seconds: f32) -> Vec3 {
        let turned = turning * seconds;
        let at_once = from_none_to_whole(EASED_WHOLLY_UNDER, EASED_NO_MORE_FROM, turning.length());

        self.owed += turned * (1.0 - at_once);

        let paid = self.owed * easing(seconds, EASED_OVER);

        self.owed -= paid;

        turned * at_once + paid
    }
}

#[cfg(test)]
mod tests;
