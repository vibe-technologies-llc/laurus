use glam::DVec3;
use laurus_physics::water_over;
use laurus_scene::Scene;

use super::Depths;
use crate::game::{Game, STEP};

const STILL_WATERS: &str = r#"
laurus = "scene"
version = 1

[entities.pool]
place = { at = [0.0, 2.0, 0.0], bearing = 90.0 }
water = { wide = 10.0, long = 4.0, ripples = 0.0, clear = 3.0 }

[entities.tank]
place.at = [30.0, 1.0, 0.0]
basin = { size = [4.0, 6.0, 4.0], holds = 32.0 }

[entities.lake]
place.at = [60.0, 5.0, 0.0]
water = { wide = 20.0, long = 20.0, ripples = 0.0 }

[entities.cave]
place.at = [60.0, 0.0, 0.0]
basin = { size = [4.0, 4.0, 4.0], keeps_out = true }

[entities.brook]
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
const A_GALE: &str = r#"
laurus = "scene"
version = 1

[wind]
speed = 12.0

[entities.sea]
place = {}
water = { wide = 300.0, long = 300.0 }

[entities.lifts]
parent = "sea"
place.at = [0.0, -10.0, 0.0]
solid.size = [300.0, 20.0, 300.0]
fluid = {}
"#;

const RISES_IN_A_STEP: f64 = 0.1;

fn played(scene: &str, steps: usize) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    for _ in 0..steps {
        game.advance(STEP);
    }

    game
}

#[test]
fn ears_are_under_every_water_an_eye_is_under_and_nowhere_else() {
    let mut game = played(STILL_WATERS, 3);

    let depths = Depths::of(&mut game.world);
    let faces = [
        ("in the pool", [0.0, 1.0, 4.0], Some(2.0)),
        ("above the pool", [0.0, 2.1, 4.0], None),
        ("beside the pool, which is turned", [4.0, 1.0, 0.0], None),
        ("in the tank", [30.0, -1.5, 0.0], Some(0.0)),
        ("above what the tank holds", [30.0, 0.5, 0.0], None),
        ("below the tank", [30.0, -2.5, 0.0], None),
        ("in the lake", [66.0, 1.0, 0.0], Some(5.0)),
        ("in the dry cave under it", [60.0, 0.5, 0.0], None),
        ("in the brook", [110.0, -0.5, 1.0], Some(0.0)),
        ("in the bed of the brook", [110.0, -2.0, 1.0], None),
        ("on its bank", [110.0, -0.5, 5.0], None),
    ];

    for (said, at, wanted) in faces {
        let at = DVec3::from(at);
        let face = depths.face_over(&game.world, at);

        assert_eq!(
            depths.murk_seen_from(&game.world, at).is_some(),
            face.is_some(),
            "{said}"
        );
        assert!(
            match (face, wanted) {
                (Some(face), Some(wanted)) => (face - wanted).abs() < 0.02,
                (face, wanted) => face.is_none() && wanted.is_none(),
            },
            "{said}: {face:?}"
        );
    }
}

#[test]
fn waves_pass_over_the_ears_as_high_as_what_floats_in_them_feels_them() {
    let mut game = played(A_GALE, 0);
    let mut under = 0;
    let mut above = 0;

    for step in 0..300 {
        game.advance(STEP);

        let depths = Depths::of(&mut game.world);
        let at = DVec3::new(f64::from(step) * 0.3 - 40.0, 0.1, f64::from(step) * 0.17);

        let face = depths.face_over(&game.world, at);
        let felt = water_over(&game.world, at).map(|over| at.y + over);

        match (face, felt) {
            (Some(face), Some(felt)) if felt > at.y => {
                under += 1;

                assert!((face - felt).abs() < RISES_IN_A_STEP, "{face} {felt}");
            }

            (None, _) => above += 1,
            (Some(face), _) => assert!(face - at.y < RISES_IN_A_STEP, "{face}"),
        }
    }

    assert!(under > 30 && above > 30, "{under} {above}");
}

#[test]
fn a_world_without_water_has_no_depths() {
    let mut dry = played("laurus = \"scene\"\nversion = 1\n", 1);
    let mut wet = played(A_GALE, 1);

    assert!(Depths::of(&mut dry.world).are_none());
    assert!(!Depths::of(&mut wet.world).are_none());
}

const PONDS_OF_A_FLAT_SCENE: &str = r#"
laurus = "scene"
version = 1

[flat]

[entities.box]
place.at = [0.0, -2.0, 0.0]
solid = { size = [4.0, 4.0, 1.0], lets_through = true }
fluid = {}

[entities.shape]
place.at = [10.0, -2.0, 0.0]
shape = { wide = 4.0, high = 4.0 }
solid = { shape = "hull", lets_through = true }
fluid = {}

[entities.tiles]
place.at = [20.0, 0.0, 0.0]
tilemap = { tileset = "water.png", metres = 1.0, tiles = "1 1 1\n1 1 1" }
solid = { shape = "mesh", lets_through = true }
fluid = {}

[entities.wind]
place.at = [30.0, -2.0, 0.0]
solid = { size = [4.0, 4.0, 1.0], lets_through = true }
fluid = { density = 1.2 }
"#;

#[test]
fn a_pond_of_a_flat_scene_is_water_to_what_is_heard_and_colours_nothing() {
    let mut game = played(PONDS_OF_A_FLAT_SCENE, 3);
    let mut from_above = played(
        &PONDS_OF_A_FLAT_SCENE.replace("[flat]", "[flat]\nfalls = false"),
        3,
    );

    let depths = Depths::of(&mut game.world);
    let of_one_seen_from_above = Depths::of(&mut from_above.world);

    for (at, face) in [
        (DVec3::new(0.0, -1.0, 8.0), Some(0.0)),
        (DVec3::new(10.0, -3.0, 8.0), Some(0.0)),
        (DVec3::new(21.5, -0.5, 8.0), Some(0.0)),
        (DVec3::new(30.0, -1.0, 8.0), None),
        (DVec3::new(0.0, 0.5, 8.0), None),
        (DVec3::new(5.0, -1.0, 8.0), None),
    ] {
        assert_eq!(depths.face_over(&game.world, at), face, "{at}");
        assert_eq!(depths.murk_seen_from(&game.world, at), None, "{at}");
        assert_eq!(
            of_one_seen_from_above.face_over(&from_above.world, at),
            None,
            "{at}"
        );
    }
}
