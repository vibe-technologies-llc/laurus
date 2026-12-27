use bevy_ecs::world::World;
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use super::{Beheld, Wished};

pub const WHAT_IS_HEARD: &str = "what_is_heard";

const ONLY_OF_WHAT_IS_THERE: &[Refuses] = &[Refuses::Gone];

fn is_wished(world: &mut World, wished: Wished) -> Result<Said, Refusal> {
    if let Some(mut beheld) = world.get_resource_mut::<Beheld>()
        && beheld.is_made
    {
        beheld.wished = Some(wished);
    }

    Ok(Said::Nothing)
}

fn what_is_in_the_view(world: &mut World, _call: &Call<'_>) -> Result<Said, Refusal> {
    is_wished(world, Wished::InTheView)
}

fn what_is_it(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    is_wished(world, Wished::Of(entity))
}

fn what_is_heard(world: &mut World, _call: &Call<'_>) -> Result<Said, Refusal> {
    if let Some(mut beheld) = world.get_resource_mut::<Beheld>()
        && beheld.is_made
    {
        beheld.wishes_what_is_heard = true;
    }

    Ok(Said::Nothing)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: WHAT_IS_HEARD,
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Writes in the console and the log which sounds play, how loud each comes to the ears, what shuts them off and why one is not heard, while the game is made.",
        example: "what_is_heard();",
        does: what_is_heard,
    },
    Verb {
        name: "what_is",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Writes in the console what lies under the pointer where it is free, or in the middle of the view, while the game is made.",
        example: "what_is();",
        does: what_is_in_the_view,
    },
    Verb {
        name: "what_is",
        takes: &[("thing", Takes::Entity)],
        gives: Gives::Nothing,
        refuses: ONLY_OF_WHAT_IS_THERE,
        says: "Writes in the console what an entity is, what it is drawn and solid as and what its script keeps, while the game is made.",
        example: "what_is(me);",
        does: what_is_it,
    },
];
