use std::collections::HashMap;

use bevy_ecs::{component::Component, entity::Entity, resource::Resource, world::World};
use laurus_audio::Fade;
use laurus_scene::Part;
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

use crate::sound::Sound;

const SOUND: (&str, Takes) = ("sound", Takes::Entity);
const SECONDS: (&str, Takes) = ("seconds", Takes::Number);
const REFUSES: &[Refuses] = &[Refuses::Gone, Refuses::Without];
const REFUSES_A_VALUE: &[Refuses] = &[Refuses::Gone, Refuses::Without, Refuses::Part];
const SILENT_AT_OR_UNDER: f32 = -100.0;
pub(super) const LONGEST_APART: f64 = 60.0;

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct SoundHead {
    pub seconds: f64,
    pub sought: Option<f64>,
    pub file: String,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct Lengths(pub HashMap<String, f64>);

#[derive(Clone, Copy, Debug, Component)]
pub struct FadesFrom(pub f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Level {
    from: f32,
    to: f32,
    over: f64,
    gone: f64,
    asked: (f32, f32),
}

#[derive(Default)]
pub(super) struct Rang(HashMap<String, [f64; 2]>);

fn gain_of(decibels: f32, faded_by: f32) -> f32 {
    if decibels + faded_by <= SILENT_AT_OR_UNDER {
        0.0
    } else {
        10.0_f32.powf(faded_by / 20.0)
    }
}

impl Level {
    pub(super) fn begun(sound: &Sound, fades_from: Option<FadesFrom>) -> Self {
        let (faded_by, over) =
            fades_from.map_or((sound.faded_by, sound.fades_over), |from| (from.0, 0.0));
        let gain = gain_of(sound.decibels, faded_by);

        let mut level = Self {
            from: gain,
            to: gain,
            over: 0.0,
            gone: 0.0,
            asked: (faded_by, over),
        };

        level.follows(sound);
        level
    }

    pub(super) fn follows(&mut self, sound: &Sound) {
        let asked = (sound.faded_by, sound.fades_over);

        if asked != self.asked {
            self.from = self.now();
            self.over = f64::from(sound.fades_over);
            self.gone = 0.0;
            self.asked = asked;
        }

        self.to = gain_of(sound.decibels, sound.faded_by);
    }

    pub(super) fn goes_by(&mut self, seconds: f64) {
        self.gone = (self.gone + seconds).min(self.over);
    }

    pub(super) fn now(&self) -> f32 {
        if self.is_done() {
            self.to
        } else {
            self.from + (self.to - self.from) * (self.gone / self.over) as f32
        }
    }

    pub(super) fn is_done(&self) -> bool {
        self.gone >= self.over
    }

    pub(super) fn told(&self, pace: f64) -> Fade {
        Fade {
            now: self.now(),
            to: self.to,
            over: ((self.over - self.gone) / pace) as f32,
        }
    }
}

impl Rang {
    pub(super) fn goes_by(&mut self, in_the_world: f64, really: f64) {
        self.0.retain(|_, [world, real]| {
            *world += in_the_world;
            *real += really;

            world.min(*real) < LONGEST_APART
        });
    }

    pub(super) fn lets_ring(&mut self, sound: &Sound) -> bool {
        let is_too_soon = self
            .0
            .get(&sound.file)
            .is_some_and(|ago| ago[usize::from(sound.everywhere)] < f64::from(sound.apart));

        if !is_too_soon {
            self.0.insert(sound.file.clone(), [0.0; 2]);
        }

        !is_too_soon
    }
}

impl Sound {
    pub(super) fn forgets_its_fading(&mut self) {
        self.faded_by = 0.0;
        self.fades_over = 0.0;
        self.stops_faded = false;
    }
}

fn with_a_sound(world: &World, call: &Call<'_>) -> Result<(Entity, Sound), Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    let sound = world
        .get::<Sound>(entity)
        .ok_or(Refusal::Without { part: Sound::NAME })?;

    Ok((entity, sound.clone()))
}

fn as_a_field(field: &str, number: f64) -> Result<Sound, Refusal> {
    let mut sound = Sound::default();

    sound
        .set(field, &laurus_scene::Value::Number(number))
        .map_err(|source| Refusal::Part {
            part: Sound::NAME,
            source,
        })?;

    Ok(sound)
}

fn led_to(world: &mut World, entity: Entity, (faded_by, over, stops): (f32, f32, bool)) {
    let was_faded_by = world
        .get::<Sound>(entity)
        .filter(|sound| {
            let is_the_first = world.get::<FadesFrom>(entity).is_none();

            sound.plays && (is_the_first || sound.fades_over <= 0.0)
        })
        .map(|sound| sound.faded_by);

    if let Some(was) = was_faded_by {
        world.entity_mut(entity).insert(FadesFrom(was));
    }

    if let Some(mut sound) = world.get_mut::<Sound>(entity) {
        sound.faded_by = faded_by;
        sound.fades_over = over;
        sound.stops_faded = stops;
        a_script_wrote(
            world,
            entity,
            Sound::NAME,
            &["faded_by", "fades_over", "stops_faded"],
        );
    }
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "sound_at",
        takes: &[SOUND],
        gives: Gives::Number,
        refuses: REFUSES,
        says: "How many seconds into its file a sound stands, or where it was just sent; 0 while it does not play.",
        example: "let bell = play(\"bell.ogg\", stands_at(me), -6);\n\nprint(sound_at(bell));",
        does: |world, call| {
            let (entity, sound) = with_a_sound(world, call)?;

            let head = world.get::<SoundHead>(entity);

            let stands_at = head
                .and_then(|head| head.sought)
                .or_else(|| head.filter(|_| sound.plays).map(|head| head.seconds));

            Ok(Said::Number(stands_at.unwrap_or_default()))
        },
    },
    Verb {
        name: "sound_lasts",
        takes: &[SOUND],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: REFUSES,
        says: "How many seconds a sound's file lasts, or () until it has been read.",
        example: "let bell = play(\"bell.ogg\", stands_at(me), -6);\n\nprint(sound_lasts(bell));",
        does: |world, call| {
            let (entity, sound) = with_a_sound(world, call)?;

            let taken = world
                .get::<SoundHead>(entity)
                .map(|head| head.file.as_str())
                .filter(|file| !file.is_empty());

            let files = sound.files();
            let file = taken.or_else(|| files.each().next());

            let lasts = file.and_then(|file| world.get_resource::<Lengths>()?.0.get(file));

            Ok(lasts.map_or(Said::Nothing, |lasts| Said::Number(*lasts)))
        },
    },
    Verb {
        name: "seek_sound",
        takes: &[SOUND, SECONDS],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Sends a sound to a place so many seconds into its file, held within it; one that does not play begins there.",
        example: "let bell = play(\"bell.ogg\", stands_at(me), -6);\n\nseek_sound(bell, 0.5);",
        does: |world, call| {
            let (entity, _) = with_a_sound(world, call)?;
            let seconds = call.number(1)?;

            let mut head = world.get::<SoundHead>(entity).cloned().unwrap_or_default();

            head.sought = Some(if seconds.is_finite() {
                seconds.max(0.0)
            } else {
                0.0
            });
            world.entity_mut(entity).insert(head);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "fade_sound",
        takes: &[SOUND, ("decibels", Takes::Number), SECONDS],
        gives: Gives::Nothing,
        refuses: REFUSES_A_VALUE,
        says: "Fades a sound over so many seconds to be as loud as so many decibels of its part would make it.",
        example: "let bell = play(\"bell.ogg\", stands_at(me), -6);\n\nfade_sound(bell, -30, 2);",
        does: |world, call| {
            let (entity, sound) = with_a_sound(world, call)?;
            let decibels = as_a_field("decibels", call.number(1)?)?.decibels;
            let over = as_a_field("fades_over", call.number(2)?)?.fades_over;

            led_to(world, entity, (decibels - sound.decibels, over, false));

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "fade_out_sound",
        takes: &[SOUND, SECONDS],
        gives: Gives::Nothing,
        refuses: REFUSES_A_VALUE,
        says: "Fades a sound to silence over so many seconds and then stops it.",
        example: "let bell = play(\"bell.ogg\", stands_at(me), -6);\n\nfade_out_sound(bell, 1.5);",
        does: |world, call| {
            let (entity, sound) = with_a_sound(world, call)?;
            let over = as_a_field("fades_over", call.number(1)?)?.fades_over;

            if sound.plays {
                let faded_by = SILENT_AT_OR_UNDER - sound.decibels;

                led_to(world, entity, (faded_by, over, true));
            }

            Ok(Said::Nothing)
        },
    },
];
