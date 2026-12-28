mod actions;
mod settings;
#[cfg(test)]
mod tests;

use std::time::Duration;

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::{Input, Player};
use laurus_script::{Refusal, Verb};

pub(crate) use self::actions::{
    Ends, KeptListening, ends_a_listening, listening_kept, listens_again,
};
pub use self::{
    actions::{Listens, gives_up_listening, listens_on},
    settings::AsSet,
};
use crate::interface::{CHOOSE, CLICK};

const PRESS_IS_ANSWERED_WITHIN: Duration = Duration::from_secs(1);
const CHOOSES: [&str; 2] = [CHOOSE, CLICK];

pub const VERBS_OF_SETTINGS: &[Verb] = settings::VERBS;
pub const VERBS_OF_ACTIONS: &[Verb] = actions::VERBS;

#[derive(Clone, Copy, Debug, Default, Resource)]
pub struct SincePressed(Option<Duration>);

#[derive(Debug, Default, Resource)]
pub struct BoundAnew(pub bool);

impl SincePressed {
    pub fn is_lately(self) -> bool {
        self.0
            .is_some_and(|since| since <= PRESS_IS_ANSWERED_WITHIN)
    }
}

pub fn are_known(world: &mut World) {
    world.init_resource::<AsSet>();
    world.init_resource::<SincePressed>();
    world.init_resource::<BoundAnew>();
    world.init_resource::<Listens>();
}

pub fn a_frame_passes(world: &mut World, really_passed: Duration, is_pressed: bool) {
    let mut since = world.resource_mut::<SincePressed>();

    since.0 = if is_pressed {
        Some(Duration::ZERO)
    } else {
        since.0.map(|since| since.saturating_add(really_passed))
    };

    actions::listening_passes(world, really_passed);
}

pub fn is_asked_of(world: &mut World, asked: &Input) {
    let is_pressed = asked.of(Player::FIRST).actions().any(|(action, now)| {
        now.pressed || now.released || (now.held && CHOOSES.contains(&action))
    });

    if is_pressed {
        world.resource_mut::<SincePressed>().0 = Some(Duration::ZERO);
    }
}

fn answers_a_press(world: &World) -> Result<(), Refusal> {
    if world.resource::<SincePressed>().is_lately() {
        Ok(())
    } else {
        Err(Refusal::NothingWasPressed)
    }
}

fn nearest(to: &str, among: impl IntoIterator<Item = String>) -> String {
    among
        .into_iter()
        .min_by_key(|one| (apart(to, one), one.clone()))
        .unwrap_or_default()
}

fn apart(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().flat_map(char::to_lowercase).collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();

    for (at, letter) in one.chars().flat_map(char::to_lowercase).enumerate() {
        let mut before = row[0];

        row[0] = at + 1;

        for (column, &against) in other.iter().enumerate() {
            let changed = before + usize::from(letter != against);

            before = row[column + 1];
            row[column + 1] = changed.min(before + 1).min(row[column] + 1);
        }
    }

    row[other.len()]
}
