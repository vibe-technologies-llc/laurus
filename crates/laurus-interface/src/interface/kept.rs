use bevy_ecs::entity::Entity;

use super::{Held, Interface, Laid, menus::Stand};

#[derive(Clone, Copy, Debug)]
pub(super) struct Kept {
    panel: Entity,
    before: Option<Entity>,
}

impl Laid {
    pub(super) fn keepers(&self) -> Vec<usize> {
        self.opened()
            .filter(|ordered| {
                self.briefly[ordered.block].keeps_to_itself
                    && self.tops[ordered.top].opacity * self.faded[ordered.block] > 0.0
                    && self.lifted != Some(ordered.block)
                    && !self.is_in_a_hint(ordered.block)
            })
            .map(|ordered| ordered.block)
            .collect()
    }

    pub(super) fn holder(&self) -> Option<usize> {
        self.keeping.last().copied()
    }

    pub(super) fn is_kept_in(&self, block: usize, above: usize) -> bool {
        let mut from = block;

        for _ in 0..=self.raised.len() {
            if self.is_within(from, above) {
                return true;
            }

            let Some(raised) = self
                .raised
                .iter()
                .find(|raised| self.is_within(from, raised.block))
            else {
                break;
            };

            from = raised.from;
        }

        false
    }

    pub(super) fn is_left_to_reach(&self, block: usize) -> bool {
        self.holder()
            .is_none_or(|holder| self.is_kept_in(block, holder))
    }
}

impl Interface {
    pub fn keeps_from(&self, at: [f32; 2]) -> bool {
        let Some(holder) = self.laid.holder() else {
            return false;
        };

        let lies_under = |block: usize| {
            self.laid.rects[block]
                .cut_to(self.laid.within[block].cut.as_ref())
                .holds(at)
                && !self.laid.is_cut_by_a_corner(block, at)
        };
        let is_over_it = lies_under(holder)
            || self.laid.raised.iter().any(|raised| {
                !raised.is_a_hint
                    && self.laid.is_kept_in(raised.block, holder)
                    && lies_under(raised.block)
            });

        !is_over_it
            && !self.is_open()
            && !self
                .buttons
                .iter()
                .any(|button| self.laid.is_at(button, at))
    }

    pub(super) fn settles_who_keeps(&mut self) {
        let showing: Vec<Entity> = self
            .laid
            .keeping
            .iter()
            .map(|block| self.laid.shown[*block].of)
            .collect();

        let mut goes_back = None;
        let mut at = 0;

        while let Some(kept) = self.kept.get(at).copied() {
            if showing.contains(&kept.panel) {
                at += 1;

                continue;
            }

            self.kept.remove(at);

            match self.kept.get_mut(at) {
                Some(above) => above.before = kept.before,
                None => goes_back = Some(kept.before),
            }
        }

        let holder = showing.last().copied();
        let has_held = self.kept.last().map(|kept| kept.panel);

        match holder.filter(|holder| has_held != Some(*holder)) {
            Some(panel) => {
                let before = goes_back.unwrap_or(match self.stands {
                    Some(Stand::On(of)) => Some(of),
                    _ => self.over,
                });

                self.kept.retain(|kept| kept.panel != panel);
                self.kept.push(Kept { panel, before });
                self.stands = Some(Stand::FirstIn(panel));
            }

            None => {
                if let Some(before) = goes_back {
                    self.comes_back_to(before, holder);
                }
            }
        }
    }

    fn comes_back_to(&mut self, before: Option<Entity>, holder: Option<Entity>) {
        let still_there = before.filter(|before| self.reachable(*before).is_some());

        match (still_there, holder) {
            (Some(before), _) => self.stands = Some(Stand::On(before)),
            (None, Some(panel)) => self.stands = Some(Stand::FirstIn(panel)),

            (None, None) => {
                self.stands = None;
                self.over = None;
            }
        }
    }

    pub fn take_what_is_newly_stood_on(&mut self) -> Option<Entity> {
        let over = self.over.filter(|over| {
            self.buttons
                .iter()
                .any(|button| button.of == *over && self.laid.shown[button.block].button.is_some())
        });

        if over == self.told_stood_on {
            return None;
        }

        self.told_stood_on = over;

        over
    }

    pub fn holds_down_by_the_keys(&mut self, of: Entity) {
        if self.buttons.iter().any(|button| button.of == of) {
            self.held = Some(Held {
                of,
                by_the_keys: true,
            });
        }
    }

    pub fn lets_the_keys_go(&mut self) {
        self.held = self.held.filter(|held| !held.by_the_keys);
    }
}
