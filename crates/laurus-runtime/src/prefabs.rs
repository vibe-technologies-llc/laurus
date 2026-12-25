use std::{
    collections::{BTreeMap, BTreeSet},
    path::{self, Path, PathBuf},
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    world::{Mut, World},
};
use laurus_asset::{files, write_whole};
use laurus_scene::{
    Amiss, Differing, Id, Known, Parts, Place, Prefabs, Registry, Scene, Unfolded, Written,
};

use crate::{
    error::{Error, Result},
    mods::{ModsPlayed, saved_over_a_game},
    net::files::{FilesPlayed, Holds},
    project::Opened,
    regions::Regions,
    roots::Roots,
    stage::Folders,
    watch::{Eye, Stamp},
};

const MOST_BYTES_OF_A_SCENE: u64 = 16 << 20;
const MOST_IN_A_SCENE: usize = 1 << 20;
const BROUGHT: &str = "brought";

#[derive(Clone, Resource)]
pub struct PrefabFiles {
    roots: Roots,
    prefabs: Prefabs,
    as_read: BTreeMap<String, Stamp>,
    drafted: BTreeMap<PathBuf, Arc<Scene>>,
    brought: u64,
    eye: Eye,
    played: FilesPlayed,
}

fn read_and_noted(
    path: &Path,
    registry: &Registry,
    played: &FilesPlayed,
    (file, holds): (&str, Holds),
) -> Result<Scene> {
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

    let scene = Scene::read(&text, registry).map_err(|source| Error::Scene {
        path: path.to_owned(),
        source,
    })?;

    played.holds(file, holds, &text);

    Ok(scene)
}

fn whole(path: &Path) -> PathBuf {
    path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

fn single(id: &Id, file: &str, place: &Place) -> Scene {
    Scene {
        entities: BTreeMap::from([(id.clone(), made_from(file, place))]),
        ..Scene::default()
    }
}

fn made_from(file: &str, place: &Place) -> Written {
    Written {
        from: Some(file.to_owned()),
        ..Written::default()
    }
    .with(place)
}

impl PrefabFiles {
    pub(crate) fn within(roots: Roots) -> Self {
        Self {
            roots,
            prefabs: Prefabs::default(),
            as_read: BTreeMap::new(),
            drafted: BTreeMap::new(),
            brought: 0,
            eye: Eye::default(),
            played: FilesPlayed::default(),
        }
    }

    pub(crate) fn watched_by(self, eye: Eye) -> Self {
        Self { eye, ..self }
    }

    pub(crate) fn read_anew(&self) -> Self {
        Self {
            prefabs: Prefabs::default(),
            as_read: BTreeMap::new(),
            brought: 0,
            ..self.clone()
        }
    }

    pub(crate) fn played(&self) -> FilesPlayed {
        self.played.clone()
    }

    pub(crate) fn heard_by_nobody(&self) -> Self {
        Self {
            eye: Eye::default(),
            played: FilesPlayed::default(),
            ..self.clone()
        }
    }

    pub(crate) fn mods(&self) -> Option<ModsPlayed> {
        ModsPlayed::over(self.roots.project()?)
    }

    pub(crate) fn named_in_the_game(&self, file: &str) -> Option<String> {
        self.roots.named(&self.roots.found(file).ok()?)
    }

    pub(crate) fn is_there(&self, file: &str) -> bool {
        self.roots.found(file).is_ok()
    }

    pub(crate) fn as_written(&self, file: &str, registry: &Registry) -> Result<Arc<Scene>> {
        if let Some(held) = self.prefabs.held(file) {
            return Ok(Arc::clone(held));
        }

        let path = self.roots.found(file)?;

        self.said_at(&path, file, registry)
    }

    fn said_at(&self, path: &Path, file: &str, registry: &Registry) -> Result<Arc<Scene>> {
        if let Some(drafted) = self.drafted.get(&whole(path)) {
            self.played
                .holds(file, Holds::APrefab, &drafted.written(registry));

            return Ok(Arc::clone(drafted));
        }

        read_and_noted(path, registry, &self.played, (file, Holds::APrefab)).map(Arc::new)
    }

    pub fn path_of(&self, file: &str) -> Result<PathBuf> {
        self.roots.found(file).map(|path| whole(&path))
    }

    pub fn read_at(&self, path: &Path, registry: &Registry) -> Result<Scene> {
        let unheard = FilesPlayed::default();
        let named = path.display().to_string();

        read_and_noted(path, registry, &unheard, (&named, Holds::APrefab))
    }

    #[must_use]
    pub fn with_drafts_of(mut self, other: &Self) -> Self {
        self.drafted.clone_from(&other.drafted);
        self
    }

    pub fn says_instead(&mut self, path: &Path, says: &Arc<Scene>, is_drafted: bool) {
        for file in self.named_at(path) {
            self.prefabs.keep(file, Arc::clone(says));
        }

        if is_drafted {
            self.drafted.insert(whole(path), Arc::clone(says));
        } else {
            self.drafted.remove(&whole(path));
        }
    }

    pub fn named_at(&self, path: &Path) -> BTreeSet<String> {
        self.as_read
            .keys()
            .filter(|file| self.path_of(file).is_ok_and(|found| found == whole(path)))
            .cloned()
            .collect()
    }

    pub fn was_written(&mut self, path: &Path) {
        for file in self.named_at(path) {
            self.as_read.insert(file, Stamp::of(path.to_owned()));
        }

        self.drafted.remove(&whole(path));
    }

    pub fn differing(
        &self,
        scene: &Scene,
        placed: &Id,
        only: Option<&Id>,
        registry: &Registry,
    ) -> Result<Differing> {
        self.prefabs
            .differing(scene, placed, only, registry)
            .map_err(|source| Error::Placing { source })
    }

    pub fn laid_out_from(&mut self, folded: &Scene, registry: &Registry) -> Result<Unfolded> {
        self.placed_out(folded, None, registry, MOST_IN_A_SCENE)
    }

    pub(crate) fn leaving_regions_folded(self) -> Self {
        Self {
            prefabs: self.prefabs.leaving_regions_folded(),
            ..self
        }
    }

    pub fn without(&self, files: &BTreeSet<String>) -> Self {
        let mut without = self.clone();

        without.prefabs.forget(files);
        without.as_read.retain(|file, _| !files.contains(file));
        without
    }

    pub fn written_again(&self) -> BTreeSet<String> {
        self.as_read
            .iter()
            .filter(|(file, as_read)| {
                self.roots.found(file).ok().map(Stamp::of).as_ref() != Some(*as_read)
            })
            .map(|(file, _)| file.clone())
            .collect()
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

        Ok(self
            .unfolded(&folded, None, registry, MOST_IN_A_SCENE)?
            .scene)
    }

    pub(crate) fn to_play(&self, scene: &Scene, registry: &Registry) -> Result<Unfolded> {
        let folded = self
            .prefabs
            .folded(scene, registry)
            .map_err(|source| Error::Placing { source })?;

        self.clone()
            .leaving_regions_folded()
            .unfolded(&folded, None, registry, MOST_IN_A_SCENE)
    }

    pub(crate) fn region(
        &mut self,
        id: &Id,
        folded: &Scene,
        registry: &Registry,
    ) -> Result<Unfolded> {
        self.unfolded(folded, Some(id), registry, MOST_IN_A_SCENE)
    }

    pub fn beside(scene: &Path, folders: &Folders) -> Self {
        let project = Opened::around(scene);

        Self::within(Roots::of(scene, project.as_ref(), &folders.sources))
    }

    pub fn opened(&mut self, path: &Path, registry: &Registry) -> Result<Scene> {
        Ok(self.opened_with_regions(path, registry)?.scene)
    }

    pub(crate) fn opened_with_regions(
        &mut self,
        path: &Path,
        registry: &Registry,
    ) -> Result<Unfolded> {
        let name = self
            .roots
            .named(path)
            .unwrap_or_else(|| path.display().to_string());
        let scene = read_and_noted(path, registry, &self.played, (&name, Holds::TheScene))?;

        self.unfolded(&scene, None, registry, MOST_IN_A_SCENE)
            .map_err(|error| match error {
                Error::Placing { source } => Error::Scene {
                    path: path.to_owned(),
                    source,
                },
                error => error,
            })
    }

    pub fn looked_into(&mut self, path: &Path, registry: &Registry) -> Result<Scene> {
        Ok(self.laid_out(path, registry)?.scene)
    }

    pub(crate) fn laid_out(&mut self, path: &Path, registry: &Registry) -> Result<Unfolded> {
        let scene = read_and_noted(
            path,
            registry,
            &self.played,
            (&path.display().to_string(), Holds::TheScene),
        )?;

        self.placed_out(&scene, None, registry, MOST_IN_A_SCENE)
    }

    pub fn folded(&self, scene: &Scene, registry: &Registry) -> Result<Scene> {
        self.prefabs
            .folded(scene, registry)
            .map_err(|source| Error::Placing { source })
    }

    pub fn holds_instead(&mut self, file: &str, scene: Scene) {
        self.prefabs.keep(file.to_owned(), scene);
    }

    pub fn placed_files(&self) -> impl Iterator<Item = (&str, PathBuf)> {
        self.as_read
            .keys()
            .filter_map(|file| Some((file.as_str(), self.roots.found(file).ok()?)))
    }

    pub fn placing(
        &mut self,
        id: &Id,
        file: &str,
        place: &Place,
        registry: &Registry,
    ) -> Result<Scene> {
        let scene = single(id, file, place);

        Ok(self
            .unfolded(&scene, None, registry, MOST_IN_A_SCENE)?
            .scene)
    }

    pub fn save(&self, scene: &Scene, path: &Path, registry: &Registry) -> Result<()> {
        let text = self.copied(scene, registry)?;

        match saved_over_a_game(path, &text) {
            Some(kept) => kept.map(|_| ()),
            None => write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source }),
        }
    }

    pub fn copied(&self, scene: &Scene, registry: &Registry) -> Result<String> {
        Ok(self.folded(scene, registry)?.written(registry))
    }

    pub fn pasted(&mut self, text: &str, registry: &Registry) -> Result<Scene> {
        let scene = Scene::read(text, registry).map_err(|source| Error::Pasting { source })?;

        Ok(self
            .unfolded(&scene, None, registry, MOST_IN_A_SCENE)?
            .scene)
    }

    fn unfolded(
        &mut self,
        scene: &Scene,
        region: Option<&Id>,
        registry: &Registry,
        most: usize,
    ) -> Result<Unfolded> {
        let unfolded = self.placed_out(scene, region, registry, most)?;

        for amiss in &unfolded.amiss {
            tracing::warn!(%amiss, "a scene asks for what is not there");
        }

        Ok(unfolded)
    }

    fn placed_out(
        &mut self,
        scene: &Scene,
        region: Option<&Id>,
        registry: &Registry,
        most: usize,
    ) -> Result<Unfolded> {
        loop {
            let missing = self.prefabs.missing_around(scene, region);

            if missing.is_empty() {
                break;
            }

            for file in missing {
                self.eye.on(&file);

                let path = self.roots.found(&file)?;
                let as_read = Stamp::of(path.clone());
                let prefab = self.said_at(&path, &file, registry)?;

                self.as_read.insert(file.clone(), as_read);
                self.prefabs.keep(file, prefab);
            }
        }

        self.prefabs
            .unfolded_around(scene, region, most)
            .map_err(|source| Error::Placing { source })
    }

    fn unused(&mut self, known: &Known, regions: &Regions) -> Option<Id> {
        loop {
            self.brought += 1;

            let id = Id::new(&format!("{BROUGHT}-{}", self.brought))?;

            if known.entity(&id).is_none() && !regions.keep_one_called(&id) {
                return Some(id);
            }
        }
    }
}

pub fn number_after(word: &str, id: &Id) -> Option<u64> {
    id.as_str()
        .strip_prefix(word)?
        .strip_prefix('-')?
        .parse()
        .ok()
}

pub fn number_brought_as(id: &Id) -> Option<u64> {
    number_after(BROUGHT, id)
}

pub fn was_brought(id: &Id) -> bool {
    number_brought_as(id).is_some()
}

pub fn unused(world: &mut World) -> Option<Id> {
    world.try_resource_scope(|world, mut files: Mut<'_, PrefabFiles>| {
        files.unused(world.resource(), world.resource())
    })?
}

pub struct Instance {
    pub id: Id,
    pub scene: Scene,
    pub lacks: Option<Id>,
}

pub fn instance(
    world: &mut World,
    file: &str,
    place: &Place,
    given: BTreeMap<Id, Parts>,
    most: usize,
) -> Option<Result<Instance>> {
    world.try_resource_scope(|world, mut files: Mut<'_, PrefabFiles>| {
        let id = files.unused(world.resource(), world.resource())?;

        let mut scene = single(&id, file, place);
        let mut changed = BTreeMap::new();

        for (inner, parts) in given {
            let change = Written {
                parts,
                ..Written::default()
            };

            let changes = inner.within(&id)?;

            changed.insert(changes.clone(), inner);
            scene.entities.insert(changes, change);
        }

        let unfolded = files.unfolded(&scene, None, world.resource(), most);

        if let Ok(unfolded) = &unfolded {
            world
                .resource_mut::<Regions>()
                .hears(unfolded.called_anew.clone());
        }

        Some(unfolded.map(|unfolded| {
            let lacks = unfolded.amiss.iter().find_map(|amiss| match amiss {
                Amiss::NoLongerThere { id } => changed.remove(id),
                Amiss::HangsElsewhere { .. } => None,
            });

            Instance {
                id,
                scene: unfolded.scene,
                lacks,
            }
        }))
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
