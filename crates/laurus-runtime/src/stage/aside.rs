use std::{path::PathBuf, time::Duration};

use glam::{DVec3, Vec3};
use laurus_asset::{Library, Plain, plain_cooked};
use laurus_platform::Size;
use laurus_render::{
    Effort, Emitter, Exposure, EyeId, Glance, Grading, Lens, Lit, Material, Placing, Placings,
    Scene, Shot, Shutter, Sky, Textured, Turns, View, World,
};

use super::Stage;
use crate::{
    error::{Error, Result},
    models::{meshes_of, standing_alone},
    particles::{EffectAlone, METRES_THE_FLOOR_LIES_BELOW},
};

const FLOOR: [f32; 4] = [0.28, 0.28, 0.3, 1.0];
const LUX_ABOVE_THE_AIR: f32 = 200.0;
const TOWARD_THE_LIGHT: Vec3 = Vec3::new(0.35, 0.5, 0.75);

const HELD: Exposure = Exposure::Held { stops: 9.0 };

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

    pub(super) fn glance(&self, since_the_last: Duration) -> Option<Glance<'_>> {
        let aside = self.shown.as_ref()?;
        let floor = match &self.floor {
            Floor::Lies(floor) if aside.has_a_floor => floor,
            _ => Default::default(),
        };

        Some(Glance {
            eye: aside.looks.eye,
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
        let pictures = shown.map(|(alone, _)| alone.pictures().map(str::to_owned).collect());

        self.of_particles
            .are_also_asked_for(pictures.unwrap_or_default());

        self.asides.shown = shown.map(|(alone, looks)| Aside {
            looks,
            emitters: alone.emitters(|picture, pages| self.of_particles.pages_of(picture, pages)),
            has_a_floor: alone.strikes(),
        });

        if self
            .asides
            .shown
            .as_ref()
            .is_some_and(|aside| aside.has_a_floor)
        {
            let Asides { library, floor, .. } = &mut self.asides;

            floor.lies(library, &mut self.world);
        }
    }
}
