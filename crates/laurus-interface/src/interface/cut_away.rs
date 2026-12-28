use super::{Laid, Reachable};
use crate::{drawn::Rounding, laid::Rect};

const SHORT_OF_THE_ARC: f32 = 1.0 / 16.0;

const ROUNDS_TOWARD_A_PLACE: usize = 64;

const STEPS_BACK_TOWARD_THE_MIDDLE: i32 = 16;

impl Laid {
    fn corners_cutting(&self, block: usize) -> impl Iterator<Item = Rounding> {
        self.outlines_from(self.within[block].rounded_by)
            .filter_map(|(rect, round)| Rounding::of(&rect, round))
    }

    pub(super) fn is_cut_by_a_corner(&self, block: usize, at: [f32; 2]) -> bool {
        self.corners_cutting(block)
            .any(|corner| corner.cuts_away(at))
    }

    pub(super) fn is_at(&self, one: &Reachable, at: [f32; 2]) -> bool {
        one.rect.holds(at)
            && one.cut.is_none_or(|cut| cut.holds(at))
            && !self.is_cut_by_a_corner(one.block, at)
    }

    pub(super) fn place_no_corner_cuts(&self, block: usize, seen: &Rect) -> Option<[f32; 2]> {
        let middle = seen.middle();

        if !self.is_cut_by_a_corner(block, middle) {
            return Some(middle);
        }

        let mut near = middle;

        for _ in 0..ROUNDS_TOWARD_A_PLACE {
            near = self.corners_cutting(block).fold(near, |near, corner| {
                corner.nearest_short_of_the_arc(near, SHORT_OF_THE_ARC)
            });
            near =
                [0, 1].map(|axis| near[axis].clamp(seen.at[axis], seen.at[axis] + seen.size[axis]));
        }

        (1..=STEPS_BACK_TOWARD_THE_MIDDLE)
            .map(|step| {
                let share = 0.5_f32.powi(step);

                [0, 1].map(|axis| near[axis] + (middle[axis] - near[axis]) * share)
            })
            .find(|at| seen.holds(*at) && !self.is_cut_by_a_corner(block, *at))
    }
}
