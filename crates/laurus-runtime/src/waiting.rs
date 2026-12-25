use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::Sender,
    },
};

use bevy_ecs::{entity::Entity, world::World};
use laurus_interface::{Followed, Follows, Interface, Speech};
use laurus_render::{Area, Gpu, Overlay, World as Drawn};
use laurus_scene::{Known, Registry};

use crate::{
    ahead::readying::GivesWay,
    error::{Error, Result},
    interface::{Pointing, Screen},
    prefabs::PrefabFiles,
    project::Opened,
    roots::Roots,
    watch::Watcher,
};

pub const OPENED: &str = "opened";

const STEPS_BESIDE_THE_MODELS: u32 = 5;

#[derive(Debug, Default)]
struct Steps {
    all: AtomicU32,
    taken: AtomicU32,
}

#[derive(Clone, Debug, Default)]
pub struct Progress(Arc<Steps>);

impl Progress {
    pub fn has_read_the_scene(&self, models: usize) {
        let models = u32::try_from(models).unwrap_or(u32::MAX);

        self.0.all.store(
            models.saturating_add(STEPS_BESIDE_THE_MODELS),
            Ordering::Release,
        );
        self.steps_on();
    }

    pub fn steps_on(&self) {
        self.0.taken.fetch_add(1, Ordering::Release);
    }

    pub fn share(&self, is_ready_for_worlds: bool) -> f32 {
        let all = self.0.all.load(Ordering::Acquire);

        if all == 0 {
            return 0.0;
        }

        let taken = self.0.taken.load(Ordering::Acquire) + u32::from(is_ready_for_worlds);

        (f64::from(taken) / f64::from(all)).min(1.0) as f32
    }
}

#[derive(Default)]
pub struct Tidings {
    pub progress: Progress,
    pub waiting: Option<Sender<Waiting>>,
    pub gives_way: Option<GivesWay>,
}

impl Tidings {
    pub fn waits_for_room_in(&self, drawn: &Drawn) -> Result<()> {
        self.gives_way.as_ref().map_or(Ok(()), |gives_way| {
            gives_way.waits_for_room(|| drawn.room())
        })
    }

    pub fn tell_of_the_panel(
        &self,
        gpu: &Gpu,
        project: Option<&Opened>,
        roots: &Roots,
        registry: &Registry,
        (speech, pointing): (Speech, Pointing),
    ) {
        let Some(sends) = &self.waiting else {
            return;
        };

        let Some(path) = project.and_then(Opened::waiting) else {
            return;
        };

        match panel_at(&path, roots, registry, pointing) {
            Ok(mut world) => {
                world.insert_resource(speech);

                let screen = Screen::new(gpu, roots.clone(), &Watcher::default());

                sends.send(Waiting::new(world, screen)).ok();
            }

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "only the engine's own picture is shown while the scene opens"
            ),
        }
    }
}

pub fn panel_at(
    path: &Path,
    roots: &Roots,
    registry: &Registry,
    pointing: Pointing,
) -> Result<World> {
    let scene = PrefabFiles::within(roots.clone()).opened(path, registry)?;
    let mut world = World::new();

    world.init_resource::<Known>();
    world.init_resource::<Interface>();
    world.insert_resource(pointing);

    scene
        .spawned(&mut world, registry)
        .map_err(|source| Error::Spawning { source })?;

    Ok(world)
}

pub fn shown_while_opening(
    world: &mut World,
    share: f32,
) -> (BTreeMap<Entity, Followed>, Vec<String>) {
    let mut follows = world.query::<(Entity, &Follows)>();

    let mut shown = BTreeMap::new();
    let mut unknown = Vec::new();

    for (of, follows) in follows.iter(world) {
        if follows.variable == OPENED {
            shown.insert(of, follows.shows(f64::from(share)));
        } else if !follows.variable.is_empty() {
            shown.insert(of, follows.shows_nothing());
            unknown.push(follows.variable.clone());
        }
    }

    (shown, unknown)
}

pub struct Waiting {
    world: World,
    screen: Screen,
    said: BTreeSet<String>,
    draws: bool,
}

impl Waiting {
    const fn new(world: World, screen: Screen) -> Self {
        Self {
            world,
            screen,
            said: BTreeSet::new(),
            draws: false,
        }
    }

    pub fn shows(&mut self, share: f32, world_in: Area) -> Result<()> {
        let (shown, unknown) = shown_while_opening(&mut self.world, share);

        for variable in unknown {
            if self.said.insert(variable.clone()) {
                tracing::warn!(
                    variable,
                    "a panel shown while a scene opens follows what is not known then; it is shown as nothing"
                );
            }
        }

        self.world.resource_mut::<Interface>().follows(shown);
        self.screen.shows_over_nothing(&mut self.world, world_in)?;
        self.draws = !self.screen.overlay().indices.is_empty();

        Ok(())
    }

    pub const fn draws(&self) -> bool {
        self.draws
    }

    pub fn overlay(&self) -> Overlay<'_> {
        self.screen.overlay()
    }
}

#[cfg(test)]
mod tests;
