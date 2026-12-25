use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::entity::Entity;

use super::{Ordered, Scale, Shown, in_steps};
use crate::{
    easing::Eased,
    laid::{Block, Rect, Scrolled},
};

const SMALLEST_GROWN: f32 = 1.0 / 64.0;
const MOST_GROWN: f32 = 8.0;
const SEEN_WHOLE: f32 = 1.0;
const UNSEEN: f32 = 0.0;

pub(super) struct Moved<'a> {
    pub blocks: &'a [Block],
    pub rects: &'a mut [Rect],
    pub scales: &'a mut [Scale],
    pub scrolled: &'a mut BTreeMap<usize, Scrolled>,
}

fn seen_of(eased: &Eased) -> f32 {
    if eased.grows >= SMALLEST_GROWN && eased.opacity > UNSEEN {
        eased.opacity.min(SEEN_WHOLE)
    } else {
        UNSEEN
    }
}

fn grown_in_steps(times: f32) -> f32 {
    if times >= SMALLEST_GROWN {
        in_steps(times.min(MOST_GROWN))
    } else {
        SMALLEST_GROWN
    }
}

impl Moved<'_> {
    pub(super) fn eased(
        &mut self,
        shown: &[Arc<Shown>],
        order: &[Ordered],
        eased: &BTreeMap<Entity, Eased>,
    ) -> Vec<f32> {
        let mut faded = vec![SEEN_WHOLE; self.blocks.len()];

        if eased.is_empty() {
            return faded;
        }

        for Ordered { block, .. } in order.iter().filter(|ordered| !ordered.closes) {
            if let Some(eased) = eased.get(&shown[*block].of) {
                faded[*block] *= seen_of(eased);

                self.moves(*block, eased.offset, grown_in_steps(eased.grows));
            }

            for child in &self.blocks[*block].children {
                faded[*child] = faded[*block];
            }
        }

        faded
    }

    pub(super) fn lifts(&mut self, field: usize, root: usize, clear_to: f32) {
        let rect = self.rects[field];
        let past = rect.at[1] + rect.size[1] - clear_to;

        let by = past.min(rect.at[1]);

        if by > 0.0 {
            let a_unit = self.scales[root].a_unit;

            self.moves(root, [0.0, -by / a_unit], 1.0);
        }
    }

    pub(super) fn moves_by_pixels(&mut self, block: usize, by: [f32; 2]) {
        let a_unit = self.scales[block].a_unit;

        self.moves(block, by.map(|by| by / a_unit), 1.0);
    }

    fn moves(&mut self, block: usize, offset: [f32; 2], grows: f32) {
        if offset == [0.0; 2] && grows == 1.0 {
            return;
        }

        let about = self.rects[block].middle();
        let scale = self.scales[block];
        let by = offset.map(|units| {
            if units.is_finite() {
                scale.pixels(units)
            } else {
                0.0
            }
        });

        let mut left = vec![block];

        while let Some(below) = left.pop() {
            self.rects[below] = self.rects[below].grown_about(about, grows).moved_by(by);
            self.scales[below] = self.scales[below].times(grows);

            if let Some(scrolled) = self.scrolled.get_mut(&below) {
                scrolled.inside = scrolled.inside.grown_about(about, grows).moved_by(by);
                scrolled.at *= grows;
                scrolled.most *= grows;
            }

            left.extend(&self.blocks[below].children);
        }
    }
}
