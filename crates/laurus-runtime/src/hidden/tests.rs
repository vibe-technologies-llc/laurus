mod at_rest;

use std::{
    path::Path,
    time::{Duration, Instant},
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    world::{EntityWorldMut, World},
};
use glam::{DVec3, Vec3};
use laurus_asset::Wanted;
use laurus_physics::{Basin, Past, Physics};
use laurus_scene::{
    Decal, Hidden, Id, Known, Lamp, Model, Murk, Particles, Patch, Place, Resting, River, Scene,
    Sprite, Standing, Strewn, Terrain, Tilemap, Water,
};
use laurus_script::Scripts;

use super::{is_far_from_all, is_in_sight, is_near_again};
use crate::{
    depths::Depths,
    films::Video,
    game::{Game, STEP},
    lamps::PatternsOfLamps,
    particles::emitters_into,
    regions::Afar,
    roots::Roots,
    stage::{lamps_into, murks_into},
    watch::Watcher,
};

const COUNTS: &str = "counts.rhai";
const COUNTS_ITS_STEPS: &str = "
let steps = 0;

fn each_step(seconds) {
    steps += 1;
    me.place.at = vec(0, steps, 0);
}
";

const OF_EVERY_KIND: &str = r#"
laurus = "scene"
version = 1

[entities.shed]
place = {}

[entities.lamp]
parent = "shed"
place = {}
lamp = {}

[entities.murk]
parent = "shed"
place = {}
murk = {}

[entities.smoke]
parent = "shed"
place = {}
particles = {}

[entities.pool]
parent = "shed"
place.at = [0.0, 2.0, 0.0]
water = { wide = 10.0, long = 10.0, ripples = 0.0 }

[entities.tank]
parent = "shed"
place.at = [30.0, 1.0, 0.0]
basin = { size = [4.0, 6.0, 4.0], holds = 32.0 }

[entities.brook]
parent = "shed"
place = {}
river = { wide = 6.0, deep = 1.5 }

[entities.brook-1]
parent = "brook"
place.at = [100.0, 0.0, 0.0]
point.rank = 0

[entities.brook-2]
parent = "brook"
place.at = [110.0, 0.0, 0.0]
point.rank = 1

[entities.brook-3]
parent = "brook"
place.at = [120.0, 0.0, 0.0]
point.rank = 2
"#;

pub fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

pub fn named(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("an entity of this id")
}

fn turned(game: &mut Game, entity: Entity, is_hidden: bool) {
    game.world
        .entity_mut(entity)
        .get_mut::<Hidden>()
        .expect("a hidden part")
        .is_hidden = is_hidden;
    game.advance(Duration::ZERO);
}

fn in_sight(game: &Game, all: &[Entity]) -> Vec<bool> {
    all.iter()
        .map(|entity| is_in_sight(&game.world, *entity))
        .collect()
}

fn under(game: &mut Game, above: Option<Entity>) -> Entity {
    let mut spawned = game.world.spawn((Place::default(), Standing::default()));

    if let Some(above) = above {
        spawned.insert(ChildOf(above));
    }

    spawned.id()
}

#[test]
fn what_is_hidden_hides_all_that_hangs_from_it_however_deep_and_shows_it_again() {
    let mut game = Game::default();

    let root = under(&mut game, None);
    let middle = under(&mut game, Some(root));
    let leaf = under(&mut game, Some(middle));
    let beside = under(&mut game, None);

    let all = [root, middle, leaf, beside];

    game.world.entity_mut(root).insert(Hidden::default());
    game.advance(Duration::ZERO);

    let hidden = in_sight(&game, &all);

    turned(&mut game, root, false);

    let turned_off = in_sight(&game, &all);

    turned(&mut game, root, true);

    let turned_on = in_sight(&game, &all);

    game.world.entity_mut(root).remove::<Hidden>();
    game.advance(Duration::ZERO);

    assert_eq!(hidden, [false, false, false, true]);
    assert_eq!(turned_off, [true; 4]);
    assert_eq!(turned_on, hidden);
    assert_eq!(in_sight(&game, &all), [true; 4]);
}

#[test]
fn a_thing_hidden_twice_shows_once_both_let_it() {
    let mut game = Game::default();

    let root = under(&mut game, None);
    let middle = under(&mut game, Some(root));
    let leaf = under(&mut game, Some(middle));

    let all = [root, middle, leaf];

    game.world.entity_mut(root).insert(Hidden::default());
    game.world.entity_mut(middle).insert(Hidden::default());
    game.advance(Duration::ZERO);
    turned(&mut game, root, false);

    let by_the_inner = in_sight(&game, &all);

    turned(&mut game, middle, false);

    assert_eq!(by_the_inner, [true, false, false]);
    assert_eq!(in_sight(&game, &all), [true; 3]);
}

#[test]
fn what_is_hung_under_a_hidden_thing_hides_and_what_is_taken_out_shows_in_any_order() {
    let mut game = Game::default();

    let hidden = under(&mut game, None);

    game.world.entity_mut(hidden).insert(Hidden::default());
    game.advance(Duration::ZERO);

    let top = under(&mut game, None);
    let below = under(&mut game, Some(top));

    let all = [top, below];

    game.world.entity_mut(top).insert(ChildOf(hidden));

    let late = under(&mut game, Some(below));

    game.advance(Duration::ZERO);

    let hung = in_sight(&game, &all);
    let hung_after = is_in_sight(&game.world, late);

    game.world.entity_mut(top).remove::<ChildOf>();
    game.advance(Duration::ZERO);

    let let_go = in_sight(&game, &all);

    game.world.entity_mut(top).insert(ChildOf(hidden));
    game.advance(Duration::ZERO);

    let elsewhere = under(&mut game, None);

    game.world.entity_mut(top).insert(ChildOf(elsewhere));
    game.advance(Duration::ZERO);

    assert_eq!(hung, [false; 2]);
    assert!(!hung_after);
    assert_eq!(let_go, [true; 2]);
    assert_eq!(in_sight(&game, &all), [true; 2]);
    assert!(is_in_sight(&game.world, late));
}

#[test]
fn a_region_that_comes_near_shows_nothing_hidden_and_what_shows_again_stays_out_while_it_is_far() {
    let mut game = Game::default();

    let hidden = under(&mut game, None);
    let plain = under(&mut game, None);

    let all = [hidden, plain];

    game.world.entity_mut(hidden).insert(Hidden::default());
    game.advance(Duration::ZERO);

    let goes_far = |world: &mut World| all.map(|entity| is_far_from_all(world, entity));
    let comes_near = |world: &mut World| all.map(|entity| is_near_again(world, entity));

    goes_far(&mut game.world);

    let far = in_sight(&game, &all);

    comes_near(&mut game.world);

    let near = in_sight(&game, &all);

    goes_far(&mut game.world);
    turned(&mut game, hidden, false);

    let shown_while_far = in_sight(&game, &all);

    comes_near(&mut game.world);

    assert_eq!(far, [false; 2]);
    assert_eq!(near, [false, true]);
    assert_eq!(shown_while_far, [false; 2]);
    assert_eq!(in_sight(&game, &all), [true; 2]);
    assert!(game.world.get::<Afar>(hidden).is_none());
}

#[test]
fn a_still_world_hides_as_one_that_is_played() {
    let mut game = Game::default();

    let root = under(&mut game, None);
    let leaf = under(&mut game, Some(root));

    game.world.entity_mut(root).insert(Hidden::default());
    game.stand();

    let hidden = in_sight(&game, &[root, leaf]);

    game.world
        .get_mut::<Hidden>(root)
        .expect("a hidden part")
        .is_hidden = false;
    game.stand();

    assert_eq!(hidden, [false; 2]);
    assert_eq!(in_sight(&game, &[root, leaf]), [true; 2]);
}

#[test]
fn no_lamp_murk_smoke_or_water_that_is_hidden_is_staged_and_each_comes_back() {
    let mut game = begun(OF_EVERY_KIND);

    let shed = named(&game, "shed");
    let nowhere = Path::new("no-folder-at-all");
    let of_lamps = PatternsOfLamps::kept_in(
        nowhere.to_owned(),
        Roots::of(nowhere, None, nowhere),
        &Watcher::default(),
        Wanted::default(),
    );
    let staged = |game: &mut Game| {
        let mut lamps = Vec::new();
        let mut murks = Vec::new();
        let mut emitters = Vec::new();

        lamps_into(&mut game.world, &of_lamps, &mut lamps);
        murks_into(&mut game.world, &mut murks);
        emitters_into(&mut game.world, |_, _| None, &mut emitters);

        let depths = Depths::of(&mut game.world);
        let is_wet = |at: [f64; 3]| depths.face_over(&game.world, DVec3::from(at)).is_some();
        let wet = [[0.0, 1.0, 0.0], [30.0, -1.5, 0.0], [110.0, -0.5, 1.0]].map(is_wet);

        (lamps.len(), murks.len(), emitters.len(), wet)
    };

    game.advance(STEP);

    let before = staged(&mut game);

    game.world.entity_mut(shed).insert(Hidden::default());
    game.advance(STEP);

    let hidden = staged(&mut game);

    turned(&mut game, shed, false);

    assert_eq!(before, (1, 1, 1, [true; 3]));
    assert_eq!(hidden, (0, 0, 0, [false; 3]));
    assert_eq!(staged(&mut game), before);
}

fn is_drawn_by<T: Component + Default>(game: &mut Game) -> [usize; 3] {
    fn seen<T: Component>(game: &mut Game) -> usize {
        let mut all = game.world.query_filtered::<Entity, With<T>>();

        all.iter(&game.world)
            .filter(|entity| is_in_sight(&game.world, *entity))
            .count()
    }

    let holds = under(game, None);
    let one = under(game, Some(holds));

    game.world.entity_mut(one).insert(T::default());
    game.advance(Duration::ZERO);

    let before = seen::<T>(game);

    game.world.entity_mut(holds).insert(Hidden::default());
    game.advance(Duration::ZERO);

    let hidden = seen::<T>(game);

    turned(game, holds, false);

    [before, hidden, seen::<T>(game)]
}

#[test]
fn every_kind_that_is_drawn_is_marked_where_what_it_hangs_from_is_hidden() {
    let mut game = Game::default();

    let of_each_kind = [
        is_drawn_by::<Model>,
        is_drawn_by::<Sprite>,
        is_drawn_by::<Tilemap>,
        is_drawn_by::<Terrain>,
        is_drawn_by::<Strewn>,
        is_drawn_by::<Water>,
        is_drawn_by::<River>,
        is_drawn_by::<Basin>,
        is_drawn_by::<Lamp>,
        is_drawn_by::<Murk>,
        is_drawn_by::<Patch>,
        is_drawn_by::<Decal>,
        is_drawn_by::<Particles>,
        is_drawn_by::<Video>,
    ];

    for of_a_kind in of_each_kind {
        assert_eq!(of_a_kind(&mut game), [1, 0, 1]);
    }
}

#[test]
fn a_hidden_wall_still_bars_and_its_script_goes_on() {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read(COUNTS, COUNTS_ITS_STEPS)
        .expect("a script");

    let scene = Scene::read(
        r#"
laurus = "scene"
version = 1

[entities.wall]
place = {}
solid = { size = [4.0, 200.0, 1.0] }
script = { file = "counts.rhai" }
hidden = {}
"#,
        game.registry(),
    )
    .expect("a scene");

    game.begin(&scene).expect("it begins");

    for _ in 0..10 {
        game.advance(STEP);
    }

    let wall = named(&game, "wall");
    let met = game.world.resource::<Physics>().ray(
        DVec3::new(0.0, 0.0, 5.0),
        Vec3::NEG_Z,
        10.0,
        Past::default(),
    );

    assert!(!is_in_sight(&game.world, wall));
    assert!(met.is_some());
    assert!(game.world.get::<Place>(wall).expect("a place").at[1] >= 9.0);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_hiding_costs_in_a_world_of_ten_thousand() {
    const MANY: usize = 10_000;
    const HIDDEN: usize = 1_000;
    const RUNS: u32 = 1_000;

    let mut game = Game::default();

    let root = under(&mut game, None);

    for at in 0..MANY {
        let above = (at < HIDDEN).then_some(root);
        let entity = under(&mut game, above);

        game.world.entity_mut(entity).insert(Sprite::default());
    }

    game.advance(Duration::ZERO);

    let begun = Instant::now();

    for _ in 0..RUNS {
        super::what_is_told_to_goes(&mut game.world);
    }

    let with_nothing_hidden = begun.elapsed() / RUNS;

    let mut turns = |turned: &dyn Fn(&mut EntityWorldMut<'_>)| {
        turned(&mut game.world.entity_mut(root));

        let begun = Instant::now();

        super::what_is_told_to_goes(&mut game.world);
        begun.elapsed()
    };

    let hiding = turns(&|root| {
        root.insert(Hidden::default());
    });
    let showing = turns(&|root| {
        root.remove::<Hidden>();
    });
    let resting = turns(&|root| {
        root.insert(Resting::default());
    });
    let waking = turns(&|root| {
        root.remove::<Resting>();
    });

    println!(
        "{MANY} entities: {with_nothing_hidden:?} a time with nothing hidden; {HIDDEN} of them: \
         {hiding:?} to hide, {showing:?} to show, {resting:?} to rest, {waking:?} to wake"
    );
}
