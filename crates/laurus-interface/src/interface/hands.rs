use bevy_ecs::{entity::Entity, world::World};

use super::{Does, Interface, Reachable, Scrolled, Typing, Way};
use crate::parts::{Field, Scrolls, Slider, Tick, Words};

const ASIDE_COUNTS: f32 = 3.0;
const OFF_THE_MIDDLE_COUNTS: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Letter(char),
    TakesBack,
    TakesAhead,
    Left,
    Right,
    Start,
    End,
    Done,
    GivesUp,
}

impl Reachable {
    fn is_at(&self, at: [f32; 2]) -> bool {
        self.rect.holds(at) && self.cut.is_none_or(|cut| cut.holds(at))
    }

    fn is_seen(&self) -> bool {
        self.cut.is_none_or(|cut| cut.holds(self.rect.middle()))
    }
}

fn byte_of(text: &str, letter: usize) -> usize {
    text.char_indices()
        .nth(letter)
        .map_or(text.len(), |(byte, _)| byte)
}

impl Interface {
    fn button(&self, of: Entity) -> Option<&Reachable> {
        self.buttons.iter().find(|button| button.of == of)
    }

    pub fn points_at(&mut self, at: Option<[f32; 2]>) -> Option<Entity> {
        self.over = at.and_then(|at| {
            self.buttons
                .iter()
                .rev()
                .find(|button| button.is_at(at))
                .map(|button| button.of)
        });

        self.over
    }

    pub fn moves(&mut self, world: &mut World, way: Way) -> Option<Entity> {
        let Some(from) = self.over.and_then(|over| self.button(over)).copied() else {
            self.over = self
                .buttons
                .iter()
                .find(|button| button.is_seen())
                .map(|button| button.of);

            return None;
        };

        let (along, sign) = match way {
            Way::Left => (0, -1.0),
            Way::Right => (0, 1.0),
            Way::Up => (1, -1.0),
            Way::Down => (1, 1.0),
        };

        if along == 0
            && let Some(mut slider) = world.get_mut::<Slider>(from.of)
        {
            let to = slider.a_step_on(sign);

            if slider.at == to {
                return None;
            }

            slider.at = to;

            return Some(from.of);
        }

        let middle = from.rect.middle();
        let how_far = |button: &Reachable| {
            let to = button.rect.middle();
            let across = 1 - along;
            let ahead = (to[along] - middle[along]) * sign;

            let off_the_middle = (to[across] - middle[across]).abs();
            let both_halves = (button.rect.size[across] + from.rect.size[across]) / 2.0;

            let aside = (off_the_middle - both_halves).max(0.0);

            (ahead > 0.5)
                .then_some(ahead + ASIDE_COUNTS * aside + OFF_THE_MIDDLE_COUNTS * off_the_middle)
        };
        let nearest = |is_one: &dyn Fn(&Reachable) -> bool| {
            self.buttons
                .iter()
                .filter(|button| button.of != from.of && is_one(button))
                .filter_map(|button| Some((*button, how_far(button)?)))
                .min_by(|(_, one), (_, other)| one.total_cmp(other))
                .map(|(button, _)| button)
        };

        let to = from
            .list
            .and_then(|list| nearest(&|button| button.list == Some(list)))
            .or_else(|| nearest(&Reachable::is_seen));

        if let Some(to) = to {
            self.over = Some(to.of);
            self.brings_into_sight(world, &to);
        }

        None
    }

    fn brings_into_sight(&self, world: &mut World, button: &Reachable) {
        let Some((list, scrolled)) = button
            .list
            .and_then(|list| Some((list, *self.laid.scrolled.get(&list)?)))
        else {
            return;
        };
        let Scrolled { inside, along, .. } = scrolled;

        let before = inside.at[along] - button.rect.at[along];
        let past =
            button.rect.at[along] + button.rect.size[along] - inside.at[along] - inside.size[along];

        if before > 0.0 {
            self.scrolls_by(world, list, -before);
        } else if past > 0.0 {
            self.scrolls_by(world, list, past.min(-before));
        }
    }

    fn scrolls_by(&self, world: &mut World, list: usize, pixels: f32) {
        let Some(scrolled) = self.laid.scrolled.get(&list) else {
            return;
        };
        let to = (scrolled.at + pixels).clamp(0.0, scrolled.most);

        if let Some(mut scrolls) = world.get_mut::<Scrolls>(self.laid.shown[list].of)
            && to != scrolled.at
        {
            scrolls.at = to / self.laid.scale.0;
        }
    }

    pub fn scrolls(&self, world: &mut World, at: [f32; 2], units: f32) -> bool {
        let list = self.laid.order.iter().rev().find(|ordered| {
            let is_under = |scrolled: &Scrolled| {
                let cut = self.laid.within[ordered.block].cut;

                scrolled.most > 0.0 && scrolled.inside.cut_to(cut.as_ref()).holds(at)
            };

            self.laid.scrolled.get(&ordered.block).is_some_and(is_under)
        });

        if let Some(list) = list {
            self.scrolls_by(world, list.block, self.laid.scale.pixels(units));
        }

        list.is_some()
    }

    pub fn chooses(&mut self, world: &mut World) -> Option<Entity> {
        let over = self.over?;

        if self.typing.as_ref().is_some_and(|typing| typing.of == over) {
            return self.is_done_typing();
        }

        if let Some(mut tick) = world.get_mut::<Tick>(over) {
            tick.is_ticked = !tick.is_ticked;
        } else if world.get::<Slider>(over).is_some() {
            return None;
        } else if world.get::<Field>(over).is_some() {
            let before = world
                .get::<Words>(over)
                .map(|words| words.says.clone())
                .unwrap_or_default();

            self.typing = Some(Typing {
                of: over,
                caret: before.chars().count(),
                before,
            });

            return None;
        }

        Some(over)
    }

    pub fn presses(&mut self, world: &mut World, at: [f32; 2]) -> Option<Entity> {
        let over = self.points_at(Some(at))?;

        if world.get::<Slider>(over).is_some() {
            self.dragging = Some(over);

            return self.drags(world, at);
        }

        let is_typed_in = |typing: &Typing| typing.of == over;

        let chosen = if self.typing.as_ref().is_some_and(is_typed_in) {
            None
        } else {
            self.chooses(world)
        };

        self.puts_the_caret_at(at);

        chosen
    }

    fn puts_the_caret_at(&mut self, at: [f32; 2]) {
        let Some(block) = self
            .typing
            .as_ref()
            .and_then(|typing| self.button(typing.of))
            .map(|button| button.block)
        else {
            return;
        };

        if let Some(pen) = &mut self.pen
            && let Some(typing) = &mut self.typing
        {
            typing.caret = self
                .laid
                .line(&mut pen.faces, block, Some(typing))
                .nearest_to(at[0]);
        }
    }

    pub fn drags(&mut self, world: &mut World, at: [f32; 2]) -> Option<Entity> {
        let of = self.dragging?;
        let block = self.button(of)?.block;
        let Does::Slide(shown) = &self.laid.shown[block].does else {
            return None;
        };

        let inside = self.laid.inside(block);
        let knob = self.laid.scale.track(shown, &inside).knob.size[0];

        let share = (at[0] - inside.at[0] - knob / 2.0) / (inside.size[0] - knob).max(1.0);

        let mut slider = world.get_mut::<Slider>(of)?;

        let to = slider.at_a_share(share);

        if slider.at == to {
            return None;
        }

        slider.at = to;

        Some(of)
    }

    pub fn lets_go(&mut self) {
        self.dragging = None;
    }

    pub fn is_done_typing(&mut self) -> Option<Entity> {
        self.typing.take().map(|typing| typing.of)
    }

    pub fn types(&mut self, world: &mut World, stroke: Stroke) -> Option<Entity> {
        let typing = self.typing.as_mut()?;
        let most = world.get::<Field>(typing.of).map_or(0, Field::holds);

        if world.get::<Words>(typing.of).is_none() {
            world.entity_mut(typing.of).insert(Words::default());
        }

        let mut words = world.get_mut::<Words>(typing.of)?;

        let letters = words.says.chars().count();
        let caret = typing.caret.min(letters);

        match stroke {
            Stroke::Letter(letter) if letters < most && !letter.is_control() => {
                let at = byte_of(&words.says, caret);

                words.says.insert(at, letter);
                typing.caret = caret + 1;
            }

            Stroke::Letter(_) => {}

            Stroke::TakesBack if caret > 0 => {
                let at = byte_of(&words.says, caret - 1);

                words.says.remove(at);
                typing.caret = caret - 1;
            }

            Stroke::TakesAhead if caret < letters => {
                let at = byte_of(&words.says, caret);

                words.says.remove(at);
            }

            Stroke::TakesBack | Stroke::TakesAhead => {}
            Stroke::Left => typing.caret = caret.saturating_sub(1),
            Stroke::Right => typing.caret = (caret + 1).min(letters),
            Stroke::Start => typing.caret = 0,
            Stroke::End => typing.caret = letters,
            Stroke::Done => return self.is_done_typing(),

            Stroke::GivesUp => {
                words.says.clone_from(&typing.before);
                self.typing = None;
            }
        }

        None
    }
}
