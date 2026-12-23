use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::Duration,
};

use laurus_asset::{BYTES_OF_A_NAME, Levels, Library, Model, Since};
use laurus_color::ColoursIn;
use laurus_core::{Coding, span};
use laurus_platform::Size;
use laurus_render::{Brought, Loader, Stored, Streamed, Texels, TextureId, World};
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    models::with_the_edged,
};

pub const ACROSS_A_TAIL: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Textures,
    Pictures,
}

struct OnAShelf {
    folder: PathBuf,
    shelf: Shelf,
    name: [u8; BYTES_OF_A_NAME],
}

pub struct Tail {
    levels: Levels,
    from: Arc<OnAShelf>,
}

#[derive(Default)]
pub struct FinerLevels {
    coming: Option<Receiver<Brought>>,
}

impl Stored for OnAShelf {
    fn levels_since(&self, level: u32) -> Option<Vec<Vec<u8>>> {
        let library = Library::in_folder(&self.folder);
        let since = Since::Level(level);

        let read = match self.shelf {
            Shelf::Textures => library.texture_since(&self.name, since),
            Shelf::Pictures => library.picture_since(&self.name, since),
        };

        match read {
            Ok(levels) => (levels.left_out == level).then_some(levels.held),

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the finer levels of a texture could not be read; it stays as coarse as it is"
                );

                None
            }
        }
    }
}

impl Tail {
    pub const SINCE: Since = Since::SidesOf(ACROSS_A_TAIL);

    pub fn of(
        library: &Library,
        shelf: Shelf,
        name: [u8; BYTES_OF_A_NAME],
        levels: Levels,
    ) -> Self {
        Self {
            levels,
            from: Arc::new(OnAShelf {
                folder: library.folder().to_owned(),
                shelf,
                name,
            }),
        }
    }

    pub const fn colours(&self) -> ColoursIn {
        self.levels.colours
    }

    pub const fn coding(&self) -> Coding {
        self.levels.coding
    }

    fn streamed(&self) -> Streamed<'_> {
        let Self { levels, from } = self;
        let (width, height) = Coding::level_of(levels.width, levels.height, levels.left_out);
        let from: Arc<OnAShelf> = Arc::clone(from);

        Streamed {
            tail: Texels {
                coding: levels.coding,
                size: Size { width, height },
                levels: &levels.held,
            },
            size: Size {
                width: levels.width,
                height: levels.height,
            },
            left_out: levels.left_out,
            from,
        }
    }
}

pub fn put_up<'a>(
    loader: &mut Loader,
    tails: impl IntoIterator<Item = &'a Tail>,
) -> laurus_render::Result<Vec<TextureId>> {
    let streamed: Vec<Streamed<'_>> = tails.into_iter().map(Tail::streamed).collect();

    loader.streamed(&streamed)
}

pub fn tails_of(loader: &mut Loader, library: &Library, model: &Model) -> Result<Vec<TextureId>> {
    let tails = model
        .textures
        .par_iter()
        .map_init(
            || span("read tails of pictures"),
            |_, name| {
                library
                    .texture_since(name, Tail::SINCE)
                    .map(|levels| Tail::of(library, Shelf::Textures, *name, levels))
            },
        )
        .collect::<laurus_asset::Result<Vec<_>>>()
        .map_err(|source| Error::Asset { source })?;

    put_up(loader, &tails)
        .map(|textures| with_the_edged(model, textures))
        .map_err(|source| Error::Render { source })
}

fn told_of<T>(said: laurus_render::Result<T>) -> Option<T> {
    said.inspect_err(|error| {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "textures and meshes could not be made finer or coarser"
        );
    })
    .ok()
}

impl FinerLevels {
    pub fn follow(&mut self, world: &mut World, passed: Duration) {
        self.takes_what_came(world);

        let Some(raise) = told_of(world.streams(passed)).flatten() else {
            return;
        };
        let (sends, comes) = mpsc::sync_channel(1);

        rayon::spawn(move || {
            let _brings = span("bring finer levels and pages");

            sends.send(raise.brought()).ok();
        });

        self.coming = Some(comes);
    }

    fn takes_what_came(&mut self, world: &mut World) {
        let Some(coming) = &self.coming else {
            return;
        };

        match coming.try_recv() {
            Ok(brought) => {
                told_of(world.takes_up(brought));
                self.coming = None;
            }

            Err(TryRecvError::Disconnected) => self.coming = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    pub fn wait_for_what_comes(&mut self, world: &mut World) {
        if let Some(brought) = self.coming.take().and_then(|coming| coming.recv().ok()) {
            told_of(world.takes_up(brought));
        }
    }
}

impl Drop for FinerLevels {
    fn drop(&mut self) {
        if let Some(coming) = self.coming.take() {
            coming.recv().ok();
        }
    }
}
