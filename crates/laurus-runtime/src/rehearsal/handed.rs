use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::entity::Entity;
use laurus_input::{Player, Reads};
use laurus_interface::Button;
use laurus_scene::{Id, Standing};
use laurus_script::{Asks, Refusal};

use super::tape::{Held, Tape, Winding};
use crate::{
    game::{Bound, Game, STEP},
    interface::{Chosen, Wishes},
    motion::stands_now,
    person::Person,
    screen::WINDOW,
    sketches::MAKING,
    talkover::TALKING,
};

pub struct Wound {
    winding: Winding,
    held: Held,
}

impl Tape {
    pub const STEP: Duration = STEP;

    pub fn steps_in(lasts: Duration) -> u32 {
        let steps = (lasts.as_secs_f64() / STEP.as_secs_f64()).round();

        steps as u32
    }
}

impl Wound {
    pub fn of(tape: Tape) -> Self {
        Self {
            winding: Winding::of(tape, Duration::ZERO),
            held: Held::default(),
        }
    }

    pub fn asks_what_is_due_at(&mut self, step: u32, game: &mut Game) {
        let mut bound = game.world.resource_mut::<Bound>();

        self.winding
            .asks_what_is_due_by(STEP.saturating_mul(step), &mut self.held, &mut bound.0);
    }
}

fn within_a_lean(by: [f32; 2]) -> [f32; 2] {
    by.map(|by| by.clamp(-1.0, 1.0))
}

fn asked_as(action: &str, reads: &Reads, asks: Asks) -> Result<[f32; 2], Refusal> {
    let (is, asks_for) = match (reads, asks) {
        (Reads::Button(_), Asks::Pressed) => return Ok([1.0, 0.0]),

        (Reads::Between { .. }, Asks::Leant([across, _])) => {
            return Ok(within_a_lean([across, 0.0]));
        }

        (Reads::Way { .. }, Asks::Leant(by)) => return Ok(within_a_lean(by)),

        (Reads::Push { .. } | Reads::Wheel { .. } | Reads::Turn { .. }, Asks::Pushed(by)) => {
            return Ok(by);
        }

        (Reads::Button(_) | Reads::Between { .. } | Reads::Way { .. }, Asks::LetGo) => {
            return Ok([0.0; 2]);
        }

        (Reads::Button(_), _) => ("a button", "press, release and tap are for"),
        (Reads::Between { .. } | Reads::Way { .. }, _) => ("leant", "stick is for"),

        (Reads::Push { .. } | Reads::Wheel { .. } | Reads::Turn { .. }, _) => {
            ("pushed", "push is for")
        }
    };

    Err(Refusal::AnotherActionThan {
        name: action.to_owned(),
        is,
        asks_for,
    })
}

const fn hand_of(reads: &Reads) -> &'static str {
    match reads {
        Reads::Button(_) => "press",
        Reads::Between { .. } | Reads::Way { .. } => "stick",
        Reads::Push { .. } | Reads::Wheel { .. } | Reads::Turn { .. } => "push",
    }
}

impl Game {
    pub fn actions(&self) -> BTreeMap<String, &'static str> {
        let controls = &self.world.resource::<Bound>().0;

        controls
            .contexts()
            .filter(|(name, _)| ![WINDOW, MAKING, TALKING].contains(name))
            .flat_map(|(_, context)| {
                context.actions().filter_map(|action| {
                    let reads = context.reads(action)?;

                    Some((action.to_owned(), hand_of(reads)))
                })
            })
            .collect()
    }

    pub fn action_asked(&self, action: &str, asks: Asks) -> Result<[f32; 2], Refusal> {
        let controls = &self.world.resource::<Bound>().0;

        let Some(reads) = controls.asks_by_name(action) else {
            let there_are = Vec::from_iter(self.actions().into_keys()).join(", ");

            return Err(Refusal::NoSuchAction {
                name: action.to_owned(),
                there_are,
            });
        };

        asked_as(action, reads, asks)
    }

    pub fn buttons(&mut self) -> BTreeMap<Id, Entity> {
        let mut buttons = self.world.query::<(Entity, &Id, &Button)>();

        buttons
            .iter(&self.world)
            .map(|(entity, id, _)| (id.clone(), entity))
            .collect()
    }

    pub fn chooses_button(&mut self, button: Entity) {
        self.world
            .resource_mut::<Wishes>()
            .asks(button, laurus_core::Asks::ChoosesIt);
    }

    pub fn has_chosen(&self, button: Entity) -> bool {
        self.world.resource::<Chosen>().0.contains(&button)
    }

    pub fn stands_the_played(&mut self) -> Option<Standing> {
        self.stands_player(Player::FIRST)
    }

    pub fn stands_player(&mut self, number: Player) -> Option<Standing> {
        let mut people = self.world.query::<(Entity, &Id, &Person)>();

        let played = people
            .iter(&self.world)
            .filter(|(.., person)| {
                person.player == u32::from(number.number())
                    && (number != Player::FIRST || person.is_played)
            })
            .min_by_key(|(_, id, _)| *id)
            .map(|(entity, ..)| entity);

        played.map(|played| stands_now(&self.world, played))
    }
}
