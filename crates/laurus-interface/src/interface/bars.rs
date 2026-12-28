use bevy_ecs::{entity::Entity, world::World};

use super::{Interface, Laid, Ordered, Reachable, WIDER_WHERE_IT_IS_GONE_THROUGH, WIDTH_OF_A_BAR};
use crate::{
    laid::{Rect, Scrolled},
    parts::Scrolls,
};

const WIDE_TO_BE_PRESSED_AT_LEAST: f32 = 24.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Barred {
    pub(super) of: Entity,
    grip: f32,
}

#[derive(Clone, Copy)]
struct UnderThePointer {
    list: usize,
    thumb: Rect,
    along: usize,
}

impl Laid {
    pub(super) fn thick_of_a_bar(&self, list: usize, is_gone_through: bool) -> f32 {
        let wide = if is_gone_through {
            WIDTH_OF_A_BAR * WIDER_WHERE_IT_IS_GONE_THROUGH
        } else {
            WIDTH_OF_A_BAR
        };

        self.scales[list].pixels(wide).max(1.0)
    }

    pub(super) fn thumb_of(&self, list: usize, thick: f32) -> Option<Rect> {
        let Scrolled {
            inside,
            along,
            at,
            most,
        } = *self
            .scrolled
            .get(&list)
            .filter(|scrolled| scrolled.most > 0.0)?;

        let room = inside.size[along];
        let long = (room * room / (room + most)).max(thick).min(room);
        let gone = if along == 0 && self.mirrors[list] {
            1.0 - at / most
        } else {
            at / most
        };

        let mut thumb = self.strip_of_a_bar(list, (along, inside), thick);

        thumb.at[along] = inside.at[along] + (room - long) * gone;
        thumb.size[along] = long;

        Some(thumb)
    }

    fn strip_of_a_bar(&self, list: usize, (along, inside): (usize, Rect), thick: f32) -> Rect {
        let across = 1 - along;
        let outer = &self.rects[list];
        let stands_at_its_start = across == 0 && self.mirrors[list];

        let mut strip = inside;

        strip.at[across] = if stands_at_its_start {
            outer.at[across]
        } else {
            outer.at[across] + outer.size[across] - thick
        };
        strip.size[across] = thick;

        strip
    }

    fn is_scrolled_by(&self, button: &Reachable, list: usize) -> bool {
        button.block == list
            || std::iter::successors(button.list, |above| self.within[*above].list)
                .any(|above| above == list)
    }
}

impl Interface {
    pub fn presses_a_bar(&mut self, world: &mut World, at: [f32; 2]) -> bool {
        let Some(UnderThePointer { list, thumb, along }) = self.bar_under(at) else {
            return false;
        };
        let Some(Scrolled { inside, .. }) = self.laid.scrolled.get(&list).copied() else {
            return false;
        };

        self.pressed = None;
        self.held = None;
        self.rests.is_hushed = true;

        let is_before = at[along] < thumb.at[along];
        let is_past = at[along] > thumb.at[along] + thumb.size[along];

        if !is_before && !is_past {
            self.barred = Some(Barred {
                of: self.laid.shown[list].of,
                grip: at[along] - thumb.at[along],
            });

            return true;
        }

        let runs_back = along == 0 && self.laid.mirrors[list];
        let page = inside.size[along];

        self.scrolls_by(
            world,
            list,
            if is_before == runs_back { page } else { -page },
        );

        true
    }

    fn bar_under(&self, at: [f32; 2]) -> Option<UnderThePointer> {
        let innermost = self.laid.innermost_that_keeps(&self.opened);
        let topmost = self
            .buttons
            .iter()
            .rev()
            .find(|button| self.laid.is_at(button, at));

        self.laid
            .order
            .iter()
            .rev()
            .filter(|ordered| !ordered.closes)
            .find_map(|&Ordered { block, top, .. }| {
                let along = self.laid.scrolled.get(&block)?.along;
                let shown = &self.laid.shown[block];
                let scrolls = shown.scrolls.as_ref()?;
                let is_gone_through = self.over == Some(shown.of);

                let opacity = self.laid.tops[top].opacity * self.laid.faded[block];
                let is_seen = opacity > 0.0 && (is_gone_through || scrolls.opacity > 0.0);
                let is_cut_away = self.laid.within[block]
                    .cut
                    .is_some_and(|cut| !cut.holds(at))
                    || self.laid.is_cut_by_a_corner(block, at);

                if !is_seen || is_cut_away || !self.laid.is_reached(block, innermost) {
                    return None;
                }

                let thick = self.laid.thick_of_a_bar(block, is_gone_through);
                let thumb = self.laid.thumb_of(block, thick)?;

                let scale = self.laid.scales[block];
                let wide = scale.pixels(WIDE_TO_BE_PRESSED_AT_LEAST).max(thick);
                let inside = self.laid.scrolled.get(&block)?.inside;

                let strip = self.laid.strip_of_a_bar(block, (along, inside), wide);

                let is_the_bars = match topmost {
                    Some(button) => thumb.holds(at) && self.laid.is_scrolled_by(button, block),
                    None => strip.holds(at),
                };

                is_the_bars.then_some(UnderThePointer {
                    list: block,
                    thumb,
                    along,
                })
            })
    }

    pub(super) fn drags_the_bar(&mut self, world: &mut World, at: [f32; 2]) {
        let Some(Barred { of, grip }) = self.barred else {
            return;
        };
        let Some(list) = self
            .laid
            .opened()
            .map(|ordered| ordered.block)
            .find(|block| self.laid.shown[*block].of == of)
        else {
            return;
        };
        let thick = self.laid.thick_of_a_bar(list, true);

        let (Some(thumb), Some(&scrolled)) = (
            self.laid.thumb_of(list, thick),
            self.laid.scrolled.get(&list),
        ) else {
            return;
        };
        let Scrolled {
            inside,
            along,
            most,
            ..
        } = scrolled;

        let room = inside.size[along] - thumb.size[along];

        if room <= 0.0 {
            return;
        }

        let gone = ((at[along] - grip - inside.at[along]) / room).clamp(0.0, 1.0);
        let share = if along == 0 && self.laid.mirrors[list] {
            1.0 - gone
        } else {
            gone
        };
        let to = share * most / self.laid.scales[list].a_unit;

        if let Some(mut scrolls) = world.get_mut::<Scrolls>(of)
            && scrolls.at != to
        {
            scrolls.at = to;
        }
    }
}
