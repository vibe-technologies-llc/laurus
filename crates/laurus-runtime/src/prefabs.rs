use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_asset::{files, write_whole};
use laurus_scene::{Id, Known, Place, Prefabs, Registry, Scene, Written};

use crate::{
    error::{Error, Result},
    project::Opened,
    roots::Roots,
    stage::Folders,
    watch::Eye,
};

const MOST_BYTES_OF_A_SCENE: u64 = 16 << 20;
const MOST_IN_A_SCENE: usize = 1 << 20;
const BROUGHT: &str = "brought";

#[derive(Clone, Resource)]
pub struct PrefabFiles {
    roots: Roots,
    prefabs: Prefabs,
    brought: u64,
    eye: Eye,
}

fn read(path: &Path, registry: &Registry) -> Result<Scene> {
    let reading = |source| Error::ReadingAScene {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_SCENE {
        return Err(Error::SceneTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    let text = files::read_to_string(path).map_err(reading)?;

    Scene::read(&text, registry).map_err(|source| Error::Scene {
        path: path.to_owned(),
        source,
    })
}

fn single(id: &Id, file: &str, place: &Place) -> Scene {
    let placed = Written {
        from: Some(file.to_owned()),
        ..Written::default()
    }
    .with(place);

    Scene {
        entities: BTreeMap::from([(id.clone(), placed)]),
        ..Scene::default()
    }
}

impl PrefabFiles {
    pub(crate) fn within(roots: Roots) -> Self {
        Self {
            roots,
            prefabs: Prefabs::default(),
            brought: 0,
            eye: Eye::default(),
        }
    }

    pub(crate) fn watched_by(self, eye: Eye) -> Self {
        Self { eye, ..self }
    }

    pub fn without(&self, files: &BTreeSet<String>) -> Self {
        let mut without = self.clone();

        without.prefabs.forget(files);
        without
    }

    pub fn unfolded_anew(
        &mut self,
        scene: &Scene,
        before: &Self,
        registry: &Registry,
    ) -> Result<Scene> {
        let folded = before
            .prefabs
            .folded(scene, registry)
            .map_err(|source| Error::Placing { source })?;

        self.unfolded(&folded, registry, MOST_IN_A_SCENE)
    }

    pub fn beside(scene: &Path, folders: &Folders) -> Self {
        let project = Opened::around(scene);

        Self::within(Roots::of(scene, project.as_ref(), &folders.sources))
    }

    pub fn opened(&mut self, path: &Path, registry: &Registry) -> Result<Scene> {
        let scene = read(path, registry)?;

        self.unfolded(&scene, registry, MOST_IN_A_SCENE)
            .map_err(|error| match error {
                Error::Placing { source } => Error::Scene {
                    path: path.to_owned(),
                    source,
                },
                error => error,
            })
    }

    pub fn placing(
        &mut self,
        id: &Id,
        file: &str,
        place: &Place,
        registry: &Registry,
    ) -> Result<Scene> {
        let scene = single(id, file, place);

        self.unfolded(&scene, registry, MOST_IN_A_SCENE)
    }

    pub fn save(&self, scene: &Scene, path: &Path, registry: &Registry) -> Result<()> {
        let text = self.copied(scene, registry)?;

        write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
    }

    pub fn copied(&self, scene: &Scene, registry: &Registry) -> Result<String> {
        let folded = self
            .prefabs
            .folded(scene, registry)
            .map_err(|source| Error::Placing { source })?;

        Ok(folded.written(registry))
    }

    pub fn pasted(&mut self, text: &str, registry: &Registry) -> Result<Scene> {
        let scene = Scene::read(text, registry).map_err(|source| Error::Pasting { source })?;

        self.unfolded(&scene, registry, MOST_IN_A_SCENE)
    }

    fn unfolded(&mut self, scene: &Scene, registry: &Registry, most: usize) -> Result<Scene> {
        loop {
            let missing = self.prefabs.missing(scene);

            if missing.is_empty() {
                break;
            }

            for file in missing {
                self.eye.on(&file);

                let prefab = read(&self.roots.found(&file)?, registry)?;

                self.prefabs.keep(file, prefab);
            }
        }

        let unfolded = self
            .prefabs
            .unfolded(scene, most)
            .map_err(|source| Error::Placing { source })?;

        for amiss in &unfolded.amiss {
            tracing::warn!(%amiss, "a scene asks for what is not there");
        }

        Ok(unfolded.scene)
    }

    fn unused(&mut self, known: &Known) -> Option<Id> {
        loop {
            self.brought += 1;

            let id = Id::new(&format!("{BROUGHT}-{}", self.brought))?;

            if known.entity(&id).is_none() {
                return Some(id);
            }
        }
    }
}

pub fn instance(
    world: &mut World,
    file: &str,
    at: DVec3,
    most: usize,
) -> Option<Result<(Id, Scene)>> {
    world.try_resource_scope(|world, mut files: Mut<'_, PrefabFiles>| {
        let id = files.unused(world.resource::<Known>())?;
        let place = Place {
            at: at.to_array(),
            ..Place::default()
        };

        let scene = single(&id, file, &place);

        Some(
            files
                .unfolded(&scene, world.resource::<Registry>(), most)
                .map(|scene| (id, scene)),
        )
    })?
}

pub fn stood(world: &mut World, id: &Id, scene: &Scene) -> Result<Option<Entity>> {
    world
        .resource_scope(|world, registry: Mut<'_, Registry>| {
            scene.entities_spawned(world, &registry)
        })
        .map_err(|source| Error::Spawning { source })?;

    Ok(world.resource::<Known>().entity(id))
}
