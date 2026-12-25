use std::{
    collections::{BTreeMap, BTreeSet},
    mem, panic,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
};

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use laurus_asset::{Library, Photometry, Role, Since, Texture, Wanted, photometry_of};
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, LampProfile, Loader, Parcel, ParcelId, Texels, TextureId, ThrownPicture, Throws,
    World,
};
use laurus_scene::{EvenAtRest, Lamp, Spot};

use crate::{
    error::Error,
    hands::SOON,
    pictured::Pictured,
    regions::Afar,
    roots::Roots,
    watch::{Eye, Watcher},
};

const BRINGS_PATTERNS: &str = "laurus-lamps";
pub const MOST_ACROSS_A_THROWN_PICTURE: u32 = 2048;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Asked {
    Picture(String),
    Profile(String),
}

type Asks = [Option<Asked>; 2];

const NOTHING: Asks = [None, None];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thrown {
    pub picture: Option<ThrownPicture>,
    pub profile: Option<Spread>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub over: LampProfile,
    pub times_its_mean_at_the_most: f32,
}

#[derive(Clone, Copy)]
enum Laid {
    Picture(ThrownPicture),
    Profile(Spread),
}

#[derive(Clone, Copy)]
enum Read {
    Picture {
        texture: TextureId,
        size: Size,
        colours_in: ColoursIn,
    },
    Profile {
        texture: TextureId,
        throws: Throws,
        times_its_mean_at_the_most: f32,
    },
}

struct Brought {
    parcel: Parcel,
    read: Read,
}

struct Here {
    parcel: ParcelId,
    laid: Laid,
}

struct Bringer {
    library: Library,
    roots: Roots,
    eye: Eye,
}

struct Coming {
    asked: Asked,
    thread: JoinHandle<Result<Brought, Error>>,
}

pub struct PatternsOfLamps {
    bringer: Arc<Bringer>,
    here: BTreeMap<Asked, Here>,
    stale: BTreeSet<Asked>,
    coming: Vec<Coming>,
    left_out: BTreeSet<Asked>,
    missing: BTreeSet<String>,
    worn: BTreeMap<Entity, Asks>,
    shone_alike: Vec<Entity>,
    written_again: Receiver<String>,
    wanted: Wanted,
}

pub fn picture_of_a_spot(spot: &Spot) -> Option<Pictured<&str>> {
    Some(Pictured::alone(&spot.picture, Role::Colour)).filter(|picture| !picture.file.is_empty())
}

pub fn profile_of_a_lamp(lamp: &Lamp) -> Option<&str> {
    Some(lamp.profile.as_str()).filter(|file| !file.is_empty())
}

fn asked_by(lamp: &Lamp, spot: Option<&Spot>) -> Asks {
    [
        spot.and_then(picture_of_a_spot)
            .map(|picture| Asked::Picture(picture.file.to_owned())),
        profile_of_a_lamp(lamp).map(|file| Asked::Profile(file.to_owned())),
    ]
}

impl Asked {
    fn file(&self) -> &str {
        match self {
            Self::Picture(file) | Self::Profile(file) => file,
        }
    }
}

impl Bringer {
    fn brings(&self, asked: &Asked, loader: Loader) -> Result<Brought, Error> {
        self.eye.on(asked.file());

        match asked {
            Asked::Picture(file) => self.brings_a_picture(file, loader),
            Asked::Profile(file) => self.brings_a_profile(file, loader),
        }
    }

    fn brings_a_picture(&self, file: &str, mut loader: Loader) -> Result<Brought, Error> {
        let render = |source| Error::Render { source };

        let picture: Texture = Pictured::alone(file, Role::Colour)
            .found(|file| self.roots.found(file))?
            .cooked(&self.library, Since::SidesOf(MOST_ACROSS_A_THROWN_PICTURE))
            .map_err(|source| Error::Asset { source })?
            .it
            .into();
        let size = Size {
            width: picture.width,
            height: picture.height,
        };
        let bytes = picture.levels.iter().map(|level| level.len() as u64).sum();

        loader.makes_do_with_the_room_there_is(&[bytes], 0);

        let texture = loader
            .texture(&Texels {
                coding: picture.coding,
                size,
                levels: &picture.levels,
            })
            .map_err(render)?;

        Ok(Brought {
            parcel: loader.parcel().map_err(render)?,
            read: Read::Picture {
                texture,
                size,
                colours_in: picture.colours,
            },
        })
    }

    fn brings_a_profile(&self, file: &str, mut loader: Loader) -> Result<Brought, Error> {
        let render = |source| Error::Render { source };

        let path = self.roots.found(file)?;
        let measured = photometry_of(&path).map_err(|source| Error::Asset { source })?;

        tracing::info!(
            file,
            lumens = measured.lumens,
            "a lamp was measured to give so much; how much it gives here is its own lumens"
        );

        let texture = loader
            .texture(&Texels {
                coding: Photometry::CODING,
                size: Size {
                    width: measured.width,
                    height: measured.height,
                },
                levels: &measured.levels,
            })
            .map_err(render)?;

        Ok(Brought {
            parcel: loader.parcel().map_err(render)?,
            read: Read::Profile {
                texture,
                throws: Throws {
                    ahead: measured.lights_ahead,
                    radius: measured.lights_around,
                    within: measured.lights_within,
                },
                times_its_mean_at_the_most: measured.times_its_mean_at_the_most,
            },
        })
    }
}

fn taken_in(Brought { parcel, read }: Brought, world: &mut World) -> Result<Here, Error> {
    let render = |source| Error::Render { source };
    let parcel = world.take_in(parcel).map_err(render)?;

    let laid = match read {
        Read::Picture {
            texture,
            size,
            colours_in,
        } => world
            .thrown_picture(parcel, texture, size, colours_in)
            .map(Laid::Picture),

        Read::Profile {
            texture,
            throws,
            times_its_mean_at_the_most,
        } => world.lamp_profile(parcel, texture, throws).map(|over| {
            Laid::Profile(Spread {
                over,
                times_its_mean_at_the_most,
            })
        }),
    };

    Ok(Here {
        parcel,
        laid: laid.map_err(render)?,
    })
}

impl PatternsOfLamps {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            bringer: Arc::new(Bringer {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                roots,
                eye,
            }),
            here: BTreeMap::new(),
            stale: BTreeSet::new(),
            coming: Vec::new(),
            left_out: BTreeSet::new(),
            missing: BTreeSet::new(),
            worn: BTreeMap::new(),
            shone_alike: Vec::new(),
            written_again,
            wanted,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming.first().map(|coming| coming.asked.file())
    }

    pub fn thrown_by(&self, entity: Entity, lamp: &Lamp, spot: Option<&Spot>) -> Option<Thrown> {
        let asks = [
            spot.and_then(picture_of_a_spot).is_some(),
            profile_of_a_lamp(lamp).is_some(),
        ];

        if asks == [false; 2] {
            return Some(Thrown::default());
        }

        let worn = self.worn.get(&entity)?;
        let laid = worn
            .iter()
            .zip(asks)
            .filter_map(|(worn, is_asked)| worn.as_ref().filter(|_| is_asked))
            .filter_map(|worn| self.here.get(worn));

        Some(
            laid.fold(Thrown::default(), |thrown, here| match here.laid {
                Laid::Picture(picture) => Thrown {
                    picture: Some(picture),
                    ..thrown
                },

                Laid::Profile(profile) => Thrown {
                    profile: Some(profile),
                    ..thrown
                },
            }),
        )
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "what a lamp throws was written again");

            let known = self
                .here
                .keys()
                .chain(self.coming.iter().map(|coming| &coming.asked))
                .filter(|asked| asked.file() == file)
                .cloned();

            self.stale.extend(known);
            self.left_out.retain(|asked| asked.file() != file);
            self.missing.remove(&file);
        }

        let finished: Vec<Coming> = self
            .coming
            .extract_if(.., |coming| coming.thread.is_finished())
            .collect();

        for coming in finished {
            self.arrived(coming, world);
        }

        let mut lamps = entities
            .query_filtered::<(Entity, &Lamp, Option<&Spot>), (Without<Afar>, EvenAtRest)>();

        let shone_alike = mem::take(&mut self.shone_alike);
        let mut asked = BTreeMap::new();

        for (entity, lamp, spot) in lamps.iter(entities) {
            let asks = asked_by(lamp, spot);

            if asks == NOTHING {
                self.shone_alike.push(entity);
            } else {
                asked.insert(entity, asks);
            }
        }

        for one in asked.values().flatten().flatten() {
            self.sees_to(one, world);
        }

        self.wears(&asked, &shone_alike);
        self.lets_go_of_what_nothing_asks_for(&asked, world);
    }

    pub fn follow_until_all_is_here(&mut self, entities: &mut Entities, world: &mut World) {
        self.follow(entities, world);

        while !self.coming.is_empty() {
            let coming = self.coming.remove(0);

            self.arrived(coming, world);
            self.follow(entities, world);
        }
    }

    fn sees_to(&mut self, asked: &Asked, world: &World) {
        let is_coming = self.coming.iter().any(|coming| coming.asked == *asked);
        let is_settled = !self.stale.contains(asked)
            && (self.here.contains_key(asked) || self.left_out.contains(asked));

        if !is_coming && !is_settled {
            self.stale.remove(asked);
            self.sends_for(asked.clone(), world);
        }
    }

    fn is_awaited(&self, asked: &Asked) -> bool {
        !self.here.contains_key(asked) && self.coming.iter().any(|coming| coming.asked == *asked)
    }

    fn wears(&mut self, asked: &BTreeMap<Entity, Asks>, shone_alike: &[Entity]) {
        self.worn.retain(|entity, _| asked.contains_key(entity));

        for (entity, now) in asked {
            let awaits = now
                .each_ref()
                .map(|one| one.as_ref().is_some_and(|one| self.is_awaited(one)));

            let had = match self.worn.remove(entity) {
                Some(had) => had,
                None if awaits == [false; 2] || shone_alike.contains(entity) => NOTHING,
                None => continue,
            };

            let [picture, profile] = now.clone();
            let [had_picture, had_profile] = had;

            self.worn.insert(
                *entity,
                [
                    if awaits[0] { had_picture } else { picture },
                    if awaits[1] { had_profile } else { profile },
                ],
            );
        }
    }

    fn lets_go_of_what_nothing_asks_for(
        &mut self,
        asked: &BTreeMap<Entity, Asks>,
        world: &mut World,
    ) {
        let worn = &self.worn;
        let is_asked = |one: &Asked| {
            asked
                .values()
                .chain(worn.values())
                .flatten()
                .flatten()
                .any(|held| held == one)
        };

        for (_, here) in self.here.extract_if(.., |one, _| !is_asked(one)) {
            world.let_go(here.parcel);
        }

        self.stale.retain(is_asked);
        self.left_out.retain(is_asked);
        self.missing
            .retain(|file| self.left_out.iter().any(|one| one.file() == file));
    }

    fn sends_for(&mut self, asked: Asked, world: &World) {
        let bringer = Arc::clone(&self.bringer);
        let loader = world.loader();

        let sent = Builder::new()
            .name(BRINGS_PATTERNS.to_owned())
            .spawn({
                let asked = asked.clone();

                move || SOON.do_it(|| bringer.brings(&asked, loader))
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming { asked, thread }),
            Err(error) => self.leaves_out(asked, &error),
        }
    }

    fn leaves_out(&mut self, asked: Asked, error: &Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file = asked.file(),
            "a lamp shines without what it would throw"
        );

        self.missing.insert(asked.file().to_owned());
        self.left_out.insert(asked);
    }

    fn arrived(&mut self, Coming { asked, thread }: Coming, world: &mut World) {
        let taken = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|brought| taken_in(brought, world));

        let before = match taken {
            Ok(here) => self.here.insert(asked, here),

            Err(error) => {
                let before = self.here.remove(&asked);

                self.leaves_out(asked, &error);
                before
            }
        };

        if let Some(before) = before {
            world.let_go(before.parcel);
        }
    }
}

impl Drop for PatternsOfLamps {
    fn drop(&mut self) {
        self.wanted.give_up();

        for coming in self.coming.drain(..) {
            coming.thread.join().ok();
        }
    }
}
