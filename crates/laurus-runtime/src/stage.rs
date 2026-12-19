use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{entity::Entity, query::With};
use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{Library, Light, Made, Model, Wanted};
use laurus_audio::{Desk, Ears};
use laurus_color::{Chromaticity, Primaries};
use laurus_input::Controls;
use laurus_physics::{Cast, Form, Forms, Piece, Solid};
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Cone, Cut, Exposure, Finish, Fog, Gpu, Lamp, Loader, Material, MaterialId, MeshId,
    Placing, RoughnessIn, Scene, Shape, Sky, Texels, TextureId, Textured, View, World,
};
use laurus_scene::{self as scene, Id, Name, Registry, Spot, Standing, Whole};
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    game::{Bound, Game, Seat},
    governor::A_SIXTIETH,
    roots::Roots,
    scripts::ScriptFiles,
    sound::{Sound, Sounds},
};

const READ_AT_ONCE: usize = 16;
const MOST_BYTES_OF_A_SCENE: u64 = 16 << 20;
const MOST_BYTES_OF_BINDINGS: u64 = 1 << 20;
const BINDINGS: &str = "bindings.toml";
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
    pub settings: PathBuf,
}

impl Folders {
    pub fn of_this_person() -> Result<Self> {
        let set = |name| {
            env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let home = |within| set("HOME").map(|home| home.join(within));

        let data = set("XDG_DATA_HOME")
            .or_else(|| home(".local/share"))
            .ok_or(Error::NoDataFolder)?
            .join("laurus");
        let settings = set("XDG_CONFIG_HOME")
            .or_else(|| home(".config"))
            .ok_or(Error::NoDataFolder)?
            .join("laurus");

        Ok(Self {
            sources: data.join("sources"),
            library: data.join("library"),
            settings,
        })
    }
}

pub struct Stage {
    pub(crate) world: World,
    pub game: Game,
    models: BTreeMap<Dress, Loaded>,
    scripts: ScriptFiles,
    pub(crate) sounds: Sounds,
    shown: Shown,
}

#[derive(Default)]
struct Shown {
    placings: Vec<Placing>,
    lamps: Vec<Lamp>,
    sky: Sky,
    fog: Option<Fog>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Dress {
    file: String,
    nits: u32,
    kelvin: Option<u32>,
}

struct Loaded {
    placings: Vec<Placing>,
    lamps: Vec<Lamp>,
    views: Vec<Named>,
}

struct Brought {
    model: Model,
    asked: scene::Model,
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

impl Dress {
    fn of(model: &scene::Model) -> Self {
        Self {
            file: model.file.clone(),
            nits: model.nits.to_bits(),
            kelvin: model.kelvin.map(f32::to_bits),
        }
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

fn fog_of(fog: &scene::Fog) -> Fog {
    Fog {
        lost_a_metre: LOST_WHERE_NOTHING_IS_MADE_OUT / fog.visibility,
        reflects: Vec3::from(fog.colour),
        forward: fog.forward,
        level: fog.level,
        thins_over: fog.thins_over,
    }
}

fn lamp_of(lamp: &scene::Lamp, spot: Option<&Spot>, standing: &Standing) -> Lamp {
    Lamp {
        at: standing.at,
        toward: standing.toward(Vec3::NEG_Z),
        candela: light_of(lamp.kelvin, Primaries::WORKING) * (lamp.lumens / FOUR_PI),
        radius: lamp.radius,
        cone: spot.map(|spot| Cone {
            inner: spot.inner.min(spot.outer).to_radians(),
            outer: spot.outer.to_radians(),
        }),
    }
}

fn view_of(view: &scene::View, standing: &Standing) -> View {
    View {
        position: standing.at,
        toward: standing.toward(Vec3::NEG_Z),
        up: standing.toward(Vec3::Y),
        vertical_field: view.field.to_radians(),
        exposure: view.stops.map_or(
            Exposure::Metered {
                brighter: view.brighter,
            },
            |stops| Exposure::Held { stops },
        ),
        white: view.white,
    }
}

fn scene_at(path: &Path, registry: &Registry) -> Result<scene::Scene> {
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

    scene::Scene::read(&text, registry).map_err(|source| Error::Scene {
        path: path.to_owned(),
        source,
    })
}

fn bound_as_this_person_likes(controls: &mut Controls, folders: &Folders) {
    let path = folders.settings.join(BINDINGS);
    let small = fs::metadata(&path).is_ok_and(|found| found.len() <= MOST_BYTES_OF_BINDINGS);

    if !small {
        return;
    }

    let read = fs::read_to_string(&path)
        .map_err(|source| Error::ReadingBindings {
            path: path.clone(),
            source,
        })
        .and_then(|text| {
            controls
                .bind_as_written(&text)
                .map_err(|source| Error::Bindings {
                    path: path.clone(),
                    source,
                })
        });

    if let Err(error) = read {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "the bindings are left as the game has them"
        );
    }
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

fn laid_out(rows: [[f32; 4]; 3]) -> (Mat3, Vec3) {
    let column = |column: usize| Vec3::from(rows.map(|row| row[column]));

    (Mat3::from_cols(column(0), column(1), column(2)), column(3))
}

impl Brought {
    fn meshes(&self, loader: &mut Loader, library: &Library) -> Result<Vec<MeshId>> {
        let render = |source| Error::Render { source };
        let textures = textures_of(loader, library, &self.model)?;

        let materials = self
            .model
            .materials
            .iter()
            .map(|material| loader.material(&material_of(material, &textures, &self.asked)))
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
            .zip(0..)
            .map(|(placing, whose)| {
                let (turned, at) = laid_out(placing.rows);

                Placing {
                    whose,
                    mesh: meshes[placing.mesh as usize],
                    turned,
                    at: at.as_dvec3(),
                }
            })
            .collect()
    }

    fn lamps(&self) -> Vec<Lamp> {
        let kelvin = self.asked.kelvin;

        self.model
            .lamps
            .iter()
            .filter_map(|lamp| {
                let (candela, cone) = match lamp.light {
                    Light::Sun { .. } => return None,
                    Light::Lamp { candela } => (candela, None),

                    Light::Spot {
                        candela,
                        inner,
                        outer,
                    } => (candela, Some(Cone { inner, outer })),
                };

                Some(Lamp {
                    at: Vec3::from(lamp.position).as_dvec3(),
                    toward: Vec3::from(lamp.toward),
                    candela: warmed(out_of_bt709(candela), kelvin, Primaries::WORKING),
                    radius: RADIUS_OF_A_LAMP,
                    cone,
                })
            })
            .collect()
    }

    fn views(&self) -> Vec<Named> {
        self.model
            .views
            .iter()
            .map(|view| Named {
                name: view.name.clone(),
                view: View {
                    position: Vec3::from(view.position).as_dvec3(),
                    toward: Vec3::from(view.toward),
                    up: Vec3::from(view.up),
                    vertical_field: view.vertical_field,
                    exposure: METERED,
                    white: None,
                },
            })
            .collect()
    }

    fn loaded(&self, loader: &mut Loader, library: &Library) -> Result<Loaded> {
        let meshes = self.meshes(loader, library)?;

        Ok(Loaded {
            placings: self.placings(&meshes),
            lamps: self.lamps(),
            views: self.views(),
        })
    }
}

impl Loaded {
    fn stood<'a>(
        &'a self,
        whose: u32,
        standing: &'a Standing,
    ) -> impl Iterator<Item = Placing> + 'a {
        self.placings.iter().map(move |placing| Placing {
            whose: u64::from(whose) << 32 | placing.whose,
            turned: standing.turned * placing.turned,
            at: standing.point(placing.at.as_vec3()),
            mesh: placing.mesh,
        })
    }

    fn lit<'a>(&'a self, times: f32, standing: &'a Standing) -> impl Iterator<Item = Lamp> + 'a {
        self.lamps
            .iter()
            .filter(move |_| times > 0.0)
            .map(move |lamp| Lamp {
                at: standing.point(lamp.at.as_vec3()),
                toward: standing.toward(lamp.toward),
                candela: lamp.candela * times,
                ..*lamp
            })
    }

    fn seen<'a>(&'a self, standing: &'a Standing) -> impl Iterator<Item = Named> + 'a {
        self.views.iter().map(|named| Named {
            name: named.name.clone(),
            view: View {
                position: standing.point(named.view.position.as_vec3()),
                toward: standing.toward(named.view.toward),
                up: standing.toward(named.view.up),
                ..named.view
            },
        })
    }
}

fn dresses_of(written: &scene::Scene) -> BTreeMap<Dress, scene::Model> {
    written
        .entities
        .values()
        .filter_map(scene::Written::part::<scene::Model>)
        .filter(|model| !model.file.is_empty())
        .map(|model| (Dress::of(&model), model))
        .collect()
}

fn sounds_of(written: &scene::Scene) -> HashSet<String> {
    written
        .entities
        .values()
        .filter_map(scene::Written::part::<Sound>)
        .map(|sound| sound.file)
        .filter(|file| !file.is_empty())
        .collect()
}

fn casts_of(written: &scene::Scene) -> BTreeMap<String, BTreeSet<Cast>> {
    let mut casts: BTreeMap<String, BTreeSet<Cast>> = BTreeMap::new();

    for entity in written.entities.values() {
        if let (Some(model), Some(cast)) = (
            entity.part::<scene::Model>(),
            entity.part::<Solid>().and_then(|solid| solid.cast()),
        ) {
            casts.entry(model.file).or_default().insert(cast);
        }
    }

    casts
}

fn pieces_of(model: &Model) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = model
        .meshes
        .par_iter()
        .map(|mesh| {
            let one_walks_through_it = model.materials[mesh.material as usize].transmission > 0.0;

            if one_walks_through_it {
                return Piece::default();
            }

            let (corners, _) = mesh.corners.as_chunks();
            let (triangles, _) = mesh.indices.as_chunks();

            Piece {
                points: corners
                    .iter()
                    .map(|corner| mesh.grid.unpacked(corner).position)
                    .collect(),
                triangles: triangles.to_vec(),
                placed: Vec::new(),
            }
        })
        .collect();

    for placing in &model.placings {
        let (matrix, at) = laid_out(placing.rows);
        let piece = &mut pieces[placing.mesh as usize];

        if !piece.triangles.is_empty() {
            piece.placed.push((matrix, at));
        }
    }

    pieces
}

impl Stage {
    pub fn open(gpu: &Gpu, path: &Path, folders: &Folders, game: Game) -> Result<Self> {
        Self::open_while(&Wanted::default(), gpu, path, folders, game)
    }

    pub(crate) fn open_while(
        wanted: &Wanted,
        gpu: &Gpu,
        path: &Path,
        folders: &Folders,
        mut game: Game,
    ) -> Result<Self> {
        let written = scene_at(path, game.registry())?;
        let library = Library::in_folder(&folders.library).while_it_is(wanted.clone());
        let roots = Roots::of(path, &folders.sources);

        for part in written.unknown_to(game.registry()) {
            tracing::warn!(
                part,
                "nothing here knows a part of the scene; it is kept as it is"
            );
        }

        let mut loader = Loader::new(gpu).map_err(|source| Error::Render { source })?;
        let mut models = BTreeMap::new();
        let mut forms = Forms::default();
        let casts = casts_of(&written);

        for (dress, asked) in dresses_of(&written) {
            let file = roots.found(&asked.file)?;
            let cooked = laurus_asset::imported(&file, &library)
                .map_err(|source| Error::Asset { source })?;

            tracing::info!(
                model = %file.display(),
                cooked = cooked.made == Made::JustNow,
                meshes = cooked.it.meshes.len(),
                placings = cooked.it.placings.len(),
                "brought in a model"
            );

            let brought = Brought {
                model: cooked.it,
                asked,
            };

            for cast in casts.get(&dress.file).into_iter().flatten() {
                if !forms.has(&dress.file, *cast) {
                    let form = Form::cast(*cast, &pieces_of(&brought.model));

                    forms.keep(dress.file.clone(), *cast, form);
                }
            }

            models.insert(dress, brought.loaded(&mut loader, &library)?);
        }

        game.world.insert_resource(forms);
        bound_as_this_person_likes(&mut game.world.resource_mut::<Bound>().0, folders);

        let mut scripts = ScriptFiles::within(roots.clone());
        let mut sounds = Sounds::within(roots);

        sounds.bring(&sounds_of(&written));
        game.bring_to_life(&written)?;
        scripts.bring_what_is_asked_for(&mut game.world);
        game.advance(Duration::ZERO);

        let mut stage = Self {
            world: loader.finish().map_err(|source| Error::Render { source })?,
            game,
            models,
            scripts,
            sounds,
            shown: Shown::default(),
        };

        stage.gather();

        Ok(stage)
    }

    pub fn advance(&mut self, passed: Duration) {
        self.scripts.bring_what_is_asked_for(&mut self.game.world);
        self.game.advance(passed);
        self.gather();
    }

    pub fn play_for(&mut self, played: Duration) {
        for _ in 0..played.as_nanos() / A_SIXTIETH.as_nanos() {
            self.advance(A_SIXTIETH);
        }
    }

    fn gather(&mut self) {
        let Self {
            game,
            models,
            shown,
            ..
        } = self;

        let world = &mut game.world;

        shown.placings.clear();
        shown.lamps.clear();

        let mut standing_models = world.query::<(Entity, &scene::Model, &Standing)>();

        for (entity, model, standing) in standing_models.iter(world) {
            if let Some(loaded) = models.get(&Dress::of(model)) {
                shown
                    .placings
                    .extend(loaded.stood(entity.index_u32(), standing));
                shown.lamps.extend(loaded.lit(model.lamps, standing));
            }
        }

        let mut standing_lamps = world.query::<(&scene::Lamp, Option<&Spot>, &Standing)>();

        shown.lamps.extend(
            standing_lamps
                .iter(world)
                .map(|(lamp, spot, standing)| lamp_of(lamp, spot, standing)),
        );

        let mut whole =
            world.query_filtered::<(Option<&scene::Sky>, Option<&scene::Fog>), With<Whole>>();

        let (sky, fog) = whole.iter(world).next().unwrap_or_default();

        shown.sky = sky.map_or_else(|| sky_of(&scene::Sky::default()), sky_of);
        shown.fog = fog.map(fog_of);
    }

    pub(crate) fn hear(&mut self, desk: Option<&mut Desk>, view: &View, really_passed: Duration) {
        let ears = Ears {
            at: view.position,
            ahead: view.toward,
            up: view.up,
        };

        self.sounds
            .hear(&mut self.game.world, desk, ears, really_passed);
    }

    pub(crate) fn watched(&self) -> Option<View> {
        let world = &self.game.world;
        let watched = world.resource::<Seat>().watches?;

        Some(view_of(
            world.get::<scene::View>(watched)?,
            world.get::<Standing>(watched)?,
        ))
    }

    pub(crate) fn scene(&self) -> Scene<'_> {
        Scene {
            placings: &self.shown.placings,
            lamps: &self.shown.lamps,
            sky: self.shown.sky,
            fog: self.shown.fog,
        }
    }

    pub fn views(&mut self) -> Vec<Named> {
        let Self { game, models, .. } = self;

        let world = &mut game.world;
        let mut authored = world.query::<(&Id, Option<&Name>, &scene::View, &Standing)>();

        let mut authored: Vec<_> = authored.iter(world).collect();

        authored.sort_by_key(|(id, _, view, _)| (view.rank, *id));

        let mut named: Vec<Named> = authored
            .into_iter()
            .map(|(id, name, view, standing)| Named {
                name: name.map_or_else(|| id.to_string(), |name| name.0.clone()),
                view: view_of(view, standing),
            })
            .collect();

        let mut standing_models = world.query::<(&Id, &scene::Model, &Standing)>();

        let mut standing_models: Vec<_> = standing_models.iter(world).collect();

        standing_models.sort_by_key(|(id, ..)| *id);
        named.extend(
            standing_models
                .into_iter()
                .filter_map(|(_, model, standing)| Some((models.get(&Dress::of(model))?, standing)))
                .flat_map(|(loaded, standing)| loaded.seen(standing)),
        );

        named
    }

    pub fn view(&mut self, name: Option<&str>) -> Result<View> {
        let mut views = self.views().into_iter();

        match name {
            None => Ok(views.next().map_or(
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

            Some(name) => views
                .find(|named| named.name == name)
                .map(|named| named.view)
                .ok_or_else(|| Error::NoSuchView {
                    name: name.to_owned(),
                }),
        }
    }
}
