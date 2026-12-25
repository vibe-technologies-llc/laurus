use std::path::Path;

use laurus_asset::Library;
use laurus_physics::{InThePlane, in_the_plane};
use laurus_scene::{FlatShape, Id, Known, Sprite, Standing};

use crate::{
    error::Result,
    project::Opened,
    roots::Roots,
    scenario::Scenario,
    shapes::reach_of_a_shape,
    sprites::reach_of_a_sprite_without_a_card,
    stage::{Folders, Reach, Stage},
    undrawn::Undrawn,
};

impl Stage {
    pub fn in_the_plane(&self, id: &Id) -> Option<InThePlane> {
        let world = &self.game.world;

        in_the_plane(world, world.resource::<Known>().entity(id)?)
    }
}

impl Scenario {
    pub fn brings_the_shapes_of_models(&mut self, path: &Path, folders: &Folders) -> Result<()> {
        let roots = Roots::of(path, Opened::around(path).as_ref(), &folders.sources);
        let scene = self.snapshot();

        Undrawn::within(&roots, folders.library.clone())
            .brings_what_is_written(&scene, &mut self.game.world)
    }

    pub fn in_the_plane(&self, id: &Id) -> Option<InThePlane> {
        let world = &self.game.world;

        in_the_plane(world, world.resource::<Known>().entity(id)?)
    }

    pub fn reach_of_a_picture(&self, id: &Id, path: &Path, folders: &Folders) -> Option<Reach> {
        let world = &self.game.world;
        let entity = world.resource::<Known>().entity(id)?;

        let standing = *world.get::<Standing>(entity)?;

        let within = world.get::<Sprite>(entity).map_or_else(
            || world.get::<FlatShape>(entity).and_then(reach_of_a_shape),
            |sprite| {
                let roots = Roots::of(path, Opened::around(path).as_ref(), &folders.sources);
                let library = Library::in_folder(folders.library.clone());

                Some(reach_of_a_sprite_without_a_card(sprite, &roots, &library))
            },
        )?;

        Some(Reach { standing, within })
    }
}
