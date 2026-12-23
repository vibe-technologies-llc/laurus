#[cfg(test)]
mod tests;

use std::{
    collections::BTreeSet,
    panic,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
};

use bevy_ecs::{query::With, world::World as Entities};
use glam::Vec3;
use laurus_asset::{Cooked, Library, SkyLevels, SunWithin, Wanted};
use laurus_platform::Size;
use laurus_render::{
    Loader, Parcel, ParcelId, PicturedSky, PicturedSun, SkyPicture, Texels, TextureId, World,
};
use laurus_scene::{Shines, Sky, Whole};

use crate::{
    error::Error,
    finer::{Tail, put_up},
    hands::SOON,
    roots::Roots,
    watch::{Eye, Watcher},
};

const BRINGS_SKIES: &str = "laurus-skies";

struct Bringer {
    library: Library,
    roots: Roots,
    eye: Eye,
}

struct Brought {
    parcel: Parcel,
    texture: TextureId,
    from_afar: TextureId,
    sun: Option<SunWithin>,
}

struct Coming {
    file: String,
    thread: JoinHandle<Result<Brought, Error>>,
}

struct Here {
    file: String,
    parcel: ParcelId,
    picture: SkyPicture,
    sun: Option<SunWithin>,
}

pub struct PictureOfTheSky {
    bringer: Arc<Bringer>,
    here: Option<Here>,
    coming: Option<Coming>,
    left_out: Option<String>,
    missing: BTreeSet<String>,
    was_written_again: bool,
    written_again: Receiver<String>,
    wanted: Wanted,
}

pub fn picture_of_the_sky(sky: &Sky) -> Option<&str> {
    Some(sky.picture.as_str()).filter(|file| !file.is_empty())
}

fn turned_clockwise([east, up, south]: [f32; 3], turned: f32) -> Vec3 {
    let (sine, cosine) = turned.sin_cos();

    Vec3::new(
        east * cosine - south * sine,
        up,
        south * cosine + east * sine,
    )
}

fn shown_as(sky: &Sky, picture: SkyPicture, sun: Option<SunWithin>) -> PicturedSky {
    let turned = sky.turned.to_radians();

    PicturedSky {
        picture,
        nits: sky.nits,
        turned,
        sun: sun
            .filter(|_| sky.sun_that_shines() == Shines::OfThePicture)
            .map(|sun| PicturedSun {
                toward: turned_clockwise(sun.toward, turned),
                lux: Vec3::from(sun.light) * sky.nits,
                angle_across: sun.across,
            }),
    }
}

impl Bringer {
    fn brings(&self, file: &str, mut loader: Loader) -> Result<Brought, Error> {
        self.eye.on(file);

        let path = self.roots.found(file)?;
        let Cooked {
            name,
            it:
                SkyLevels {
                    sun,
                    from_afar,
                    levels,
                },
            ..
        } = self
            .library
            .levels_of_a_sky(&path, Tail::SINCE_OF_A_SKY)
            .map_err(|source| Error::Asset { source })?;

        let render = |source| Error::Render { source };
        let longest_side = loader.longest_side_of_a_texture();

        let from_afar = loader
            .texture(&Texels {
                coding: from_afar.coding,
                size: Size {
                    width: from_afar.width,
                    height: from_afar.height,
                },
                levels: &from_afar.levels,
            })
            .map_err(render)?;
        let tail = Tail::of_a_sky(&self.library, name, levels, longest_side);
        let texture = put_up(&mut loader, [&tail]).map_err(render)?[0];

        Ok(Brought {
            parcel: loader.parcel().map_err(render)?,
            texture,
            from_afar,
            sun,
        })
    }
}

impl PictureOfTheSky {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            bringer: Arc::new(Bringer {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                roots,
                eye,
            }),
            here: None,
            coming: None,
            left_out: None,
            missing: BTreeSet::new(),
            was_written_again: false,
            written_again,
            wanted,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming.as_ref().map(|coming| coming.file.as_str())
    }

    pub fn shown_for(&self, sky: &Sky) -> Option<PicturedSky> {
        picture_of_the_sky(sky)?;

        self.here
            .as_ref()
            .map(|here| shown_as(sky, here.picture, here.sun))
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "the picture of the sky was written again");
            self.missing.remove(&file);
            self.left_out.take_if(|left_out| *left_out == file);
            self.was_written_again |= self
                .here
                .as_ref()
                .map(|here| &here.file)
                .into_iter()
                .chain(self.coming.as_ref().map(|coming| &coming.file))
                .any(|known| *known == file);
        }

        if let Some(coming) = self.coming.take_if(|coming| coming.thread.is_finished()) {
            self.arrived(coming, world);
        }

        let mut whole = entities.query_filtered::<&Sky, With<Whole>>();

        let asked = whole
            .iter(entities)
            .next()
            .and_then(picture_of_the_sky)
            .map(str::to_owned);

        let Some(file) = asked else {
            self.lets_go(world);
            self.missing.clear();
            self.left_out = None;

            return;
        };

        let is_here = self.here.as_ref().is_some_and(|here| here.file == file);
        let is_left_out = self.left_out.as_ref() == Some(&file);

        let is_settled = !self.was_written_again && (is_here || is_left_out);

        if !is_settled && self.coming.is_none() {
            self.was_written_again = false;
            self.sends_for(file, world);
        }
    }

    pub fn follow_until_it_is_here(&mut self, entities: &mut Entities, world: &mut World) {
        self.follow(entities, world);

        while let Some(coming) = self.coming.take() {
            self.arrived(coming, world);
            self.follow(entities, world);
        }
    }

    fn lets_go(&mut self, world: &mut World) {
        if let Some(here) = self.here.take() {
            world.let_go(here.parcel);
        }
    }

    fn sends_for(&mut self, file: String, world: &mut World) {
        let bringer = Arc::clone(&self.bringer);
        let loader = world.loader();

        let sent = Builder::new()
            .name(BRINGS_SKIES.to_owned())
            .spawn({
                let file = file.clone();

                move || SOON.do_it(|| bringer.brings(&file, loader))
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming = Some(Coming { file, thread }),
            Err(error) => self.leaves_out(file, &error, world),
        }
    }

    fn leaves_out(&mut self, file: String, error: &Error, world: &mut World) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file,
            "the sky is worked out from the air for want of its picture"
        );

        self.lets_go(world);
        self.missing = BTreeSet::from([file.clone()]);
        self.left_out = Some(file);
    }

    fn arrived(&mut self, Coming { file, thread }: Coming, world: &mut World) {
        let taken = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(
                |Brought {
                     parcel,
                     texture,
                     from_afar,
                     sun,
                 }| {
                    let render = |source| Error::Render { source };
                    let parcel = world.take_in(parcel).map_err(render)?;

                    let picture = world
                        .sky_picture(parcel, texture, from_afar)
                        .map_err(render)?;

                    Ok(Here {
                        file: file.clone(),
                        parcel,
                        picture,
                        sun,
                    })
                },
            );

        match taken {
            Ok(here) => {
                self.lets_go(world);
                self.missing.clear();
                self.left_out = None;
                self.here = Some(here);
            }

            Err(error) => self.leaves_out(file, &error, world),
        }
    }
}

impl Drop for PictureOfTheSky {
    fn drop(&mut self) {
        self.wanted.give_up();

        if let Some(coming) = self.coming.take() {
            coming.thread.join().ok();
        }
    }
}
