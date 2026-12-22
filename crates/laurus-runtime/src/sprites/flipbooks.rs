#[cfg(test)]
mod tests;

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{Changed, Without},
    system::{Commands, Query, Res},
    world::{Mut, World as Entities},
};
use laurus_scene::{Clip, Clips, Clock, Flipbook, Part, Sprite};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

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

    fn clip_named(&mut self, flipbook: &Flipbook, name: &str) -> Option<Clip> {
        self.clips(&flipbook.clips)?.named(name).cloned()
    }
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

fn goes_on(flipbook: &mut Mut<'_, Flipbook>, leafed: &mut Leafed, clip: Clip, passed: f32) -> Clip {
    let seconds = flipbook.seconds + passed;

    if !clip.has_ended_at(seconds) {
        flipbook.seconds = if clip.loops {
            seconds.rem_euclid(clip.seconds())
        } else {
            seconds
        };

        return clip;
    }

    let next = (!flipbook.next.is_empty())
        .then(|| leafed.clip_named(flipbook, &flipbook.next))
        .flatten();

    match next {
        Some(next) => {
            flipbook.clip.clone_from(&next.name);
            flipbook.seconds = 0.0;
            leafed.clip.clone_from(&next.name);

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
    leafed: &mut Leafed,
    passed: Option<f32>,
) {
    is_another_clip(flipbook, leafed);

    if let Some(clip) = leafed.clip_named(flipbook, &flipbook.clip) {
        let clip = match passed {
            Some(passed) if flipbook.plays => goes_on(flipbook, leafed, clip, passed),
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
    flipbooks: impl Iterator<Item = Leafing<'a>>,
    passed: Option<f32>,
) {
    for (entity, mut flipbook, mut sprite, leafed) in flipbooks {
        match leafed {
            Some(mut leafed) => leafs(&mut flipbook, &mut sprite, &mut leafed, passed),

            None => {
                let mut leafed = Leafed::of(&flipbook);

                leafs(&mut flipbook, &mut sprite, &mut leafed, passed);
                commands.entity(entity).insert(leafed);
            }
        }
    }
}

pub fn flipbooks_turn(
    clock: Res<'_, Clock>,
    mut commands: Commands<'_, '_>,
    mut flipbooks: Query<'_, '_, Leaves, Without<Afar>>,
) {
    each_leafs(&mut commands, flipbooks.iter_mut(), Some(clock.seconds()));
}

pub fn flipbooks_show(
    mut commands: Commands<'_, '_>,
    mut flipbooks: Query<'_, '_, Leaves, (Changed<Flipbook>, Without<Afar>)>,
) {
    each_leafs(&mut commands, flipbooks.iter_mut(), None);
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

    let Some(mut flipbook) = world.get_mut::<Flipbook>(entity) else {
        return Err(Refusal::Without {
            part: Flipbook::NAME,
        });
    };

    let has_it = Clips::of(&flipbook)
        .ok()
        .is_some_and(|clips| clips.named(name).is_some());

    if !has_it {
        return Err(Refusal::NoSuchClip {
            name: name.to_owned(),
        });
    }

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
