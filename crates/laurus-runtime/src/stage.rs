mod ahead;
mod aside;
mod beheld;
mod consoled;
mod edits;
mod eyes;
mod halted;
mod holding;
mod listening;
mod looked_back;
mod looks;
mod panels;
mod recordings;
mod scrubbed;
mod settings;
mod talkover;
mod touch;
mod tried;

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    env, iter, mem,
    path::{self, Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
    time::Duration,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::Children,
    query::{Or, With, Without},
    world::{Mut, World as Everything},
};
use glam::{Affine3A, DVec2, DVec3, Vec2, Vec3};
use laurus_asset::{COOKED, Ground, Heights, Rig, Wanted, files};
use laurus_audio::{Desk, Ears, ScoreId};
use laurus_core::{Reading, span};
use laurus_interface::{Interface, Rect};
use laurus_physics::{Basin, Forms, Opening, Shard, Tracks, Trodden, bytes_of_solids};
use laurus_platform::{PointerPicture, Scale, ScreenNamed, Size};
use laurus_render::{
    Area, Brand, Clouds, Cone, Crowd, Decal, Effort, Emitter, Exposure, Flat, Fog, Footage, Form,
    Found, Gpu, Grading, Holdings, Lamp, Lens, Likeness, LikenessId, Lit, Moon, Murk, Outlined,
    Outlines, Overlay, Patch, Pattern, PicturedSky, Placing, Placings, Reveal, Scene,
    Shot as Pictured, Shutter, Sky, Stars, Streaming, Studio, Track, Trod, View, Weather, Wind,
    World,
};
use laurus_scene::{
    self as scene, Clock, EvenAtRest, Id, Known, Lighting, Name, Registry, Spot, Standing, Tide,
    Unfolded, Value, Whole,
};
use laurus_script::{Halt, Said, Scripts, Telling, Told, bytes_scripts_keep, script_shows};

#[cfg(test)]
pub(crate) use self::looks::looking_at;
use self::{
    aside::Asides, beheld::Beholding, consoled::Consoled, eyes::EyesOfPanels,
    recordings::Recordings, scrubbed::Scrubbed, talkover::Talked,
};
pub use self::{
    aside::{EffectPictured, SeenAlone, an_effect_pictured},
    edits::Changed,
    looked_back::WhyNoRun,
    panels::{InPixels, PanelThere},
    recordings::Recording,
    scrubbed::{Led, Moment},
    settings::Preview,
    touch::{Felt, Touch},
    tried::Given,
};
pub(crate) use self::{
    edits::{HeldByHand, Owed, what_is_held_stays_in_hand},
    listening::hears_what_plays,
    looks::Looks,
    talkover::TalkShown,
};
use crate::{
    ahead::Ahead,
    along::Along,
    attending::Attending,
    beheld::{Audibly, Beheld, Corner},
    behind::{Trailing, ViewsBehind},
    beside::{Beside, Onlooker, angle_of_a_pixel},
    bindings::{BindingFiles, bound_as_this_person_likes},
    cables::{Cable, Cables},
    carried::Bearing,
    choices::AsSet,
    console::{Lines, OPENS_THE_CONSOLE},
    costs::InTheRenderer,
    counted::{HeldBesides, bytes_of_the_parts},
    course::{Kept, Wish, Wished},
    crashes,
    cutscenes::{Filmed, SaidIn, Shot, blended, filmed, lines_said},
    day::{SkySetByLanes, led_sky},
    decals::{PicturesOfDecals, decals_into, reach_of_a_decal},
    depths::Depths,
    error::{Error, Result},
    films::{Films, Shows, Video},
    finer::FinerLevels,
    game::{Asked, Bound, Game, Goes, Revealed, Seat},
    hidden::{OutOfSight, is_in_sight},
    interface::{Pointing, Screen},
    jolts::as_it_is_shaken,
    lamps::{PatternsOfLamps, Thrown},
    late::{Judge, Late, LateFrames},
    lenses::{kept_in_focus, lens_of, shutter_of},
    meanings::{as_meant, colours_by_meaning},
    models::{
        Dressing, Guise, METERED, Models, Named, Needed, light_through,
        made::{ClipsOfAModel, HeldOver},
    },
    mods::{ModsOfAGame, ModsPlayed, OthersThan, is_made_over_a_game},
    motion::{HeldAt, HeldClip, Posture, Rigs, a_posture_is_lacking},
    music::{self, Layer, Music},
    navigation::{Footing, Grounds, a_still_world_is_surveyed},
    outline::{self, Outlining},
    overseer::Pointed,
    pace::A_SIXTIETH,
    packs::PACKS,
    pads::Pads,
    panning::{RoomToPan, as_it_pans_on_the_screen, room_to_pan},
    parallax::{Layers, layers_go_by},
    particles::{
        EffectFiles, PicturesOfParticles, emitters_into, reach_of_particles, the_tried_go_on,
    },
    person::who_is_played_takes_the_seat,
    placed::{LaidFlat, Placed},
    prefabs::PrefabFiles,
    preferences::{Preferences, Volumes},
    project::{Opened, has_making_aids, is_being_made},
    project_tables::ProjectTables,
    reading::reads_the_game,
    record::Record,
    regions::{
        Following, LooksFrom, Most, Regions, Room, from_where_one_looks, where_it_truly_is,
        with_the_regions,
    },
    rerun::Happening,
    rivers::Rivers,
    roots::Roots,
    saves::{self, PlayedBefore, Saved, Saves, Went, picture_named, time_played},
    scripts::ScriptFiles,
    settings::read_as_asked,
    shapes::Shapes,
    shared_values::{SharedValueFiles, SharedValues},
    sighting,
    sketches::{MAKING, SHOWS_SKETCHES, Sketched},
    skies::PictureOfTheSky,
    sound::{Sound, Sounds, ears::ears_of, groups::SoundGroups},
    speech::{SpokenIn, Tells, WordFiles},
    sprites::{Looker, Seen, Sprites, TagsOfFiles},
    stories::{self, Story, StoryDrafts, StoryFiles},
    strewn::Strewing,
    subtitles::{Captions, Speaking, WaitNoted},
    tables::{GradingTables, grading_of},
    terrains::{Sight, Terrains},
    upscaling,
    verbs::PointerHeldBy,
    voices::{VoicedIn, VoicesOfTheGame},
    waiting::Tidings,
    watch::{Eye, Watcher},
    water::Waters,
    weather::{
        Blown, falls_of,
        lightning::{Stormed, flash_at},
    },
};

pub(crate) const LOST_WHERE_NOTHING_IS_MADE_OUT: f32 = 3.912;
const MOST_TURNS_UNTIL_ALL_IS_HERE: usize = 1000;
const ANGLE_OF_A_PIXEL_UNTIL_SEEN: f32 = 0.8 / 1080.0;
pub const SAVED: &str = "saved";
pub const NOT_SAVED: &str = "not saved";
pub const NOT_LOADED: &str = "not loaded";
const FOUR_PI: f32 = 4.0 * std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub standing: Standing,
    pub within: [Vec3; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    pub sources: PathBuf,
    pub library: PathBuf,
    pub settings: PathBuf,
    pub saves: PathBuf,
    pub upscalers: PathBuf,
    pub packs: PathBuf,
}

fn folder_said_by(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn under_home(within: &str) -> Option<PathBuf> {
    folder_said_by("HOME").map(|home| home.join(within))
}

pub fn data_home_of_this_person() -> Result<PathBuf> {
    folder_said_by("XDG_DATA_HOME")
        .or_else(|| under_home(".local/share"))
        .ok_or(Error::NoDataFolder)
}

impl Folders {
    pub fn of_this_person() -> Result<Self> {
        let data = data_home_of_this_person()?.join("laurus");
        let settings = folder_said_by("XDG_CONFIG_HOME")
            .or_else(|| under_home(".config"))
            .ok_or(Error::NoDataFolder)?
            .join("laurus");

        Ok(Self {
            sources: data.join("sources"),
            library: data.join("library"),
            saves: data.join("saves"),
            packs: data.join(PACKS),
            settings,
            upscalers: data,
        })
    }

    pub fn mods_of(&self, game: &str) -> PathBuf {
        self.saves.with_file_name("mods").join(game)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenedTo {
    Play,
    Edit,
}

pub struct Stage {
    pub(crate) world: World,
    pub game: Game,
    edited: Option<Edited>,
    roots: Roots,
    preferences: Preferences,
    screens_there: Vec<ScreenNamed>,
    preview: Option<Preview>,
    pub(crate) upscaling: upscaling::Upscaling,
    bindings_at: Option<PathBuf>,
    binding_files: BindingFiles,
    pads: Pads,
    falls_silent: bool,
    waits_for_regions: bool,
    models: Models,
    terrains: Terrains,
    strewing: Strewing,
    along: Along,
    cables: Cables,
    waters: Waters,
    rivers: Rivers,
    films: Films,
    music: music::Playing,
    finer: FinerLevels,
    sprites: Sprites,
    shapes: Shapes,
    of_particles: PicturesOfParticles,
    of_effects: EffectFiles,
    story_drafts: StoryDrafts,
    of_decals: PicturesOfDecals,
    of_the_sky: PictureOfTheSky,
    tables: GradingTables,
    of_lamps: PatternsOfLamps,
    angle_of_a_pixel: f32,
    looked_at: Option<DVec3>,
    scripts: ScriptFiles,
    shared_values: SharedValueFiles,
    words: WordFiles,
    spoken: SpokenIn,
    voiced: VoicedIn,
    voices: VoicesOfTheGame,
    pub(crate) sounds: Sounds,
    captions: Captions,
    shown: Shown,
    pointed_out: PointedOut,
    screen: Screen,
    grounds: Grounds,
    sketched: Sketched,
    beheld: Corner,
    audibly: Audibly,
    beholding: Beholding,
    is_being_made: bool,
    consoled: Consoled,
    talked: Talked,
    settings: PathBuf,
    folders: Folders,
    played: Played,
    saves: Saves,
    not_saved: Option<Error>,
    pictured: Option<LikenessId>,
    project: Option<Opened>,
    lit_by: Option<Lighting>,
    watcher: Watcher,
    eye: Eye,
    onlookers: Vec<Onlooker>,
    beside: Vec<Beside>,
    eyes_of_panels: EyesOfPanels,
    asides: Asides,
    written_again: Receiver<String>,
    halts: Vec<Halt>,
    attending: Option<Attending>,
    hold: holding::Hold,
    looked_back: looked_back::LookedBack,
}

#[derive(Clone)]
struct Played {
    path: PathBuf,
    began: Arc<Unfolded>,
    kept_before: Kept,
    played_before: PlayedBefore,
}

struct Edited {
    written: scene::Scene,
    set_aside: Option<Game>,
    path: PathBuf,
    written_again: BTreeSet<String>,
    scrubbed: Scrubbed,
    recordings: Recordings,
    owed: Owed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointedOut {
    pub of: Vec<(Id, [u8; 4])>,
    pub wide: f32,
}

#[derive(Default)]
struct Shown {
    outlined: Vec<Outlined>,
    outlining: Outlining,
    placed: Placed,
    lamps: Vec<Lamp>,
    sky: Sky,
    fog: Option<Fog>,
    clouds: Option<Clouds>,
    weather: Option<Weather>,
    murks: Vec<Murk>,
    patches: Vec<Patch>,
    decals: Vec<Decal>,
    emitters: Vec<Emitter>,
    depths: Depths,
    crowds: Vec<Crowd>,
    trod: Vec<Trod>,
    tracks: Option<Arc<[Track]>>,
    tracks_as: u64,
    wind: Option<Wind>,
    grain: f32,
    since: f64,
}

fn toward(height: f32, bearing: f32) -> Vec3 {
    let (up, flat) = height.to_radians().sin_cos();
    let (east, north) = bearing.to_radians().sin_cos();

    Vec3::new(east * flat, up, -north * flat)
}

fn sky_of(sky: &scene::Sky, picture: Option<PicturedSky>, day: Option<&scene::Day>) -> Sky {
    let is_without_a_sun = picture.is_some() && sky.sun_that_shines() != scene::Shines::OfTheScene;

    Sky {
        toward_the_sun: toward(sky.sun_height, sky.sun_bearing),
        lux_above_the_air: if is_without_a_sun { 0.0 } else { sky.lux },
        kelvin: sky.kelvin,
        angle_across_the_sun: sky.sun_across.to_radians(),
        haze: sky.haze,
        ground_reflectance: sky.ground,
        above_the_sea: sky.above_the_sea,
        moon: sky.moon_height.map(|height| Moon {
            toward: toward(height, sky.moon_bearing),
            angle_across: sky.moon_across.to_radians(),
        }),
        stars: (sky.stars > 0.0).then(|| Stars {
            brightness: sky.stars,
            turned: sky.stars_turned(day),
        }),
        picture,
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

pub(crate) fn fog_as_led(
    world: &Everything,
    (entity, fog): (Entity, &scene::Fog),
    weather: Option<&scene::Weather>,
) -> Fog {
    fog_of(&as_meant(world, entity, fog).led_by(weather))
}

const fn clouds_of(clouds: &scene::Clouds) -> Clouds {
    Clouds {
        covers: clouds.covers,
        base: clouds.level,
        thick: clouds.thick,
        lost_a_metre: LOST_WHERE_NOTHING_IS_MADE_OUT / clouds.visibility,
        across: clouds.across,
        number: clouds.pattern,
    }
}

fn murk_of(murk: &scene::Murk, standing: &Standing) -> Murk {
    let scale = standing.scale();
    let size = DVec3::from(murk.size).as_vec3();

    Murk {
        form: if murk.is_a_ball() {
            Form::Ball
        } else {
            Form::Box
        },
        at: standing.at,
        turned: standing.turned * scale.recip(),
        half: size * scale * 0.5,
        lost_a_metre: LOST_WHERE_NOTHING_IS_MADE_OUT / murk.visibility,
        reflects: Vec3::from(murk.colour),
        forward: murk.forward,
        thins_over: murk.thins_over * scale,
    }
}

fn patch_of(patch: &scene::Patch, standing: &Standing) -> Patch {
    let scale = standing.scale();

    Patch {
        at: standing.at,
        turned: standing.turned * scale.recip(),
        half: Vec3::from(patch.half) * scale,
        fades: patch.fades * scale,
        wet: patch.wet,
        pools: patch.pools,
        lies: patch.lies,
    }
}

fn tracks_of(tracks: &Tracks) -> Option<Arc<[Track]>> {
    (tracks.all().len() > 0).then(|| {
        tracks
            .all()
            .map(|track| Track {
                from: track.from,
                to: track.to,
                radius: track.radius as f32,
                pressed: track.pressed,
            })
            .collect()
    })
}

fn trod_of(trod: laurus_physics::Trod) -> Trod {
    let laurus_physics::Trod {
        from,
        to,
        radius,
        risen,
    } = trod;

    Trod {
        from,
        to,
        radius: radius as f32,
        risen: risen.map(|share| share as f32),
    }
}

fn wind_of(wind: &scene::Wind, blown_before: DVec2, passed: f64, seconds: f64) -> Wind {
    let toward = Vec2::from(wind.blows());

    Wind {
        toward,
        metres_a_second: wind.speed,
        blown: blown_before + toward.as_dvec2() * f64::from(wind.speed) * passed,
        seconds,
    }
}

pub(crate) fn lamps_into(
    world: &mut Everything,
    of_lamps: &PatternsOfLamps,
    lamps: &mut Vec<Lamp>,
) {
    let mut standing = world
        .query_filtered::<(Entity, &scene::Lamp, Option<&Spot>, &Standing), Without<OutOfSight>>();

    lamps.extend(
        standing
            .iter(world)
            .filter_map(|(entity, lamp, spot, standing)| {
                let thrown = of_lamps.thrown_by(entity, lamp, spot)?;

                let lamp = as_meant(world, entity, lamp);

                Some(lamp_of(&lamp, spot, standing, thrown))
            }),
    );
}

pub(crate) fn murks_into(world: &mut Everything, murks: &mut Vec<Murk>) {
    let mut standing =
        world.query_filtered::<(Entity, &scene::Murk, &Standing), Without<OutOfSight>>();

    murks.extend(
        standing
            .iter(world)
            .map(|(entity, murk, standing)| murk_of(&as_meant(world, entity, murk), standing)),
    );
}

pub(crate) fn patches_into(world: &mut Everything, patches: &mut Vec<Patch>) {
    let mut standing = world.query_filtered::<(&scene::Patch, &Standing), Without<OutOfSight>>();

    patches.extend(
        standing
            .iter(world)
            .map(|(patch, standing)| patch_of(patch, standing)),
    );
}

fn lamp_of(
    lamp: &scene::Lamp,
    spot: Option<&Spot>,
    standing: &Standing,
    Thrown { picture, profile }: Thrown,
) -> Lamp {
    let times_its_mean = profile.map_or(1.0, |spread| spread.times_its_mean_at_the_most);
    let throws = picture.is_some() || profile.is_some();

    Lamp {
        at: standing.at,
        toward: standing.toward(Vec3::NEG_Z),
        candela: light_through(lamp.kelvin, lamp.tint) * (lamp.lumens / FOUR_PI * times_its_mean),
        radius: lamp.radius,
        cone: spot.map(|spot| Cone {
            inner: spot.inner.min(spot.outer).to_radians(),
            outer: spot.outer.to_radians(),
        }),
        pattern: throws.then(|| Pattern {
            right: standing.toward(Vec3::X),
            picture,
            profile: profile.map(|spread| spread.over),
        }),
    }
}

pub(crate) fn flat_of(world: &Everything) -> Option<scene::Flat> {
    let mut whole = world.try_query_filtered::<&scene::Flat, With<Whole>>()?;

    whole.iter(world).next().cloned()
}

fn flattened(view: View, flat: Option<&scene::Flat>) -> View {
    match flat {
        Some(flat) => View {
            toward: Vec3::NEG_Z,
            up: Vec3::Y,
            flat: view.flat.or(Some(Flat { high: flat.high })),
            ..view
        },
        None => View { flat: None, ..view },
    }
}

pub(crate) fn as_the_world_sees(world: &Everything, view: View) -> View {
    flattened(view, flat_of(world).as_ref())
}

fn seen_flat(view: &View, size: Size) -> Option<Seen> {
    let flat = view.flat.filter(|_| view.toward == Vec3::NEG_Z)?;
    let high = f64::from(flat.high);
    let aspect = f64::from(size.width.max(1)) / f64::from(size.height.max(1));

    Some(Seen {
        middle: view.position.truncate(),
        half: DVec2::new(high * aspect, high) * 0.5,
    })
}

const WIDEST_FIELD: f32 = 170.0_f32.to_radians();

pub(crate) fn view_of(view: &scene::View, standing: &Standing) -> View {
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
        flat: view.high.map(|high| Flat { high }),
        grade: grading_of(view),
        lens: lens_of(view),
        shutter: shutter_of(view),
    }
}

fn slot_worn_by(models: &Models, world: &Everything, entity: Entity, part: u32) -> Option<String> {
    let held = world.get_entity(entity).ok()?;
    let model = as_meant(world, entity, held.get::<scene::Model>()?);

    models.slot_of(&model, Guise::worn_on(held), part)
}

pub fn watched(world: &Everything) -> Option<View> {
    let to = sighting::eyes_of(world)
        .and_then(|eyes| seen_through(world, eyes))
        .or_else(|| seen_through(world, world.resource::<Seat>().watches?))?;

    Some(match sighting::going_over(world) {
        Some((from, share)) => blended(from, to, share),
        None => to,
    })
}

fn seen_through(world: &Everything, watched: Entity) -> Option<View> {
    let flat = flat_of(world);
    let behind = world
        .get_resource::<Trailing>()
        .and_then(|trailing| trailing.stands_for(watched));
    let (stands, wider) = match behind {
        Some(behind) => (behind, 0.0),
        None => match world.get_resource::<Bearing>() {
            Some(bearing) if let Some(carried) = bearing.stands_for(watched) => carried,
            _ => (*world.get::<Standing>(watched)?, 0.0),
        },
    };

    let view = view_of(world.get::<scene::View>(watched)?, &stands);

    let seen = flattened(
        View {
            vertical_field: (view.vertical_field + wider.to_radians()).min(WIDEST_FIELD),
            ..kept_in_focus(world, watched, view)
        },
        flat.as_ref(),
    );

    Some(as_it_pans_on_the_screen(world, watched, seen))
}

fn made_as_its_project_says(game: &mut Game, project: &Opened) {
    if let Err(error) = project.makes_its_own(game) {
        tracing::error!(
            error = &error as &dyn std::error::Error,
            "what the project binds is left out"
        );
    }
}

fn lends_its_making_aids(game: &mut Game, project: Option<&Opened>, is_being_made: bool) {
    let shows = is_being_made && game.are_sketches_shown();
    let shows_solids = is_being_made && game.are_solids_shown();
    let shows_sounds = is_being_made && game.are_sounds_shown();

    game.shows_sketches(shows);
    game.shows_solids(shows_solids);
    game.shows_sounds(shows_sounds);
    game.world
        .resource_mut::<Beheld>()
        .is_of_a_game_being_made(is_being_made);
    game.world
        .resource_mut::<Lines>()
        .are_also_of_who_joined(has_making_aids(project));

    if is_being_made {
        game.world.resource_mut::<Bound>().0.enter(MAKING);
    }
}

fn absolutely(path: &Path) -> String {
    path::absolute(path)
        .unwrap_or_else(|_| path.to_owned())
        .to_string_lossy()
        .into_owned()
}

fn where_one_looks_at_first(world: &mut Everything) -> Option<DVec3> {
    who_is_played_takes_the_seat(world);

    from_where_one_looks(world).or_else(|| where_the_first_view_is(world))
}

fn where_the_first_view_is(world: &mut Everything) -> Option<DVec3> {
    let mut views = world.query_filtered::<(&scene::View, &Id, Entity), EvenAtRest>();

    views
        .iter(world)
        .min_by_key(|(view, id, _)| (view.rank, *id))
        .map(|(.., eyes)| eyes)
        .map(|eyes| where_it_truly_is(world, eyes))
}

pub(crate) enum Begins {
    AtOnce(Option<Box<Saved>>),
    OnceGoneOverTo,
}

pub(crate) fn begun_or_come_back(
    game: &mut Game,
    began: &Unfolded,
    files: PrefabFiles,
    saved: Option<Saved>,
) -> Result<()> {
    lends_its_mods(game, &files);

    let Some(saved) = saved else {
        is_filled(game, began, files)?;
        comes_to_life(game);

        return Ok(());
    };

    game.world.insert_resource(files.played());
    game.world.remove_resource::<music::Carried>();

    let (saved, heard) = saved.with_the_names_of_now(began, &files, game.registry());
    let scene = saved
        .changes
        .clone()
        .made_to(began.scene.clone())
        .map_err(|source| Error::Spawning { source })?;

    let regions = Regions::of(began.regions.clone(), saved.regions.clone(), files)
        .having_heard(heard)
        .asked_before(saved.asked_of_regions())
        .watching_again(saved.watched());

    game.fill(&scene)?;
    looks_around(game, regions, saved.looked_from());
    comes_to_life(game);
    saved.comes_back_to(&mut game.world);

    Ok(())
}

fn lends_its_mods(game: &mut Game, files: &PrefabFiles) {
    if let Some(mods) = files.mods() {
        game.world.insert_resource(mods);
    }
}

pub(crate) fn with_all_below<'a>(
    world: &Everything,
    ids: impl IntoIterator<Item = &'a Id>,
) -> BTreeSet<Entity> {
    let known = world.resource::<Known>();
    let mut left: Vec<Entity> = ids.into_iter().filter_map(|id| known.entity(id)).collect();
    let mut things = BTreeSet::new();

    while let Some(entity) = left.pop() {
        if things.insert(entity) {
            left.extend(world.get::<Children>(entity).into_iter().flatten());
        }
    }

    things
}

pub(crate) fn is_filled(game: &mut Game, began: &Unfolded, files: PrefabFiles) -> Result<()> {
    lends_its_mods(game, &files);
    game.world.insert_resource(files.played());
    game.fill(&began.scene)?;
    looks_around(
        game,
        Regions::of(began.regions.clone(), BTreeMap::new(), files),
        None,
    );

    Ok(())
}

pub(crate) fn comes_to_life(game: &mut Game) {
    music::what_is_carried_goes_on(&mut game.world);
    game.comes_to_life();
}

fn looks_around(game: &mut Game, mut regions: Regions, from: Option<DVec3>) {
    let world = &mut game.world;
    let first = where_one_looks_at_first(world);

    world.insert_resource(
        from.or(first)
            .map_or(LooksFrom::WhoIsWatched, LooksFrom::WhoIsWatchedOr),
    );
    regions.bring_in_at_once(world);
    world.insert_resource(regions);
}

fn sounds_of(written: &scene::Scene) -> HashSet<String> {
    written
        .entities
        .values()
        .flat_map(|entity| {
            let of_the_sound = entity.part::<Sound>().map(|sound| sound.files());
            let of_music = [
                entity.part::<Music>().map(|music| music.stinger),
                entity.part::<Layer>().map(|layer| layer.file),
            ];

            of_the_sound
                .unwrap_or_default()
                .each()
                .map(str::to_owned)
                .chain(of_music.into_iter().flatten())
                .collect::<Vec<_>>()
        })
        .filter(|file| !file.is_empty())
        .collect()
}

fn reach_of_a_basin(basin: &Basin) -> [Vec3; 2] {
    let half = DVec3::from(basin.size).as_vec3() * 0.5;

    [-half, half]
}

fn reach_of_an_opening(opening: &Opening) -> [Vec3; 2] {
    let half = Vec3::new(opening.wide, opening.high, 0.0) * 0.5;

    [-half, half]
}

impl Shown {
    fn wholly_seen_by<'a>(
        &'a self,
        view: &View,
        (size, lit): (Size, Lit),
        (waters, world): (&'a Waters, &Everything),
    ) -> Pictured<'a> {
        Pictured {
            scene: self.scene_seen_from(view.position, waters, world),
            view: *view,
            effort: Effort {
                lit,
                ..Effort::REFERENCE
            },
            size,
            since_the_last: Duration::MAX,
            reveals: None,
        }
    }

    fn scene_seen_from<'a>(
        &'a self,
        eye: DVec3,
        waters: &'a Waters,
        world: &Everything,
    ) -> Scene<'a> {
        Scene {
            placings: self.placed.placings(),
            lamps: &self.lamps,
            sky: self.sky,
            fog: self.depths.murk_seen_from(world, eye).or(self.fog),
            murks: &self.murks,
            patches: &self.patches,
            emitters: &self.emitters,
            decals: &self.decals,
            clouds: self.clouds,
            weather: self.weather,
            crowds: &self.crowds,
            trod: &self.trod,
            tracks: self.tracks.as_ref(),
            wind: self.wind,
            grain: self.grain,
            stirring: waters.stirring_near(eye),
        }
    }
}

impl Stage {
    pub fn open(gpu: &Gpu, path: &Path, folders: &Folders, game: Game) -> Result<Self> {
        Self::open_while(
            &Wanted::default(),
            &Tidings::default(),
            gpu,
            path,
            folders,
            (game, Begins::AtOnce(None)),
            OpenedTo::Play,
        )
    }

    pub fn open_to_edit(gpu: &Gpu, path: &Path, folders: &Folders, game: Game) -> Result<Self> {
        Self::open_while(
            &Wanted::default(),
            &Tidings::default(),
            gpu,
            path,
            folders,
            (game, Begins::AtOnce(None)),
            OpenedTo::Edit,
        )
    }

    pub(crate) fn open_while(
        wanted: &Wanted,
        tidings: &Tidings,
        gpu: &Gpu,
        path: &Path,
        folders: &Folders,
        (mut game, begins): (Game, Begins),
        opened_to: OpenedTo,
    ) -> Result<Self> {
        let project = Opened::around(path);
        let roots = Roots::of(path, project.as_ref(), &folders.sources);
        let preferences = Preferences::of_this_person(&folders.settings);
        let watcher = Watcher::within(roots.clone());
        let (eye, written_again) = watcher.eye();

        let shared_values = SharedValueFiles::within(roots.clone(), &watcher);

        let story_drafts = StoryDrafts::default();

        shared_values.lends_them_to(&mut game.world);
        game.world
            .insert_resource(StoryFiles::within(roots.clone(), &watcher).drafted_by(&story_drafts));
        game.world
            .insert_resource(ProjectTables::within(roots.clone(), &watcher));
        game.world
            .insert_resource(TagsOfFiles::within(roots.clone(), &watcher));

        let words = WordFiles::within(
            roots.clone(),
            project.as_ref(),
            &watcher,
            match opened_to {
                OpenedTo::Play => Tells::WhatIsWrong,
                OpenedTo::Edit => Tells::WhatIsMissingToo,
            },
        );
        let spoken = *game.world.get_resource_or_init::<SpokenIn>();
        let played_by = (opened_to == OpenedTo::Play).then_some(&preferences);

        let speech = words.speech().speaking(words.asked_for(spoken, played_by));
        let voiced = *game.world.get_resource_or_init::<VoicedIn>();
        let heard_in = words.voices_asked_for(spoken, voiced, played_by);
        let voices = VoicesOfTheGame::looked_for_in(roots.project(), words.made_in());

        game.world.insert_resource(speech.clone());
        game.world.insert_resource(heard_in);
        game.world.insert_resource(voices.clone());

        tidings.tell_of_the_panel(
            gpu,
            project.as_ref(),
            &roots,
            game.registry(),
            (speech, read_as_asked(|setting| preferences.value(setting))),
        );

        let binding_files = BindingFiles::new(&watcher, &folders.settings, project.as_ref());
        let mut prefabs = PrefabFiles::within(roots.clone()).watched_by(eye.clone());

        let mut leaving_regions = prefabs.clone().leaving_regions_folded();

        eye.on(&absolutely(path));

        let began = match opened_to {
            OpenedTo::Play => leaving_regions.opened_with_regions(path, game.registry())?,
            OpenedTo::Edit => prefabs.opened_with_regions(path, game.registry())?,
        };
        let began = Arc::new(began);
        let written = began.scene.clone();
        let needed = match opened_to {
            OpenedTo::Play => Needed::by(&written),
            OpenedTo::Edit => Needed::none(),
        };

        tidings.progress.has_read_the_scene(needed.how_many());

        for part in written.unknown_to(game.registry()) {
            tracing::warn!(
                part,
                "nothing here knows a part of the scene; it is kept as it is"
            );
        }

        let mut world = World::new(gpu).map_err(|source| Error::Render { source })?;
        let mut forms = Forms::default();
        let library = files::pack_around(path)
            .filter(|_| !is_made_over_a_game(path))
            .map_or_else(|| folders.library.clone(), |pack| pack.join(COOKED));
        let mut models = Models::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone());
        let mut terrains =
            Terrains::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone());
        let strewing = Strewing::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone());
        let along = Along::kept_in(
            (folders.library.clone(), library.clone()),
            roots.clone(),
            &watcher,
            wanted.clone(),
        );
        let sprites = Sprites::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone());
        let of_effects = EffectFiles::of(roots.clone(), &watcher);
        let of_particles =
            PicturesOfParticles::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone());
        let of_decals =
            PicturesOfDecals::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone());
        let of_the_sky =
            PictureOfTheSky::kept_in(library.clone(), roots.clone(), &watcher, wanted.clone());
        let tables = GradingTables::kept_in(roots.clone(), &watcher);
        let of_lamps = PatternsOfLamps::kept_in(library, roots.clone(), &watcher, wanted.clone());

        if opened_to == OpenedTo::Play {
            models.bring_all(needed, &mut forms, &mut world, tidings)?;
            terrains.bring_forms_of(&written, &mut forms)?;
        }

        tidings.progress.steps_on();

        game.world.insert_resource(forms);
        game.world.insert_resource(prefabs);
        game.world.insert_resource(preferences.volumes());
        game.world.insert_resource(AsSet::preferred(&preferences));

        let is_being_made = is_being_made(path, project.as_ref());

        if let Some(project) = &project {
            made_as_its_project_says(&mut game, project);
        }

        lends_its_making_aids(&mut game, project.as_ref(), is_being_made);

        let bindings_at = bound_as_this_person_likes(
            &mut game.world.resource_mut::<Bound>().0,
            &folders.settings,
            project.as_ref(),
        );

        let saves = Saves::of_the_game_of(path, project.as_ref(), &folders.saves);

        let begins_at_once = matches!(begins, Begins::AtOnce(_));
        let come_back_to = match &begins {
            Begins::AtOnce(saved) => saved.as_deref(),
            Begins::OnceGoneOverTo => None,
        };

        if begins_at_once {
            crashes::notes_the_scene(path, project.as_ref());
        }

        let played_before = come_back_to.map_or_else(
            || {
                game.world
                    .get_resource::<PlayedBefore>()
                    .copied()
                    .unwrap_or_default()
            },
            Saved::played_before,
        );
        let played = Played {
            path: path.to_owned(),
            played_before,
            began: Arc::clone(&began),
            kept_before: come_back_to
                .map_or_else(|| game.world.resource::<Kept>().clone(), Saved::kept_before),
        };

        game.world.insert_resource(saves.clone());

        let screen = Screen::new(gpu, roots.clone(), &watcher).showing_the_saves_in(saves.folder());
        let mut scripts = ScriptFiles::within(roots.clone(), &watcher);
        let mut sounds = Sounds::within(roots.clone(), &watcher).kept_in(folders.library.clone());

        let edited = match opened_to {
            OpenedTo::Play => {
                sounds.is_heard_in(heard_in);
                sounds.bring(&sounds_of(&written));

                match begins {
                    Begins::AtOnce(saved) => {
                        begun_or_come_back(
                            &mut game,
                            &began,
                            leaving_regions,
                            saved.map(|saved| *saved),
                        )?;
                        scripts.bring_what_is_asked_for(&mut game.world);
                        game.advance(Duration::ZERO);
                    }

                    Begins::OnceGoneOverTo => {
                        is_filled(&mut game, &began, leaving_regions)?;
                        scripts.bring_what_is_asked_for(&mut game.world);
                        game.stands_before_it_lives();
                    }
                }

                None
            }

            OpenedTo::Edit => {
                game.fill(&written)?;
                game.stand();

                Some(Edited {
                    written,
                    set_aside: None,
                    path: path.to_owned(),
                    owed: Owed::default(),
                    written_again: BTreeSet::new(),
                    scrubbed: Scrubbed::default(),
                    recordings: Recordings::within(
                        folders.library.clone(),
                        roots.clone(),
                        &watcher,
                    ),
                })
            }
        };

        tidings.progress.steps_on();

        let films = Films::within(roots.clone(), gpu).watched_by(&watcher);
        let captions = Captions::within(roots.clone(), &watcher);
        let sketched = Sketched::new(gpu, Screen::new(gpu, roots.clone(), &watcher));
        let beheld = Corner::new(gpu, Screen::new(gpu, roots.clone(), &watcher));
        let audibly = Audibly::new(gpu, Screen::new(gpu, roots.clone(), &watcher));

        let mut stage = Self {
            world,
            game,
            edited,
            roots,
            upscaling: upscaling::Upscaling::within(folders, &preferences, gpu.takes(Brand::Dlss)),
            preferences,
            screens_there: Vec::new(),
            preview: None,
            bindings_at,
            binding_files,
            pads: Pads::of_this_person(&folders.settings),
            falls_silent: false,
            waits_for_regions: true,
            models,
            terrains,
            strewing,
            along,
            cables: Cables::default(),
            waters: Waters::default(),
            rivers: Rivers::default(),
            films,
            music: music::Playing::default(),
            finer: FinerLevels::default(),
            sprites,
            shapes: Shapes::default(),
            of_particles,
            of_effects,
            story_drafts,
            of_decals,
            of_the_sky,
            tables,
            of_lamps,
            angle_of_a_pixel: ANGLE_OF_A_PIXEL_UNTIL_SEEN,
            looked_at: None,
            scripts,
            shared_values,
            words,
            spoken,
            voiced,
            voices,
            sounds,
            captions,
            shown: Shown::default(),
            pointed_out: PointedOut::default(),
            screen,
            grounds: Grounds::new(gpu),
            sketched,
            beheld,
            beholding: Beholding::default(),
            audibly,
            is_being_made,
            consoled: Consoled::default(),
            talked: Talked::default(),
            settings: folders.settings.clone(),
            folders: folders.clone(),
            played,
            saves,
            not_saved: None,
            pictured: None,
            project,
            lit_by: None,
            watcher,
            eye,
            onlookers: Vec::new(),
            asides: Asides::kept_in(folders.library.clone()),
            beside: Vec::new(),
            eyes_of_panels: EyesOfPanels::default(),
            written_again,
            halts: Vec::new(),
            attending: None,
            hold: holding::Hold::default(),
            looked_back: looked_back::LookedBack::default(),
        };

        if opened_to == OpenedTo::Play {
            tidings.waits_for_room_in(&stage.world)?;
            stage.brings_what_an_opening_waits_for();
        }

        if begins_at_once {
            stage.gather(Duration::ZERO);
        }

        tidings.progress.steps_on();

        Ok(stage)
    }

    fn leaves_the_pointer_free(&self) -> bool {
        self.stands_still().is_some()
            || self.is_held()
            || self.is_its_console_open()
            || self.game.world.resource::<Interface>().takes_the_keys()
    }

    pub fn holds_the_pointer(&self) -> bool {
        let world = &self.game.world;

        !self.leaves_the_pointer_free()
            && (world.contains_resource::<PointerHeldBy>()
                || world.resource::<Seat>().holds_the_pointer)
    }

    pub(crate) fn takes_the_pointer_to_look_around(&self) -> bool {
        self.is_held()
            || !self.leaves_the_pointer_free()
                && self.game.world.resource::<Seat>().watches.is_none()
    }

    pub const fn is_still(&self) -> bool {
        matches!(
            &self.edited,
            Some(Edited {
                set_aside: None,
                ..
            })
        )
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.models
            .is_bringing()
            .or_else(|| self.terrains.is_bringing())
            .or_else(|| self.strewing.is_bringing())
            .or_else(|| self.sprites.is_bringing())
            .or_else(|| self.of_particles.is_bringing())
            .or_else(|| self.of_effects.is_bringing())
            .or_else(|| self.of_decals.is_bringing())
            .or_else(|| self.of_the_sky.is_bringing())
            .or_else(|| self.tables.is_bringing())
            .or_else(|| self.of_lamps.is_bringing())
    }

    pub fn missing(&self) -> BTreeSet<String> {
        self.models
            .missing()
            .chain(self.terrains.missing())
            .chain(self.strewing.missing())
            .chain(self.sprites.missing())
            .chain(self.of_particles.missing())
            .chain(self.of_effects.missing())
            .chain(self.of_decals.missing())
            .chain(self.of_the_sky.missing())
            .chain(self.tables.missing())
            .chain(self.of_lamps.missing())
            .cloned()
            .collect()
    }

    pub fn reach_of(&self, id: &Id) -> Option<Reach> {
        let world = &self.game.world;
        let entity = world.resource::<Known>().entity(id)?;

        let of_its_model = || {
            let model = as_meant(world, entity, world.get::<scene::Model>(entity)?);

            self.models
                .worn_by(&model, Guise::worn_on(world.entity(entity)))?
                .reach(world.get::<Shard>(entity).map(|shard| shard.number))
        };
        let of_its_murk = || {
            let half = DVec3::from(world.get::<scene::Murk>(entity)?.size).as_vec3() * 0.5;

            Some([-half, half])
        };

        let of_its_patch = || {
            let half = Vec3::from(world.get::<scene::Patch>(entity)?.half);

            Some([-half, half])
        };

        let of_its_footing = || {
            let reach = world.get::<Footing>(entity)?.reach(self.is_flat())?;

            Some(reach.map(|corner| corner.as_vec3()))
        };

        Some(Reach {
            standing: self
                .sprites
                .seen_standing(entity, *world.get::<Standing>(entity)?),
            within: self
                .terrains
                .reach_of(entity)
                .or_else(|| self.waters.reach_of(entity))
                .or_else(|| self.rivers.reach_of(entity, world.get(entity)?))
                .or_else(|| self.along.reach_of(entity))
                .or_else(|| self.cables.reach_of(entity, world.get(entity)?))
                .or_else(|| self.films.reach_of(entity))
                .or_else(|| self.sprites.reach_of(world, entity))
                .or_else(|| self.shapes.reach_of(world, entity))
                .or_else(of_its_model)
                .or_else(of_its_murk)
                .or_else(of_its_patch)
                .or_else(|| world.get(entity).map(reach_of_a_basin))
                .or_else(|| world.get(entity).map(reach_of_an_opening))
                .or_else(|| world.get(entity).map(reach_of_a_decal))
                .or_else(of_its_footing)
                .or_else(|| world.get(entity).map(reach_of_particles))?,
        })
    }

    fn is_flat(&self) -> bool {
        flat_of(&self.game.world).is_some()
    }

    pub fn edges_of_a_footing(&self, id: &Id) -> Vec<[DVec3; 2]> {
        let world = &self.game.world;
        let found = world.resource::<Known>().entity(id).and_then(|entity| {
            Some((
                world.get::<Footing>(entity)?,
                world.get::<Standing>(entity)?,
            ))
        });

        found.map_or_else(Vec::new, |(footing, standing)| {
            footing.edges(standing, self.is_flat())
        })
    }

    pub fn things_with_all_below(&self, ids: impl IntoIterator<Item = Id>) -> Vec<u32> {
        let ids: Vec<Id> = ids.into_iter().collect();

        with_all_below(&self.game.world, &ids)
            .into_iter()
            .map(Entity::index_u32)
            .collect()
    }

    pub fn standing_of(&self, id: &Id) -> Option<Standing> {
        let world = &self.game.world;

        world
            .get::<Standing>(world.resource::<Known>().entity(id)?)
            .copied()
    }

    pub fn room_to_pan(&self, id: &Id) -> Option<RoomToPan> {
        let world = &self.game.world;

        room_to_pan(world, world.resource::<Known>().entity(id)?)
    }

    pub fn gone_by(&self, id: &Id) -> DVec3 {
        let world = &self.game.world;

        world
            .resource::<Known>()
            .entity(id)
            .map_or(DVec3::ZERO, |entity| {
                world.resource::<Layers>().gone_by(entity)
            })
    }

    pub fn rig_of(&self, id: &Id) -> Option<Arc<Rig>> {
        let world = &self.game.world;
        let model = world.get::<scene::Model>(world.resource::<Known>().entity(id)?)?;

        world.resource::<Rigs>().of(&model.file)
    }

    pub fn rig_in(&self, file: &str) -> Option<Arc<Rig>> {
        self.game.world.resource::<Rigs>().of(file)
    }

    pub fn slots_of(&self, id: &Id) -> Vec<String> {
        let world = &self.game.world;

        world
            .resource::<Known>()
            .entity(id)
            .and_then(|entity| world.get_entity(entity).ok())
            .and_then(|entity| {
                let model = as_meant(world, entity.id(), entity.get::<scene::Model>()?);

                Some(self.models.slots_in(&model, Guise::worn_on(entity)))
            })
            .unwrap_or_default()
    }

    pub fn drafts_a_figure(
        &mut self,
        file: &str,
        draft: Option<&laurus_asset::Figure>,
    ) -> Result<()> {
        let draft = draft
            .map(|figure| figure.written().map(Arc::from))
            .transpose()
            .map_err(|source| Error::Asset { source })?;

        self.models
            .drafts_a_figure(file, draft, self.game.world.resource::<Forms>());

        Ok(())
    }

    pub fn take_draft_faults(&mut self) -> Vec<(String, Error)> {
        self.models.take_draft_faults()
    }

    pub fn drafts_a_material(&mut self, file: &str, draft: Option<scene::MaterialFile>) {
        self.models.materials_mut().drafts(file, draft);
    }

    pub fn drafts_an_effect(&mut self, file: &str, draft: Option<scene::EffectFile>) {
        self.of_effects.drafts(file, draft);
    }

    pub fn drafts_shared_values(&mut self, file: &str, draft: Option<scene::SharedFile>) {
        self.shared_values.drafts(file, draft);
    }

    pub fn drafts_a_story(&self, file: &str, draft: Option<scene::StoryFile>) {
        self.story_drafts.drafts_a_story(file, draft);
    }

    pub fn drafts_a_cast(&self, file: &str, draft: Option<scene::CastFile>) {
        self.story_drafts.drafts_a_cast(file, draft);
    }

    pub fn shows_a_story_as_it_stands(&mut self, story: Option<&Story>) {
        if self.is_still() {
            stories::is_shown_as_it_stands(&mut self.game.world, story);
        }
    }

    pub fn story_played_in(&self, id: &Id) -> Option<&Story> {
        let world = &self.game.world;

        world
            .get::<Story>(world.resource::<Known>().entity(id)?)
            .filter(|story| story.plays)
    }

    pub fn sends_a_story_to(&mut self, id: &Id, node: &Id) {
        let world = &mut self.game.world;
        let sent = world.resource::<Known>().entity(id);

        if let Some(mut story) = sent.and_then(|entity| world.get_mut::<Story>(entity)) {
            story.is_put_back();
            story.plays = true;
            story.enters = true;
            node.as_str().clone_into(&mut story.node);
        }
    }

    pub const fn shared_values(&self) -> &SharedValues {
        self.shared_values.values()
    }

    pub fn variants_in(&self, file: &str) -> Arc<[String]> {
        self.models.variants_in(file)
    }

    pub fn joints_of(&self, id: &Id) -> Option<&[Affine3A]> {
        let world = &self.game.world;
        let of = world.resource::<Known>().entity(id)?;

        world.get::<Posture>(of).map(Posture::stood)
    }

    pub fn clips_of(&self, file: &str) -> Option<&ClipsOfAModel> {
        self.models.clips_of(file)
    }

    pub fn holds_clips(&mut self, over: &BTreeMap<String, HeldOver>) {
        self.models.holds_clips(over);
    }

    pub fn holds_a_motion_at(&mut self, held: Option<(&Id, Option<&str>, f32)>) {
        self.holds_at(held, false);
    }

    pub fn shows_a_clip_alone(&mut self, (id, clip, seconds): (&Id, &str, f32)) {
        self.holds_at(Some((id, Some(clip), seconds)), true);
    }

    fn holds_at(&mut self, held: Option<(&Id, Option<&str>, f32)>, alone: bool) {
        let world = &mut self.game.world;
        let known = world.resource::<Known>();
        let held = held.and_then(|(id, clip, seconds)| {
            Some(HeldClip {
                of: known.entity(id)?,
                clip: clip.map(str::to_owned),
                seconds,
                alone,
            })
        });

        *world.resource_mut::<HeldAt>() = HeldAt(held);
    }

    pub const fn written(&self) -> Option<&scene::Scene> {
        match &self.edited {
            Some(edited) => Some(&edited.written),
            None => None,
        }
    }

    pub fn change(&mut self, written: &scene::Scene, changed: &Changed) -> Result<()> {
        let is_played = self.plays_what_is_edited();
        let Some(edited) = &mut self.edited else {
            return Err(Error::NotEdited);
        };

        edited.owed.notes(&mut edited.written, (written, changed));

        if !is_played {
            edited.owed = Owed::default();
        }

        let world = match &mut edited.set_aside {
            Some(game) => &mut game.world,
            None => &mut self.game.world,
        };

        world
            .resource_scope(|world, registry: Mut<'_, Registry>| {
                written.followed_by(world, &registry, &changed.entities)?;

                if changed.whole {
                    written.whole_followed_by(world, &registry)?;
                }

                Ok(())
            })
            .map_err(|source| Error::Spawning { source })?;

        edited.scrubbed.is_stale = true;

        self.leads_what_is_owed()
    }

    pub fn play(&mut self, game: Game) -> Result<()> {
        let Some(edited) = &self.edited else {
            return Err(Error::NotEdited);
        };

        if edited.set_aside.is_some() {
            return Ok(());
        }

        let path = edited.path.clone();
        let played = Played {
            began: self.written_in(&path).map(Arc::new)?,
            kept_before: Kept::default(),
            played_before: PlayedBefore::default(),
            path,
        };

        self.terrains.is_to_be_felt_at_once();

        self.hold = holding::Hold::default();

        let set_aside = self.plays(played, None, game, None)?;

        if let Some(edited) = &mut self.edited {
            edited.set_aside = Some(set_aside);
        }

        self.begins_a_run(None);

        Ok(())
    }

    pub fn plays_what_another_does(&mut self, other: &Self, game: Game) -> Result<()> {
        self.terrains.is_to_be_felt_at_once();

        let before = self.plays(other.played.clone(), None, game, None)?;

        if let Some(edited) = &mut self.edited
            && edited.set_aside.is_none()
        {
            edited.set_aside = Some(before);
        }

        Ok(())
    }

    fn plays(
        &mut self,
        played: Played,
        saved: Option<Saved>,
        mut game: Game,
        how: Option<Happening>,
    ) -> Result<Game> {
        self.gives_up_where_it_stands();

        if let Some(edited) = &mut self.edited {
            edited.owed = Owed::default();
        }

        let wishes = self.game.world.resource::<Bound>().0.wishes().clone();
        let opened = Opened::around(&played.path);

        self.words.is_of(opened.as_ref());

        if let Some(project) = &opened {
            if let Some(groups) = self.game.world.get_resource::<SoundGroups>() {
                game.world.insert_resource(groups.clone());
            }

            made_as_its_project_says(&mut game, project);
        }

        let shows_sketches = game.are_sketches_shown() || self.game.are_sketches_shown();

        let shows_solids = game.are_solids_shown() || self.game.are_solids_shown();

        let shows_sounds = game.are_sounds_shown() || self.game.are_sounds_shown();

        game.shows_sketches(shows_sketches);
        game.shows_solids(shows_solids);
        game.shows_sounds(shows_sounds);
        lends_its_making_aids(&mut game, opened.as_ref(), self.is_being_made);

        let asked = self.words.asked_for(self.spoken, Some(&self.preferences));

        game.world
            .insert_resource(self.words.speech().speaking(asked));
        game.world.insert_resource(self.words.voices_asked_for(
            self.spoken,
            self.voiced,
            Some(&self.preferences),
        ));
        game.world.insert_resource(self.voices.clone());

        if let Err(error) = game.world.resource_mut::<Bound>().0.wishes_are(wishes) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the game is played with its own bindings"
            );
        }

        let volumes = *self.game.world.resource::<Volumes>();

        game.world
            .insert_resource(self.game.world.resource::<PrefabFiles>().clone());
        game.world.insert_resource(volumes);
        game.world
            .insert_resource(AsSet::preferred(&self.preferences));
        game.world.insert_resource(self.saves.clone());
        game.has_the_record_of(&self.game);
        game.has_given_the_waits_of(&self.game);
        game.has_the_music_of(&self.game);
        game.world.insert_resource(played.kept_before.clone());
        game.world.insert_resource(played.played_before);
        self.shared_values.lends_them_to(&mut game.world);
        game.world.insert_resource(
            StoryFiles::within(self.roots.clone(), &self.watcher).drafted_by(&self.story_drafts),
        );
        game.world
            .insert_resource(ProjectTables::within(self.roots.clone(), &self.watcher));
        game.world
            .insert_resource(TagsOfFiles::within(self.roots.clone(), &self.watcher));
        begun_or_come_back(
            &mut game,
            &played.began,
            self.game
                .world
                .resource::<PrefabFiles>()
                .read_anew()
                .leaving_regions_folded(),
            saved,
        )
        .inspect_err(|_| self.words.is_of(self.project.as_ref()))?;
        game.world
            .insert_resource(mem::take(&mut *self.game.world.resource_mut::<Forms>()));

        self.project = opened;
        self.scripts = ScriptFiles::within(self.roots.clone(), &self.watcher);
        self.scripts.bring_what_is_asked_for(&mut game.world);

        self.waits_for_regions = true;

        self.saves.tell_nobody();

        let before = mem::replace(&mut self.game, game);

        self.eye.on(&absolutely(&played.path));
        self.played = played;
        self.falls_silent = true;
        self.screen.shows_another_game();
        self.captions.starts_over();
        self.heeds_the_marks();
        self.begins_a_run(how);
        self.takes_up_a_scene_as_it_was_held();

        Ok(before)
    }

    pub(crate) fn began_with(&self, id: &Id) -> bool {
        self.played.began.scene.entities.contains_key(id)
    }

    pub fn plays_what_is_edited(&self) -> bool {
        self.edited.as_ref().is_some_and(|edited| {
            edited.set_aside.is_some() && absolutely(&self.played.path) == absolutely(&edited.path)
        })
    }

    pub fn found(&self, file: &str) -> Result<PathBuf> {
        self.roots.found(file)
    }

    pub fn ground_of(&self, id: &Id) -> Option<(Standing, Arc<Ground>)> {
        let world = &self.game.world;
        let entity = world.resource::<Known>().entity(id)?;

        Some((
            *world.get::<Standing>(entity)?,
            Arc::clone(self.terrains.ground_of(entity)?),
        ))
    }

    pub fn picture_of_a_ground(&self, file: &str) -> Result<Arc<Heights>> {
        let held = self
            .terrains
            .picture(file)
            .or_else(|| self.strewing.picture(file));

        match held {
            Some(held) => Ok(held),

            None => Heights::read(&self.found(file)?)
                .map(Arc::new)
                .map_err(|source| Error::Asset { source }),
        }
    }

    pub fn shapes(&mut self, file: &str, heights: &Arc<Heights>) {
        self.eye.on(file);
        self.terrains.shapes(file, Arc::clone(heights));
        self.strewing.shapes(file, Arc::clone(heights));
    }

    pub(crate) fn least_time_of_a_frame(&self) -> Option<Duration> {
        let limit = match self.preview {
            Some(preview) if self.is_still() => preview.limit,
            _ => self.setting(crate::settings::RATE),
        };

        laurus_scene::Project::FRAMES_A_SECOND
            .contains(&limit)
            .then(|| Duration::from_secs_f32(limit.recip()))
    }

    pub(crate) fn prefers_the_screen_filled(&mut self, fills: bool) {
        self.preferences.prefers_the_screen_filled(fills);
    }

    pub(crate) fn scene_played(&self) -> &Path {
        &self.played.path
    }

    pub(crate) fn is_of(&self, path: &Path) -> bool {
        self.played.path == path
    }

    pub fn take_wishes(&mut self) -> Vec<Wish> {
        mem::take(&mut self.game.world.resource_mut::<Wished>().0)
    }

    pub fn start_over(&mut self, game: Game) -> Result<()> {
        if self.is_still() {
            return Ok(());
        }

        let mut played = self.played.clone();

        if self.plays_what_is_edited() {
            played.began = self.written_in(&played.path).map(Arc::new)?;
        }

        self.plays(played, None, game, Some(Happening::StartedOver))?;

        Ok(())
    }

    pub fn go_to(&mut self, scene: &str, game: Game) -> Result<()> {
        if self.is_still() {
            return Ok(());
        }

        let path = self.roots.found(scene)?;
        let played = Played {
            began: self.written_in(&path).map(Arc::new)?,
            kept_before: self.game.world.resource::<Kept>().clone(),
            played_before: PlayedBefore(time_played(&self.game.world)),
            path,
        };

        self.plays(
            played,
            None,
            game,
            Some(Happening::WentTo {
                scene: scene.to_owned(),
            }),
        )?;

        Ok(())
    }

    pub fn save(&mut self, slot: &Id, by: Option<Entity>) -> Result<()> {
        self.save_saying(slot, by, None)
    }

    pub fn save_saying(
        &mut self,
        slot: &Id,
        by: Option<Entity>,
        says: Option<&BTreeMap<String, Said>>,
    ) -> Result<()> {
        if self.is_still() || self.stands_still().is_some() || self.looks_back() {
            return Ok(());
        }

        let Played {
            path,
            began,
            kept_before,
            ..
        } = &self.played;
        let scene = self.roots.named(path).ok_or(Error::NotToBeNamed)?;

        let taken = with_the_regions(&mut self.game.world, |regions, world| {
            saves::taken(world, regions, &scene, began, kept_before)
        });

        self.saves
            .writes(slot, (taken.saying(says), self.pictured), by);

        Ok(())
    }

    pub(crate) fn is_about_to_be_saved(&self) -> bool {
        let wished = &self.game.world.resource::<Wished>().0;

        !self.is_still() && wished.iter().any(|wish| matches!(wish, Wish::Save { .. }))
    }

    pub(crate) const fn is_pictured_as(&mut self, likeness: Option<LikenessId>) {
        self.pictured = likeness;
    }

    pub(crate) fn is_shown(&self, likeness: Likeness) {
        self.saves.is_shown(likeness);
    }

    pub fn wait_for_its_saves(&mut self) -> Result<()> {
        self.saves.wait_for_all();
        self.hears_how_its_saves_went();

        self.take_why_it_was_not_saved().map_or(Ok(()), Err)
    }

    pub const fn take_why_it_was_not_saved(&mut self) -> Option<Error> {
        self.not_saved.take()
    }

    fn hears_how_its_saves_went(&mut self) {
        for Went { slot, by, how } in self.saves.take_how_it_went() {
            let what = if how.is_ok() { SAVED } else { NOT_SAVED };

            self.screen.shows_again(picture_named(&slot));

            for by in by {
                self.tells_of_a_slot(by, what, &slot);
            }

            if let Err(error) = how {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    %slot,
                    "the game could not be saved"
                );
                self.not_saved = Some(error);
            }
        }
    }

    pub(crate) fn saved(&self, slot: &Id) -> Result<(PathBuf, Saved)> {
        self.saves.wait_for(slot);

        let saved = self
            .saves
            .read(slot, self.game.registry(), self.game.world.resource())?;

        Ok((self.roots.found(&saved.scene)?, saved))
    }

    pub(crate) fn others_than_in(&self, slot: &Id) -> Option<OthersThan> {
        let played = self.game.world.get_resource::<ModsPlayed>()?;

        self.saves.wait_for(slot);
        played.others_than(&self.saves.head_of(slot).mods?)
    }

    pub(crate) fn mods(&self) -> Option<ModsOfAGame> {
        ModsOfAGame::around(self.scene_played(), &self.folders)
    }

    pub(crate) fn mods_played(&self) -> ModsPlayed {
        self.game
            .world
            .get_resource::<ModsPlayed>()
            .cloned()
            .unwrap_or_default()
    }

    pub fn load(&mut self, slot: &Id, game: Game) -> Result<()> {
        let (path, saved) = self.saved(slot)?;

        self.comes_back(path, saved, game)
    }

    pub(crate) fn comes_back(&mut self, path: PathBuf, saved: Saved, game: Game) -> Result<()> {
        if self.is_still() {
            return Ok(());
        }

        let played = Played {
            began: self.written_in(&path).map(Arc::new)?,
            kept_before: saved.kept_before(),
            played_before: saved.played_before(),
            path,
        };

        self.plays(played, Some(saved), game, Some(Happening::CameBack))?;

        Ok(())
    }

    pub fn says_it_could_not(&mut self, wish: &Wish) {
        let (by, slot, what) = match wish {
            Wish::Save { by, slot, .. } => (by, slot, NOT_SAVED),
            Wish::Load { by, slot } | Wish::LoadAllTheSame { by, slot } => (by, slot, NOT_LOADED),

            Wish::MakeReady { .. } => {
                Ahead::is_not_to_be_had(&mut self.game.world);

                return;
            }

            _ => return,
        };

        self.tells_of_a_slot(*by, what, slot);
    }

    fn tells_of_a_slot(&mut self, to: Entity, what: &str, slot: &Id) {
        self.game.world.resource_mut::<Told>().0.push(Telling {
            to,
            what: what.to_owned(),
            with_it: Said::Text(slot.to_string()),
        });
    }

    fn written_in(&self, path: &Path) -> Result<Unfolded> {
        if let Some(edited) = &self.edited
            && absolutely(path) == absolutely(&edited.path)
        {
            let still = edited.set_aside.as_ref().unwrap_or(&self.game);

            return still
                .prefab_files()
                .to_play(&edited.written, self.game.registry());
        }

        self.game
            .world
            .resource::<PrefabFiles>()
            .read_anew()
            .leaving_regions_folded()
            .opened_with_regions(path, self.game.registry())
    }

    pub fn is_kept_at(&mut self, path: &Path) {
        if let Some(edited) = &mut self.edited
            && edited.path != path
        {
            self.eye.on(&absolutely(path));

            if edited.set_aside.is_some()
                && absolutely(&self.played.path) == absolutely(&edited.path)
            {
                self.played.path = path.to_owned();
            }

            edited.path = path.to_owned();
        }
    }

    pub fn take_what_was_written_again(&mut self) -> BTreeSet<String> {
        self.edited
            .as_mut()
            .map(|edited| mem::take(&mut edited.written_again))
            .unwrap_or_default()
    }

    fn follows_its_files(&mut self) {
        let files: BTreeSet<String> = self.written_again.try_iter().collect();

        if files.is_empty() {
            return;
        }

        let forgets = |game: &mut Game| {
            let without = game.world.resource::<PrefabFiles>().without(&files);

            game.world.insert_resource(without);
            game.world.resource_mut::<Regions>().forget(&files);
        };

        forgets(&mut self.game);
        self.is_changed_from_outside();

        if let Some(edited) = &mut self.edited {
            edited.set_aside.iter_mut().for_each(forgets);
            edited.written_again.extend(files);

            return;
        }

        match self.takes_up_what_was_written_again() {
            Ok(0) => {}
            Ok(entities) => tracing::info!(entities, "the scene was written again"),

            Err(error) => tracing::error!(
                error = &error as &dyn std::error::Error,
                "a scene written again makes no sense and goes on as it was"
            ),
        }
    }

    fn takes_up_what_was_written_again(&mut self) -> Result<usize> {
        let spawning = |source| Error::Spawning { source };
        let after = self.written_in(&self.played.path)?;

        let registry = self.game.registry().clone();
        let (before, next, anew) =
            with_the_regions(&mut self.game.world, |regions, world| -> Result<_> {
                regions.settle(world);

                let anew = regions.anew(after.regions.clone(), &registry)?;

                Ok((
                    regions.with_what_is_here(&self.played.began.scene),
                    anew.with_what_is_here(&after.scene),
                    anew,
                ))
            })?;

        let world = &mut self.game.world;

        let taken_up = world
            .resource_scope(|world, registry: Mut<'_, Registry>| {
                let rewritten = scene::Scene::of(world, &registry).rewritten(&before, &next);

                rewritten.scene.is_a_forest()?;
                rewritten
                    .scene
                    .followed_by(world, &registry, &rewritten.entities)?;

                if rewritten.whole {
                    rewritten.scene.whole_followed_by(world, &registry)?;
                }

                Ok(rewritten.entities.len() + usize::from(rewritten.whole))
            })
            .map_err(spawning)?;

        self.game
            .world
            .resource_mut::<Regions>()
            .are_as_written(anew);
        self.played.began = Arc::new(after);

        Ok(taken_up)
    }

    pub fn stop(&mut self) {
        self.gives_up_where_it_stands();
        self.ends_its_run();
        self.closes_its_console();
        self.attending = None;
        self.hold = holding::Hold::default();

        let Some(edited) = &mut self.edited else {
            return;
        };
        let Some(game) = edited.set_aside.take() else {
            return;
        };

        let mut played = mem::replace(&mut self.game, game);

        edited.owed = Owed::default();

        let world = &mut self.game.world;

        world.insert_resource(mem::take(&mut *played.world.resource_mut::<Forms>()));
        world.insert_resource(*played.world.resource::<Volumes>());
        world.insert_resource(played.world.resource::<Record>().clone());
        world.insert_resource(*played.world.resource::<ViewsBehind>());
        self.game.shows_sketches(played.are_sketches_shown());
        self.falls_silent = true;
        self.saves.tell_nobody();
        self.screen.shows_another_game();
        self.captions.starts_over();
        self.advance(Duration::ZERO);
    }

    pub fn advance(&mut self, passed: Duration) {
        let _advances = span("advance the world");

        if self.follows_its_look_back(passed) {
            return;
        }

        self.lets_go_what_is_written_again();

        if self.stands_still().is_some() {
            return;
        }

        self.follow_bindings();
        self.follows_its_files();
        self.hears_how_its_saves_went();
        self.follows_what_was_edited();

        let written_again = self.scripts.bring_what_is_asked_for(&mut self.game.world);

        if !written_again.is_empty() {
            self.is_changed_from_outside();
        }

        self.forgets_the_marks_in(&written_again);
        self.words.follows_its_files();
        self.follow_the_language();
        self.shared_values.follows_its_files();
        self.shared_values.lends_them_to(&mut self.game.world);

        if self.is_still() {
            self.lets_the_tried_go_on(passed);
            the_tried_go_on(&mut self.game.world, passed);
            self.shows_the_moment();
            self.game.stand();
            self.lets_the_tried_go_on(Duration::ZERO);
            the_tried_go_on(&mut self.game.world, Duration::ZERO);
            self.gather(passed);

            return;
        }

        if self.waits_where_it_is_held() {
            self.stays_held(passed);

            return;
        }

        let waited = self.waits_for_regions;
        let waits = self.follows_its_regions(passed);
        let goes = if waits {
            Goes::AsTimeSays(Duration::ZERO)
        } else {
            self.goes_as_it_is_held(passed)
        };

        self.tells_scripts_what_is_set();
        self.is_about_to_step(passed);
        self.steps(goes);
        self.notes_where_it_stopped();
        self.has_stepped();

        if self.stands_still().is_none() {
            self.takes_what_scripts_set();
        }

        if waited && !waits {
            with_the_regions(&mut self.game.world, |regions, world| {
                self.waits_for_regions = !regions.are_settled(world);
            });
        }

        self.hears_what_its_maker_asks();
        self.its_console_is_answered();

        if self.stands_still().is_none() {
            self.gather(passed);
        }
    }

    fn follows_its_regions(&mut self, passed: Duration) -> bool {
        let mut waits = self.waits_for_regions;

        self.follows_the_regions(passed, |follows, regions, world| {
            let _follows = span("follow the regions");

            regions.follow(world, follows);
            waits = waits && !regions.are_settled(world);
        });

        let lacks_a_form = self.terrains.lacks_a_form() || self.along.lacks_a_form();
        let waits = waits || (self.waits_for_regions && lacks_a_form);

        self.waits_for_regions = waits;

        waits
    }

    fn hears_what_its_maker_asks(&mut self) {
        if self.stands_still().is_some() {
            return;
        }

        let asked = &self.game.world.resource::<Asked>().0;
        let [shows_sketches, opens_the_console] =
            [SHOWS_SKETCHES, OPENS_THE_CONSOLE].map(|action| asked.pressed(action));

        if shows_sketches {
            self.shows_sketches(!self.are_sketches_shown());
        }

        if opens_the_console {
            self.wishes_for_its_console();
        }

        self.hears_what_is_asked_of_what_is_there();
    }

    pub(crate) fn hears_of_late(&mut self, judge: &Judge) {
        self.game.world.resource_mut::<LateFrames>().hears(judge);
    }

    pub fn late_frames(&self) -> &[Late] {
        self.game.world.resource::<LateFrames>().kept()
    }

    pub const fn is_being_made(&self) -> bool {
        self.is_being_made
    }

    pub fn are_sketches_shown(&self) -> bool {
        self.game.are_sketches_shown()
    }

    pub fn shows_sketches(&mut self, shows: bool) {
        self.game.shows_sketches(shows && self.is_being_made);
    }

    pub fn looks_from(&mut self, at: DVec3) {
        self.game
            .world
            .insert_resource(LooksFrom::WhoIsWatchedOr(at));
    }

    fn is_seen_from(&mut self, at: DVec3) {
        self.game.world.insert_resource(LooksFrom::Here(at));
        self.wait_for_what_is_coming();
    }

    pub fn is_seen_by(&mut self, view: &View, size: Size) {
        let view = self.as_it_is_looked_at(*view);

        self.looked_at = Some(view.position);
        self.angle_of_a_pixel = angle_of_a_pixel(&view, size);

        let beside = self.onlookers.iter().map(|onlooker| &onlooker.looks);

        self.sprites.sees(
            seen_flat(&view, size)
                .into_iter()
                .chain(beside.filter_map(|beside| seen_flat(&beside.view, beside.size))),
        );

        if self.the_layers_go_by(view.position) {
            self.stands_what_is_shown();
        }

        self.turns_what_faces();
    }

    fn turns_what_faces(&mut self) {
        if self.sprites.has_nothing_that_faces() {
            return;
        }

        let _turns = span("turn what faces the eye");

        let itself = self.looked_at.or_else(|| self.will_be_looked_at_from());
        let mut beside: Vec<_> = self
            .onlookers
            .iter()
            .map(|onlooker| (onlooker.looks.eye, onlooker.looks.view.position))
            .collect();

        beside.sort_by_key(|(eye, _)| *eye);

        let eyes: Vec<_> = itself
            .map(|at| (Looker::Itself, at))
            .into_iter()
            .chain(
                beside
                    .into_iter()
                    .map(|(eye, at)| (Looker::Beside(eye), at)),
            )
            .collect();
        let is_flat = self.is_flat();

        let turned = self
            .sprites
            .turns_what_faces(&self.game.world, is_flat, &eyes);

        self.shown
            .placed
            .turn_the_sprites(&self.game.world, &turned, &self.sprites);
    }

    fn the_layers_go_by(&mut self, from: DVec3) -> bool {
        let from = from.truncate();
        let mut seen = self.sprites.seen().to_vec();

        if let Some(itself) = seen.first_mut() {
            itself.middle = from;
        }

        layers_go_by(&mut self.game.world, from, seen)
    }

    fn will_be_looked_at_from(&self) -> Option<DVec3> {
        if let LooksFrom::Here(at) = self.game.world.resource::<LooksFrom>() {
            return Some(*at);
        }

        if self.is_still() || self.is_held() {
            return self.looked_at;
        }

        let watched = self.watched();
        let filmed = self.filmed(watched).map(|filmed| filmed.view);

        filmed
            .or(watched)
            .map(|view| view.position)
            .or(self.looked_at)
    }

    pub fn waits_for_all_seen_from(&mut self, view: Option<&str>, size: Size) -> Result<View> {
        self.wait_for_what_is_coming();
        self.game.world.resource_mut::<Pointing>().screen = [size.width, size.height];

        let filmed = view
            .is_none()
            .then(|| {
                let eye = self.watched().or_else(|| self.view(None).ok());

                self.filmed(eye)
            })
            .flatten();
        let view = match filmed {
            Some(filmed) => filmed.view,
            None => self.view(view)?,
        };
        let view = as_it_is_shaken(&self.game.world, view);

        self.waits_for_all_in_sight_of(&view, size);

        Ok(view)
    }

    pub fn waits_for_all_in_sight_of(&mut self, view: &View, size: Size) {
        self.is_seen_by(view, size);
        self.is_seen_from(view.position);
    }

    pub fn play_for(&mut self, played: Duration) {
        for _ in 0..played.as_nanos() / A_SIXTIETH.as_nanos() {
            self.advance(A_SIXTIETH);
            self.hears_in_silence(A_SIXTIETH);
            self.wait_for_what_is_coming();
        }
    }

    pub fn hears_in_silence(&mut self, really_passed: Duration) {
        if let Some(view) = self.watched().or_else(|| self.view(None).ok()) {
            self.hear(None, &view, really_passed);
        }
    }

    pub(crate) const fn waits_for_its_regions(&self) -> bool {
        self.waits_for_regions
    }

    pub fn wait_for_what_is_coming(&mut self) {
        if self.stands_still().is_some() {
            return;
        }

        self.models
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);

        for _ in 0..MOST_TURNS_UNTIL_ALL_IS_HERE {
            if self.is_still() || !self.brings_in_the_regions_around() {
                break;
            }

            self.game.advance(Duration::ZERO);
            self.models
                .follow_until_all_is_here(&mut self.game.world, &mut self.world);
        }

        if let Some(from) = self.will_be_looked_at_from() {
            self.the_layers_go_by(from);
        }

        self.brings_the_ground();
        self.game.sounds_its_shores_before_a_step();
        self.sprites
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);

        if self
            .of_effects
            .follow_until_all_is_here(&mut self.game.world)
        {
            self.game.advance(Duration::ZERO);
        }

        self.of_particles
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);
        self.of_decals
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);
        self.of_the_sky
            .follow_until_it_is_here(&mut self.game.world, &mut self.world);
        self.tables
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);
        self.of_lamps
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);
        self.sounds.wait_for_what_is_being_read();

        let plays = !self.is_still();

        if self.moment().is_some() {
            let cued = self.films_at_the_moment();

            self.films.follow_until_all_is_here(
                &mut self.game.world,
                &mut self.world,
                Shows::AtAMoment(&cued),
            );
        }

        if plays {
            self.films.follow_until_all_is_here(
                &mut self.game.world,
                &mut self.world,
                Shows::AsTheWorldSays,
            );
        }

        let speaking = self.speaking();

        self.captions.wait_for_all_of(&speaking);

        if a_posture_is_lacking(&mut self.game.world) {
            if self.is_still() {
                self.game.stand();
            } else {
                self.game.advance(Duration::ZERO);
            }
        }

        self.gather(Duration::ZERO);
    }

    fn sights(&mut self) -> Vec<Sight> {
        let world = &mut self.game.world;
        let from = from_where_one_looks(world).or_else(|| where_the_first_view_is(world));

        let itself = Sight {
            at: from.unwrap_or_default(),
            angle_of_a_pixel: self.angle_of_a_pixel,
        };

        iter::once(itself)
            .chain(self.onlookers.iter().map(|onlooker| onlooker.looks.sight()))
            .collect()
    }

    fn brings_the_ground(&mut self) {
        let sights = self.sights();
        let plays = !self.is_still();

        self.terrains.keeps_what_went_beside(plays);
        self.terrains
            .follow_until_all_is_here(&mut self.game.world, &mut self.world, &sights);
        self.strewing
            .sounds_its_boxes(&mut self.game.world, !plays, true);
        self.strewing.follow_until_all_is_here(
            &mut self.game.world,
            &self.terrains,
            &mut self.world,
            &sights,
        );
        self.along.follow_until_all_is_here(
            &mut self.game.world,
            (&self.models, &self.terrains),
            &mut self.world,
            &sights,
        );
    }

    fn follows_the_regions<T>(
        &mut self,
        passed: Duration,
        follows: impl FnOnce(&Following<'_>, &mut Regions, &mut Everything) -> T,
    ) -> T {
        let missing = &self.missing();
        let most = self.project.as_ref().and_then(Opened::memory_for_regions);
        let Self {
            game,
            models,
            strewing,
            terrains,
            world: drawn,
            ..
        } = self;
        let room = drawn.room_with_textures_at_their_coarsest();

        let following = Following {
            missing,
            passed,

            room: Room {
                most: most.map_or(
                    Most::OfTheDevice {
                        most: room.most,
                        used: room.used,
                    },
                    Most::Told,
                ),
                weighs: &|file| {
                    models.least_bytes_of(file, drawn)
                        + strewing.least_bytes_of(file, drawn)
                        + terrains.least_bytes_of(file, drawn)
                },
            },
        };

        with_the_regions(&mut game.world, |regions, world| {
            follows(&following, regions, world)
        })
    }

    fn brings_in_the_regions_around(&mut self) -> bool {
        self.follows_the_regions(Duration::ZERO, |follows, regions, world| {
            if regions.are_settled(world) {
                return false;
            }

            regions.bring_in_at_once(world);
            regions.follow(world, follows);

            true
        })
    }

    fn gather(&mut self, passed: Duration) {
        let _gathers = span("gather what is seen");

        let from = self.will_be_looked_at_from().unwrap_or_default();

        colours_by_meaning(&mut self.game.world);
        self.the_layers_go_by(from);

        {
            let _models = span("follow the models");

            self.models
                .follow(&mut self.game.world, &mut self.world, passed);
            self.models
                .follow_the_dials(&mut self.game.world, &mut self.world);
        }

        let sights = self.sights();
        let plays = !self.is_still();

        let grounds = span("follow the ground");

        self.terrains.keeps_what_went_beside(plays);
        self.terrains
            .follow(&mut self.game.world, &mut self.world, &sights, passed);
        self.strewing
            .sounds_its_boxes(&mut self.game.world, !plays, false);
        self.strewing.follow(
            &mut self.game.world,
            &self.terrains,
            &mut self.world,
            &sights,
            passed,
        );
        self.along.follow(
            &mut self.game.world,
            (&self.models, &self.terrains),
            &mut self.world,
            &sights,
            passed,
        );

        {
            let _cables = span("follow the cables");

            self.cables.follow(
                &mut self.game.world,
                self.models.materials(),
                &mut self.world,
                &sights,
            );
        }

        self.waters.follow(&mut self.game.world, &mut self.world);
        self.rivers.follow(&mut self.game.world, &mut self.world);
        drop(grounds);

        {
            let _sprites = span("follow the sprites");

            self.sprites.follow(&mut self.game.world, &mut self.world);
            self.shapes.follow(&mut self.game.world, &mut self.world);
        }

        {
            let _particles = span("follow the particles");

            self.of_effects.follow(&mut self.game.world);
            self.of_particles
                .follow(&mut self.game.world, &mut self.world);
        }

        {
            let _finer = span("bring finer levels in");

            self.finer.follow(&mut self.world, passed);
        }

        {
            let _decals = span("follow the decals");

            self.of_decals.follow(&mut self.game.world, &mut self.world);
        }

        {
            let _sky = span("follow the picture of the sky");

            self.of_the_sky
                .follow(&mut self.game.world, &mut self.world);
        }

        {
            let _tables = span("follow the grading tables");

            self.tables.follow(&mut self.game.world, &mut self.world);
        }

        {
            let _lamps = span("follow what lamps throw");

            self.of_lamps.follow(&mut self.game.world, &mut self.world);
        }

        let cued = self.is_still().then(|| self.films_at_the_moment());

        {
            let _videos = span("follow the videos");

            self.films.follow(
                &mut self.game.world,
                &mut self.world,
                passed,
                cued.as_ref()
                    .map_or(Shows::AsTheWorldSays, Shows::AtAMoment),
            );
        }

        self.stands_what_is_shown();
        self.turns_what_faces();
    }

    fn stands_what_is_shown(&mut self) {
        let Self {
            game,
            models,
            terrains,
            strewing,
            along,
            cables,
            waters,
            rivers,
            films,
            sprites,
            shapes,
            of_particles,
            of_decals,
            of_the_sky,
            of_lamps,
            angle_of_a_pixel,
            shown,
            pointed_out,
            onlookers,
            world: drawn,
            ..
        } = self;

        let world = &mut game.world;

        let is_flat = flat_of(world).is_some();

        drawn.tells_the_seconds(world.resource::<Tide>().shown);
        shown.lamps.clear();
        shown.murks.clear();
        shown.patches.clear();
        shown.crowds.clear();
        shown.trod.clear();
        shown.outlined.clear();

        let mut standing_screens =
            world.query_filtered::<(Entity, &Standing), (With<Video>, Without<OutOfSight>)>();

        let screens: Vec<(Entity, Placing)> = standing_screens
            .iter(world)
            .filter_map(|(entity, standing)| Some((entity, films.stood(entity, standing)?)))
            .collect();

        {
            let _places = span("place what is drawn");

            shown.placed.follow(
                world,
                models,
                (terrains, waters, rivers, &screens),
                LaidFlat {
                    sprites,
                    shapes,
                    is_flat,
                },
            );
            shown.placed.follow_what_is_laid_along(
                along
                    .shown()
                    .chain(cables.shown())
                    .filter(|((entity, _), _)| is_in_sight(world, *entity)),
            );
        }

        shown.lamps.extend(shown.placed.lamps());
        shown.lamps.extend(
            along
                .shown()
                .filter(|((entity, _), _)| is_in_sight(world, *entity))
                .flat_map(|(_, shown)| &shown.lamps)
                .copied(),
        );

        shown.outlining.follow(world, &pointed_out.of);

        for (&entity, &outline) in &shown.outlining.of {
            shown.outlined.extend(
                shown
                    .placed
                    .slots_of(entity)
                    .map(|placing| Outlined { placing, outline }),
            );
        }

        shown.depths = Depths::of(world);

        let strews = span("stand what is strewn");

        strewing.stood_into(world, *angle_of_a_pixel, &mut shown.crowds);

        for Onlooker { looks, crowds } in onlookers {
            crowds.clear();
            strewing.stood_into(world, looks.sight().angle_of_a_pixel, crowds);
        }

        drop(strews);

        lamps_into(world, of_lamps, &mut shown.lamps);
        murks_into(world, &mut shown.murks);
        patches_into(world, &mut shown.patches);

        emitters_into(
            world,
            |picture, pages| of_particles.pages_of(picture, pages),
            &mut shown.emitters,
        );
        decals_into(world, of_decals, &mut shown.decals);

        let mut whole = world.query_filtered::<(
            Entity,
            Option<&scene::Sky>,
            Option<&scene::Day>,
            Option<&SkySetByLanes>,
            Option<&scene::Fog>,
            Option<&scene::Wind>,
            Option<&scene::Clouds>,
            Option<&scene::Grain>,
            Option<&scene::Weather>,
            Option<&scene::Flat>,
        ), With<Whole>>();

        let (scene_wide, sky, day, set_by_lanes, fog, wind, clouds, grain, weather, flat) = whole
            .iter(world)
            .next()
            .map(
                |(entity, sky, day, set_by_lanes, fog, wind, clouds, grain, weather, flat)| {
                    (
                        Some(entity),
                        sky,
                        day,
                        set_by_lanes,
                        fog,
                        wind,
                        clouds,
                        grain,
                        weather,
                        flat,
                    )
                },
            )
            .unwrap_or_default();

        let sky = sky.map(|sky| led_sky(sky, day, set_by_lanes));

        shown.sky = sky.as_ref().map_or_else(
            || sky_of(&scene::Sky::default(), None, day),
            |sky| sky_of(sky, of_the_sky.shown_for(sky), day),
        );
        shown.fog = scene_wide
            .zip(fog)
            .map(|(entity, fog)| fog_as_led(world, (entity, fog), weather));
        shown.clouds = clouds.map(|clouds| clouds_of(&clouds.led_by(weather)));
        shown.grain = grain.map_or(0.0, |grain| grain.strength);

        let since = world.resource::<Clock>().since_the_start.as_secs_f64();
        let &Tide {
            shown: tide, ahead, ..
        } = world.resource::<Tide>();

        shown.trod.extend(
            world
                .resource::<Trodden>()
                .seen_at(tide - ahead)
                .map(trod_of),
        );

        let tracks = world.resource::<Tracks>();

        if tracks.changes() != shown.tracks_as {
            shown.tracks = tracks_of(tracks);
            shown.tracks_as = tracks.changes();
        }

        let blown = shown.wind.map_or(DVec2::ZERO, |wind| wind.blown);
        let passed = since - mem::replace(&mut shown.since, since);

        let still_air = scene::Wind {
            speed: 0.0,
            ..scene::Wind::default()
        };

        let led = wind.map(|wind| wind.led_by(weather));

        let around = from_where_one_looks(world).unwrap_or(DVec3::ZERO);
        let flash = weather.filter(|_| flat.is_none()).and_then(|weather| {
            flash_at((weather, world.resource::<Stormed>()), clouds, tide, around)
        });

        shown.lamps.extend(flash.map(|(_, lamp)| lamp));
        shown.weather = weather.filter(|_| flat.is_none()).map(|weather| {
            falls_of(
                weather,
                led.as_ref(),
                (
                    world.resource::<Blown>(),
                    world.resource::<Clock>(),
                    world.resource::<Tide>(),
                ),
                flash.map(|(flash, _)| flash),
            )
        });
        shown.wind = led
            .or_else(|| (!rivers.is_empty()).then_some(still_air))
            .map(|wind| wind_of(&wind, blown, passed, tide));
    }

    pub(crate) fn lets_its_music_go_on(&mut self) -> Option<ScoreId> {
        music::Carried::out_of(&self.game.world)?;

        self.music.lets_go_of_what_leads()
    }

    pub(crate) const fn goes_on_with_the_music(&mut self, before: Option<ScoreId>) {
        self.music.goes_on_from(before);
    }

    pub(crate) fn is_heard_no_more(&mut self, mut desk: Option<&mut Desk>) {
        self.talked.talking.closes();
        self.talked.talking.is_heard_no_more(desk.as_deref_mut());
        self.sounds.fall_silent(desk.as_deref_mut());
        self.films.fall_silent(desk.as_deref_mut());
        self.music.falls_silent(desk);
    }

    pub(crate) fn lets_its_voices_go(&mut self, mut desk: Option<&mut Desk>) {
        self.talked.talking.is_heard_no_more(desk.as_deref_mut());
        self.sounds.lets_its_voices_go(desk.as_deref_mut());
        self.films.fall_silent(desk.as_deref_mut());
        self.music.falls_silent(desk);
    }

    pub fn hear(&mut self, mut desk: Option<&mut Desk>, view: &View, really_passed: Duration) {
        let _hears = span("hear the world");

        if !self.looks_back() {
            self.preferences
                .follow(*self.game.world.resource::<Volumes>(), really_passed);
        }

        if let Some(desk) = &mut desk {
            desk.hear_through(self.heard_through());
        }

        if mem::take(&mut self.falls_silent) {
            self.sounds.fall_silent(desk.as_deref_mut());
            self.films.fall_silent(desk.as_deref_mut());
            self.music
                .is_of_another_scene(&self.game.world, desk.as_deref_mut());
        }

        if self.looks_back() {
            return;
        }

        self.sounds.read_again_what_was_written_again();

        let mut ears = Ears {
            at: view.position,
            ahead: view.toward,
            up: view.up,
        };

        if !self.is_still() {
            ears = ears_of(&mut self.game.world, ears);
        }

        let volume = self.preview.map_or(1.0, |preview| preview.volume);

        if self.is_still() {
            self.sounds.is_told_of(false);
            self.hears_the_moment(desk, (&ears, volume), really_passed);
            self.hears_others_speak(None, &ears, &[], really_passed);

            return;
        }

        self.sounds.is_told_of(self.is_told_what_is_heard());

        if self.stands_still().is_some() || self.keeps_still() {
            self.holds_its_sounds(desk.as_deref_mut(), (&ears, volume));
            self.hears_others_speak(desk, &ears, &[], really_passed);
            self.answers_what_is_heard();

            return;
        }

        let from_heads = self.talked.talking.heads_heard(&mut self.game.world);
        let arrives = hears_what_plays(
            &mut self.game.world,
            (&mut self.sounds, &mut self.films, &mut self.music),
            desk.as_deref_mut(),
            (&ears, volume),
            from_heads,
            really_passed,
        );

        self.hears_others_speak(desk, &ears, &arrives, really_passed);
        self.answers_what_is_heard();
    }

    pub(crate) fn named_by(&mut self, found: Found) -> Option<Pointed> {
        let world = &mut self.game.world;
        let mut standing = world.query_filtered::<(Entity, &Id), (
            EvenAtRest,
            Or<(
                With<scene::Model>,
                With<scene::Terrain>,
                With<scene::Water>,
                With<scene::River>,
                With<Basin>,
                With<Opening>,
                With<scene::Strewn>,
                Or<(
                    With<scene::Row>,
                    With<scene::Profile>,
                    With<scene::Moulding>,
                    With<Cable>,
                    With<scene::Block>,
                )>,
                With<Video>,
                With<scene::Sprite>,
                With<scene::Tilemap>,
                With<scene::FlatShape>,
            )>,
        )>();

        standing
            .iter(world)
            .find(|(entity, _)| u64::from(entity.index_u32()) == found.whose >> 32)
            .map(|(entity, id)| Pointed {
                id: id.clone(),
                metres_ahead: found.metres_ahead,
                facing: found.facing,
                slot: slot_worn_by(&self.models, world, entity, found.whose as u32),
            })
    }

    pub fn slot_of_part(&self, id: &Id, part: u32) -> Option<String> {
        let entity = self.game.world.resource::<Known>().entity(id)?;

        slot_worn_by(&self.models, &self.game.world, entity, part)
    }

    pub fn watched(&self) -> Option<View> {
        watched(&self.game.world)
    }

    pub(crate) fn filmed(&self, otherwise: Option<View>) -> Option<Filmed> {
        let world = &self.game.world;

        filmed(world, otherwise).map(|filmed| Filmed {
            view: as_the_world_sees(world, filmed.view),
            ..filmed
        })
    }

    pub fn footage_on_screen(&self) -> Option<&Footage> {
        self.films.on_screen()
    }

    pub fn as_the_scene_sees(&self, view: View) -> View {
        as_the_world_sees(&self.game.world, view)
    }

    pub fn as_it_is_looked_at(&self, view: View) -> View {
        match self.flat() {
            Some(flat) => flattened(view, Some(&flat)),
            None => view,
        }
    }

    pub fn flat(&self) -> Option<scene::Flat> {
        flat_of(&self.game.world)
    }

    pub(crate) fn holds_in_the_renderer(&self) -> InTheRenderer {
        let Holdings {
            meshes,
            triangles,
            materials,
        } = self.world.holdings();

        InTheRenderer {
            meshes,
            triangles,
            materials,
        }
    }

    pub fn streaming(&self) -> Streaming {
        self.world.streaming()
    }

    pub fn holds(&self) -> [(HeldBesides, u64); HeldBesides::ALL.len()] {
        let set_aside = self
            .edited
            .as_ref()
            .and_then(|edited| edited.set_aside.as_ref());
        let of_the_worlds = |weighs: fn(&Game) -> u64| {
            [Some(&self.game), set_aside]
                .into_iter()
                .flatten()
                .map(weighs)
                .sum()
        };

        HeldBesides::ALL.map(|what| {
            let bytes = match what {
                HeldBesides::Motions => self.models.bytes_of_motions(),
                HeldBesides::Heights => self.terrains.bytes_of_heights(),
                HeldBesides::Sounds => self.sounds.bytes(),
                HeldBesides::Parts => of_the_worlds(|game| bytes_of_the_parts(&game.world)),
                HeldBesides::Solids => of_the_worlds(|game| bytes_of_solids(&game.world) as u64),

                HeldBesides::Scripts => {
                    of_the_worlds(|game| bytes_scripts_keep(&game.world) as u64)
                }

                HeldBesides::Interface => of_the_worlds(|game| {
                    game.world
                        .get_resource::<Interface>()
                        .map_or(0, |interface| interface.bytes() as u64)
                }),
            };

            (what, bytes)
        })
    }

    pub fn points_out(&mut self, pointed_out: PointedOut) {
        self.pointed_out = pointed_out;
    }

    pub(crate) fn outlines(&self, pixels_high: u32) -> Outlines<'_> {
        let wide = if self.pointed_out.of.is_empty() {
            outline::wide_at(pixels_high)
        } else {
            self.pointed_out.wide
        };

        Outlines {
            lines: &self.shown.outlining.lines,
            of: &self.shown.outlined,
            wide,
        }
    }

    pub const fn placings(&self) -> &Placings {
        self.shown.placed.placings()
    }

    pub(crate) fn scene_seen_from(&self, eye: DVec3) -> Scene<'_> {
        self.shown
            .scene_seen_from(eye, &self.waters, &self.game.world)
    }

    pub(crate) fn brings_what_is_wanted(
        &mut self,
        studio: &mut Studio,
        (views, size): (&[View], Size),
    ) -> Result<()> {
        let lit = self.lit();
        let Self {
            world,
            shown,
            waters,
            game,
            finer,
            onlookers,
            asides,
            ..
        } = self;

        finer.wait_for_what_comes(world);

        let of_other_eyes = onlookers.iter().map(|onlooker| {
            let scene = shown.scene_seen_from(onlooker.looks.view.position, waters, &game.world);

            onlooker.glance(scene, Duration::MAX).shot
        });
        let shots: Vec<Pictured<'_>> = views
            .iter()
            .map(|view| shown.wholly_seen_by(view, (size, lit), (waters, &game.world)))
            .chain(of_other_eyes)
            .chain(asides.glance(Duration::MAX).map(|glance| glance.shot))
            .collect();

        studio
            .brings_what_is_wanted(world, &shots)
            .map_err(|source| Error::Render { source })
    }

    pub(crate) fn brings_every_shape_wanted(&mut self, views: &[View], size: Size) -> Result<()> {
        let lit = self.lit();
        let Self {
            world,
            shown,
            waters,
            game,
            finer,
            ..
        } = self;

        finer.wait_for_what_comes(world);

        let shots: Vec<Pictured<'_>> = views
            .iter()
            .map(|view| shown.wholly_seen_by(view, (size, lit), (waters, &game.world)))
            .collect();

        world
            .brings_every_shape_wanted(&shots)
            .map_err(|source| Error::Render { source })
    }

    pub fn texts_of_a_script(&self, file: &str) -> BTreeMap<String, String> {
        self.scripts.with_all_they_use([file])
    }

    pub fn kept_by_the_script_of(&self, id: &Id) -> Option<laurus_script::Shown> {
        let entity = self.game.world.get_resource::<Known>()?.entity(id)?;

        script_shows(&self.game.world, entity)
    }

    pub fn variables_of(&self, script: &str) -> Vec<(String, Value)> {
        self.game
            .world
            .resource::<Scripts>()
            .variables(script)
            .into_iter()
            .filter_map(|(name, said)| Some((name, said.value()?)))
            .filter(|(_, value)| *value != Value::Nothing)
            .collect()
    }

    pub fn draws_the_pointer(
        &mut self,
        is_over_what_the_game_shows: bool,
        scale: Scale,
    ) -> Option<Arc<PointerPicture>> {
        let world = &mut self.game.world;
        let at = world
            .resource::<Pointing>()
            .at
            .filter(|_| is_over_what_the_game_shows);

        let pointer = world.resource_scope(|world, interface: Mut<'_, Interface>| {
            interface.points_with(world, at)
        });

        self.screen.draws_the_pointer(pointer.as_ref(), scale)
    }

    pub const fn hides_its_interface(&mut self, is_hidden: bool) {
        self.screen.is_hidden = is_hidden;
    }

    pub fn lays_its_interface(&mut self, world_in: Area, view: &View) -> Result<()> {
        let _lays = span("lay the interface");

        self.follow_how_the_interface_is_read();
        self.follow_the_language();
        self.follows_what_is_said(view);
        self.screen.shows(&mut self.game.world, world_in, view)?;
        self.draws_the_grounds(world_in, view, false);
        self.draws_what_is_beheld(world_in, view)?;
        self.draws_the_sketches(world_in, view)?;
        self.shows_its_console(world_in, view)?;
        self.opens_every_eye();
        self.screen
            .shows_captions(&mut self.captions, &self.game.world, world_in)
    }

    pub fn lays_its_whole_interface(&mut self, world_in: Area, view: &View) -> Result<()> {
        self.follows_what_is_said(view);
        self.screen
            .shows_once_all_is_there(&mut self.game.world, world_in, view)?;
        self.opens_every_eye();

        if !self.onlookers.is_empty() {
            self.wait_for_what_is_coming();
            self.screen
                .shows_once_all_is_there(&mut self.game.world, world_in, view)?;
        }

        self.draws_the_grounds(world_in, view, true);
        self.draws_what_is_beheld(world_in, view)?;
        self.draws_the_sketches(world_in, view)?;
        self.shows_its_console(world_in, view)?;
        self.screen
            .shows_captions(&mut self.captions, &self.game.world, world_in)
    }

    fn draws_the_grounds(&mut self, world_in: Area, view: &View, until_it_is_whole: bool) {
        if !self.grounds.is_shown() {
            return;
        }

        let _draws = span("draw where one walks");

        if self.is_still() {
            a_still_world_is_surveyed(&mut self.game.world, view.position, until_it_is_whole);
        }

        self.grounds.follow(&self.game.world, world_in, view);
    }

    pub(crate) fn reads(&self, title: String) -> Reading {
        let mut reading = reads_the_game(&self.game.world, title);

        self.sketched.is_told_with(&mut reading);
        self.beheld.is_told_with(&mut reading);
        self.captions.is_told_with(&mut reading);
        self.is_told_with_its_console(&mut reading);

        reading
    }

    fn draws_the_sketches(&mut self, world_in: Area, view: &View) -> Result<()> {
        let _draws = span("draw what scripts sketch");
        let how_it_is_read = (&self.speech_as_asked(), self.times_words_are_larger());

        self.sketched
            .follow(&self.game.world, (world_in, view), how_it_is_read)
    }

    pub fn shows_where_one_walks(&mut self, is_shown: bool) -> Result<()> {
        self.grounds.shows(is_shown)
    }

    fn speaking(&self) -> Vec<Speaking> {
        if self.is_still() {
            return self.speaking_at_the_moment();
        }

        let world = &self.game.world;

        self.films
            .speaking(world, |of| self.sounds.decibels_lost_to_captions(of))
            .into_iter()
            .chain(self.sounds.speaking(world))
            .collect()
    }

    fn follows_what_is_said(&mut self, view: &View) {
        let speaking = self.speaking();
        let asked = self.subtitling();
        let of_cutscenes = if self.is_still() {
            self.lines_at_the_moment()
        } else {
            lines_said(&self.game.world)
        };
        let of_stories = stories::lines_said(&self.game.world).iter().cloned();

        let lines: Vec<SaidIn> = of_cutscenes.into_iter().chain(of_stories).collect();

        self.captions.follow(
            (&speaking, &lines),
            view.position,
            asked,
            (self.words.speech(), self.words.subtitle_font()),
        );
        self.captions
            .notes(WaitNoted::of(&self.game.world, self.words.speech()));
    }

    pub fn subtitles_shown(&self) -> Vec<(String, Rect)> {
        self.captions.laid_in()
    }

    pub(crate) fn overlays(&self) -> impl Iterator<Item = Overlay<'_>> {
        let of_the_game = self.revealed().is_none().then(|| self.screen.overlay());

        self.grounds
            .overlay()
            .into_iter()
            .chain(of_the_game)
            .chain(self.audibly.overlays())
            .chain(self.beheld.overlays())
            .chain(self.sketched.overlays())
            .chain(self.overlay_of_its_console())
    }

    pub fn volumes(&self) -> Volumes {
        *self.game.world.resource::<Volumes>()
    }

    pub fn sound_at(&mut self, volumes: Volumes) {
        self.game.world.insert_resource(volumes);
    }

    pub(crate) fn keep_what_is_preferred(&mut self) {
        self.preferences.save();
    }

    pub const fn lit_by(&mut self, lighting: Option<Lighting>) {
        self.lit_by = lighting;
    }

    pub fn lit(&self) -> Lit {
        let chosen = self
            .lit_by
            .or_else(|| self.project.as_ref()?.project.lighting);

        match chosen {
            Some(Lighting::Rasterized) => Lit::Rasterized,
            Some(Lighting::Traced) | None => Lit::Traced,
        }
    }

    pub fn reveals(&mut self, reveal: Option<Reveal>) {
        self.game.world.insert_resource(Revealed(reveal));
    }

    pub fn revealed(&self) -> Option<Reveal> {
        self.game.world.resource::<Revealed>().0
    }

    pub fn views(&mut self) -> Vec<Named> {
        let Self { game, models, .. } = self;

        let world = &mut game.world;
        let flat = flat_of(world);
        let mut authored = world.query_filtered::<(
            Entity,
            &Id,
            Option<&Name>,
            &scene::View,
            &Standing,
            Option<&Shot>,
        ), EvenAtRest>();

        let mut authored: Vec<_> = authored.iter(world).collect();

        authored.sort_by_key(|(_, id, _, view, _, shot)| (shot.is_some(), view.rank, *id));

        let mut named: Vec<Named> = authored
            .into_iter()
            .map(|(eye, id, name, view, standing, _)| Named {
                name: name.map_or_else(|| id.to_string(), |name| name.0.clone()),
                view: as_it_pans_on_the_screen(
                    world,
                    eye,
                    flattened(
                        kept_in_focus(world, eye, view_of(view, standing)),
                        flat.as_ref(),
                    ),
                ),
            })
            .collect();

        let mut standing_models = world.query_filtered::<(
            Entity,
            &Id,
            &scene::Model,
            &Standing,
            Dressing<'_>,
        ), Without<Shard>>();

        let mut standing_models: Vec<_> = standing_models.iter(world).collect();

        standing_models.sort_by_key(|(_, id, ..)| *id);
        named.extend(
            standing_models
                .into_iter()
                .filter_map(|(entity, _, model, standing, dressing)| {
                    let model = as_meant(world, entity, model);

                    Some((models.worn_by(&model, Guise::of(dressing))?, standing))
                })
                .flat_map(|(held, standing)| held.seen(standing)),
        );

        named
    }

    pub fn view(&mut self, name: Option<&str>) -> Result<View> {
        let mut views = self.views().into_iter();
        let flat = flat_of(&self.game.world);

        match name {
            None => Ok(views.next().map_or_else(
                || {
                    flattened(
                        View {
                            position: DVec3::new(0.0, 1.7, 0.0),
                            toward: Vec3::NEG_Z,
                            up: Vec3::Y,
                            vertical_field: 0.9,
                            exposure: METERED,
                            white: None,
                            flat: None,
                            grade: Grading::NONE,
                            lens: Lens::NONE,
                            shutter: Shutter::NONE,
                        },
                        flat.as_ref(),
                    )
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
