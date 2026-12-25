#[cfg(test)]
mod tests;

use std::path::Path;

use bevy_ecs::{
    change_detection::DetectChanges,
    component::Component,
    entity::Entity,
    query::Without,
    system::{Commands, Query, Res, ResMut},
    world::{Mut, World as Entities},
};
use laurus_core::is_named_as_aseprite;
use laurus_scene::{Clips, Clock, Flipbook, Part, Sprite};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

use super::tags::{Played, TagsOfFiles};
use crate::regions::Afar;

const SPRITE: (&str, Takes) = ("sprite", Takes::Entity);

pub const VERBS: &[Verb] = &[
    Verb {
        name: "play_frames",
        takes: &[SPRITE, ("clip", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without, Refuses::NoSuchClip],
        says: "Plays a clip of the sprite's flipbook from its first frame.",
        example: "let figure = make();\n\nfigure.sprite = #{ columns: 4 };\nfigure.flipbook = #{ clips: \"walk 0-3 8\" };\nplay_frames(figure, \"walk\");",
        does: play_frames,
    },
    Verb {
        name: "frame_of",
        takes: &[SPRITE],
        gives: Gives::Count,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "The frame of its sheet a sprite shows, counted along the rows from the top left.",
        example: "let figure = make();\n\nfigure.sprite = #{ columns: 4, frame: 2 };\nprint(frame_of(figure));",
        does: frame_of,
    },
];

type Leaves = (
    Entity,
    &'static mut Flipbook,
    &'static mut Sprite,
    Option<&'static mut Leafed>,
);
type Leafing<'a> = (
    Entity,
    Mut<'a, Flipbook>,
    Mut<'a, Sprite>,
    Option<Mut<'a, Leafed>>,
);

#[derive(Debug, Default, Component)]
pub struct Leafed {
    read: Option<(String, Option<Clips>)>,
    clip: String,
    seconds: f32,
}

impl Leafed {
    fn of(flipbook: &Flipbook) -> Self {
        Self {
            read: None,
            clip: flipbook.clip.clone(),
            seconds: flipbook.seconds,
        }
    }

    fn clips(&mut self, text: &str) -> Option<&Clips> {
        if self.read.as_ref().is_none_or(|(read, _)| read != text) {
            let clips = Clips::read(text)
                .inspect_err(|error| {
                    tracing::warn!(
                        error = error as &dyn std::error::Error,
                        "the clips of a flipbook make no sense, so it plays none"
                    );
                })
                .ok();

            self.read = Some((text.to_owned(), clips));
        }

        self.read.as_ref().and_then(|(_, clips)| clips.as_ref())
    }

    fn clip_named(
        &mut self,
        (flipbook, picture, tags): (&Flipbook, &str, &mut TagsOfFiles),
        name: &str,
    ) -> Option<Played> {
        if has_the_tags_of(flipbook, picture) {
            return tags.clip_named(picture, name).map(Played::Tagged);
        }

        self.clips(&flipbook.clips)?
            .named(name)
            .cloned()
            .map(Played::Written)
    }
}

fn has_the_tags_of(flipbook: &Flipbook, picture: &str) -> bool {
    flipbook.clips.trim().is_empty() && is_named_as_aseprite(Path::new(picture))
}

fn is_another_clip(flipbook: &mut Mut<'_, Flipbook>, leafed: &mut Leafed) {
    if flipbook.clip == leafed.clip {
        return;
    }

    let was_set_with_it = flipbook.seconds.to_bits() != leafed.seconds.to_bits();

    if !was_set_with_it && flipbook.seconds != 0.0 {
        flipbook.seconds = 0.0;
    }

    leafed.clip.clone_from(&flipbook.clip);
}

fn goes_on(
    (flipbook, picture, tags): (&mut Mut<'_, Flipbook>, &str, &mut TagsOfFiles),
    leafed: &mut Leafed,
    clip: Played,
    passed: f32,
) -> Played {
    let seconds = flipbook.seconds + passed;

    if !clip.has_ended_at(seconds) {
        flipbook.seconds = if clip.loops() {
            seconds.rem_euclid(clip.seconds())
        } else {
            seconds
        };

        return clip;
    }

    let next = (!flipbook.next.is_empty())
        .then(|| leafed.clip_named((flipbook, picture, tags), &flipbook.next))
        .flatten();

    match next {
        Some(next) => {
            next.name().clone_into(&mut flipbook.clip);
            flipbook.seconds = 0.0;
            next.name().clone_into(&mut leafed.clip);

            next
        }

        None => {
            flipbook.plays = false;
            flipbook.seconds = clip.seconds();

            clip
        }
    }
}

fn leafs(
    flipbook: &mut Mut<'_, Flipbook>,
    sprite: &mut Mut<'_, Sprite>,
    (leafed, tags): (&mut Leafed, &mut TagsOfFiles),
    passed: Option<f32>,
) {
    is_another_clip(flipbook, leafed);

    if let Some(clip) = leafed.clip_named((flipbook, &sprite.picture, tags), &flipbook.clip) {
        let clip = match passed {
            Some(passed) if flipbook.plays => {
                goes_on((flipbook, &sprite.picture, tags), leafed, clip, passed)
            }

            _ => clip,
        };
        let frame = clip.frame_at(flipbook.seconds);

        if sprite.frame != frame {
            sprite.frame = frame;
        }
    }

    leafed.seconds = flipbook.seconds;
}

fn each_leafs<'a>(
    commands: &mut Commands<'_, '_>,
    tags: &mut TagsOfFiles,
    flipbooks: impl Iterator<Item = Leafing<'a>>,
    passed: Option<f32>,
) {
    for (entity, mut flipbook, mut sprite, leafed) in flipbooks {
        match leafed {
            Some(mut leafed) => leafs(&mut flipbook, &mut sprite, (&mut leafed, tags), passed),

            None => {
                let mut leafed = Leafed::of(&flipbook);

                leafs(&mut flipbook, &mut sprite, (&mut leafed, tags), passed);
                commands.entity(entity).insert(leafed);
            }
        }
    }
}

pub fn flipbooks_turn(
    clock: Res<'_, Clock>,
    mut tags: ResMut<'_, TagsOfFiles>,
    mut commands: Commands<'_, '_>,
    mut flipbooks: Query<'_, '_, Leaves, Without<Afar>>,
) {
    tags.follows_its_files();
    each_leafs(
        &mut commands,
        &mut tags,
        flipbooks.iter_mut(),
        Some(clock.seconds()),
    );
}

pub fn flipbooks_show(
    mut tags: ResMut<'_, TagsOfFiles>,
    mut commands: Commands<'_, '_>,
    mut flipbooks: Query<'_, '_, Leaves, Without<Afar>>,
) {
    let are_others = tags.follows_its_files();

    each_leafs(
        &mut commands,
        &mut tags,
        flipbooks.iter_mut().filter(|(_, flipbook, sprite, _)| {
            are_others
                || flipbook.is_changed()
                || (sprite.is_changed() && has_the_tags_of(flipbook, &sprite.picture))
        }),
        None,
    );
}

fn a_sprite(world: &Entities, call: &Call<'_>) -> Result<Entity, Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    Ok(entity)
}

fn play_frames(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = a_sprite(world, call)?;
    let name = call.text(1)?;

    if world.get::<Flipbook>(entity).is_none() {
        return Err(Refusal::Without {
            part: Flipbook::NAME,
        });
    }

    let has_it = world.resource_scope(|world, mut tags: Mut<'_, TagsOfFiles>| {
        let flipbook = world.get::<Flipbook>(entity)?;
        let picture = world
            .get::<Sprite>(entity)
            .map_or("", |sprite| sprite.picture.as_str());

        if has_the_tags_of(flipbook, picture) {
            tags.clip_named(picture, name).map(|_| ())
        } else {
            Clips::of(flipbook).ok()?.named(name).map(|_| ())
        }
    });

    let Some(mut flipbook) = has_it.and_then(|()| world.get_mut::<Flipbook>(entity)) else {
        return Err(Refusal::NoSuchClip {
            name: name.to_owned(),
        });
    };

    flipbook.clip = name.to_owned();
    flipbook.seconds = 0.0;
    flipbook.plays = true;
    a_script_wrote(world, entity, Flipbook::NAME, &["clip", "seconds", "plays"]);

    Ok(Said::Nothing)
}

fn frame_of(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = a_sprite(world, call)?;

    let sprite = world
        .get::<Sprite>(entity)
        .ok_or(Refusal::Without { part: Sprite::NAME })?;

    Ok(Said::Count(i64::from(sprite.frame)))
}
