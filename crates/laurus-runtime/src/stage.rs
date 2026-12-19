use std::{
    env, fs,
    path::{Component, Path, PathBuf},
};

use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{Library, Light, Made, Model, Wanted};
use laurus_color::{Chromaticity, Primaries};
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Cone, Cut, Exposure, Finish, Fog, Gpu, Lamp, Loader, Material, MaterialId, MeshId,
    Placing, Room, RoughnessIn, Scene, Shape, Sky, Texels, TextureId, Textured, View, World,
};
use laurus_scene as scene;
use rayon::prelude::*;

use crate::error::{Error, Result};

const READ_AT_ONCE: usize = 16;
const MOST_BYTES_OF_A_SCENE: u64 = 16 << 20;
const METERED: Exposure = Exposure::Metered { brighter: 0.0 };
const RADIUS_OF_A_LAMP: f32 = 0.04;
const AS_GOOD_AS_WHITE: f32 = 0.02;
const LOST_WHERE_NOTHING_IS_MADE_OUT: f32 = 3.912;
const FOUR_PI: f32 = 4.0 * std::f32::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    pub view: View,
}

pub struct Folders {
    pub sources: PathBuf,
    pub library: PathBuf,
}

impl Folders {
    pub fn of_this_person() -> Result<Self> {
        let set = |name| {
            env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let data = set("XDG_DATA_HOME")
            .or_else(|| set("HOME").map(|home| home.join(".local/share")))
            .ok_or(Error::NoDataFolder)?
            .join("laurus");

        Ok(Self {
            sources: data.join("sources"),
            library: data.join("library"),
        })
    }
}

pub struct Stage {
    pub(crate) world: World,
    placings: Vec<Placing>,
    lamps: Vec<Lamp>,
    sky: Sky,
    fog: Option<Fog>,
    views: Vec<Named>,
}

struct Moved {
    turned: Mat3,
    at: DVec3,
}

struct Brought<'a> {
    model: Model,
    asked: &'a scene::Model,
    moved: Moved,
}

fn light_of(kelvin: f32, primaries: Primaries) -> Vec3 {
    primaries
        .light_of(Chromaticity::of_a_black_body(f64::from(kelvin)))
        .map_or(Vec3::ONE, |light| {
            Vec3::from(light.map(|part| part.max(0.0) as f32))
        })
}

fn out_of_bt709(colour: [f32; 3]) -> Vec3 {
    Primaries::BT709
        .to(Primaries::WORKING)
        .map_or(Vec3::from(colour), |matrix| {
            Vec3::from((matrix * colour.map(f64::from)).map(|part| part as f32))
        })
}

fn warmed(light: Vec3, kelvin: Option<f32>, primaries: Primaries) -> Vec3 {
    match kelvin {
        Some(kelvin) if is_white(light) => light_of(kelvin, primaries) * light.max_element(),
        _ => light,
    }
}

fn is_white(light: Vec3) -> bool {
    light.max_element() - light.min_element() <= light.max_element() * AS_GOOD_AS_WHITE
}

impl Moved {
    fn of(asked: &scene::Model) -> Self {
        Self {
            turned: Mat3::from_rotation_y(-asked.bearing.to_radians()) * asked.scale,
            at: DVec3::from(asked.at),
        }
    }

    fn place(&self, at: Vec3) -> DVec3 {
        self.at + (self.turned * at).as_dvec3()
    }
}

fn sky_of(sky: &scene::Sky) -> Sky {
    let height = sky.sun_height.to_radians();
    let bearing = sky.sun_bearing.to_radians();

    Sky {
        toward_the_sun: Vec3::new(
            bearing.sin() * height.cos(),
            height.sin(),
            -bearing.cos() * height.cos(),
        ),
        lux_above_the_air: sky.lux,
        kelvin: sky.kelvin,
        angle_across_the_sun: sky.sun_across.to_radians(),
        haze: sky.haze,
        ground_reflectance: sky.ground,
    }
}

fn fog_of(fog: scene::Fog) -> Fog {
    Fog {
        lost_a_metre: LOST_WHERE_NOTHING_IS_MADE_OUT / fog.visibility,
        reflects: Vec3::from(fog.colour),
        forward: fog.forward,
        level: fog.level,
        thins_over: fog.thins_over,
    }
}

fn lamp_of(lamp: &scene::Lamp) -> Lamp {
    let cone = lamp.spot.map(|spot| Cone {
        inner: spot.inner.to_radians(),
        outer: spot.outer.to_radians(),
    });

    Lamp {
        at: DVec3::from(lamp.at),
        toward: lamp
            .spot
            .map_or(Vec3::NEG_Y, |spot| Vec3::from(spot.toward)),
        candela: light_of(lamp.kelvin, Primaries::WORKING) * (lamp.lumens / FOUR_PI),
        radius: lamp.radius,
        cone,
    }
}

fn view_of(view: &scene::View) -> Named {
    Named {
        name: view.name.clone(),
        view: View {
            position: DVec3::from(view.at),
            toward: Vec3::from(view.toward),
            up: Vec3::from(view.up),
            vertical_field: view.field.to_radians(),
            exposure: view.stops.map_or(
                Exposure::Metered {
                    brighter: view.brighter,
                },
                |stops| Exposure::Held { stops },
            ),
            white: view.white,
        },
    }
}

fn found(file: &str, roots: [&Path; 2]) -> Result<PathBuf> {
    let relative = Path::new(file);
    let stays = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));

    if !stays {
        return Err(Error::ModelOutsideItsFolders {
            path: relative.to_owned(),
        });
    }

    roots
        .into_iter()
        .map(|root| root.join(relative))
        .find(|path| path.is_file())
        .ok_or_else(|| Error::NoSuchModel {
            path: relative.to_owned(),
        })
}

fn scene_at(path: &Path) -> Result<scene::Scene> {
    let reading = |source| Error::ReadingAScene {
        path: path.to_owned(),
        source,
    };
    let bytes = fs::metadata(path).map_err(reading)?.len();

    if bytes > MOST_BYTES_OF_A_SCENE {
        return Err(Error::SceneTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    let text = fs::read_to_string(path).map_err(reading)?;

    scene::Scene::read(&text).map_err(|source| Error::Scene {
        path: path.to_owned(),
        source,
    })
}

fn textures_of(loader: &mut Loader, library: &Library, model: &Model) -> Result<Vec<TextureId>> {
    let mut textures = Vec::with_capacity(model.textures.len());

    for names in model.textures.chunks(READ_AT_ONCE) {
        let read = names
            .par_iter()
            .map(|name| library.texture(name))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|source| Error::Asset { source })?;

        for texture in read {
            textures.push(
                loader
                    .texture(&Texels {
                        coding: texture.coding,
                        size: Size {
                            width: texture.width,
                            height: texture.height,
                        },
                        levels: &texture.levels,
                    })
                    .map_err(|source| Error::Render { source })?,
            );
        }
    }

    Ok(textures)
}

fn material_of(
    material: &laurus_asset::Material,
    textures: &[TextureId],
    asked: &scene::Model,
) -> Material {
    let texture = |index: u32| textures.get(index as usize).copied();
    let glow = Vec3::from(material.glow.factor);
    let glow = match material.glow.texture {
        Some(_) => glow,
        None => warmed(glow, asked.kelvin, Primaries::BT709),
    };

    Material {
        colour: Textured {
            factor: material.colour.factor,
            texture: material.colour.texture.and_then(texture),
        },
        finish: match material.surface {
            laurus_asset::Surface::MetalAndRoughness {
                metalness,
                roughness,
                texture: held,
            } => Finish::MetalAndRoughness {
                metalness,
                roughness,
                texture: held.and_then(|(index, within)| {
                    let within = match within {
                        laurus_asset::RoughnessIn::Red => RoughnessIn::Red,
                        laurus_asset::RoughnessIn::Green => RoughnessIn::Green,
                    };

                    texture(index).map(|texture| (texture, within))
                }),
            },

            laurus_asset::Surface::SpecularAndGloss {
                specular,
                gloss,
                texture: held,
            } => Finish::SpecularAndGloss {
                specular: Vec3::from(specular),
                gloss,
                texture: held.and_then(texture),
            },
        },
        nits: Textured {
            factor: glow * asked.nits,
            texture: material.glow.texture.and_then(texture),
        },
        relief: Textured {
            factor: material.relief.factor,
            texture: material.relief.texture.and_then(texture),
        },
        cut: match material.cut {
            laurus_asset::Cut::Nothing => Cut::Nothing,
            laurus_asset::Cut::Below(alpha) => Cut::Below(alpha),
            laurus_asset::Cut::ByChance => Cut::ByChance,
        },
        transmission: material.transmission,
        colours_in: ColoursIn::Bt709,
    }
}

impl Brought<'_> {
    fn room(&self) -> Room {
        Room {
            corners: self
                .model
                .meshes
                .iter()
                .map(|mesh| (mesh.corners.len() / laurus_core::BYTES_OF_A_CORNER) as u64)
                .sum(),
            indices: self
                .model
                .meshes
                .iter()
                .map(|mesh| mesh.indices.len() as u64)
                .sum(),
            materials: self.model.materials.len() as u64,
            meshes: self.model.meshes.len() as u64,
        }
    }

    fn loaded(&self, loader: &mut Loader, library: &Library) -> Result<Vec<MeshId>> {
        let render = |source| Error::Render { source };
        let textures = textures_of(loader, library, &self.model)?;

        let materials = self
            .model
            .materials
            .iter()
            .map(|material| loader.material(&material_of(material, &textures, self.asked)))
            .collect::<std::result::Result<Vec<MaterialId>, _>>()
            .map_err(render)?;

        self.model
            .meshes
            .iter()
            .map(|mesh| {
                loader.mesh(&Shape {
                    grid: mesh.grid,
                    corners: &mesh.corners,
                    indices: &mesh.indices,
                    material: materials[mesh.material as usize],
                })
            })
            .collect::<std::result::Result<_, _>>()
            .map_err(render)
    }

    fn placings(&self, meshes: &[MeshId]) -> Vec<Placing> {
        self.model
            .placings
            .iter()
            .map(|placing| {
                let rows = placing.rows;
                let turned = Mat3::from_cols(
                    Vec3::from(rows.map(|row| row[0])),
                    Vec3::from(rows.map(|row| row[1])),
                    Vec3::from(rows.map(|row| row[2])),
                );

                Placing {
                    mesh: meshes[placing.mesh as usize],
                    turned: self.moved.turned * turned,
                    at: self.moved.place(Vec3::from(rows.map(|row| row[3]))),
                }
            })
            .collect()
    }

    fn lamps(&self) -> impl Iterator<Item = Lamp> {
        self.model.lamps.iter().filter_map(|lamp| {
            let (candela, cone) = match lamp.light {
                Light::Sun { .. } => return None,
                Light::Lamp { candela } => (candela, None),

                Light::Spot {
                    candela,
                    inner,
                    outer,
                } => (candela, Some(Cone { inner, outer })),
            };

            (self.asked.lamps > 0.0).then(|| Lamp {
                at: self.moved.place(Vec3::from(lamp.position)),
                toward: self.moved.turned * Vec3::from(lamp.toward),
                candela: warmed(out_of_bt709(candela), self.asked.kelvin, Primaries::WORKING)
                    * self.asked.lamps,
                radius: RADIUS_OF_A_LAMP,
                cone,
            })
        })
    }

    fn views(&self) -> impl Iterator<Item = Named> {
        self.model.views.iter().map(|view| Named {
            name: view.name.clone(),
            view: View {
                position: self.moved.place(Vec3::from(view.position)),
                toward: (self.moved.turned * Vec3::from(view.toward)).normalize_or(Vec3::NEG_Z),
                up: (self.moved.turned * Vec3::from(view.up)).normalize_or(Vec3::Y),
                vertical_field: view.vertical_field,
                exposure: METERED,
                white: None,
            },
        })
    }
}

impl Stage {
    pub fn open(gpu: &Gpu, path: &Path, folders: &Folders) -> Result<Self> {
        Self::open_while(&Wanted::default(), gpu, path, folders)
    }

    pub(crate) fn open_while(
        wanted: &Wanted,
        gpu: &Gpu,
        path: &Path,
        folders: &Folders,
    ) -> Result<Self> {
        let written = scene_at(path)?;
        let library = Library::in_folder(&folders.library).while_it_is(wanted.clone());
        let beside = path.parent().unwrap_or(Path::new(""));

        let brought = written
            .models
            .iter()
            .map(|asked| {
                let file = found(&asked.file, [beside, &folders.sources])?;
                let cooked = laurus_asset::imported(&file, &library)
                    .map_err(|source| Error::Asset { source })?;

                tracing::info!(
                    model = %file.display(),
                    cooked = cooked.made == Made::JustNow,
                    meshes = cooked.it.meshes.len(),
                    placings = cooked.it.placings.len(),
                    "brought in a model"
                );

                Ok(Brought {
                    moved: Moved::of(asked),
                    model: cooked.it,
                    asked,
                })
            })
            .collect::<Result<Vec<_>>>()?;

        let room = brought
            .iter()
            .map(Brought::room)
            .fold(Room::default(), |together, one| Room {
                corners: together.corners + one.corners,
                indices: together.indices + one.indices,
                materials: together.materials + one.materials,
                meshes: together.meshes + one.meshes,
            });
        let mut loader = Loader::new(gpu, room).map_err(|source| Error::Render { source })?;
        let mut placings = Vec::new();

        for one in &brought {
            let meshes = one.loaded(&mut loader, &library)?;

            placings.extend(one.placings(&meshes));
        }

        Ok(Self {
            world: loader.finish().map_err(|source| Error::Render { source })?,
            placings,
            lamps: written
                .lamps
                .iter()
                .map(lamp_of)
                .chain(brought.iter().flat_map(Brought::lamps))
                .collect(),
            sky: sky_of(&written.sky),
            fog: written.fog.map(fog_of),
            views: written
                .views
                .iter()
                .map(view_of)
                .chain(brought.iter().flat_map(Brought::views))
                .collect(),
        })
    }

    pub(crate) fn scene(&self) -> Scene<'_> {
        Scene {
            placings: &self.placings,
            lamps: &self.lamps,
            sky: self.sky,
            fog: self.fog,
        }
    }

    pub fn views(&self) -> &[Named] {
        &self.views
    }

    pub fn view(&self, name: Option<&str>) -> Result<View> {
        match name {
            None => Ok(self.views.first().map_or(
                View {
                    position: DVec3::new(0.0, 1.7, 0.0),
                    toward: Vec3::NEG_Z,
                    up: Vec3::Y,
                    vertical_field: 0.9,
                    exposure: METERED,
                    white: None,
                },
                |named| named.view,
            )),

            Some(name) => self
                .views
                .iter()
                .find(|named| named.name == name)
                .map(|named| named.view)
                .ok_or_else(|| Error::NoSuchView {
                    name: name.to_owned(),
                }),
        }
    }
}
