use std::{
    collections::{BTreeMap, BTreeSet},
    panic,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
};

use bevy_ecs::{query::Without, world::World as Entities};
use laurus_asset::{Library, Wanted};
use laurus_core::Filter;
use laurus_platform::Size;
use laurus_render::{
    Loader, Look, Material, MaterialId, Pages, Parcel, ParcelId, Texels, Textured, World,
};
use laurus_scene::{EvenAtRest, Particles};

use crate::{
    error::{Error, Result},
    hands::SOON,
    particles::{effects::pictures_of_effects, picture_of_particles},
    regions::Afar,
    roots::Roots,
    watch::{Eye, Watcher},
};

const BRINGS_A_PICTURE: &str = "laurus-particles";

struct Bringer {
    library: Library,
    roots: Roots,
    eye: Eye,
}

struct Brought {
    parcel: Parcel,
    material: MaterialId,
}

struct Coming {
    file: String,
    thread: JoinHandle<Result<Brought>>,
}

#[derive(Clone, Copy)]
struct Here {
    parcel: ParcelId,
    look: Look,
}

pub struct PicturesOfParticles {
    bringer: Arc<Bringer>,
    here: BTreeMap<String, Here>,
    coming: Vec<Coming>,
    missing: BTreeSet<String>,
    besides: BTreeSet<String>,
    written_again: Receiver<String>,
    wanted: Wanted,
}

impl Bringer {
    fn brings(&self, file: &str, mut loader: Loader) -> Result<Brought> {
        let render = |source| Error::Render { source };
        let role = picture_of_particles(&Particles {
            picture: file.to_owned(),
            ..Particles::default()
        })
        .1;

        self.eye.on(file);

        let texture = self
            .roots
            .found(file)
            .and_then(|path| {
                self.library
                    .picture(&path, role)
                    .map_err(|source| Error::Asset { source })
            })?
            .it;
        let bytes = texture.levels.iter().map(|level| level.len() as u64).sum();

        loader.makes_do_with_the_room_there_is(&[bytes], 0);

        let held = loader
            .texture(&Texels {
                coding: texture.coding,
                size: Size {
                    width: texture.width,
                    height: texture.height,
                },
                levels: &texture.levels,
            })
            .map_err(render)?;
        let material = loader
            .material(&Material {
                colour: Textured {
                    factor: [1.0; 4],
                    texture: Some(held.filtered(Filter::Smooth)),
                },
                colours_in: texture.colours,
                ..Material::default()
            })
            .map_err(render)?;

        Ok(Brought {
            parcel: loader.parcel().map_err(render)?,
            material,
        })
    }
}

impl PicturesOfParticles {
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
            missing: BTreeSet::new(),
            besides: BTreeSet::new(),
            written_again,
            wanted,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming.first().map(|coming| coming.file.as_str())
    }

    pub fn pages_of(&self, picture: &str, [across, down]: [u32; 2]) -> Option<Pages> {
        self.here.get(picture).map(|here| Pages {
            look: here.look,
            across,
            down,
        })
    }

    pub fn are_also_asked_for(&mut self, besides: BTreeSet<String>) {
        self.besides = besides;
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a picture of particles was written again");
            self.missing.remove(&file);

            if let Some(here) = self.here.remove(&file) {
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

        let mut asked = entities.query_filtered::<&Particles, (Without<Afar>, EvenAtRest)>();

        let of_effects = pictures_of_effects(entities);
        let besides = self.besides.clone();

        let asked: BTreeSet<&str> = asked
            .iter(entities)
            .map(|particles| particles.picture.as_str())
            .chain(of_effects.iter().chain(&besides).map(String::as_str))
            .filter(|file| !file.is_empty())
            .collect();

        for (_, here) in self
            .here
            .extract_if(.., |file, _| !asked.contains(file.as_str()))
        {
            world.let_go(here.parcel);
        }

        for file in asked {
            let is_known = self.here.contains_key(file)
                || self.missing.contains(file)
                || self.coming.iter().any(|coming| coming.file == file);

            if !is_known {
                self.sends_for(file, world);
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

    fn sends_for(&mut self, file: &str, world: &World) {
        let bringer = Arc::clone(&self.bringer);
        let loader = world.loader();

        let sent = Builder::new()
            .name(BRINGS_A_PICTURE.to_owned())
            .spawn({
                let file = file.to_owned();

                move || SOON.do_it(|| bringer.brings(&file, loader))
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming {
                file: file.to_owned(),
                thread,
            }),
            Err(error) => self.leaves_out(file, &error),
        }
    }

    fn leaves_out(&mut self, file: &str, error: &Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file,
            "a picture of particles is left out"
        );

        self.missing.insert(file.to_owned());
    }

    fn arrived(&mut self, Coming { file, thread }: Coming, world: &mut World) {
        let taken = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|Brought { parcel, material }| {
                let render = |source| Error::Render { source };
                let parcel = world.take_in(parcel).map_err(render)?;

                let look = world.look(parcel, material).map_err(render)?;

                Ok(Here { parcel, look })
            });

        match taken {
            Ok(here) => {
                if let Some(before) = self.here.insert(file, here) {
                    world.let_go(before.parcel);
                }
            }

            Err(error) => self.leaves_out(&file, &error),
        }
    }
}

impl Drop for PicturesOfParticles {
    fn drop(&mut self) {
        self.wanted.give_up();

        for coming in self.coming.drain(..) {
            coming.thread.join().ok();
        }
    }
}
