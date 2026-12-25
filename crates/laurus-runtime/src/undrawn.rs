use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

use bevy_ecs::{query::With, resource::Resource, world::World};
use laurus_asset::Wanted;
use laurus_physics::Breaks;
use laurus_scene::{Id, Scene, Sprite};
use parking_lot::Mutex;

use crate::{
    along::Along,
    error::{Error, Result},
    game::STEP,
    interface::is_measured_without_a_screen,
    models::{Models, Needed},
    music::Unheard,
    particles::EffectFiles,
    regions::{Regions, with_the_regions},
    roots::Roots,
    scripts::ScriptFiles,
    strewn::Strewing,
    terrains::Terrains,
    watch::Watcher,
};

pub struct Undrawn {
    models: Models,
    terrains: Terrains,
    strewing: Strewing,
    along: Along,
    effects: EffectFiles,
    scripts: ScriptFiles,
    music: Unheard,
    needs_a_device: BTreeSet<Id>,
    roots: Roots,
}

#[derive(Resource)]
pub struct FollowedUndrawn(Mutex<Undrawn>);

impl Undrawn {
    pub fn within(roots: &Roots, library: PathBuf) -> Self {
        let watcher = Watcher::default();
        let wanted = Wanted::default();

        Self {
            models: Models::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone()),
            terrains: Terrains::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone()),
            strewing: Strewing::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone()),
            along: Along::kept_in(
                (library.clone(), library.clone()),
                roots.clone(),
                &watcher,
                wanted,
            ),
            effects: EffectFiles::of(roots.clone(), &watcher),
            scripts: ScriptFiles::within(roots.clone(), &watcher),
            music: Unheard::within(library, roots.clone()).waiting_for_its_files(),
            needs_a_device: BTreeSet::new(),
            roots: roots.clone(),
        }
    }

    pub fn brings_what_is_written(&mut self, written: &Scene, world: &mut World) -> Result<()> {
        self.models.bring_all_unseen(Needed::by(written), world)?;
        self.terrains
            .bring_forms_of(written, &mut world.resource_mut())
    }

    pub fn reads_scripts_as_they_were(&mut self, texts: BTreeMap<String, Arc<str>>) {
        self.scripts.reads_as_they_were(texts);
    }

    fn notes_what_needs_a_device(&mut self, world: &mut World) {
        let mut broken = world.query_filtered::<&Id, (With<Sprite>, With<Breaks>)>();

        self.needs_a_device.extend(broken.iter(world).cloned());
    }

    pub fn follow(&mut self, world: &mut World) {
        with_the_regions(world, Regions::follow_with_no_picture);
        self.scripts.bring_what_is_asked_for(world);
        self.models.follow_with_no_picture(world);
        self.effects.follow_until_all_is_here(world);
        self.terrains.follow_with_no_picture(world);
        self.strewing.follow_with_no_picture(world, &self.terrains);
        self.along.follow_with_no_picture(world, &self.terrains);
        self.notes_what_needs_a_device(world);
        is_measured_without_a_screen(world, &self.roots);
    }

    pub fn has_found(&mut self) -> Result<()> {
        if let Some((_, error)) = self.scripts.take_what_was_left_out().pop_first() {
            return Err(error);
        }

        match self.needs_a_device.pop_first() {
            Some(id) => Err(Error::CutOnADevice { id }),
            None => Ok(()),
        }
    }
}

impl From<Undrawn> for FollowedUndrawn {
    fn from(undrawn: Undrawn) -> Self {
        Self(Mutex::new(undrawn))
    }
}

pub fn follows_what_is_undrawn(world: &mut World) {
    with_what_is_undrawn(world, |undrawn, world| {
        undrawn.follow(world);
        undrawn.music.counts(world, STEP);
    });
}

pub fn with_what_is_undrawn<T>(
    world: &mut World,
    does: impl FnOnce(&mut Undrawn, &mut World) -> T,
) -> Option<T> {
    let mut followed = world.remove_resource::<FollowedUndrawn>()?;

    let done = does(followed.0.get_mut(), world);

    world.insert_resource(followed);

    Some(done)
}
