use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{entity::Entity, query::With};
use glam::{DVec3, Vec3};
use laurus_asset::Wanted;
use laurus_audio::{Desk, Ears};
use laurus_color::Primaries;
use laurus_input::Controls;
use laurus_physics::Forms;
use laurus_render::{Cone, Exposure, Fog, Gpu, Lamp, Placing, Scene, Sky, View, World};
use laurus_scene::{self as scene, Id, Name, Spot, Standing, Whole};

use crate::{
    error::{Error, Result},
    game::{Bound, Game, Seat},
    governor::A_SIXTIETH,
    models::{METERED, Models, Named, light_of},
    prefabs::PrefabFiles,
    roots::Roots,
    scripts::ScriptFiles,
    sound::{Sound, Sounds},
};

const MOST_BYTES_OF_BINDINGS: u64 = 1 << 20;
const BINDINGS: &str = "bindings.toml";
const LOST_WHERE_NOTHING_IS_MADE_OUT: f32 = 3.912;
const FOUR_PI: f32 = 4.0 * std::f32::consts::PI;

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
    models: Models,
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

fn sounds_of(written: &scene::Scene) -> HashSet<String> {
    written
        .entities
        .values()
        .filter_map(scene::Written::part::<Sound>)
        .map(|sound| sound.file)
        .filter(|file| !file.is_empty())
        .collect()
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
        let roots = Roots::of(path, &folders.sources);
        let mut prefabs = PrefabFiles::within(roots.clone());

        let written = prefabs.opened(path, game.registry())?;

        for part in written.unknown_to(game.registry()) {
            tracing::warn!(
                part,
                "nothing here knows a part of the scene; it is kept as it is"
            );
        }

        let mut world = World::new(gpu).map_err(|source| Error::Render { source })?;
        let mut forms = Forms::default();
        let mut models = Models::kept_in(folders.library.clone(), roots.clone(), wanted.clone());

        models.bring_all_of(&written, &mut forms, &mut world)?;
        game.world.insert_resource(forms);
        game.world.insert_resource(prefabs);
        bound_as_this_person_likes(&mut game.world.resource_mut::<Bound>().0, folders);

        let mut scripts = ScriptFiles::within(roots.clone());
        let mut sounds = Sounds::within(roots);

        sounds.bring(&sounds_of(&written));
        game.bring_to_life(&written)?;
        scripts.bring_what_is_asked_for(&mut game.world);
        game.advance(Duration::ZERO);

        let mut stage = Self {
            world,
            game,
            models,
            scripts,
            sounds,
            shown: Shown::default(),
        };

        stage.gather(Duration::ZERO);

        Ok(stage)
    }

    pub fn advance(&mut self, passed: Duration) {
        self.scripts.bring_what_is_asked_for(&mut self.game.world);
        self.game.advance(passed);
        self.gather(passed);
    }

    pub fn play_for(&mut self, played: Duration) {
        for _ in 0..played.as_nanos() / A_SIXTIETH.as_nanos() {
            self.advance(A_SIXTIETH);
            self.wait_for_what_is_coming();
        }
    }

    pub fn wait_for_what_is_coming(&mut self) {
        self.models
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);
        self.gather(Duration::ZERO);
    }

    fn gather(&mut self, passed: Duration) {
        self.models
            .follow(&mut self.game.world, &mut self.world, passed);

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
            if let Some(held) = models.worn_by(model) {
                shown
                    .placings
                    .extend(held.stood(entity.index_u32(), standing));
                shown.lamps.extend(held.lit(model.lamps, standing));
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
                .filter_map(|(_, model, standing)| Some((models.worn_by(model)?, standing)))
                .flat_map(|(held, standing)| held.seen(standing)),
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
