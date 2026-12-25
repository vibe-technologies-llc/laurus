use std::collections::BTreeSet;

use glam::{DVec3, Vec3};
use laurus_navigation::{By, TileAt};
use laurus_physics::Moving;
use laurus_scene::Scene;

use super::{A_SIXTIETH, Navigation, after_steps, at, entity, has_arrived, until};
use crate::{
    game::Game,
    navigation::{Headings, Navigates},
};

const A_CORRIDOR_WITH_A_DOOR: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [30.0, 1.0, 20.0]

[entities.left]
place.at = [0.0, 1.5, -1.65]
solid.size = [20.0, 3.0, 0.3]

[entities.right]
place.at = [0.0, 1.5, 1.65]
solid.size = [20.0, 3.0, 0.3]

[entities.hinge]
place = { at = [0.0, 1.02, -1.45], bearing = 90.0 }
hinge = { least = -170.0, most = 170.0 }

[entities.door]
parent = "hinge"
place.at = [0.65, 0.0, 0.0]
solid.size = [1.2, 2.0, 0.08]
body.kilograms = 40.0
"#;

const WHO_WALKS_EAST: &str = r#"
[entities.guard]
place.at = [-8.0, 0.02, -1.0]
walker = {}
navigates.to = [8.0, 0.0, -1.0]
"#;

const WHO_STAYS_BEHIND: &str = r#"
[entities.guard]
place.at = [-8.0, 0.02, -1.0]
walker = {}
navigates = {}
"#;

const A_HOUSE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [30.0, 1.0, 12.0]

[entities.left]
place.at = [-8.05, 1.5, 0.0]
solid.size = [15.0, 3.0, 0.3]

[entities.right]
place.at = [8.05, 1.5, 0.0]
solid.size = [15.0, 3.0, 0.3]

[entities.hinge]
place.at = [-0.52, 1.02, 0.0]
hinge = { least = -170.0, most = 170.0 }

[entities.way-in]
place.at = [0.0, 0.0, 1.0]
crossing = { to = [0.0, 0.0, -2.0], by = "door" }

[entities.guard]
place.at = [0.5, 0.02, 4.0]
walker = {}
navigates.to = [0.5, 0.0, -4.0]
"#;

const ITS_LEAF: &str = r#"
[entities.door]
parent = "hinge"
place.at = [0.52, 0.0, 0.0]
solid.size = [1.0, 2.0, 0.08]
body.kilograms = 40.0
"#;

const BESIDE_THE_OPEN_LEAF: DVec3 = DVec3::new(0.0, 0.0, -0.8);

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn is_walked(game: &Game, at: DVec3) -> bool {
    game.world
        .resource::<Navigation>()
        .meshes()
        .next()
        .is_some_and(|mesh| mesh.stands(at))
}

fn is_spun(game: &mut Game, degrees_a_second: f32) {
    let door = entity(game, "door");

    game.world.get_mut::<Moving>(door).expect("a body").spin =
        Vec3::Y * degrees_a_second.to_radians();
}

fn sends(game: &mut Game, to: [f64; 3]) {
    let guard = entity(game, "guard");

    game.world
        .get_mut::<Navigates>(guard)
        .expect("it navigates")
        .to = Some(to);
}

#[test]
fn a_door_that_stands_open_into_a_corridor_is_gone_round_and_the_way_is_whole_once_it_is_shut() {
    let mut game = begun(&format!("{A_CORRIDOR_WITH_A_DOOR}{WHO_WALKS_EAST}"));

    let stood = at(&game, "door");
    let mut farthest = f64::NEG_INFINITY;

    for _ in 0..16 * 60 {
        game.advance(A_SIXTIETH);

        let guard = at(&game, "guard");

        if guard.x.abs() < 0.3 {
            farthest = farthest.max(guard.z);
        }
    }

    assert!(has_arrived(&game, "guard"), "{}", at(&game, "guard"));
    assert!(farthest > 0.0, "{farthest}");
    assert!(at(&game, "door").distance(stood) < 0.02);
    assert!(!is_walked(&game, BESIDE_THE_OPEN_LEAF));

    is_spun(&mut game, 120.0);

    assert!(until(&mut game, 10, |game| is_walked(
        game,
        BESIDE_THE_OPEN_LEAF
    )));
}

#[test]
fn a_door_in_its_own_doorway_is_counted_once_and_bars_no_way_shut_or_ajar() {
    let ajar = A_HOUSE.replace(
        "place.at = [-0.52, 1.02, 0.0]",
        "place = { at = [-0.52, 1.02, 0.0], bearing = 45.0 }",
    );
    let mut hung = begun(&format!("{A_HOUSE}{ITS_LEAF}"));

    let laid = |scene: &str| {
        let mut game = begun(scene);

        after_steps(&mut game, 30, |_| A_SIXTIETH);

        game.world
            .resource::<Navigation>()
            .meshes()
            .flat_map(|mesh| mesh.tiles().map(|tile| format!("{tile:?}")))
            .collect::<BTreeSet<_>>()
    };

    let bare = laid(A_HOUSE);

    assert_ne!(ajar, A_HOUSE);
    assert!(bare == laid(&format!("{A_HOUSE}{ITS_LEAF}")));
    assert!(bare == laid(&format!("{ajar}{ITS_LEAF}")));

    for to in [[0.5, 0.0, -4.0], [0.5, 0.0, 4.0], [0.5, 0.0, -4.0]] {
        sends(&mut hung, to);
        hung.advance(A_SIXTIETH);

        let goes_through = until(&mut hung, 10, |game| {
            game.world
                .resource::<Headings>()
                .crosses_by(entity(game, "guard"))
                == Some(By::Door)
        });

        assert!(goes_through, "{to:?}: {}", at(&hung, "guard"));
        assert!(
            until(&mut hung, 10, |game| has_arrived(game, "guard")),
            "{to:?}: {}",
            at(&hung, "guard")
        );
    }
}

#[test]
fn a_door_that_swings_to_and_fro_lays_no_tile_while_it_does() {
    let swings = A_CORRIDOR_WITH_A_DOOR.replace(
        "most = 170.0",
        "most = 170.0, rests_at = 0.0, pull = 270.0, slowed = 0.0",
    );
    let mut game = begun(&format!("{swings}{WHO_STAYS_BEHIND}"));

    after_steps(&mut game, 60, |_| A_SIXTIETH);

    let laid = |game: &Game| {
        game.world
            .resource::<Navigation>()
            .meshes()
            .next()
            .and_then(|mesh| mesh.laid_as(TileAt::of(BESIDE_THE_OPEN_LEAF)))
    };
    let door = entity(&game, "door");
    let mut layings = 0;
    let mut turns = 0;
    let mut spun = 1.0;

    game.world.get_mut::<Moving>(door).expect("a body").velocity = Vec3::X * 1.5;

    for _ in 0..10 * 60 {
        let before = laid(&game);

        game.advance(A_SIXTIETH);

        let spins = game.world.get::<Moving>(door).expect("a body").spin.y;

        layings += usize::from(laid(&game) != before);
        turns += usize::from(spins * spun < 0.0);
        spun = spins;
    }

    assert!(turns > 5, "{turns}");
    assert_eq!(layings, 1);
}
