use bevy_ecs::{change_detection::Tick, entity::Entity};
use laurus_interface::{Sees, Style, Words};
use laurus_scene::{Decal, FlatShape, Id, Known, Lamp, Part, Scene, Sprite};

use super::{Coloured, as_meant, colours_by_meaning};
use crate::{game::Game, interface::Pointing};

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
