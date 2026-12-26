use std::{collections::BTreeSet, time::Duration};

use bevy_ecs::{entity::Entity, world::World};
use laurus_audio::{Desk, Ears, Piece, Sounding};
use laurus_scene::Standing;

use super::Stage;
use crate::{
    cutscenes::{CuedSince, cued_at, cued_ever},
    films::{self, Films, Video},
    lips::{Voiced, is_a_voice},
    music::{self, Layer, Music},
    sound::{Cued, OnASheet, Sound, Sounds, groups::SoundGroups, whose_turn},
};

const HEARD_AFTER_A_MOVE: Duration = Duration::from_millis(200);
const BETWEEN_TWO_PLACES_HEARD: Duration = Duration::from_millis(80);
const SECONDS_OFF_WHILE_SCRUBBED: f64 = 0.04;
const SECONDS_OFF_WHILE_IT_GOES: f64 = 0.2;
const LETS_GO_AT_ONCE: f64 = f64::INFINITY;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeardAt {
    pub cutscene: Entity,
    pub seconds: f64,
    pub goes: bool,
}

#[derive(Default)]
pub(super) struct Listening {
    last: Option<HeardAt>,
    still_for: Duration,
    since_a_place: Duration,
}

pub(crate) fn hears_what_plays(
    world: &mut World,
    (sounds, films, music): (&mut Sounds, &mut Films, &mut music::Playing),
    mut desk: Option<&mut Desk>,
    (ears, volume): (&Ears, f32),
    from_heads: Vec<OnASheet>,
    really_passed: Duration,
) -> Vec<(Entity, Sounding)> {
    let mut on_sheets = films.on_sheets(world);

    on_sheets.extend(from_heads);

    sounds.is_also_voiced_by(films.says(world, desk.as_deref()));

    let from_sheets = sounds.hear(
        world,
        desk.as_deref_mut(),
        (ears, volume),
        &on_sheets,
        really_passed,
    );

    films.hear(
        world,
        desk.as_deref_mut(),
        (ears, volume),
        &from_sheets,
        sounds.telling_mut(),
    );
    music.hears(
        world,
        sounds,
        desk,
        music::Heard {
            volume,
            passed: really_passed,
            is_held: false,
        },
    );

    if let Some(telling) = sounds.telling_mut() {
        music.tells(world, telling);
        telling.ends();
    }

    from_sheets
}

impl Stage {
    pub(crate) fn asks_for_all_that_may_sound(&mut self) {
        let world = &mut self.game.world;
        let mut sounds = world.query::<&Sound>();
        let mut layers = world.query::<&Layer>();
        let mut music = world.query::<&Music>();

        let files: BTreeSet<String> = sounds
            .iter(world)
            .flat_map(|sound| sound.files().each().map(str::to_owned).collect::<Vec<_>>())
            .chain(layers.iter(world).map(|layer| layer.file.clone()))
            .chain(music.iter(world).map(|music| music.stinger.clone()))
            .filter(|file| !file.is_empty())
            .collect();

        for file in files {
            self.sounds.asks_for(&file);
        }
    }
}

fn cued<'a>(
    world: &World,
    sounds: &mut Sounds,
    sound_of: impl Fn(&str) -> Option<&'a Piece>,
    at: HeardAt,
) -> Vec<Cued> {
    let mut cued = Vec::new();

    for (of, CuedSince { seconds, turn }) in cued_at(world, at.cutscene, at.seconds) {
        let stands = world.get::<Standing>(of).map(|standing| standing.at);

        if let Some(sound) = world.get::<Sound>(of)
            && let Some(stands) = stands
            && !sound.file.is_empty()
        {
            let by = whose_turn(world, of, sound);

            cued.push(sounds.cued((of, by), &sound.at_turn(turn), stands, seconds));
        } else if let Some(video) = world.get::<Video>(of)
            && let Some(piece) = sound_of(&video.file)
        {
            let mut sound = films::sound_of(video);

            sound.everywhere |= stands.is_none();
            sounds.lends(&video.file, piece);
            cued.push(Cued {
                of,
                by: String::new(),
                said: sound.clone(),
                sound,
                at: world
                    .get::<Standing>(of)
                    .map(films::sounds_from)
                    .unwrap_or_default(),
                seconds,
            });
        }
    }

    cued
}

fn moves_the_lips_at(world: &mut World, sounds: &mut Sounds, cued: &[Cued]) {
    let groups = world
        .get_resource::<SoundGroups>()
        .cloned()
        .unwrap_or_default();
    let voiced: Vec<Voiced> = cued
        .iter()
        .filter(|cued| is_a_voice(groups.of_the_five(&cued.sound.group), &cued.sound.said_by))
        .filter_map(|cued| {
            let gone = cued.seconds * f64::from(cued.sound.pitch);
            let lasts = sounds.lasts_of(&cued.sound.file)?;

            Some(Voiced {
                by: cued.of,
                file: cued.sound.file.clone(),
                seconds: if cued.sound.loops {
                    gone.rem_euclid(lasts)
                } else {
                    gone
                },
                goes: 0.0,
                of_a_film: None,
            })
        })
        .collect();

    sounds.moves_the_lips_of_who_says(world, &voiced, LETS_GO_AT_ONCE);
}

fn asks_for_all_that_is_cued(world: &World, sounds: &mut Sounds, cutscene: Entity) {
    for of in cued_ever(world, cutscene) {
        if let Some(sound) = world.get::<Sound>(of) {
            sounds.asks_for_every_file_of(sound);
        }
    }
}

pub(super) fn says_it_alone(
    (world, sounds): (&mut World, &mut Sounds),
    desk: Option<&mut Desk>,
    (voice, seconds): (&Sound, f64),
    (ears, volume): (&Ears, f32),
    passed: Duration,
) {
    sounds.asks_for(&voice.file);

    let said = sounds.cued(
        (Entity::PLACEHOLDER, String::new()),
        voice,
        ears.at,
        seconds,
    );

    moves_the_lips_at(world, sounds, &[]);
    sounds.hears_what_is_cued(
        world,
        desk,
        (ears, volume),
        (&[said], SECONDS_OFF_WHILE_IT_GOES),
        passed,
    );
}

impl Listening {
    fn is_heard(&mut self, now: Option<HeardAt>, passed: Duration) -> bool {
        let last = std::mem::replace(&mut self.last, now);

        let (Some(now), Some(last)) = (now, last) else {
            self.still_for = HEARD_AFTER_A_MOVE;

            return now.is_some_and(|now| now.goes);
        };

        let gone = (now.seconds - last.seconds).abs();
        let has_moved = last.cutscene == now.cutscene
            && if last.goes {
                gone > SECONDS_OFF_WHILE_IT_GOES
            } else {
                gone > 0.0
            };

        self.still_for = if has_moved {
            Duration::ZERO
        } else if last.goes {
            HEARD_AFTER_A_MOVE
        } else {
            self.still_for.saturating_add(passed)
        };

        now.goes || self.still_for < HEARD_AFTER_A_MOVE
    }

    pub fn hears<'a>(
        &mut self,
        (world, sounds): (&mut World, &mut Sounds),
        sound_of: impl Fn(&str) -> Option<&'a Piece>,
        desk: Option<&mut Desk>,
        at: Option<HeardAt>,
        (ears, volume): (&Ears, f32),
        passed: Duration,
    ) {
        let stood_in = self.last.map(|last| last.cutscene);
        let is_heard = self.is_heard(at, passed);

        if let Some(HeardAt { cutscene, .. }) = at
            && stood_in != Some(cutscene)
        {
            asks_for_all_that_is_cued(world, sounds, cutscene);
        }

        let stands_at = at.map_or_else(Vec::new, |at| cued(world, sounds, sound_of, at));

        moves_the_lips_at(world, sounds, &stands_at);

        let cued = if is_heard { stands_at } else { Vec::new() };
        let goes = at.is_some_and(|at| at.goes);

        self.since_a_place = self.since_a_place.saturating_add(passed);

        let strays = if goes {
            SECONDS_OFF_WHILE_IT_GOES
        } else if self.since_a_place >= BETWEEN_TWO_PLACES_HEARD {
            SECONDS_OFF_WHILE_SCRUBBED
        } else {
            f64::INFINITY
        };

        if sounds.hears_what_is_cued(world, desk, (ears, volume), (&cued, strays), passed) {
            self.since_a_place = Duration::ZERO;
        }
    }
}

#[cfg(test)]
mod tests;
