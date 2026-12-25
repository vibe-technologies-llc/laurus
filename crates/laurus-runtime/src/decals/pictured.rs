use std::{
    collections::{BTreeMap, BTreeSet},
    panic,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
};

use bevy_ecs::{query::Without, world::World as Entities};
use laurus_asset::{Library, Since, Texture, Wanted};
use laurus_core::{Edge, Edges};
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Finish, Loader, Look, Material, MaterialId, Parcel, ParcelId, RoughnessIn, Texels,
    TextureId, Textured, World,
};
use laurus_scene::{Decal, EvenAtRest};

use crate::{
    decals::pictures_of_a_decal,
    error::Error,
    hands::SOON,
    materials::roughness_as_held_in,
    pictured::Pictured,
    regions::Afar,
    roots::Roots,
    watch::{Eye, Watcher},
};

const BRINGS_PICTURES: &str = "laurus-decals";
const HELD_AT_ITS_EDGES: Edges = Edges {
    across: Edge::Held,
    down: Edge::Held,
};

type Files = [String; 3];

struct Bringer {
    library: Library,
    roots: Roots,
    eye: Eye,
}

struct Brought {
    parcel: Parcel,
    material: MaterialId,
}

struct Lacks {
    file: String,
    error: Box<Error>,
}

struct Coming {
    files: Files,
    thread: JoinHandle<Result<Brought, Lacks>>,
}

#[derive(Clone, Copy)]
struct Here {
    parcel: ParcelId,
    look: Look,
}

pub struct PicturesOfDecals {
    bringer: Arc<Bringer>,
    here: BTreeMap<Files, Here>,
    coming: Vec<Coming>,
    left_out: BTreeSet<Files>,
    missing: BTreeSet<String>,
    written_again: Receiver<String>,
    wanted: Wanted,
}

fn files_of(decal: &Decal) -> Files {
    pictures_of_a_decal(decal).map(|picture| picture.file.to_owned())
}

fn texels(texture: &Texture) -> Texels<'_> {
    Texels {
        coding: texture.coding,
        size: Size {
            width: texture.width,
            height: texture.height,
        },
        levels: &texture.levels,
    }
}

fn worn([colour, relief, finish]: [Option<TextureId>; 3], roughness_in: RoughnessIn) -> Material {
    Material {
        colour: Textured {
            factor: [1.0; 4],
            texture: colour,
        },
        relief: Textured {
            factor: 1.0,
            texture: relief,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 1.0,
            roughness: 1.0,
            texture: finish.map(|texture| (texture, roughness_in)),
        },
        colours_in: ColoursIn::Bt709,
        ..Material::default()
    }
}

impl Bringer {
    fn read(&self, picture: &Pictured<&str>) -> Result<Texture, Lacks> {
        self.eye.on(picture.file);

        picture
            .found(|file| self.roots.found(file))
            .and_then(|found| {
                found
                    .cooked(&self.library, Since::Level(0))
                    .map_err(|source| Error::Asset { source })
            })
            .map(|cooked| cooked.it.into())
            .map_err(|error| Lacks {
                file: picture.file.to_owned(),
                error: Box::new(error),
            })
    }

    fn brings(&self, files: &Files, mut loader: Loader) -> Result<Brought, Lacks> {
        let decal = {
            let [picture, relief, finish] = files.clone();

            Decal {
                picture,
                relief,
                finish,
                ..Decal::default()
            }
        };
        let lacks = |source| Lacks {
            file: files
                .iter()
                .find(|file| !file.is_empty())
                .cloned()
                .unwrap_or_default(),
            error: Box::new(Error::Render { source }),
        };

        let mut read = Vec::new();

        for picture in pictures_of_a_decal(&decal) {
            read.push(if picture.file.is_empty() {
                None
            } else {
                Some(self.read(&picture)?)
            });
        }

        let bytes: Vec<u64> = read
            .iter()
            .flatten()
            .map(|texture| texture.levels.iter().map(|level| level.len() as u64).sum())
            .collect();

        loader.makes_do_with_the_room_there_is(&bytes, 0);

        let mut textures = [None; 3];

        for (held, texture) in textures.iter_mut().zip(&read) {
            if let Some(texture) = texture {
                let taken = loader.texture(&texels(texture)).map_err(lacks)?;

                *held = Some(taken.past_its_edges(HELD_AT_ITS_EDGES));
            }
        }

        let roughness_in = read[2].as_ref().map_or(RoughnessIn::Green, |finish| {
            roughness_as_held_in(finish.coding)
        });
        let material = loader
            .material(&worn(textures, roughness_in))
            .map_err(lacks)?;

        Ok(Brought {
            parcel: loader.parcel().map_err(lacks)?,
            material,
        })
    }
}

impl PicturesOfDecals {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            bringer: Arc::new(Bringer {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                roots,
                eye,
            }),
            here: BTreeMap::new(),
            coming: Vec::new(),
            left_out: BTreeSet::new(),
            missing: BTreeSet::new(),
            written_again,
            wanted,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming
            .iter()
            .flat_map(|coming| &coming.files)
            .find(|file| !file.is_empty())
            .map(String::as_str)
    }

    pub fn look_of(&self, decal: &Decal) -> Option<Look> {
        self.here.get(&files_of(decal)).map(|here| here.look)
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a picture of a decal was written again");
            self.missing.remove(&file);
            self.left_out.retain(|files| !files.contains(&file));

            for (_, here) in self.here.extract_if(.., |files, _| files.contains(&file)) {
                world.let_go(here.parcel);
            }
        }

        let finished: Vec<Coming> = self
            .coming
            .extract_if(.., |coming| coming.thread.is_finished())
            .collect();

        for coming in finished {
            self.arrived(coming, world);
        }

        let mut asked = entities.query_filtered::<&Decal, (Without<Afar>, EvenAtRest)>();

        let asked: BTreeSet<Files> = asked.iter(entities).map(files_of).collect();

        for (_, here) in self.here.extract_if(.., |files, _| !asked.contains(files)) {
            world.let_go(here.parcel);
        }

        for files in asked {
            let is_known = self.here.contains_key(&files)
                || self.left_out.contains(&files)
                || self.coming.iter().any(|coming| coming.files == files);

            if !is_known {
                self.sends_for(files, world);
            }
        }
    }

    pub fn follow_until_all_is_here(&mut self, entities: &mut Entities, world: &mut World) {
        self.follow(entities, world);

        while !self.coming.is_empty() {
            let coming = self.coming.remove(0);

            self.arrived(coming, world);
        }
    }

    fn sends_for(&mut self, files: Files, world: &World) {
        let bringer = Arc::clone(&self.bringer);
        let loader = world.loader();

        let sent = Builder::new()
            .name(BRINGS_PICTURES.to_owned())
            .spawn({
                let files = files.clone();

                move || SOON.do_it(|| bringer.brings(&files, loader))
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming { files, thread }),

            Err(error) => {
                let file = files.concat();

                self.leaves_out(
                    files,
                    Lacks {
                        file,
                        error: Box::new(error),
                    },
                );
            }
        }
    }

    fn leaves_out(&mut self, files: Files, Lacks { file, error }: Lacks) {
        tracing::error!(
            error = &*error as &dyn std::error::Error,
            file,
            "a decal is left out for want of its picture"
        );

        self.missing.insert(file);
        self.left_out.insert(files);
    }

    fn arrived(&mut self, Coming { files, thread }: Coming, world: &mut World) {
        let taken = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|Brought { parcel, material }| {
                let lacks = |source| Lacks {
                    file: files.concat(),
                    error: Box::new(Error::Render { source }),
                };
                let parcel = world.take_in(parcel).map_err(lacks)?;

                let look = world.look(parcel, material).map_err(lacks)?;

                Ok(Here { parcel, look })
            });

        match taken {
            Ok(here) => {
                if let Some(before) = self.here.insert(files, here) {
                    world.let_go(before.parcel);
                }
            }

            Err(lacks) => self.leaves_out(files, lacks),
        }
    }
}

impl Drop for PicturesOfDecals {
    fn drop(&mut self) {
        self.wanted.give_up();

        for coming in self.coming.drain(..) {
            coming.thread.join().ok();
        }
    }
}
