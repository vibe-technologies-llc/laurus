use std::{fmt, sync::Arc};

use bevy_ecs::{change_detection::Tick, entity::Entity, query::With};
use glam::DVec3;
use laurus_asset::{Heights, Wanted};
use laurus_fuzz::Scratch;
use laurus_interface::{Sees, Style, Words};
use laurus_physics::{Basin, Basins};
use laurus_render::{ColoursIn, RoughnessIn};
use laurus_scene::{
    Decal, FlatShape, Fog, Ground, Id, Known, Lamp, Model, Murk, Part, River, Scene, Sprite,
    Tilemap, Water, Weather, Whole,
};
use parking_lot::Mutex;
use tracing::{
    Event, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{
    Layer,
    layer::{Context, SubscriberExt},
    registry,
};

use super::{Coloured, as_meant, colours_by_meaning};
use crate::{
    askers::{Ask, Askers},
    depths::Depths,
    game::{Game, STEP},
    interface::Pointing,
    models::{Guise, Shade},
    rivers::{self, rivers_shown},
    roots::Roots,
    sprites::tilemaps_shown,
    stage::{fog_as_led, murks_into},
    terrains::{Terrains, covers_of, dressed_cover},
    watch::Watcher,
    water::{Filled, dressed, filled, lies_in, look_of, waters_shown},
};

const WARNS: &str = r#"laurus = "scene"
version = 1

[entities.danger]
style.otherwise = "danger-otherwise"
words = { says = "", colour = [1.0, 0.25, 0.0] }

[entities.danger-otherwise]
style = {}
words = { says = "", colour = [0.0, 0.25, 1.0] }

[entities.plate]
style = {}
panel.colour = [0.5, 0.5, 0.0]

[entities.nothing]
style = {}

[entities.sprite]
sprite = { tint = [0.1, 0.1, 0.1], means = "danger" }

[entities.shape]
shape = { means = "danger" }

[entities.decal]
decal = { means = "danger" }

[entities.lamp]
lamp = { means = "danger" }

[entities.plated]
decal = { tint = [0.2, 0.2, 0.2], means = "plate" }

[entities.unknown]
decal = { tint = [0.2, 0.2, 0.2], means = "dangre" }

[entities.colourless]
decal = { tint = [0.2, 0.2, 0.2], means = "nothing" }
"#;

const OF_THE_WORLD: &str = r#"laurus = "scene"
version = 1

[fog]
colour = [0.2, 0.2, 0.2]
means = "danger"
visibility = 1000.0

[entities.danger]
style.otherwise = "danger-otherwise"
words = { says = "", colour = [1.0, 0.25, 0.0] }

[entities.danger-otherwise]
style = {}
words = { says = "", colour = [0.0, 0.25, 1.0] }

[entities.tiles]
place = {}
tilemap = { tileset = "slime.png", tint = [0.2, 0.2, 0.2], means = "danger", tiles = "1 1 1" }
solid.shape = "mesh"

[entities.pool]
place.at = [40.0, 0.0, 0.0]
water = { wide = 10.0, long = 10.0, ripples = 0.0, colour = [0.2, 0.2, 0.2], means = "danger" }

[entities.brook]
place = {}
river = { wide = 6.0, colour = [0.2, 0.2, 0.2], means = "danger" }

[entities.brook-1]
parent = "brook"
place.at = [100.0, 0.0, 0.0]
point.rank = 0

[entities.brook-2]
parent = "brook"
place.at = [120.0, 0.0, 0.0]
point.rank = 1

[entities.mist]
place = {}
murk = { colour = [0.2, 0.2, 0.2], means = "danger" }
"#;

const AS_MADE: [f32; 3] = [1.0, 0.25, 0.0];
const PARTED: [f32; 3] = [0.0, 0.25, 1.0];
const WRITTEN: [f32; 3] = [0.2, 0.2, 0.2];

fn begun() -> Game {
    let mut game = Game::default();

    let scene = Scene::read(WARNS, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    colours_by_meaning(&mut game.world);
    game
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

fn shown<P: Coloured>(game: &Game, name: &str, colour: impl Fn(&P) -> [f32; 3]) -> [f32; 3] {
    let entity = entity(game, name);
    let written = game.world.get::<P>(entity).expect("the part");

    colour(&as_meant(&game.world, entity, written))
}

fn of_the_four(game: &Game) -> [[f32; 3]; 4] {
    [
        shown::<Sprite>(game, "sprite", |sprite| sprite.tint),
        shown::<FlatShape>(game, "shape", |shape| shape.colour),
        shown::<Decal>(game, "decal", |decal| decal.tint),
        shown::<Lamp>(game, "lamp", |lamp| lamp.tint),
    ]
}

fn changed_at<P: Part + Coloured>(game: &Game, name: &str) -> Tick {
    game.world
        .entity(entity(game, name))
        .get_change_ticks::<P>()
        .expect("the part")
        .changed
}

#[test]
fn a_thing_takes_the_colour_its_meaning_has_and_the_colour_written_stays() {
    let game = begun();
    let sprite = entity(&game, "sprite");

    assert_eq!(of_the_four(&game), [AS_MADE; 4]);
    assert_eq!(
        game.world.get::<Sprite>(sprite).expect("a sprite").tint,
        [0.1; 3]
    );
    assert_eq!(
        shown::<Decal>(&game, "plated", |decal| decal.tint),
        [0.5, 0.5, 0.0]
    );
}

#[test]
fn a_person_who_asks_for_other_colours_is_shown_them_at_once() {
    let mut game = begun();

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);

    assert_eq!(of_the_four(&game), [PARTED; 4]);

    game.world.resource_mut::<Pointing>().sees = Sees::AsItIsMade;
    colours_by_meaning(&mut game.world);

    assert_eq!(of_the_four(&game), [AS_MADE; 4]);
}

#[test]
fn a_meaning_nothing_says_a_colour_for_leaves_the_written_one() {
    let game = begun();

    assert_eq!(
        shown::<Decal>(&game, "unknown", |decal| decal.tint),
        WRITTEN
    );
    assert_eq!(
        shown::<Decal>(&game, "colourless", |decal| decal.tint),
        WRITTEN
    );
}

#[test]
fn a_meaning_named_anew_or_taken_away_and_a_style_written_anew_are_followed() {
    let mut game = begun();

    let decal = entity(&game, "plated");
    let danger = entity(&game, "danger");
    let tint = |game: &Game| shown::<Decal>(game, "plated", |decal| decal.tint);

    let renamed = |game: &mut Game, means: &str| {
        means.clone_into(&mut game.world.get_mut::<Decal>(decal).expect("a decal").means);
        colours_by_meaning(&mut game.world);
    };

    renamed(&mut game, "danger");

    let named = tint(&game);

    game.world.get_mut::<Words>(danger).expect("words").colour = [0.0, 1.0, 0.0];
    colours_by_meaning(&mut game.world);

    let restyled = tint(&game);

    renamed(&mut game, "");

    let taken_away = tint(&game);

    game.world.entity_mut(danger).remove::<Style>();
    renamed(&mut game, "danger");

    assert_eq!(named, AS_MADE);
    assert_eq!(restyled, [0.0, 1.0, 0.0]);
    assert_eq!(taken_away, WRITTEN);
    assert_eq!(tint(&game), WRITTEN);
}

#[test]
fn nothing_is_touched_while_nothing_changes() {
    let mut game = begun();

    colours_by_meaning(&mut game.world);

    let before = changed_at::<Sprite>(&game, "sprite");

    game.world.clear_trackers();
    colours_by_meaning(&mut game.world);
    colours_by_meaning(&mut game.world);

    assert_eq!(changed_at::<Sprite>(&game, "sprite"), before);
}

#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<String>>>);

struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

impl<S: Subscriber> Layer<S> for Warnings {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut message = Message(String::new());

        event.record(&mut message);
        self.0.lock().push(message.0);
    }
}

impl Warnings {
    fn times(&self, said: &str) -> usize {
        self.0
            .lock()
            .iter()
            .filter(|message| message.contains(said))
            .count()
    }
}

struct OfTheWorld {
    tilemap: [f32; 3],
    water: [f32; 3],
    under_water: [f32; 3],
    river: [f32; 3],
    under_the_river: [f32; 3],
    fog: [f32; 3],
    murk: [f32; 3],
}

fn played_of_the_world(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game.advance(STEP);
    colours_by_meaning(&mut game.world);
    game
}

fn scene_wide(game: &mut Game) -> Entity {
    game.world
        .query_filtered::<Entity, With<Whole>>()
        .single(&game.world)
        .expect("the scene's own")
}

fn fog_shown(game: &mut Game, weather: Option<&Weather>) -> laurus_render::Fog {
    let whole = scene_wide(game);
    let fog = game.world.get::<Fog>(whole).expect("fog");

    fog_as_led(&game.world, (whole, fog), weather)
}

fn of_the_world(game: &mut Game) -> OfTheWorld {
    let tilemap = tilemaps_shown(&mut game.world)
        .into_values()
        .map(|(tilemap, _)| tilemap.tint)
        .next()
        .expect("a tilemap");
    let water = waters_shown(&mut game.world)
        .into_iter()
        .map(|(_, water, _)| dressed(&filled(&water)).colour.factor)
        .next()
        .expect("water");
    let river = rivers_shown(&mut game.world)
        .into_iter()
        .map(|(_, river, _)| dressed(&rivers::filled(&river)).colour.factor)
        .next()
        .expect("a river");

    let depths = Depths::of(&mut game.world);
    let under = |at| {
        depths
            .murk_seen_from(&game.world, at)
            .expect("under it")
            .reflects
            .to_array()
    };
    let under_water = under(DVec3::new(40.0, -1.0, 0.0));
    let under_the_river = under(DVec3::new(110.0, -0.5, 0.0));

    let mut murks = Vec::new();

    murks_into(&mut game.world, &mut murks);

    OfTheWorld {
        tilemap,
        water: [water[0], water[1], water[2]],
        under_water,
        river: [river[0], river[1], river[2]],
        under_the_river,
        fog: fog_shown(game, None).reflects.to_array(),
        murk: murks[0].reflects.to_array(),
    }
}

fn murk_of_water_coloured(colour: [f32; 3]) -> [f32; 3] {
    Filled {
        colour,
        ..filled(&Water::default())
    }
    .murk(0.0)
    .reflects
    .to_array()
}

fn all_are_coloured(game: &mut Game, colour: [f32; 3]) {
    let shown = of_the_world(game);

    assert_eq!(shown.tilemap, colour, "tilemap");
    assert_eq!(shown.water, colour, "water");
    assert_eq!(
        shown.under_water,
        murk_of_water_coloured(colour),
        "under water"
    );
    assert_eq!(shown.river, colour, "river");
    assert_eq!(
        shown.under_the_river,
        murk_of_water_coloured(colour),
        "under the river"
    );
    assert_eq!(shown.fog, colour, "fog");
    assert_eq!(shown.murk, colour, "murk");
}

#[test]
fn water_fog_and_tiles_take_the_colour_meant_and_follow_one_who_parts_colours() {
    let mut game = played_of_the_world(OF_THE_WORLD);

    all_are_coloured(&mut game, AS_MADE);

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);

    all_are_coloured(&mut game, PARTED);
}

#[test]
fn water_fog_and_tiles_have_the_written_colour_back_as_the_style_goes() {
    let mut game = played_of_the_world(OF_THE_WORLD);

    let danger = entity(&game, "danger");

    game.world.entity_mut(danger).remove::<Style>();
    colours_by_meaning(&mut game.world);

    all_are_coloured(&mut game, WRITTEN);
}

#[test]
fn water_fog_and_tiles_keep_the_written_colour_where_the_name_is_no_style_and_it_is_logged_once() {
    let warnings = Warnings::default();
    let _listens = tracing::subscriber::set_default(registry().with(warnings.clone()));

    let mut game =
        played_of_the_world(&OF_THE_WORLD.replace(r#"means = "danger""#, r#"means = "dangre""#));

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);
    colours_by_meaning(&mut game.world);

    all_are_coloured(&mut game, WRITTEN);

    assert_eq!(
        warnings.times("a colour is meant by no style that says one"),
        5
    );
}

#[test]
fn fog_that_weather_leads_is_mixed_from_the_colour_meant() {
    let mut game = played_of_the_world(OF_THE_WORLD);
    let storm = Weather {
        rain: 1.0,
        visibility: 100.0,
        ..Weather::default()
    };

    let clear = fog_shown(&mut game, None);
    let led = fog_shown(&mut game, Some(&storm));

    assert!(led.lost_a_metre > clear.lost_a_metre);
    assert_eq!(led.reflects.to_array(), AS_MADE);
}

#[test]
fn a_style_that_changes_neither_marks_a_tilemap_nor_water_as_changed_so_no_solid_is_laid_again() {
    let mut game = played_of_the_world(OF_THE_WORLD);

    let ticks = |game: &Game| {
        [
            changed_at::<Tilemap>(game, "tiles"),
            changed_at::<Water>(game, "pool"),
            changed_at::<River>(game, "brook"),
            changed_at::<Murk>(game, "mist"),
        ]
    };

    game.world.clear_trackers();

    let before = ticks(&game);

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);

    assert_eq!(of_the_world(&mut game).tilemap, PARTED);
    assert_eq!(ticks(&game), before);
}

#[test]
fn a_colour_written_while_a_meaning_holds_is_hidden_and_shows_once_the_style_goes() {
    const WRITTEN_SINCE: [f32; 3] = [0.6, 0.1, 0.6];

    let mut game = played_of_the_world(OF_THE_WORLD);

    let whole = scene_wide(&mut game);
    let [tiles, pool, brook, mist, danger] =
        ["tiles", "pool", "brook", "mist", "danger"].map(|name| entity(&game, name));

    let world = &mut game.world;

    world.get_mut::<Tilemap>(tiles).expect("tiles").tint = WRITTEN_SINCE;
    world.get_mut::<Water>(pool).expect("water").colour = WRITTEN_SINCE;
    world.get_mut::<River>(brook).expect("a river").colour = WRITTEN_SINCE;
    world.get_mut::<Fog>(whole).expect("fog").colour = WRITTEN_SINCE;
    world.get_mut::<Murk>(mist).expect("a murk").colour = WRITTEN_SINCE;
    colours_by_meaning(world);

    all_are_coloured(&mut game, AS_MADE);

    game.world.entity_mut(danger).remove::<Style>();
    colours_by_meaning(&mut game.world);

    all_are_coloured(&mut game, WRITTEN_SINCE);
}

const OF_THE_REST: &str = r#"laurus = "scene"
version = 1

[entities.danger]
style.otherwise = "danger-otherwise"
words = { says = "", colour = [1.0, 0.25, 0.0] }

[entities.danger-otherwise]
style = {}
words = { says = "", colour = [0.0, 0.25, 1.0] }

[entities.rested]
style.rests_on = "danger"

[entities.thing]
place = {}
model = { file = "box.glb", tint = [0.2, 0.2, 0.2], means = "danger" }
solid.shape = "mesh"

[entities.rested-thing]
place = {}
model = { file = "rested.glb", tint = [0.2, 0.2, 0.2], means = "rested" }

[entities.hill]
place = {}
terrain = { heights = "hills.png", across = 32.0, rises = 4.0 }
solid.shape = "mesh"

[entities.turf]
parent = "hill"
ground = { over = 0, tint = [0.2, 0.2, 0.2], means = "danger" }

[entities.rested-turf]
parent = "hill"
ground = { over = 1, tint = [0.2, 0.2, 0.2], means = "rested" }

[entities.tank]
place.at = [0.0, 2.0, 0.0]
basin = { size = [4.0, 4.0, 4.0], holds = 32.0, colour = [0.2, 0.2, 0.2], means = "danger" }

[entities.sluice]
parent = "tank"
place.at = [0.0, -1.0, -2.0]
opening = { wide = 1.0, high = 1.0, open = 1.0 }

[entities.rested-tank]
place.at = [20.0, 2.0, 0.0]
basin = { size = [4.0, 4.0, 4.0], holds = 32.0, colour = [0.2, 0.2, 0.2], means = "rested" }
"#;

const WITHOUT_MEANS: &str = r#"laurus = "scene"
version = 1

[entities.hill]
place = {}
terrain = { heights = "hills.png" }

[entities.tank]
basin = { colour = [0.2, 0.3, 0.4], holds = 12.0 }
place = {}

[entities.thing]
model = { file = "box.glb", tint = [0.2, 0.3, 0.4] }
place = {}

[entities.turf]
parent = "hill"
ground = { tint = [0.2, 0.3, 0.4] }
"#;

struct OfTheRest {
    model: Shade,
    rested_model: Shade,
    cover: [f32; 3],
    rested_cover: [f32; 3],
    basin: [f32; 3],
    rested_basin: [f32; 3],
    under_basin: [f32; 3],
    under_rested_basin: [f32; 3],
    fall: [f32; 3],
}

fn played_of_the_rest(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game.advance(STEP);
    game.advance(STEP);
    colours_by_meaning(&mut game.world);
    Askers::catch_up_with(&mut game.world);
    game
}

fn shade_of(colour: [f32; 3], guise: Guise) -> Shade {
    Shade::of(
        &Model {
            tint: colour,
            ..Model::default()
        },
        guise,
    )
}

fn of_the_rest(game: &mut Game) -> OfTheRest {
    Askers::catch_up_with(&mut game.world);

    let ask_shade = |named: &str| {
        game.world
            .resource::<Askers>()
            .asks()
            .find_map(|(ask, _)| match ask {
                Ask::Seen { file, shade, .. } if file == named => Some(*shade),
                _ => None,
            })
            .expect("model asked")
    };
    let model = ask_shade("box.glb");
    let rested_model = ask_shade("rested.glb");

    let hill = entity(game, "hill");
    let covers = covers_of(&game.world, hill);
    let cover_colour = |index: usize| {
        let material = dressed_cover(
            &covers[index],
            [None; 3],
            ColoursIn::Bt709,
            RoughnessIn::Green,
        );

        [
            material.colour.factor[0],
            material.colour.factor[1],
            material.colour.factor[2],
        ]
    };
    let cover = cover_colour(0);
    let rested_cover = cover_colour(1);

    let basin_sheet = |named: &str| {
        let room_entity = entity(game, named);
        let written = game.world.get::<Basin>(room_entity).expect("a basin");
        let room = game
            .world
            .resource::<Basins>()
            .of(room_entity)
            .expect("a room");

        let water = lies_in(&as_meant(&game.world, room_entity, written), room);
        let factor = dressed(&filled(&water)).colour.factor;

        [factor[0], factor[1], factor[2]]
    };
    let basin = basin_sheet("tank");
    let rested_basin = basin_sheet("rested-tank");

    let depths = Depths::of(&mut game.world);
    let under = |at| {
        depths
            .murk_seen_from(&game.world, at)
            .expect("under basin")
            .reflects
            .to_array()
    };
    let under_basin = under(DVec3::new(0.0, 0.5, 0.0));
    let under_rested_basin = under(DVec3::new(20.0, 0.5, 0.0));

    let (_, ran) = game
        .world
        .resource::<Basins>()
        .streams()
        .next()
        .expect("a stream out of the tank");
    let fall = look_of(ran, &game.world, 1.0).expect("a fall").colour;

    OfTheRest {
        model,
        rested_model,
        cover,
        rested_cover,
        basin,
        rested_basin,
        under_basin,
        under_rested_basin,
        fall,
    }
}

fn murk_of_basin_coloured(colour: [f32; 3]) -> [f32; 3] {
    let basin = Basin {
        colour,
        ..Basin::default()
    };

    Filled {
        colour: basin.colour,
        clear: basin.clear,
        murky: basin.murky,
        ripples: basin.ripples,
        runs: None,
    }
    .murk(0.0)
    .reflects
    .to_array()
}

fn rest_are_coloured(game: &mut Game, colour: [f32; 3]) {
    let shown = of_the_rest(game);

    assert_eq!(shown.model, shade_of(colour, Guise::Whole), "model");
    assert_eq!(
        shown.rested_model,
        shade_of(colour, Guise::Whole),
        "rested model"
    );
    assert_eq!(shown.cover, colour, "cover");
    assert_eq!(shown.rested_cover, colour, "rested cover");
    assert_eq!(shown.basin, colour, "basin");
    assert_eq!(shown.rested_basin, colour, "rested basin");
    assert_eq!(
        shown.under_basin,
        murk_of_basin_coloured(colour),
        "under basin"
    );
    assert_eq!(
        shown.under_rested_basin,
        murk_of_basin_coloured(colour),
        "under rested basin"
    );
    assert_eq!(shown.fall, colour, "fall");
}

#[test]
fn models_grounds_and_basins_take_the_colour_meant_including_what_a_style_rests_on_and_follow_one_who_parts_colours()
 {
    let mut game = played_of_the_rest(OF_THE_REST);

    rest_are_coloured(&mut game, AS_MADE);

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);

    rest_are_coloured(&mut game, PARTED);
}

#[test]
fn models_grounds_and_basins_have_the_written_colour_back_as_the_style_goes() {
    let mut game = played_of_the_rest(OF_THE_REST);

    let danger = entity(&game, "danger");

    game.world.entity_mut(danger).remove::<Style>();
    colours_by_meaning(&mut game.world);

    rest_are_coloured(&mut game, WRITTEN);
}

#[test]
fn models_grounds_and_basins_keep_the_written_colour_where_the_name_is_no_style_and_it_is_logged_once()
 {
    let warnings = Warnings::default();
    let _listens = tracing::subscriber::set_default(registry().with(warnings.clone()));

    let broken = OF_THE_REST
        .replace(r#"means = "danger""#, r#"means = "dangre""#)
        .replace(r#"means = "rested""#, r#"means = "dangre""#);

    let mut game = played_of_the_rest(&broken);

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);
    colours_by_meaning(&mut game.world);

    rest_are_coloured(&mut game, WRITTEN);

    assert_eq!(
        warnings.times("a colour is meant by no style that says one"),
        6
    );
}

#[test]
fn a_colour_written_on_a_model_ground_or_basin_while_a_meaning_holds_is_hidden_and_shows_once_the_style_goes()
 {
    const WRITTEN_SINCE: [f32; 3] = [0.6, 0.1, 0.6];

    let mut game = played_of_the_rest(OF_THE_REST);

    let [
        thing,
        rested_thing,
        turf,
        rested_turf,
        tank,
        rested_tank,
        danger,
    ] = [
        "thing",
        "rested-thing",
        "turf",
        "rested-turf",
        "tank",
        "rested-tank",
        "danger",
    ]
    .map(|name| entity(&game, name));

    let world = &mut game.world;

    world.get_mut::<Model>(thing).expect("a model").tint = WRITTEN_SINCE;
    world.get_mut::<Model>(rested_thing).expect("a model").tint = WRITTEN_SINCE;
    world.get_mut::<Ground>(turf).expect("a ground").tint = WRITTEN_SINCE;
    world.get_mut::<Ground>(rested_turf).expect("a ground").tint = WRITTEN_SINCE;
    world.get_mut::<Basin>(tank).expect("a basin").colour = WRITTEN_SINCE;
    world.get_mut::<Basin>(rested_tank).expect("a basin").colour = WRITTEN_SINCE;
    colours_by_meaning(world);

    rest_are_coloured(&mut game, AS_MADE);

    game.world.entity_mut(danger).remove::<Style>();
    colours_by_meaning(&mut game.world);

    rest_are_coloured(&mut game, WRITTEN_SINCE);
}

#[test]
fn a_change_of_meaning_marks_neither_model_ground_nor_basin_as_changed_and_floods_no_room_anew() {
    let mut game = played_of_the_rest(OF_THE_REST);

    let ticks = |game: &Game| {
        [
            changed_at::<Model>(game, "thing"),
            changed_at::<Ground>(game, "turf"),
            changed_at::<Basin>(game, "tank"),
        ]
    };
    let tank = entity(&game, "tank");
    let level_before = game
        .world
        .resource::<Basins>()
        .of(tank)
        .expect("a room")
        .level();

    game.world.clear_trackers();

    let before = ticks(&game);

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);

    rest_are_coloured(&mut game, PARTED);

    assert_eq!(ticks(&game), before);
    assert_eq!(
        game.world
            .resource::<Basins>()
            .of(tank)
            .expect("a room")
            .level(),
        level_before
    );
}

#[test]
fn a_change_of_meaning_on_a_ground_cuts_no_tile_and_lays_no_solid_anew() {
    let scratch = Scratch::named("laurus-meanings-ground");
    let heights = Heights::made(33, 33, |x, z| {
        0.4 + 0.1 * (x as f32 * 0.2).sin() + 0.1 * (z as f32 * 0.2).cos()
    });

    scratch.write("hills.png", &heights.as_png());

    let roots = Roots::of(&scratch.path("scene.toml"), None, scratch.folder());
    let watcher = Watcher::within(roots.clone());

    let mut terrains =
        Terrains::kept_in(scratch.path("library"), roots, &watcher, Wanted::default());
    let mut game = played_of_the_rest(OF_THE_REST);

    let hill = entity(&game, "hill");

    terrains.follow_with_no_picture(&mut game.world);

    let ground_before = Arc::clone(terrains.ground_of(hill).expect("a ground"));

    game.world.resource_mut::<Pointing>().sees = Sees::Otherwise;
    colours_by_meaning(&mut game.world);
    terrains.follow_with_no_picture(&mut game.world);

    let ground_after = terrains.ground_of(hill).expect("a ground");

    assert!(Arc::ptr_eq(&ground_before, ground_after));
    assert_eq!(covers_of(&game.world, hill)[0].tint, PARTED);
}

#[test]
fn a_scene_without_means_on_model_ground_or_basin_writes_as_before_and_one_with_means_round_trips()
{
    let game = Game::default();
    let registry = game.registry();

    let plain = Scene::read(WITHOUT_MEANS, registry).expect("plain scene");
    let written_plain = plain.written(registry);

    assert_eq!(written_plain, WITHOUT_MEANS);
    assert!(!written_plain.contains("means"));

    let with_means = Scene::read(OF_THE_REST, registry).expect("scene with means");
    let written_means = with_means.written(registry);
    let read_again = Scene::read(&written_means, registry).expect("re-reads with means");

    let danger = Id::new("danger").expect("id");
    let named_on = |name: &str| {
        let written = &read_again.entities[&Id::new(name).expect("id")];

        registry
            .entities_named_in(&written.parts)
            .collect::<Vec<_>>()
    };

    assert_eq!(named_on("thing"), vec![("model", "means", danger.clone())]);
    assert_eq!(named_on("turf"), vec![("ground", "means", danger.clone())]);
    assert_eq!(named_on("tank"), vec![("basin", "means", danger)]);
}
