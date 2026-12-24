use laurus_interface::ENGLISH;
use laurus_script::{Gives, Refusal, Refuses, Said, Takes, Verb};

use super::{HeardIn, VoicesOfTheGame, VoicesWished, known};

const LIKE_THE_WORDS: &str = "";

pub const VERBS: &[Verb] = &[
    Verb {
        name: "voices_in",
        takes: &[],
        gives: Gives::Text,
        refuses: &[],
        says: "The code of the language voices are heard in, as en or ar. A voice that is not there in it is heard in the one the game is made in.",
        example: "if voices_in() != language() {\n    print(\"the voices are not in the language of the words\");\n}",
        does: |world, _| {
            let heard = world.get_resource::<HeardIn>().copied().unwrap_or_default();

            Ok(Said::Text(
                heard.in_turn().next().unwrap_or(ENGLISH).to_owned(),
            ))
        },
    },
    Verb {
        name: "voice_languages",
        takes: &[],
        gives: Gives::List(&Gives::Text),
        refuses: &[],
        says: "The codes of the languages the game has voices in, the one it is made in among them; none where it has them in no other.",
        example: "for code in voice_languages() {\n    print(code);\n}",
        does: |world, _| {
            let there = world
                .get_resource::<VoicesOfTheGame>()
                .map(VoicesOfTheGame::all)
                .unwrap_or_default();

            Ok(Said::List(
                there
                    .into_iter()
                    .map(|language| Said::Text(language.to_owned()))
                    .collect(),
            ))
        },
    },
    Verb {
        name: "set_voices_in",
        takes: &[("code", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::NoSuchLanguage],
        says: "Has the person at the screen hear voices in a language from now on, as the settings do, or in that of the words where the code is empty.",
        example: "set_voices_in(\"en\");\nset_voices_in(\"\");",
        does: |world, call| {
            let code = call.text(0)?;

            let language = if code == LIKE_THE_WORDS {
                None
            } else {
                let Some(language) = known(code) else {
                    return Err(Refusal::NoSuchLanguage {
                        code: code.to_owned(),
                    });
                };

                Some(language)
            };

            world.insert_resource(VoicesWished(language));

            Ok(Said::Nothing)
        },
    },
];
