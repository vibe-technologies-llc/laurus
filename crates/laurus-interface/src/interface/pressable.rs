use bevy_ecs::entity::Entity;

use super::{Interface, Ordered, Reachable};
use crate::laid::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpressable {
    Hidden,
    Off,
    Held,
    Covered,
    OutOfItsPanel,
}

struct Visible {
    reachable: Reachable,
    at: [f32; 2],
}

impl Interface {
    fn visible(&self, of: Entity) -> Result<Visible, Unpressable> {
        let ordered: &Ordered = self
            .laid
            .opened()
            .find(|ordered| self.laid.briefly[ordered.block].of == of)
            .ok_or(Unpressable::Hidden)?;

        if self.laid.tops[ordered.top].opacity * self.laid.faded[ordered.block] <= 0.0 {
            return Err(Unpressable::Hidden);
        }

        let reachable = self.laid.reached(ordered);

        if self.laid.is_hidden(&reachable) {
            return Err(Unpressable::Covered);
        }

        let screen = Rect {
            at: [0.0; 2],
            size: self.laid.screen,
        };
        let seen = reachable
            .rect
            .cut_to(reachable.cut.as_ref())
            .cut_to(Some(&screen));

        if seen.size.iter().any(|side| *side <= 0.0) {
            return Err(Unpressable::OutOfItsPanel);
        }

        let at = self
            .laid
            .place_no_corner_cuts(reachable.block, &seen)
            .ok_or(Unpressable::OutOfItsPanel)?;

        Ok(Visible { reachable, at })
    }

    pub fn place_in_sight(&self, of: Entity) -> Result<[f32; 2], Unpressable> {
        self.visible(of).map(|visible| visible.at)
    }

    pub fn place_to_press(&self, of: Entity) -> Result<[f32; 2], Unpressable> {
        let Visible { reachable, at } = self.visible(of)?;

        if !self.laid.briefly[reachable.block].is_on {
            return Err(Unpressable::Off);
        }

        let innermost = self.laid.innermost_that_keeps(&self.opened);

        if !self.laid.is_reached(reachable.block, innermost) {
            return Err(Unpressable::Held);
        }

        let uppermost = self
            .laid
            .opened()
            .map(|ordered| self.laid.reached(ordered))
            .filter(|one| self.laid.is_at(one, at) && self.laid.is_seen(one.block))
            .last();
        let is_covered = uppermost.is_some_and(|uppermost| {
            self.laid
                .itself_and_above(uppermost.block)
                .all(|block| block != reachable.block)
        });

        if is_covered {
            return Err(Unpressable::Covered);
        }

        Ok(at)
    }
}
