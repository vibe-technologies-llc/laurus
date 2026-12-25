use glam::Vec2;

use crate::terrain::{
    heights::{HIGHEST, Heights},
    relief::rolling,
};

const CLIMBS_FROM: f32 = 0.4;
const CLIMBS_OVER: f32 = 0.2;
const GROWS_FINER: f32 = 2.03;
const FINER_SHARE: f32 = 0.5;
const FINER_AWAY_BY: f32 = 19.7;
const METRES_THE_HEIGHTS_FADE_OVER: f32 = 0.5;
const DEGREES_THE_SLOPES_FADE_OVER: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub rises: f32,
    pub lowest: f32,
    pub highest: f32,
    pub flattest: f32,
    pub steepest: f32,
}

fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn between(value: f32, [least, most]: [f32; 2], fade: f32) -> f32 {
    eased((value - least) / fade + 1.0) * eased((most - value) / fade + 1.0)
}

impl Limit {
    pub(super) fn lets(&self, heights: &Heights, metres_a_sample: Vec2, [x, z]: [u32; 2]) -> f32 {
        let metres = |x: u32, z: u32| heights.at(x, z) * self.rises;

        let [before_x, before_z] = [x.saturating_sub(1), z.saturating_sub(1)];
        let [after_x, after_z] = [
            (x + 1).min(heights.wide() - 1),
            (z + 1).min(heights.deep() - 1),
        ];

        let lean = Vec2::new(
            (metres(after_x, z) - metres(before_x, z))
                / ((after_x - before_x).max(1) as f32 * metres_a_sample.x),
            (metres(x, after_z) - metres(x, before_z))
                / ((after_z - before_z).max(1) as f32 * metres_a_sample.y),
        );

        between(
            metres(x, z),
            [self.lowest, self.highest],
            METRES_THE_HEIGHTS_FADE_OVER,
        ) * between(
            lean.length().atan().to_degrees(),
            [self.flattest, self.steepest],
            DEGREES_THE_SLOPES_FADE_OVER,
        )
    }
}

pub(super) fn terraced(steps: f32, a_step: f32) -> Option<f32> {
    if !(1.0..=HIGHEST).contains(&a_step) {
        return None;
    }

    let level = (steps / a_step).floor();
    let within = steps / a_step - level;

    Some((level + eased((within - CLIMBS_FROM) / CLIMBS_OVER)) * a_step)
}

pub(super) fn roughness_at(place: Vec2, breadth: f32) -> f32 {
    let place = place / breadth.max(f32::MIN_POSITIVE);
    let around_nothing = |at: Vec2| rolling(at) * 2.0 - 1.0;

    let broad = around_nothing(place);
    let fine = around_nothing(place * GROWS_FINER + Vec2::splat(FINER_AWAY_BY));

    (broad + fine * FINER_SHARE) / (1.0 + FINER_SHARE)
}
