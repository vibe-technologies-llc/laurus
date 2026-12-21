use bevy_ecs::{resource::Resource, world::World};
use laurus_interface::{ENGLISH, Given, Speech, Values, values_written};
use laurus_script::{Call, Gives, Hook, Refusal, Refuses, Said, Takes, Verb, scripts_answer};

const KEY: (&str, Takes) = ("key", Takes::Text);
const GIVEN: (&str, Takes) = ("given", Takes::Table);

#[derive(Clone, Debug, Default, Resource)]
pub struct LastHeard(Option<Speech>);

pub fn scripts_hear_the_language(world: &mut World) {
    let speech = world.get_resource_or_init::<Speech>().clone();
    let heard = world
        .get_resource_or_init::<LastHeard>()
        .0
        .replace(speech.clone());

    if heard.is_some_and(|heard| heard != speech) {
        scripts_answer(
            world,
            Hook::Speaks,
            &[Said::Text(speech.language().to_owned())],
        );
    }
}

fn given_in(call: &Call<'_>, index: usize) -> Result<Values, Refusal> {
    call.table(index)?
        .iter()
        .map(|(name, said)| {
            let given = match said {
                Said::Count(count) => Given::number(*count as f64),
                Said::Number(number) if number.is_finite() => Given::number(*number),
                Said::Text(text) => Given::Text(text.clone()),
                _ => return Err(Refusal::NotToBeSaid { name: name.clone() }),
            };

            Ok((name.clone(), given))
        })
        .collect()
}

fn words_of(world: &World, key: &str, values: &Values) -> Said {
    let said = world
        .get_resource::<Speech>()
        .and_then(|speech| speech.says(key, values).says);

    Said::Text(said.unwrap_or_else(|| key.to_owned()))
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "words_of",
        takes: &[KEY],
        gives: Gives::Text,
        refuses: &[],
        says: "The words a key is said by in the language the game speaks, or the key itself where no table has it.",
        example: "print(words_of(\"menu.play\"));",
        does: |world, call| Ok(words_of(world, call.text(0)?, &Values::new())),
    },
    Verb {
        name: "words_of",
        takes: &[KEY, GIVEN],
        gives: Gives::Text,
        refuses: &[Refuses::NotToBeSaid],
        says: "The words a key is said by with the values they name in braces, a number written as the language writes it and in the form it counts by.",
        example: "print(words_of(\"coins.have\", #{ coins: 3, who: \"Anna\" }));",
        does: |world, call| Ok(words_of(world, call.text(0)?, &given_in(call, 1)?)),
    },
    Verb {
        name: "language",
        takes: &[],
        gives: Gives::Text,
        refuses: &[],
        says: "The code of the language the game speaks, as en or ar: the one a person chose where the game has words in it.",
        example: "if language() == \"ar\" {\n    print(words_of(\"menu.play\"));\n}",
        does: |world, _| {
            let language = world
                .get_resource::<Speech>()
                .map_or(ENGLISH, Speech::language);

            Ok(Said::Text(language.to_owned()))
        },
    },
    Verb {
        name: "given",
        takes: &[GIVEN],
        gives: Gives::Text,
        refuses: &[Refuses::NotToBeSaid],
        says: "Values as the given of words is written, for words looked up by a key to name in braces.",
        example: "let label = find(\"label\");\n\nlabel.words.key = \"coins.have\";\nlabel.words.given = given(#{ coins: 3 });",
        does: |_, call| Ok(Said::Text(values_written(&given_in(call, 0)?))),
    },
];
