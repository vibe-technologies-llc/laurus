use bevy_ecs::{entity::Entity, hierarchy::Children, world::World};
use laurus_scene::Part;
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

use super::parts::{Intent, Mind};

const MINDED: (&str, Takes) = ("entity", Takes::Entity);

pub const VERBS: &[Verb] = &[
    Verb {
        name: "mind_state",
        takes: &[MINDED],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[],
        says: "The state the entity's mind is in, or () where it has no mind.",
        example: "let state = mind_state(find(\"guard\"));",
        does: |world, call| {
            let mind = world.get::<Mind>(call.entity(0)?);

            Ok(mind.map_or(Said::Nothing, |mind| Said::Text(mind.state.clone())))
        },
    },
    Verb {
        name: "set_mind_state",
        takes: &[MINDED, ("state", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Without, Refuses::NoSuchState],
        says: "Turns the entity's mind to the state of that name, as a turn of its own would.",
        example: "try {\n    set_mind_state(find(\"guard\"), \"returns\");\n} catch (refused) {\n    print(refused);\n}",
        does: set_mind_state,
    },
    Verb {
        name: "signal",
        takes: &[MINDED, ("word", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Without],
        says: "Tells the entity's mind a word, which its turns hear once, at its next step.",
        example: "try {\n    signal(find(\"guard\"), \"alarm\");\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| {
            let word = call.text(1)?.to_owned();
            let minded = call.entity(0)?;
            let mut mind = world
                .get_mut::<Mind>(minded)
                .ok_or(Refusal::Without { part: Mind::NAME })?;

            mind.heard = word;
            a_script_wrote(world, minded, Mind::NAME, &["heard", "state"]);

            Ok(Said::Nothing)
        },
    },
];

fn has_intent(world: &World, entity: Entity, state: &str) -> bool {
    world
        .get::<Children>(entity)
        .into_iter()
        .flatten()
        .any(|child| {
            world
                .get::<Intent>(*child)
                .is_some_and(|intent| intent.name == state)
        })
}

fn set_mind_state(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let state = call.text(1)?;

    let Some(mind) = world.get::<Mind>(entity) else {
        return Err(Refusal::Without { part: Mind::NAME });
    };

    if mind.state == state {
        return Ok(Said::Nothing);
    }

    if !has_intent(world, entity, state) {
        return Err(Refusal::NoSuchState {
            name: state.to_owned(),
        });
    }

    if let Some(mut mind) = world.get_mut::<Mind>(entity) {
        mind.state = state.to_owned();
        mind.seconds = 0.0;
        mind.leaves_its_rounds();
    }

    a_script_wrote(
        world,
        entity,
        Mind::NAME,
        &[
            "state",
            "seconds",
            "point",
            "waited",
            "heads_back",
            "passed_over",
        ],
    );

    Ok(Said::Nothing)
}
