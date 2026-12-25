use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_scene::DEEPEST;

use super::{Interface, Laid, Reachable, menus::Stand};
use crate::{
    laid::Rect,
    parts::{Drags, TakesIn},
};

const RAISED_OVER_A_PLACE: [f32; 2] = [10.0, -14.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handled {
    PickedUp { thing: Entity },
    SetDown { thing: Entity, on: Option<Entity> },
    GivenUp { thing: Entity },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hand {
    OfTheKeys,
    OfThePointer { at: [f32; 2], is_held: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Carried {
    pub of: Entity,
    hand: Hand,
    grip: [f32; 2],
    answered: Option<(Entity, bool)>,
}

impl Carried {
    pub fn moves(&self, lies: &Rect, over: Option<&Rect>, a_unit: f32) -> [f32; 2] {
        match (self.hand, over) {
            (Hand::OfThePointer { at, .. }, _) => {
                [0, 1].map(|axis| at[axis] - self.grip[axis] - lies.at[axis])
            }

            (Hand::OfTheKeys, Some(over)) => {
                let [from, to] = [lies.middle(), over.middle()];

                [0, 1].map(|axis| to[axis] - from[axis] + RAISED_OVER_A_PLACE[axis] * a_unit)
            }

            (Hand::OfTheKeys, None) => RAISED_OVER_A_PLACE.map(|by| by * a_unit),
        }
    }
}

fn hangs_from(world: &World, of: Entity, above: Entity) -> bool {
    let mut below = of;

    for _ in 0..DEEPEST {
        let Some(parent) = world.get::<ChildOf>(below).map(ChildOf::parent) else {
            return false;
        };

        if parent == above {
            return true;
        }

        below = parent;
    }

    false
}

impl Laid {
    pub(super) fn places(&self) -> impl Iterator<Item = Reachable> {
        self.opened()
            .filter(|ordered| {
                let is_carried = self.lifted.is_some_and(|lifted| {
                    self.itself_and_above(ordered.block)
                        .any(|one| one == lifted)
                });

                self.shown[ordered.block].takes.is_some()
                    && self.is_left_to_reach(ordered.block)
                    && self.tops[ordered.top].opacity * self.faded[ordered.block] > 0.0
                    && !is_carried
            })
            .map(|ordered| self.reached(ordered))
    }
}

impl Interface {
    pub fn carries(&self) -> Option<Entity> {
        self.carried.as_ref().map(|carried| carried.of)
    }

    pub fn may_carry(&self, world: &World) -> bool {
        let is_on_what_drags = || {
            self.over.is_some_and(|over| {
                world.get::<Drags>(over).is_some()
                    && self.buttons.iter().any(|button| button.of == over)
            })
        };

        self.carried.is_some() || self.typing.is_none() && is_on_what_drags()
    }

    pub fn take_what_was_handled(&mut self) -> Vec<Handled> {
        std::mem::take(&mut self.handled)
    }

    pub(super) fn is_picked_up(&mut self, world: &World, of: Entity, hand: Hand) {
        let Some(lies) = self.reachable(of).map(|one| one.rect) else {
            return;
        };

        let grip = match hand {
            Hand::OfThePointer { .. } => {
                let pressed = self.pressed.map_or(lies.middle(), |pressed| pressed.at);

                [0, 1].map(|axis| (pressed[axis] - lies.at[axis]).clamp(0.0, lies.size[axis]))
            }

            Hand::OfTheKeys => [0.0; 2],
        };

        self.carried = Some(Carried {
            of,
            hand,
            grip,
            answered: None,
        });
        self.dragging = None;
        self.handled.push(Handled::PickedUp { thing: of });

        self.buttons = self.laid.places().collect();
        self.laid.leads_as_worked_out = false;
        self.lists.clear();
        self.over = self
            .buttons
            .iter()
            .rev()
            .find(|place| hangs_from(world, of, place.of))
            .or_else(|| self.buttons.first())
            .map(|place| place.of);

        if let Hand::OfThePointer { at, .. } = hand {
            self.points_at(Some(at));
        }
    }

    pub fn picks_up_what_is_over(&mut self, world: &World) {
        if self.carried.is_some() {
            self.is_set_down(None);

            return;
        }

        if let Some(over) = self.over.filter(|_| self.may_carry(world)) {
            self.is_picked_up(world, over, Hand::OfTheKeys);
        }
    }

    pub(super) fn is_carried_to(&mut self, to: Option<[f32; 2]>) {
        if let Some(carried) = &mut self.carried {
            let is_held = matches!(carried.hand, Hand::OfThePointer { is_held: true, .. });

            match (to, carried.hand) {
                (Some(at), Hand::OfTheKeys) => {
                    carried.grip = [0.0; 2];
                    carried.hand = Hand::OfThePointer { at, is_held };
                }

                (Some(at), Hand::OfThePointer { .. }) => {
                    carried.hand = Hand::OfThePointer { at, is_held };
                }

                (None, _) => {}
            }
        }
    }

    pub(super) const fn is_carried_by_the_keys(&mut self) {
        if let Some(carried) = &mut self.carried {
            carried.hand = Hand::OfTheKeys;
        }
    }

    pub(super) fn is_carried_by_a_held_pointer(&self) -> bool {
        self.carried
            .as_ref()
            .is_some_and(|carried| matches!(carried.hand, Hand::OfThePointer { is_held: true, .. }))
    }

    pub(super) fn is_set_down(&mut self, on: Option<Entity>) {
        let Some(carried) = self.carried.take() else {
            return;
        };

        self.handled.push(Handled::SetDown {
            thing: carried.of,
            on,
        });
        self.stands_after(&carried, on);
    }

    fn stands_after(&mut self, carried: &Carried, on: Option<Entity>) {
        self.stands = Some(match carried.hand {
            Hand::OfThePointer { at, .. } => Stand::UnderThePointer(at),
            Hand::OfTheKeys => Stand::WhereItWasSetDown {
                on,
                thing: carried.of,
            },
        });
    }

    pub(super) fn gives_up_what_is_carried(&mut self) {
        if let Some(carried) = self.carried.take() {
            self.handled.push(Handled::GivenUp { thing: carried.of });
            self.stands_after(&carried, None);
        }
    }

    pub fn takes_the_kind(world: &World, thing: Entity, place: Entity) -> bool {
        let kind = world.get::<Drags>(thing).map_or("", |drags| &drags.kind);

        world
            .get::<TakesIn>(place)
            .is_some_and(|takes| takes.takes_the_kind(kind))
    }

    pub fn is_where_it_was(world: &World, thing: Entity, place: Entity) -> bool {
        hangs_from(world, thing, place)
    }

    pub fn asks_whether(&self) -> Option<(Entity, Entity)> {
        let carried = self.carried.as_ref()?;
        let place = self.over?;

        carried
            .answered
            .is_none_or(|(answered, _)| answered != place)
            .then_some((carried.of, place))
    }

    pub fn is_answered(&mut self, place: Entity, takes: bool) {
        if let Some(carried) = &mut self.carried {
            carried.answered = Some((place, takes));
        }
    }

    pub(super) fn is_taken_by(&self, place: Entity) -> Option<bool> {
        self.carried
            .as_ref()?
            .answered
            .filter(|(answered, _)| *answered == place)
            .map(|(_, takes)| takes)
    }
}
