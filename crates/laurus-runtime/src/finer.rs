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
const ACROSS_THE_TAIL_OF_A_SKY: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Textures,
    Pictures,
    Skies,
}

struct OnAShelf {
    folder: PathBuf,
    shelf: Shelf,
    name: [u8; BYTES_OF_A_NAME],
    too_fine: u32,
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
        let level = level + self.too_fine;
        let since = Since::Level(level);

        let read = match self.shelf {
            Shelf::Textures => library.texture_since(&self.name, since),
            Shelf::Pictures => library.picture_since(&self.name, since),
            Shelf::Skies => library.sky_since(&self.name, since).map(|sky| sky.levels),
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
    pub const SINCE_OF_A_SKY: Since = Since::SidesOf(ACROSS_THE_TAIL_OF_A_SKY);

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
                too_fine: 0,
            }),
        }
    }

    pub fn of_a_sky(
        library: &Library,
        name: [u8; BYTES_OF_A_NAME],
        levels: Levels,
        longest_side: u32,
    ) -> Self {
        let sides = (levels.width, levels.height);

        let too_fine = Since::SidesOf(longest_side).level_of(sides, levels.left_out + 1);
        let (width, height) = Coding::level_of(levels.width, levels.height, too_fine);

        Self {
            levels: Levels {
                width,
                height,
                left_out: levels.left_out - too_fine,
                ..levels
            },
            from: Arc::new(OnAShelf {
                folder: library.folder().to_owned(),
                shelf: Shelf::Skies,
                name,
                too_fine,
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

#[cfg(test)]
mod tests {
    use laurus_asset::{Cooked, Library, Since};
    use laurus_fuzz::Scratch;
    use laurus_platform::Size;
    use laurus_render::Stored as _;

    use super::Tail;

    fn an_even_sky(width: u32) -> Vec<u8> {
        let height = width / 2;
        let head = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n");

        [
            head.into_bytes(),
            [128, 128, 128, 129].repeat((width * height) as usize),
        ]
        .concat()
    }

    #[test]
    fn a_sky_wider_than_the_card_can_hold_is_streamed_from_the_finest_level_it_can() {
        let scratch = Scratch::made();
        let sky = scratch.write("dusk.hdr", &an_even_sky(512));
        let library = Library::in_folder(scratch.path("library"));

        let tail_on_a_card_of = |longest_side: u32| {
            let Cooked { name, it, .. } = library
                .levels_of_a_sky(&sky, Since::SidesOf(64))
                .expect("a sky");

            Tail::of_a_sky(&library, name, it.levels, longest_side)
        };

        for (longest_side, across, left_out) in [(16_384, 512, 3), (512, 512, 3), (300, 256, 2)] {
            let tail = tail_on_a_card_of(longest_side);
            let streamed = tail.streamed();
            let finest = tail.from.levels_since(0).expect("every level it can hold");

            assert_eq!(
                streamed.size,
                Size {
                    width: across,
                    height: across / 2
                }
            );
            assert_eq!(streamed.left_out, left_out);
            assert_eq!(streamed.tail.size.width, 64);
            assert_eq!(finest[0].len() as u32, across * across / 2);
            assert_eq!(
                finest[left_out as usize..],
                *streamed.tail.levels,
                "{longest_side}"
            );
        }
    }
}
