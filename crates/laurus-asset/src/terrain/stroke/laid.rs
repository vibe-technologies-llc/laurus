use std::sync::Arc;

use glam::Vec2;

use crate::terrain::{
    heights::{HIGHEST, step_of},
    paged::Area,
    stroke::{Brush, SAMPLES_ALWAYS_REACHED, Stroke},
};

const LEAST_OF_A_RAMP_IN_SAMPLES: f32 = 0.5;

impl Stroke {
    fn samples_around(&self, [one, other]: [Vec2; 2], reach: f32) -> Option<Area> {
        let samples = self.samples_a_metre();
        let last = Vec2::new(
            (self.heights.wide() - 1) as f32,
            (self.heights.deep() - 1) as f32,
        );
        let least = ((one.min(other) - reach) * samples).ceil().max(Vec2::ZERO);

        let most = ((one.max(other) + reach) * samples).floor().min(last);

        least.cmple(most).all().then(|| Area {
            least: least.to_array().map(|side| side as u32),
            most: most.to_array().map(|side| side as u32),
        })
    }

    fn narrowest(&self) -> f32 {
        SAMPLES_ALWAYS_REACHED / self.samples_a_metre().max_element()
    }

    pub(super) fn lays_a_ramp(&mut self, [from, to]: [Vec2; 2], brush: &Brush) {
        let samples = self.samples_a_metre();
        let along = to - from;
        let long = along.length_squared();
        let shortest = LEAST_OF_A_RAMP_IN_SAMPLES / samples.max_element();
        let radius = brush.radius.max(self.narrowest());
        let inner = 1.0 - brush.softness.clamp(0.0, 1.0);

        let area = (long > shortest * shortest)
            .then(|| self.samples_around([from, to], radius))
            .flatten();
        let Some(area) = area else {
            self.heights = Arc::clone(&self.begun);

            return;
        };
        let [low, high] = [from, to].map(|end| {
            let end = end * samples;

            self.begun.steps_between(end.x, end.y)
        });

        let heights = self.begun.with(area, |x, z| {
            let before = self.begun.steps_at(x, z);
            let place = Vec2::new(x as f32, z as f32) / samples - from;
            let gone = place.dot(along) / long;

            let aside = (place - along * gone).length() / radius;

            if !(0.0..=1.0).contains(&gone) || aside >= 1.0 {
                return step_of(before);
            }

            let eased = ((1.0 - aside) / (1.0 - inner).max(f32::EPSILON)).min(1.0);
            let share = eased * eased * (3.0 - 2.0 * eased) * self.lets(x, z);
            let level = low + (high - low) * gone;

            step_of(before + (level - before) * share)
        });

        self.heights = Arc::new(heights);
    }

    pub(super) fn presses_a_stamp(&mut self, at: Vec2, brush: &Brush, high: f32, turned: f32) {
        let Some(picture) = self.stamp.clone().filter(|_| !self.is_stamped) else {
            return;
        };

        self.is_stamped = true;

        let radius = brush.radius.max(self.narrowest());
        let sides = Vec2::new((picture.wide() - 1) as f32, (picture.deep() - 1) as f32);

        let half = sides * (radius / sides.max_element());
        let turn = Vec2::from_angle(-turned);

        let Some(area) = self.samples_around([at, at], half.length()) else {
            return;
        };
        let samples = self.samples_a_metre();

        let heights = self.begun.with(area, |x, z| {
            let before = self.begun.steps_at(x, z);
            let within = turn.rotate(Vec2::new(x as f32, z as f32) / samples - at) / half;

            if within.abs().max_element() > 1.0 {
                return step_of(before);
            }

            let place = (within + 1.0) * 0.5 * sides;
            let risen = picture.between(place.x, place.y) * high * HIGHEST * self.lets(x, z);

            step_of(before + risen)
        });

        self.heights = Arc::new(heights);
    }
}
