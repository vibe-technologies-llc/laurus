use std::collections::BTreeMap;

use super::{Ordered, Shown, StandsAt, Top};
use crate::laid::{Block, Rect, Scrolled};

#[derive(Clone, Copy)]
struct Around {
    before: Rect,
    now: Rect,
    mirrors: bool,
}

pub(super) struct Mirrored<'a> {
    pub blocks: &'a [Block],
    pub mirrors: &'a [bool],
    pub rects: &'a mut [Rect],
    pub scrolled: &'a mut BTreeMap<usize, Scrolled>,
}

impl Around {
    fn places(&self, rect: &Rect) -> Rect {
        let from_its_left = rect.at[0] - self.before.at[0];

        let left = if self.mirrors {
            self.now.at[0] + self.now.size[0] - from_its_left - rect.size[0]
        } else {
            self.now.at[0] + from_its_left
        };

        Rect {
            at: [left, rect.at[1]],
            size: rect.size,
        }
    }
}

pub(super) fn those_that_mirror(
    runs_left: bool,
    blocks: &[Block],
    shown: &[Shown],
    order: &[Ordered],
) -> Vec<bool> {
    let mut mirrors = vec![runs_left; blocks.len()];

    for Ordered { block, .. } in order.iter().filter(|ordered| !ordered.closes) {
        mirrors[*block] &= shown[*block].panel.mirrors;

        for child in &blocks[*block].children {
            mirrors[*child] = mirrors[*block];
        }
    }

    mirrors
}

impl Mirrored<'_> {
    pub(super) fn lays(&mut self, order: &[Ordered], tops: &[Top], screen: [f32; 2]) {
        if !self.mirrors.contains(&true) {
            return;
        }

        let screen = Rect {
            at: [0.0; 2],
            size: screen,
        };
        let mut around: BTreeMap<usize, Around> = tops
            .iter()
            .map(|top| {
                let stands_on_the_screen = matches!(top.at, StandsAt::TheScreen);

                let around = Around {
                    before: screen,
                    now: screen,
                    mirrors: stands_on_the_screen && self.mirrors[top.block],
                };

                (top.block, around)
            })
            .collect();

        for Ordered { block, .. } in order.iter().filter(|ordered| !ordered.closes) {
            let Some(above) = around.get(block).copied() else {
                continue;
            };
            let before = self.rects[*block];

            let within = Around {
                before,
                now: above.places(&before),
                mirrors: self.mirrors[*block],
            };

            self.rects[*block] = within.now;

            if let Some(scrolled) = self.scrolled.get_mut(block) {
                scrolled.inside = within.places(&scrolled.inside);
            }

            for child in &self.blocks[*block].children {
                around.insert(*child, within);
            }
        }
    }
}
