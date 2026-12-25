use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use bevy_ecs::{entity::Entity, query::With, world::Mut};
use glam::DVec3;
use laurus_audio::{Desk, Ears};
use laurus_render::View;
use laurus_scene::{Id, Known, Registry, Standing, Whole};

use super::{
    Stage, as_the_world_sees,
    listening::{HeardAt, Listening, says_it_alone},
};
use crate::{
    cables::{Cable, way_of},
    cutscenes::{
        CuedSince, Cutscene, SaidIn, StoodAt, cued_at, filmed_at, lines_at, points_of, rail_of,
        stands_at,
    },
    day::SkySetByLanes,
    error::{Error, Result},
    films::Video,
    motion::Rigs,
    sound::{Sound, falls_of, turns::Come, whose_turn},
    stories::{Story, heard_as_it_stands},
    subtitles::{HeardFrom, Speaking},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub cutscene: Id,
    pub seconds: f64,
    pub goes: bool,
    pub is_looked_through: bool,
}

#[derive(Default)]
pub(super) struct Scrubbed {
    wanted: Option<Moment>,
    shown: Option<Moment>,
    pub(super) is_stale: bool,
    touched: BTreeSet<Id>,
    has_touched_the_whole: bool,
    rigs: Rigs,
    listening: Listening,
    said: Option<(Story, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Led {
    pub points: Vec<(Id, DVec3)>,
    pub along: Vec<DVec3>,
}

fn come_to(gone: f64, loops: bool, lasts: Option<f64>) -> Option<f64> {
    match lasts.filter(|lasts| *lasts > 0.0) {
        Some(lasts) if loops => Some(gone.rem_euclid(lasts)),
        Some(lasts) => Some(gone).filter(|gone| *gone < lasts),
        None => Some(gone),
    }
}

impl Stage {
    pub fn stands_at_a_moment(&mut self, moment: Option<Moment>) {
        if let Some(edited) = &mut self.edited {
            edited.scrubbed.wanted = moment;
        }
    }

    pub fn hears_a_story_as_it_stands(&mut self, said: Option<(Story, f64)>) {
        if let Some(edited) = &mut self.edited {
            edited.scrubbed.said = said;
        }
    }

    pub fn moment(&self) -> Option<&Moment> {
        self.edited
            .as_ref()
            .filter(|edited| edited.set_aside.is_none())
            .and_then(|edited| edited.scrubbed.wanted.as_ref())
    }

    pub fn rolls_at(&self, cutscene: &Id) -> Option<f64> {
        let world = &self.game.world;
        let cutscene = world.resource::<Known>().entity(cutscene)?;

        world
            .get::<Cutscene>(cutscene)
            .filter(|said| said.plays)
            .map(|said| said.seconds)
    }

    fn scrubbed(&self) -> Option<(Entity, f64)> {
        let moment = self.moment()?;
        let cutscene = self
            .game
            .world
            .resource::<Known>()
            .entity(&moment.cutscene)?;

        Some((cutscene, moment.seconds))
    }

    pub fn filmed_at_the_moment(&self, otherwise: View) -> Option<View> {
        let (cutscene, seconds) = self.scrubbed()?;
        let world = &self.game.world;

        filmed_at(world, cutscene, seconds, Some(otherwise))
            .map(|filmed| filmed.view)
            .map(|view| as_the_world_sees(world, view))
    }

    pub(super) fn films_at_the_moment(&self) -> BTreeMap<Entity, f64> {
        let Some((cutscene, seconds)) = self.scrubbed() else {
            return BTreeMap::new();
        };
        let world = &self.game.world;
        let is_looked_through = self.moment().is_some_and(|moment| moment.is_looked_through);

        cued_at(world, cutscene, seconds)
            .into_iter()
            .filter(|(of, _)| {
                world
                    .get::<Video>(*of)
                    .is_some_and(|video| is_looked_through || !video.fills_the_screen)
            })
            .map(|(of, since)| (of, since.seconds))
            .collect()
    }

    pub(super) fn hears_the_moment(
        &mut self,
        desk: Option<&mut Desk>,
        (ears, volume): (&Ears, f32),
        passed: Duration,
    ) {
        let said = self
            .edited
            .as_ref()
            .and_then(|edited| edited.scrubbed.said.as_ref());

        if let Some((story, seconds)) = said
            && let Some(voice) = heard_as_it_stands(&mut self.game.world, story)
        {
            says_it_alone(
                (&mut self.game.world, &mut self.sounds),
                desk,
                (&voice, *seconds),
                (ears, volume),
                passed,
            );

            return;
        }

        let goes = self.moment().is_some_and(|moment| moment.goes);
        let at = self.scrubbed().map(|(cutscene, seconds)| HeardAt {
            cutscene,
            seconds,
            goes,
        });

        if let Some(edited) = &mut self.edited {
            edited.scrubbed.listening.hears(
                (&mut self.game.world, &mut self.sounds),
                |file| self.films.sound_of(file),
                desk,
                at,
                (ears, volume),
                passed,
            );
        }
    }

    pub fn sounding(&self) -> BTreeSet<Id> {
        self.sounds
            .sounding()
            .filter_map(|of| self.game.world.get::<Id>(of).cloned())
            .collect()
    }

    pub(super) fn lines_at_the_moment(&self) -> Vec<SaidIn> {
        self.scrubbed()
            .map_or_else(Vec::new, |(cutscene, seconds)| {
                lines_at(&self.game.world, cutscene, seconds)
            })
    }

    pub(super) fn speaking_at_the_moment(&self) -> Vec<Speaking> {
        let Some((cutscene, seconds)) = self.scrubbed() else {
            return Vec::new();
        };
        let world = &self.game.world;

        cued_at(world, cutscene, seconds)
            .into_iter()
            .filter_map(|(of, since)| self.speaking_of(of, since))
            .collect()
    }

    fn speaking_of(&self, of: Entity, CuedSince { seconds, turn }: CuedSince) -> Option<Speaking> {
        let world = &self.game.world;
        let at = world.get::<Standing>(of).map(|standing| standing.at);
        let heard = |everywhere: bool, decibels: f32, falls| match at.filter(|_| !everywhere) {
            Some(at) => HeardFrom::At {
                at,
                decibels,
                falls,
            },
            None => HeardFrom::Everywhere,
        };

        if let Some(sound) = world.get::<Sound>(of)
            && at.is_some()
            && !sound.file.is_empty()
        {
            let by = whose_turn(world, of, sound);
            let Come { sound, seconds, .. } =
                sound
                    .at_turn(turn)
                    .come_to(&by, seconds, |file| self.sounds.lasts_of(file))?;

            let gone = seconds * f64::from(sound.pitch);

            return Some(Speaking {
                seconds: come_to(gone, sound.loops, self.sounds.lasts_of(&sound.file))?,
                heard: heard(sound.everywhere, sound.decibels, falls_of(&sound)),
                heard_in: self.sounds.heard_in_of(&sound.file),
                spoken: self.sounds.spoken(&sound.file).cloned(),
                begins_after: self.sounds.begins_after(&sound.file),
                file: sound.file,
            });
        }

        let video = world.get::<Video>(of)?;

        Some(Speaking {
            file: video.file.clone(),
            seconds: come_to(seconds, video.loops, self.films.lasts_of(&video.file))?,
            heard: heard(video.fills_the_screen, video.decibels, None),
            heard_in: self.films.heard_in_of(&video.file),
            spoken: None,
            begins_after: 0.0,
        })
    }

    pub fn led_by(&self, dolly: &Id) -> Option<Led> {
        let world = &self.game.world;
        let dolly = world.resource::<Known>().entity(dolly)?;

        let along = if world.get::<Cable>(dolly).is_some() {
            way_of(world, dolly).concat()
        } else {
            rail_of(world, dolly)?.drawn().collect()
        };

        Some(Led {
            points: points_of(world, dolly)
                .into_iter()
                .filter_map(|(point, at)| Some((world.get::<Id>(point)?.clone(), at)))
                .collect(),
            along,
        })
    }

    pub(super) fn shows_the_moment(&mut self) {
        let Some(edited) = &mut self.edited else {
            return;
        };
        let scrubbed = &mut edited.scrubbed;

        let rigs = self.game.world.resource::<Rigs>();
        let has_a_rig_come = scrubbed.wanted.is_some() && !rigs.is(&scrubbed.rigs);

        if scrubbed.wanted == scrubbed.shown && !scrubbed.is_stale && !has_a_rig_come {
            return;
        }

        scrubbed.rigs = rigs.clone();
        scrubbed.shown.clone_from(&scrubbed.wanted);
        scrubbed.is_stale = false;

        if let Err(error) = self.puts_back_what_was_scrubbed() {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what a cutscene moved is not put back as it is written"
            );
        }

        let Some((cutscene, seconds)) = self.scrubbed() else {
            return;
        };
        let world = &mut self.game.world;

        let StoodAt { touched, lacks } = stands_at(world, cutscene, seconds);
        let ids = touched
            .iter()
            .filter_map(|of| world.get::<Id>(*of).cloned())
            .collect();
        let has_touched_the_whole = touched.iter().any(|of| world.get::<Whole>(*of).is_some());

        if let Some(edited) = &mut self.edited {
            edited.scrubbed.touched = ids;
            edited.scrubbed.has_touched_the_whole = has_touched_the_whole;
            edited.scrubbed.is_stale = lacks;
        }
    }

    fn puts_back_what_was_scrubbed(&mut self) -> Result<()> {
        let Some(edited) = &mut self.edited else {
            return Ok(());
        };
        let set_by_lanes: Vec<Entity> = self
            .game
            .world
            .query_filtered::<Entity, With<SkySetByLanes>>()
            .iter(&self.game.world)
            .collect();

        for of in set_by_lanes {
            self.game.world.entity_mut(of).remove::<SkySetByLanes>();
        }

        let touched = std::mem::take(&mut edited.scrubbed.touched);
        let has_touched_the_whole = std::mem::take(&mut edited.scrubbed.has_touched_the_whole);

        self.game
            .world
            .resource_scope(|world, registry: Mut<'_, Registry>| {
                edited.written.followed_by(world, &registry, &touched)?;

                if has_touched_the_whole {
                    edited.written.whole_followed_by(world, &registry)?;
                }

                Ok(())
            })
            .map_err(|source| Error::Spawning { source })
    }
}
