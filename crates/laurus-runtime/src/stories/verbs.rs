use std::collections::BTreeMap;

use bevy_ecs::{entity::Entity, world::World};
use laurus_scene::{Id, Part};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

use super::{
    parts::{Story, TO_GO_ON, TO_SKIP},
    shown::{Offer, Worded, answers_now, spoken_now, who_speaks},
};
use crate::cutscenes::Over;

const BY_A_SCRIPT: u32 = 0;
const STORY: (&str, Takes) = ("story", Takes::Entity);
const REFUSES: &[Refuses] = &[Refuses::Gone, Refuses::Without];
const WHERE_IT_STANDS: &[&str] = &[
    "plays", "now", "node", "enters", "line", "seconds", "offers", "answered", "asked",
];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "play_story",
        takes: &[STORY],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Plays a story from where it stands, which is its beginning unless it was turned off on the way.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\" };\nplay_story(talk);",
        does: |world, call| {
            changed(world, call, &["plays"], |story| {
                story.plays = true;

                Said::Nothing
            })
        },
    },
    Verb {
        name: "stop_story",
        takes: &[STORY],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Stops a story where it is, does nothing of what is left of it, puts it back to its beginning and calls ends.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\", plays: true };\nstop_story(talk);",
        does: |world, call| {
            let story = with_a_story(world, call)?;

            if world.get::<Story>(story).is_some_and(|story| story.plays) {
                world.resource_mut::<Over>().hears_of(story);
            }

            changed(world, call, WHERE_IT_STANDS, |story| {
                story.is_put_back();

                Said::Nothing
            })
        },
    },
    Verb {
        name: "skip_story",
        takes: &[STORY],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Skips a story that plays to its next question or its end, at its next step: what it sets, tells and stages on the way is done.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\", plays: true };\nskip_story(talk);",
        does: |world, call| {
            changed(world, call, &["asked"], |story| {
                if story.plays {
                    TO_SKIP.clone_into(&mut story.asked);
                }

                Said::Nothing
            })
        },
    },
    Verb {
        name: "go_on_with_story",
        takes: &[STORY],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Goes on from the line a story is at to the next, as whoever plays does; a question waits for its answer.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\", plays: true };\ngo_on_with_story(talk);",
        does: |world, call| {
            changed(world, call, &["asked"], |story| {
                if story.plays {
                    TO_GO_ON.clone_into(&mut story.asked);
                }

                Said::Nothing
            })
        },
    },
    Verb {
        name: "answer_story",
        takes: &[STORY, ("answer", Takes::Text)],
        gives: Gives::Flag,
        refuses: REFUSES,
        says: "Gives a story that asks a question the answer of that id, and tells whether it can be given now.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\", plays: true };\n\nif !answer_story(talk, \"yes\") {\n    print(\"nothing was asked\");\n}",
        does: |world, call| {
            let answer = call.text(1)?.to_owned();

            changed(world, call, &["answered", "answered_by"], |story| {
                let is_open = story.plays && story.offered().any(|offer| offer == answer);

                if is_open {
                    story.answered = answer;
                    story.answered_by = BY_A_SCRIPT;
                }

                Said::Flag(is_open)
            })
        },
    },
    Verb {
        name: "story_answered_by",
        takes: &[STORY],
        gives: Gives::OrNothing(&Gives::Count),
        refuses: REFUSES,
        says: "The number of the player who gave a story its last answer, 1 being whoever plays at the host's screen. () where a script gave it or none has been given.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\" };\n\nif story_answered_by(talk) == () {\n    print(\"nobody has answered\");\n}",
        does: |world, call| {
            let by = the_story(world, call)?.answered_by;

            Ok(if by == BY_A_SCRIPT {
                Said::Nothing
            } else {
                Said::Count(by.into())
            })
        },
    },
    Verb {
        name: "send_story",
        takes: &[STORY, ("node", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without, Refuses::NotAnId],
        says: "Sends a story to a node of the one it is in, which it comes into at its next step, or once it plays.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\" };\nsend_story(talk, \"asks\");",
        does: |world, call| {
            let node = call.text(1)?.to_owned();

            if Id::new(&node).is_none() {
                return Err(Refusal::NotAnId { text: node });
            }

            changed(world, call, WHERE_IT_STANDS, |story| {
                story.node = node;
                story.enters = true;
                story.line = 0;
                story.seconds = 0.0;
                story.offers.clear();
                story.hears_nothing_more();

                Said::Nothing
            })
        },
    },
    Verb {
        name: "story_plays",
        takes: &[STORY],
        gives: Gives::Flag,
        refuses: REFUSES,
        says: "Whether a story is playing.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\" };\nprint(story_plays(talk));",
        does: |world, call| {
            let story = the_story(world, call)?;

            Ok(Said::Flag(story.plays))
        },
    },
    Verb {
        name: "story_node",
        takes: &[STORY],
        gives: Gives::Text,
        refuses: REFUSES,
        says: "The node a story is at, or nothing where it has not begun.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\" };\nprint(story_node(talk));",
        does: |world, call| Ok(Said::Text(the_story(world, call)?.node)),
    },
    Verb {
        name: "story_line",
        takes: &[STORY],
        gives: Gives::OrNothing(&Gives::Table(&[
            ("who", Gives::Text),
            ("name", Gives::Text),
            ("says", Gives::Text),
            ("mood", Gives::Text),
            ("portrait", Gives::Text),
        ])),
        refuses: REFUSES,
        says: "The line or the question a story is at, in the language that is spoken, for a script that shows it itself: whose it is by id and by name, what is said, the mood and the portrait for it. () where nothing is said.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\", shown_as: \"nothing\" };\n\nlet line = story_line(talk);\n\nif line != () {\n    print(`${line.name}: ${line.says}`);\n}",
        does: |world, call| {
            let story = the_story(world, call)?;

            let Some((spoken, _)) = spoken_now(world, &story).filter(|_| story.plays) else {
                return Ok(Said::Nothing);
            };

            let (name, portrait) = who_speaks(world, &story, &spoken);
            let words = Worded {
                key: spoken.key.clone(),
                says: spoken.says.clone(),
            };
            let who = spoken.who.map(|who| who.to_string()).unwrap_or_default();

            Ok(table([
                ("who", who),
                ("name", name.read(world)),
                ("says", words.read(world)),
                ("mood", spoken.mood),
                ("portrait", portrait),
            ]))
        },
    },
    Verb {
        name: "story_answers",
        takes: &[STORY],
        gives: Gives::List(&Gives::Table(&[
            ("id", Gives::Text),
            ("says", Gives::Text),
            ("locked", Gives::Flag),
            ("why", Gives::Text),
        ])),
        refuses: REFUSES,
        says: "The answers that are shown to a story now, each with the id answer_story takes and its words in the language that is spoken. One that is locked is shown and cannot be given, and why says what is shown for it.",
        example: "let talk = make();\n\ntalk.story = #{ file: \"talk.toml\", shown_as: \"nothing\" };\n\nfor answer in story_answers(talk) {\n    if !answer.locked {\n        print(`${answer.id}: ${answer.says}`);\n    }\n}",
        does: |world, call| {
            let story = the_story(world, call)?;
            let answers = answers_now(world, &story)
                .into_iter()
                .map(|offer| answer_said(world, &offer))
                .collect();

            Ok(Said::List(answers))
        },
    },
];

fn table<const MANY: usize>(held: [(&str, String); MANY]) -> Said {
    Said::Table(BTreeMap::from(
        held.map(|(name, text)| (name.to_owned(), Said::Text(text))),
    ))
}

fn answer_said(world: &World, offer: &Offer) -> Said {
    let why = offer
        .locked
        .as_ref()
        .map_or_else(String::new, |why| why.read(world));

    Said::Table(BTreeMap::from([
        ("id".to_owned(), Said::Text(offer.id.to_string())),
        ("says".to_owned(), Said::Text(offer.words.read(world))),
        ("locked".to_owned(), Said::Flag(offer.locked.is_some())),
        ("why".to_owned(), Said::Text(why)),
    ]))
}

fn with_a_story(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    if world.get::<Story>(entity).is_none() {
        return Err(Refusal::Without { part: Story::NAME });
    }

    Ok(entity)
}

fn the_story(world: &World, call: &Call<'_>) -> Result<Story, Refusal> {
    let entity = with_a_story(world, call)?;

    Ok(world.get::<Story>(entity).cloned().unwrap_or_default())
}

fn changed(
    world: &mut World,
    call: &Call<'_>,
    fields: &'static [&'static str],
    change: impl FnOnce(&mut Story) -> Said,
) -> Result<Said, Refusal> {
    let entity = with_a_story(world, call)?;
    let gives = world
        .get_mut::<Story>(entity)
        .map_or(Said::Nothing, |mut story| change(&mut story));

    a_script_wrote(world, entity, Story::NAME, fields);

    Ok(gives)
}
