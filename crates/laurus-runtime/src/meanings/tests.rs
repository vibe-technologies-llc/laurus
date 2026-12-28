use std::{fmt, sync::Arc};

use bevy_ecs::{change_detection::Tick, entity::Entity, query::With};
use glam::DVec3;
use laurus_interface::{Sees, Style, Words};
use laurus_scene::{
    Decal, FlatShape, Fog, Id, Known, Lamp, Murk, Part, River, Scene, Sprite, Tilemap, Water,
    Weather, Whole,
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
    depths::Depths,
    game::{Game, STEP},
    interface::Pointing,
    rivers::{self, rivers_shown},
    sprites::tilemaps_shown,
    stage::{fog_as_led, murks_into},
    water::{Filled, dressed, filled, waters_shown},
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
