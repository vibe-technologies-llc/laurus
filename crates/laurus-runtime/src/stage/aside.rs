use std::{
    collections::BTreeSet,
    iter::repeat_n,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::world::World as Entities;
use glam::{DVec3, Vec3};
use laurus_asset::{Library, Plain, Wanted, plain_cooked};
use laurus_platform::Size;
use laurus_render::{
    Effort, Emitter, Exposure, EyeId, Glance, Gpu, Grading, Lens, Lit, Material, Placing, Placings,
    Scene, Shot, Shutter, Sky, Studio, Textured, Turns, View, World,
};

use super::Stage;
use crate::{
    capture::{SDR, as_png},
    error::{Error, Result},
    models::{meshes_of, standing_alone},
    particles::{EffectAlone, METRES_THE_FLOOR_LIES_BELOW, PicturesOfParticles},
    roots::Roots,
    watch::Watcher,
};

const FLOOR: [f32; 4] = [0.28, 0.28, 0.3, 1.0];
const LUX_ABOVE_THE_AIR: f32 = 200.0;
const TOWARD_THE_LIGHT: Vec3 = Vec3::new(0.35, 0.5, 0.75);

const HELD: Exposure = Exposure::Held { stops: 9.0 };
const FRAMES_IT_SETTLES_IN: usize = 32;
const A_FRAME: Duration = Duration::from_millis(16);

pub struct EffectPictured {
    pub png: Vec<u8>,
    pub missing: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenAlone {
    pub eye: EyeId,
    pub from: DVec3,
    pub toward: Vec3,
    pub vertical_field: f32,
    pub size: Size,
}

struct Aside {
    looks: SeenAlone,
    emitters: Vec<Emitter>,
    has_a_floor: bool,
}

enum Floor {
    NotAskedFor,
    Lies(Placings),
    CouldNotBeLaid,
}

pub struct Asides {
    library: Library,
    shown: Option<Aside>,
    floor: Floor,
}

const LIT: Effort = Effort {
    bounces: 0,
    turns: Turns::All,
    lit: Lit::Rasterized,
    ..Effort::LIVE
};

impl SeenAlone {
    const fn view(&self) -> View {
        View {
            position: self.from,
            toward: self.toward,
            up: Vec3::Y,
            vertical_field: self.vertical_field,
            exposure: HELD,
            white: None,
            flat: None,
            grade: Grading::NONE,
            lens: Lens::NONE,
            shutter: Shutter::NONE,
        }
    }
}

fn a_floor(library: &Library, world: &mut World) -> Result<Placings> {
    let render = |source| Error::Render { source };
    let ground = plain_cooked(Plain::Ground, library)
        .map_err(|source| Error::Asset { source })?
        .it;
    let worn = Material {
        colour: Textured {
            factor: FLOOR,
            texture: None,
        },
        ..Material::default()
    };

    let mut loader = world.loader();

    let materials = vec![worn; ground.materials.len()];
    let meshes = meshes_of(&mut loader, &ground, &[], &materials).map_err(render)?;

    loader
        .parcel()
        .and_then(|parcel| world.take_in(parcel))
        .map_err(render)?;

    Ok(standing_alone(&ground, &meshes)
        .into_iter()
        .map(|placing| Placing {
            at: placing.at - Vec3::Y.as_dvec3() * METRES_THE_FLOOR_LIES_BELOW,
            ..placing
        })
        .collect())
}

impl Floor {
    fn lies(&mut self, library: &Library, world: &mut World) {
        if !matches!(self, Self::NotAskedFor) {
            return;
        }

        *self = match a_floor(library, world) {
            Ok(floor) => Self::Lies(floor),

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "an effect is shown with no floor under it"
                );

                Self::CouldNotBeLaid
            }
        };
    }
}

impl Asides {
    pub fn kept_in(library: PathBuf) -> Self {
        Self {
            library: Library::in_folder(library),
            shown: None,
            floor: Floor::NotAskedFor,
        }
    }

    fn shows(
        &mut self,
        (alone, looks): (&EffectAlone, SeenAlone),
        pictures: &PicturesOfParticles,
        world: &mut World,
    ) {
        let has_a_floor = alone.strikes();

        self.shown = Some(Aside {
            looks,
            emitters: alone.emitters(|picture, pages| pictures.pages_of(picture, pages)),
            has_a_floor,
        });

        if has_a_floor {
            self.floor.lies(&self.library, world);
        }
    }

    pub(super) fn glance(&self, since_the_last: Duration) -> Option<Glance<'_>> {
        let aside = self.shown.as_ref()?;
        let floor = match &self.floor {
            Floor::Lies(floor) if aside.has_a_floor => floor,
            _ => Default::default(),
        };

        Some(Glance {
            eye: aside.looks.eye,
            world: None,
            shot: Shot {
                scene: Scene {
                    placings: floor,
                    emitters: &aside.emitters,
                    sky: Sky {
                        toward_the_sun: TOWARD_THE_LIGHT.normalize(),
                        lux_above_the_air: LUX_ABOVE_THE_AIR,
                        ..Sky::default()
                    },
                    ..Scene::default()
                },
                view: aside.looks.view(),
                effort: LIT,
                size: aside.looks.size,
                since_the_last,
                reveals: None,
            },
            one_frame_in: 1,
            rests_after: None,
        })
    }
}

impl Stage {
    pub fn shows_an_effect_alone(&mut self, shown: Option<(&EffectAlone, SeenAlone)>) {
        self.of_particles.are_also_asked_for(
            shown
                .map(|(alone, _)| pictures_of(alone))
                .unwrap_or_default(),
        );

        match shown {
            Some(shown) => self
                .asides
                .shows(shown, &self.of_particles, &mut self.world),
            None => self.asides.shown = None,
        }
    }
}

fn pictures_of(alone: &EffectAlone) -> BTreeSet<String> {
    alone.pictures().map(str::to_owned).collect()
}

pub fn an_effect_pictured(
    gpu: &Gpu,
    (library, roots): (&Path, &Roots),
    (alone, looks): (&EffectAlone, SeenAlone),
) -> Result<EffectPictured> {
    let render = |source| Error::Render { source };

    let mut world = World::new(gpu).map_err(render)?;
    let mut asides = Asides::kept_in(library.to_owned());
    let mut pictures = PicturesOfParticles::kept_in(
        library.to_owned(),
        roots.clone(),
        &Watcher::of_nothing(),
        Wanted::default(),
    );

    pictures.are_also_asked_for(pictures_of(alone));
    pictures.follow_until_all_is_here(&mut Entities::new(), &mut world);
    asides.shows((alone, looks), &pictures, &mut world);

    let shots = asides
        .glance(A_FRAME)
        .into_iter()
        .flat_map(|glance| repeat_n(glance.shot, FRAMES_IT_SETTLES_IN));
    let filmed = Studio::new(gpu)
        .and_then(|mut studio| studio.filmed(&world, shots, &SDR))
        .map_err(render)?;

    Ok(EffectPictured {
        png: as_png(&filmed.developed, looks.size, false)?,
        missing: pictures.missing().clone(),
    })
}
