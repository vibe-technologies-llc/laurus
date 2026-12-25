use std::mem;

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    resource::Resource,
    world::{Mut, World},
};
use laurus_scene::{Part, Place, Standing, Value, is_out_of_play, story::Spoken};

use super::{
    going::{Stories, found, playing},
    parts::Story,
    shown::{cast_of, spoken_now},
};
use crate::sound::{GoesWhenHeard, PlayedBy, SentTo, Sound, VOICES};

#[derive(Clone, Copy, Debug, Component)]
pub struct VoiceOfAStory;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    file: String,
    node: String,
    line: u32,
}

struct Uttered {
    line: Line,
    sound: Option<Entity>,
    is_left_by_hand: bool,
}

#[derive(Default, Resource)]
pub struct Voiced(EntityHashMap<Uttered>);

impl Line {
    fn of(story: &Story) -> Self {
        Self {
            file: story.is_in().to_owned(),
            node: story.node.clone(),
            line: story.line,
        }
    }
}

fn group_of_the_voice_of(world: &mut World, story: &Story, spoken: &Spoken) -> String {
    let cast = cast_of(world, story);

    cast.zip(spoken.who.as_ref())
        .and_then(|(cast, who)| Some(cast.people.get(who)?.group.clone()))
        .filter(|group| !group.is_empty())
        .unwrap_or_else(|| VOICES.to_owned())
}

fn voice_of(world: &mut World, story: &Story, spoken: &Spoken) -> Option<Sound> {
    if spoken.voice.is_empty() {
        return None;
    }

    let group = group_of_the_voice_of(world, story, spoken);
    let mut sound = Sound {
        file: spoken.voice.clone(),
        everywhere: true,
        group: VOICES.to_owned(),
        ..Sound::default()
    };

    if let Err(error) = sound.set("group", &Value::Text(group)) {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            who = spoken.who.as_ref().map(ToString::to_string),
            "whoever speaks in a story is of no group of sounds, and is heard as a voice"
        );
    }

    Some(sound)
}

pub(crate) fn heard_as_it_stands(world: &mut World, story: &Story) -> Option<Sound> {
    let (spoken, _) = spoken_now(world, story)?;

    voice_of(world, story, &spoken)
}

fn begins(world: &mut World, of: Entity, story: &Story, spoken: &Spoken) -> Option<Entity> {
    let voice = voice_of(world, story, spoken)?;
    let speaker = spoken
        .who
        .as_ref()
        .and_then(|who| found(world, of, who))
        .filter(|speaker| world.get::<Place>(*speaker).is_some());

    let sound = Sound {
        everywhere: speaker.is_none(),
        ..voice
    };

    let standing = speaker
        .and_then(|speaker| world.get::<Standing>(speaker))
        .copied()
        .unwrap_or_default();
    let made = world
        .spawn((
            Place::default(),
            standing,
            sound,
            GoesWhenHeard,
            PlayedBy(of),
            VoiceOfAStory,
        ))
        .id();

    if let Some(speaker) = speaker {
        world.entity_mut(made).insert(ChildOf(speaker));
    }

    if story.seconds > 0.0 {
        world.entity_mut(made).insert(SentTo(story.seconds));
    }

    Some(made)
}

fn is_silenced(world: &mut World, uttered: &Uttered) {
    if let Some(sound) = uttered.sound
        && world.get_entity(sound).is_ok()
    {
        world.despawn(sound);
    }
}

fn is_paused(world: &World, story: Entity) -> bool {
    world
        .get::<Story>(story)
        .is_none_or(|story| !story.node.is_empty())
}

pub fn stories_are_voiced(world: &mut World) {
    let playing = playing(world);

    if playing.is_empty() && world.resource::<Voiced>().0.is_empty() {
        return;
    }

    let cut = mem::take(&mut world.resource_mut::<Stories>().cut);

    world.resource_scope(|world, mut voiced: Mut<'_, Voiced>| {
        voiced.0.retain(|of, uttered| {
            let goes_on = playing.iter().any(|(playing, _)| playing == of);

            let is_silent_from_now_on = uttered.is_left_by_hand
                || cut.contains(of)
                || is_paused(world, *of)
                || is_out_of_play(world, *of);

            if !goes_on && is_silent_from_now_on {
                is_silenced(world, uttered);
            }

            goes_on
        });

        for (of, story) in playing {
            let line = Line::of(&story);
            let before = voiced.0.get(&of);

            if before.is_some_and(|before| before.line == line) {
                continue;
            }

            let now = spoken_now(world, &story);
            let is_spoken_over = now
                .as_ref()
                .is_some_and(|(spoken, _)| !spoken.voice.is_empty());

            if let Some(before) = before
                && (before.is_left_by_hand || is_spoken_over || cut.contains(&of))
            {
                is_silenced(world, before);
            }

            let is_left_by_hand = now.as_ref().is_none_or(|(_, waits)| *waits);
            let sound = now.and_then(|(spoken, _)| begins(world, of, &story, &spoken));

            voiced.0.insert(
                of,
                Uttered {
                    line,
                    sound,
                    is_left_by_hand,
                },
            );
        }
    });
}
