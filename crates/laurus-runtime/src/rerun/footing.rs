use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        mpsc::{Sender, channel},
    },
    thread::Builder,
    time::Duration,
};

use laurus_input::Wishes;
use laurus_interface::Speech;
use laurus_scene::{Clock, Id, Known, Unfolded};
use laurus_script::{Scripts, a_script_is_off, scripts_go_on_unheard, scripts_that_are_off};

use crate::{
    beheld::Beheld,
    choices::{AsSet, KeptListening, listening_kept, listens_again},
    course::Kept,
    error::{Error, Result},
    game::{Bound, Game},
    prefabs::PrefabFiles,
    preferences::Volumes,
    record::Record,
    regions::with_the_regions,
    roots::Roots,
    saves::{self, PlayedBefore, Saved, Saves, Taken, names_what_has_none},
    slowing::Slowing,
    voices::{HeardIn, VoicesOfTheGame},
};

const WRITES_FOOTINGS: &str = "laurus-footing";

pub(crate) struct Whence {
    pub path: PathBuf,
    pub roots: Roots,
    pub library: PathBuf,
    pub prefabs: PrefabFiles,
    pub began: Arc<Unfolded>,
    pub kept_before: Kept,
    pub played_before: PlayedBefore,
    pub scene: String,
}

pub(crate) struct Footing {
    pub whence: Arc<Whence>,
    pub scripts: BTreeMap<String, Arc<str>>,
    text: Arc<OnceLock<Option<Box<str>>>>,
    named_for_it: Vec<Id>,
    off: Vec<Id>,
    left_over: Duration,
    clock: Clock,
    slowing: Slowing,
    record: Record,
    as_set: Option<AsSet>,
    volumes: Volumes,
    saves: Saves,
    speech: Option<Speech>,
    heard_in: Option<HeardIn>,
    voices: Option<VoicesOfTheGame>,
    wishes: Wishes,
    is_being_made: bool,
    listening: Option<KeptListening>,
}

struct ToWrite {
    taken: Taken,
    text: Arc<OnceLock<Option<Box<str>>>>,
}

pub(crate) struct Scribe {
    writes: Sender<ToWrite>,
}

fn written(taken: Taken) -> Option<Box<str>> {
    taken
        .text()
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "a moment of the run cannot be gone back to"
            );
        })
        .ok()
        .map(String::into_boxed_str)
}

impl Scribe {
    pub fn begin() -> Result<Self> {
        let (writes, asked) = channel::<ToWrite>();

        Builder::new()
            .name(WRITES_FOOTINGS.to_owned())
            .spawn(move || {
                for ToWrite { taken, text } in asked {
                    text.set(written(taken)).ok();
                }
            })
            .map_err(|source| Error::NoThreadToLookBackOn { source })?;

        Ok(Self { writes })
    }

    fn takes(&self, taken: Taken) -> Arc<OnceLock<Option<Box<str>>>> {
        let text = Arc::new(OnceLock::new());
        let to_write = ToWrite {
            taken,
            text: Arc::clone(&text),
        };

        if let Err(unsent) = self.writes.send(to_write) {
            unsent.0.text.set(None).ok();
        }

        text
    }
}

impl Footing {
    pub fn taken(game: &mut Game, whence: &Arc<Whence>, scribe: &Scribe) -> Self {
        let (taken, named) = with_the_regions(&mut game.world, |regions, world| {
            let named = names_what_has_none(world, regions);
            let taken = saves::taken(
                world,
                regions,
                &whence.scene,
                &whence.began,
                &whence.kept_before,
            );

            (taken, named)
        });
        let off = scripts_that_are_off(&mut game.world)
            .into_iter()
            .filter_map(|entity| game.world.get::<Id>(entity).cloned())
            .collect();
        let listening = listening_kept(&game.world);
        let named_for_it = named
            .into_iter()
            .filter_map(|entity| game.world.entity_mut(entity).take::<Id>())
            .collect();
        let world = &game.world;

        Self {
            whence: Arc::clone(whence),
            scripts: world.resource::<Scripts>().texts(),
            text: scribe.takes(taken),
            named_for_it,
            off,
            left_over: game.left_over,
            clock: *world.resource::<Clock>(),
            slowing: world.resource::<Slowing>().clone(),
            record: world.resource::<Record>().clone(),
            as_set: world.get_resource::<AsSet>().cloned(),
            volumes: *world.resource::<Volumes>(),
            saves: world.resource::<Saves>().only_looked_into(),
            speech: world.get_resource::<Speech>().cloned(),
            heard_in: world.get_resource::<HeardIn>().copied(),
            voices: world.get_resource::<VoicesOfTheGame>().cloned(),
            wishes: world.resource::<Bound>().0.wishes().clone(),
            is_being_made: world.resource::<Beheld>().is_of_one_being_made(),
            listening,
        }
    }

    pub fn bytes(&self) -> usize {
        self.text
            .get()
            .and_then(Option::as_ref)
            .map_or(0, |text| text.len())
    }

    pub fn saved(&self, game: &Game) -> Result<Saved> {
        let text = self
            .text
            .wait()
            .as_ref()
            .ok_or(Error::NothingToLookBackFrom)?;

        Saved::told_in(
            text,
            &self.whence.path,
            game.registry(),
            game.world.resource(),
        )
    }

    pub fn is_lent_to(&self, game: &mut Game) {
        let world = &mut game.world;
        let mut record = self.record.clone();

        record.is_kept_no_more();
        world.insert_resource(record);
        world.insert_resource(self.saves.clone());
        world.insert_resource(self.volumes);
        world.insert_resource(self.whence.kept_before.clone());
        world.insert_resource(self.whence.played_before);

        if let Some(as_set) = &self.as_set {
            world.insert_resource(as_set.clone());
        }

        if let Some(speech) = &self.speech {
            world.insert_resource(speech.clone());
        }

        if let Some(heard_in) = self.heard_in {
            world.insert_resource(heard_in);
        }

        if let Some(voices) = &self.voices {
            world.insert_resource(voices.clone());
        }

        world
            .resource_mut::<Beheld>()
            .is_of_a_game_being_made(self.is_being_made);

        if let Err(error) = world
            .resource_mut::<Bound>()
            .0
            .wishes_are(self.wishes.clone())
        {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the run is looked back on with other bindings"
            );
        }
    }

    pub fn is_stood_on_by(&self, game: &mut Game) {
        game.left_over = self.left_over;

        let world = &mut game.world;

        world.insert_resource(self.clock);
        world.insert_resource(self.slowing.clone());

        scripts_go_on_unheard(world);

        for id in &self.off {
            if let Some(entity) = world.resource::<Known>().entity(id) {
                a_script_is_off(world, entity);
            }
        }

        if let Some(listening) = &self.listening {
            listens_again(world, listening);
        }

        for id in &self.named_for_it {
            if let Some(entity) = world.resource::<Known>().entity(id) {
                world.entity_mut(entity).remove::<Id>();
            }
        }
    }
}
