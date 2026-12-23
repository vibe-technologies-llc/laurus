use std::sync::Arc;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::{ChildOf, Children},
    world::World,
};
use laurus_asset::Rig;
use laurus_scene::{Id, Part};
use laurus_script::{Allowance, Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

use super::{
    parts::Morph,
    posture::{Posture, Weighs},
    rig_of,
};
use crate::lips::Spoken;

pub const VERBS: &[Verb] = &[
    Verb {
        name: "morphs",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::OrNothing(&Gives::List(&Gives::Text)),
        refuses: &[],
        says: "The names of the shapes the entity's model may take, or () where its model has none.",
        example: "let shapes = morphs(find(\"guard\"));\n\nif shapes != () {\n    print(shapes);\n}",
        does: |world, call| {
            Ok(rig_of(world, call)?
                .filter(|rig| !rig.morphs.is_empty())
                .map_or(Said::Nothing, |rig| Said::List(names_of_morphs(&rig))))
        },
    },
    Verb {
        name: "morph",
        takes: &[("entity", Takes::Entity), ("name", Takes::Text)],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: &[],
        says: "How much of a shape of the entity's model shows now, 0 for nothing and 1 for all of it, or () where its model has no such shape.",
        example: "let smiles = morph(find(\"guard\"), \"smile\");\n\nif smiles != () {\n    print(smiles);\n}",
        does: |world, call| {
            let name = call.text(1)?;
            let posture = world.get::<Posture>(call.entity(0)?);

            let weight = rig_of(world, call)?.and_then(|rig| {
                let morph = rig.morph_named(name)?;
                let shown = posture.and_then(|posture| posture.weights().get(morph));

                Some(shown.copied().unwrap_or(rig.morphs[morph].at_rest))
            });

            Ok(weight.map_or(Said::Nothing, |weight| Said::Number(f64::from(weight))))
        },
    },
    Verb {
        name: "set_morph",
        takes: &[
            ("entity", Takes::Entity),
            ("name", Takes::Text),
            ("weight", Takes::Number),
        ],
        gives: Gives::Entity,
        refuses: &[Refuses::Gone, Refuses::NoSuchMorph, Refuses::TooMany],
        says: "Sets how much of a shape of the entity's model shows over what its clips say, and gives the child that holds it, which lets go of the shape once it is removed.",
        example: "try {\n    set_morph(find(\"guard\"), \"smile\", 0.8);\n} catch (refused) {\n    print(refused);\n}",
        does: set_morph,
    },
];

fn names_of_morphs(rig: &Arc<Rig>) -> Vec<Said> {
    let mut names = Vec::<&str>::new();

    for morph in &rig.morphs {
        if !names.contains(&morph.name.as_str()) {
            names.push(&morph.name);
        }
    }

    names
        .into_iter()
        .map(|name| Said::Text(name.to_owned()))
        .collect()
}

fn morph_below(world: &World, entity: Entity, name: &str) -> Option<Entity> {
    world
        .get::<Children>(entity)?
        .iter()
        .copied()
        .find(|child| {
            world
                .get::<Morph>(*child)
                .is_some_and(|morph| morph.name == name)
        })
}

fn set_morph(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let name = call.text(1)?;
    let weight = call.number(2)? as f32;

    if !weight.is_finite() {
        return Err(call.refusal(2, Takes::Number));
    }

    world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    if rig_of(world, call)?.is_some_and(|rig| rig.morph_named(name).is_none()) {
        return Err(Refusal::NoSuchMorph {
            name: name.to_owned(),
        });
    }

    let there = morph_below(world, entity, name);

    if let Some(mut morph) = there.and_then(|there| world.get_mut::<Morph>(there)) {
        morph.weight = weight;
        morph.share = 1.0;
    }

    if let Some(there) = there {
        a_script_wrote(world, there, Morph::NAME, &["weight", "share"]);

        return Ok(Said::Entity(there));
    }

    world.resource_mut::<Allowance>().makes(1)?;

    let made = world
        .spawn((
            Morph {
                name: name.to_owned(),
                weight,
                ..Morph::default()
            },
            ChildOf(entity),
        ))
        .id();

    Ok(Said::Entity(made))
}

pub(super) fn what_is_set_of_each(
    world: &mut World,
    spoken: &[Spoken],
) -> EntityHashMap<Vec<Weighs>> {
    let mut held = world.query::<(Entity, &Morph, &ChildOf, Option<&Id>)>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one, .., one_id), (other, .., id)| one_id.cmp(id).then_with(|| one.cmp(other)));

    let mut set: EntityHashMap<Vec<Weighs>> = spoken
        .iter()
        .map(|spoken| {
            let by_the_voice = spoken.weights.iter().map(|(morph, weight)| Weighs {
                morph: *morph,
                weight: *weight,
                share: spoken.share,
            });

            (spoken.of, by_the_voice.collect())
        })
        .collect();

    for (_, morph, above, _) in all {
        let Some(posture) = world.get::<Posture>(above.parent()) else {
            continue;
        };
        let of_that_name = posture
            .rig()
            .morphs
            .iter()
            .enumerate()
            .filter(|(_, one)| one.name == morph.name)
            .map(|(at, _)| Weighs {
                morph: at,
                weight: morph.weight,
                share: morph.share,
            });

        set.entry(above.parent()).or_default().extend(of_that_name);
    }

    set
}
