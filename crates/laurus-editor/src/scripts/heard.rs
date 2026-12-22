use std::path::PathBuf;

use laurus_runtime::Roots;
use laurus_scene::{
    Id,
    ecs::{
        change_detection::{DetectChanges, Tick},
        entity::Entity,
        world::{World, WorldId},
    },
};
use laurus_script::{Error, Faults, Hook, Where};

use crate::scripts::whole;

const MADE_AS_IT_RUNS: &str = "what the game made";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub path: PathBuf,
    pub at: Where,
    pub hook: Option<Hook>,
    pub words: String,
    pub whose: Vec<String>,
}

#[derive(Default)]
pub struct Hearing {
    last: Option<(WorldId, Tick, usize)>,
    pub heard: Vec<Heard>,
}

fn whose(world: &World, entity: Entity) -> String {
    world
        .get::<Id>(entity)
        .map_or_else(|| MADE_AS_IT_RUNS.to_owned(), |id| id.as_str().to_owned())
}

fn heard_in(world: &World, faults: &[(Entity, Error)], roots: &Roots) -> Vec<Heard> {
    let mut all: Vec<Heard> = Vec::new();

    for (entity, error) in faults {
        let Ok(path) = roots.found(error.file()) else {
            continue;
        };
        let heard = Heard {
            path: whole(&path),
            at: error.at(),
            hook: error.hook(),
            words: error.words(),
            whose: vec![whose(world, *entity)],
        };
        let same = all.iter_mut().find(|had| {
            (&had.path, had.at, had.hook, &had.words)
                == (&heard.path, heard.at, heard.hook, &heard.words)
        });

        match same {
            Some(had) => had.whose.extend(heard.whose),
            None => all.push(heard),
        }
    }

    all
}

impl Heard {
    pub fn says(&self) -> String {
        let whose = match self.whose.as_slice() {
            [] => MADE_AS_IT_RUNS.to_owned(),
            [one] => one.clone(),
            [one, more @ ..] => format!("{one} and {} more", more.len()),
        };

        match self.hook {
            Some(hook) => format!("{}, in {} of {whose}", self.words, hook.name()),
            None => format!("{}, in {whose}", self.words),
        }
    }
}

impl Hearing {
    pub fn listens(&mut self, world: Option<&World>, roots: Option<&Roots>) -> bool {
        let Some((world, roots)) = world.zip(roots) else {
            self.last = None;

            return false;
        };
        let Some(faults) = world.get_resource_ref::<Faults>() else {
            return false;
        };

        let now = Some((world.id(), faults.last_changed(), faults.0.len()));

        if self.last == now {
            return false;
        }

        self.last = now;
        self.heard = heard_in(world, &faults.0, roots);

        true
    }
}
