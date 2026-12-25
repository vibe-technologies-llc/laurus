use std::{path::Path, sync::Arc, time::Duration};

use bevy_ecs::world::{Mut, World};
use laurus_platform::{Event, Size};
use laurus_render::{Area, View};
use laurus_scene::{Registry, Scene, Unfolded, Unled};

use crate::{
    ahead::{Ahead, GoesAlong},
    course::Kept,
    error::Result,
    game::{Game, Taped},
    interface::Pointing,
    navigation::what_was_walked_on_is_laid_again,
    prefabs::PrefabFiles,
    project::Opened,
    project_tables::ProjectTables,
    regions::{Regions, with_the_regions},
    rerun::Footing,
    roots::Roots,
    saves::{self, Saved, Taken},
    scripts::ScriptFiles,
    shared_values::SharedValueFiles,
    speech::{SpokenIn, Tells, WordFiles},
    sprites::TagsOfFiles,
    stage::{Changed, Folders, Owed, begun_or_come_back, comes_to_life, is_filled, watched},
    stories::StoryFiles,
    undrawn::{FollowedUndrawn, Undrawn, with_what_is_undrawn},
    voices::{VoicedIn, VoicesOfTheGame},
    watch::Watcher,
};

pub struct Scenario {
    pub game: Game,
    scripts: ScriptFiles,
    written: Scene,
    began: Unfolded,
    owed: Owed,
}

#[derive(Default)]
struct Beginning {
    undrawn: Option<Undrawn>,
    saved: Option<Saved>,
}

fn is_lent_its_files(game: &mut Game, project: Option<Opened>, roots: &Roots) -> Result<()> {
    let watcher = Watcher::default();

    let words = WordFiles::within(
        roots.clone(),
        project.as_ref(),
        &watcher,
        Tells::WhatIsWrong,
    );
    let spoken = *game.world.get_resource_or_init::<SpokenIn>();
    let voiced = *game.world.get_resource_or_init::<VoicedIn>();

    let asked = words.asked_for(spoken, None);

    game.world.insert_resource(words.speech().speaking(asked));
    game.world
        .insert_resource(words.voices_asked_for(spoken, voiced, None));
    game.world.insert_resource(VoicesOfTheGame::looked_for_in(
        project.as_ref().map(|project| project.folder.as_path()),
        words.made_in(),
    ));

    if let Some(project) = project {
        project.makes_its_own(game)?;
    }

    SharedValueFiles::within(roots.clone(), &watcher).lends_them_to(&mut game.world);
    game.world
        .insert_resource(StoryFiles::within(roots.clone(), &watcher));
    game.world
        .insert_resource(ProjectTables::within(roots.clone(), &watcher));
    game.world
        .insert_resource(TagsOfFiles::within(roots.clone(), &watcher));

    Ok(())
}

fn what_is_undrawn_follows(world: &mut World) {
    with_what_is_undrawn(world, Undrawn::follow);
}

impl Scenario {
    pub fn open(path: &Path, folders: &Folders, game: Game) -> Result<Self> {
        let project = Opened::around(path);
        let roots = Roots::of(path, project.as_ref(), &folders.sources);
        let prefabs = PrefabFiles::within(roots.clone());
        let mut folded = prefabs.clone().leaving_regions_folded();

        let began = folded.opened_with_regions(path, game.registry())?;

        Self::begun(
            began,
            (prefabs, folded),
            (project, roots),
            game,
            Beginning::default(),
        )
    }

    pub fn open_undrawn(
        path: &Path,
        folders: &Folders,
        saved: Option<Saved>,
        game: Game,
    ) -> Result<Self> {
        let project = Opened::around(path);
        let roots = Roots::of(path, project.as_ref(), &folders.sources);
        let prefabs = PrefabFiles::within(roots.clone());
        let mut folded = prefabs.clone().leaving_regions_folded();

        let began = folded.opened_with_regions(path, game.registry())?;
        let undrawn = Undrawn::within(&roots, folders.library.clone());

        Self::begun(
            began,
            (prefabs, folded),
            (project, roots),
            game,
            Beginning {
                undrawn: Some(undrawn),
                saved,
            },
        )
    }

    pub(crate) fn goes_on_from(footing: &Footing, mut game: Game) -> Result<Self> {
        let whence = &*footing.whence;
        let project = Opened::around(&whence.path);
        let roots = whence.roots.clone();
        let prefabs = whence.prefabs.heard_by_nobody();
        let folded = prefabs.clone().leaving_regions_folded();
        let began = Unfolded::clone(&whence.began);

        let mut undrawn = Undrawn::within(&roots, whence.library.clone());

        undrawn.reads_scripts_as_they_were(footing.scripts.clone());
        is_lent_its_files(&mut game, project, &roots)?;
        footing.is_lent_to(&mut game);

        let saved = footing.saved(&game)?;

        undrawn.brings_what_is_written(&began.scene, &mut game.world)?;
        game.world.insert_resource(prefabs);
        begun_or_come_back(&mut game, &began, folded, Some(saved))?;
        with_the_regions(&mut game.world, Regions::settle);
        undrawn.follow(&mut game.world);
        game.stands_before_it_lives();
        undrawn.follow(&mut game.world);
        game.world.insert_resource(FollowedUndrawn::from(undrawn));
        what_was_walked_on_is_laid_again(&mut game.world);
        footing.is_stood_on_by(&mut game);

        Ok(Self {
            game,
            scripts: ScriptFiles::within(roots, &Watcher::default()),
            written: began.scene.clone(),
            began,
            owed: Owed::default(),
        })
    }

    pub fn open_ahead(path: &Path, folders: &Folders, mut game: Game) -> Result<Self> {
        let project = Opened::around(path);
        let roots = Roots::of(path, project.as_ref(), &folders.sources);
        let prefabs = PrefabFiles::within(roots.clone());
        let mut folded = prefabs.clone().leaving_regions_folded();

        let began = folded.opened_with_regions(path, game.registry())?;
        let mut undrawn = Undrawn::within(&roots, folders.library.clone());

        is_lent_its_files(&mut game, project, &roots)?;
        undrawn.brings_what_is_written(&began.scene, &mut game.world)?;
        game.world.insert_resource(prefabs);
        is_filled(&mut game, &began, folded)?;
        with_the_regions(&mut game.world, Regions::settle);
        undrawn.follow(&mut game.world);
        undrawn.has_found()?;
        game.world.insert_resource(FollowedUndrawn::from(undrawn));

        Ok(Self {
            game,
            scripts: ScriptFiles::within(roots, &Watcher::default()),
            written: began.scene.clone(),
            began,
            owed: Owed::default(),
        })
    }

    pub fn is_gone_over_to(&mut self, along: GoesAlong) -> Result<()> {
        along.goes_into(&mut self.game);
        comes_to_life(&mut self.game);
        what_is_undrawn_follows(&mut self.game.world);
        self.game.advance(Duration::ZERO);
        what_is_undrawn_follows(&mut self.game.world);

        self.what_went_wrong()
    }

    pub fn makes_nothing_ready(&mut self) {
        Ahead::is_not_to_be_had(&mut self.game.world);
    }

    pub fn of_what_is_edited(
        path: &Path,
        scene: &Scene,
        prefabs: &PrefabFiles,
        folders: &Folders,
        game: Game,
    ) -> Result<Self> {
        let project = Opened::around(path);
        let roots = Roots::of(path, project.as_ref(), &folders.sources);
        let folded = prefabs.clone().leaving_regions_folded();

        let began = prefabs.to_play(scene, game.registry())?;

        Ok(Self {
            written: scene.clone(),
            ..Self::begun(
                began,
                (prefabs.clone(), folded),
                (project, roots),
                game,
                Beginning::default(),
            )?
        })
    }

    pub fn change(&mut self, written: &Scene, changed: &Changed) -> Result<Vec<Unled>> {
        self.owed.notes(&mut self.written, (written, changed));
        self.owed
            .is_led_into(&mut self.game.world, &self.written, &mut self.began)?;

        Ok(self.owed.take_what_was_not_led())
    }

    fn begun(
        began: Unfolded,
        (prefabs, folded): (PrefabFiles, PrefabFiles),
        (project, roots): (Option<Opened>, Roots),
        mut game: Game,
        Beginning { mut undrawn, saved }: Beginning,
    ) -> Result<Self> {
        is_lent_its_files(&mut game, project, &roots)?;

        if let Some(undrawn) = &mut undrawn {
            undrawn.brings_what_is_written(&began.scene, &mut game.world)?;
        }

        game.world.insert_resource(prefabs);
        begun_or_come_back(&mut game, &began, folded, saved)?;
        with_the_regions(&mut game.world, Regions::settle);

        let mut scripts = ScriptFiles::within(roots, &Watcher::default());

        if let Some(mut undrawn) = undrawn {
            undrawn.follow(&mut game.world);
            game.advance(Duration::ZERO);
            undrawn.follow(&mut game.world);
            undrawn.has_found()?;
            game.world.insert_resource(FollowedUndrawn::from(undrawn));
        } else {
            scripts.bring_what_is_asked_for(&mut game.world);
            game.advance(Duration::ZERO);
        }

        Ok(Self {
            game,
            scripts,
            written: began.scene.clone(),
            began,
            owed: Owed::default(),
        })
    }

    pub fn advance(&mut self, passed: Duration, events: &[Event]) {
        let [width, height] = self.game.world.resource::<Pointing>().screen;

        self.game
            .hear(events, Area::whole(Size { width, height }), &|_| None);
        self.brings_its_scripts();
        self.game.advance(passed);
    }

    fn brings_its_scripts(&mut self) {
        if !self.game.world.contains_resource::<FollowedUndrawn>() {
            self.scripts.bring_what_is_asked_for(&mut self.game.world);
        }
    }

    pub fn what_went_wrong(&mut self) -> Result<()> {
        with_what_is_undrawn(&mut self.game.world, |undrawn, _| undrawn.has_found())
            .unwrap_or(Ok(()))
    }

    pub(crate) fn taken(&mut self, scene: &str, kept_before: &Kept) -> Taken {
        let began = Arc::new(self.began.clone());

        with_the_regions(&mut self.game.world, |regions, world| {
            saves::taken(world, regions, scene, &began, kept_before)
        })
    }

    #[cfg(test)]
    pub(crate) fn whence(&self, path: &Path, folders: &Folders) -> crate::rerun::Whence {
        let project = Opened::around(path);

        crate::rerun::Whence {
            path: path.to_owned(),
            roots: Roots::of(path, project.as_ref(), &folders.sources),
            library: folders.library.clone(),
            prefabs: self.game.prefab_files().clone(),
            began: Arc::new(self.began.clone()),
            kept_before: Kept::default(),
            played_before: saves::PlayedBefore::default(),
            scene: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    }

    pub fn replay(&mut self, tape: &[Taped]) {
        for frame in tape {
            self.brings_its_scripts();
            self.game.replay(frame);
        }
    }

    pub fn seen_from(&self) -> Option<View> {
        watched(&self.game.world)
    }

    pub fn snapshot(&mut self) -> Scene {
        self.game
            .world
            .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
    }
}
