use std::time::Duration;

use laurus_physics::Moving;
use laurus_scene::{Id, Known, Place, Scene, Sprite, Standing};

use crate::game::Game;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);

const HEADING: &str = r#"
laurus = "scene"
version = 1

[flat]
falls = false

[entities.ball]
place = {}
solid = { shape = "ball", size = [0.5, 0.5, 0.5] }
body.kilograms = 1.0
sprite = {}
heads = {}

[entities.mirrored]
parent = "ball"
place.bearing = 180.0
sprite = {}
heads = {}

[entities.drawn-heading-left]
parent = "ball"
place = {}
sprite = {}
heads.faces_left = true

[entities.keeps-as-it-is]
parent = "ball"
place = {}
sprite = {}
"#;

fn begun() -> Game {
    let mut game = Game::default();

    let scene = Scene::read(HEADING, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game.advance(A_SIXTIETH);
    game
}

fn flips_after_going(game: &mut Game, velocity: [f32; 3]) -> [bool; 4] {
    let known = |game: &Game, id: &str| {
        game.world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("known")
    };
    let ball = known(game, "ball");

    game.world
        .get_mut::<Moving>(ball)
        .expect("a loose body")
        .velocity = velocity.into();
    game.advance(A_SIXTIETH);
    game.advance(A_SIXTIETH);

    ["ball", "mirrored", "drawn-heading-left", "keeps-as-it-is"].map(|id| {
        let entity = known(game, id);

        assert_eq!(
            game.world.get::<Place>(entity).expect("placed").bearing,
            if id == "mirrored" { 180.0 } else { 0.0 }
        );

        game.world
            .get::<Sprite>(entity)
            .expect("a sprite")
            .flips_across
    })
}

#[test]
fn a_sprite_of_a_flat_scene_is_mirrored_the_way_it_heads_and_keeps_it_going_up_or_standing() {
    let mut game = begun();

    let left = [true, false, false, false];
    let right = [false, true, true, false];

    assert_eq!(flips_after_going(&mut game, [-3.0, 0.0, 0.0]), left);
    assert_eq!(flips_after_going(&mut game, [0.0, 3.0, 0.0]), left);
    assert_eq!(flips_after_going(&mut game, [0.1, 0.0, 0.0]), left);
    assert_eq!(flips_after_going(&mut game, [3.0, 1.0, 0.0]), right);
    assert_eq!(flips_after_going(&mut game, [0.0, 0.0, 0.0]), right);
}

const FIGURES: &str = r#"
laurus = "scene"
version = 1

[flat]
falls = false

[entities.ball]
place = {}
solid = { shape = "ball", size = [0.5, 0.5, 0.5] }
body.kilograms = 1.0

[entities.person]
parent = "ball"
place = {}
model.file = "person.figure"
heads = {}

[entities.drawn-heading-left]
parent = "ball"
place = {}
model.file = "person.figure"
heads.faces_left = true

[entities.rover]
parent = "ball"
place = {}
model.file = "rover.glb"
heads = {}
"#;

#[test]
fn a_figure_of_a_flat_scene_turns_round_at_once_and_is_never_seen_from_its_side() {
    let mut game = Game::default();

    let scene = Scene::read(FIGURES, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game.advance(A_SIXTIETH);

    let mut bearings = |velocity: [f32; 3]| {
        let known = |game: &Game, id: &str| {
            game.world
                .resource::<Known>()
                .entity(&Id::new(id).expect("an id"))
                .expect("known")
        };
        let ball = known(&game, "ball");

        game.world
            .get_mut::<Moving>(ball)
            .expect("a loose body")
            .velocity = velocity.into();

        for _ in 0..4 {
            game.advance(A_SIXTIETH / 3);

            for id in ["person", "drawn-heading-left"] {
                let stands = game
                    .world
                    .get::<Standing>(known(&game, id))
                    .expect("it stands");

                assert!(stands.turned.z_axis.z.abs() > 0.999, "{id}");
            }
        }

        ["person", "drawn-heading-left", "rover"].map(|id| {
            game.world
                .get::<Place>(known(&game, id))
                .expect("placed")
                .bearing
        })
    };

    assert_eq!(bearings([-3.0, 0.0, 0.0]), [180.0, 0.0, 0.0]);
    assert_eq!(bearings([0.0, 3.0, 0.0]), [180.0, 0.0, 0.0]);
    assert_eq!(bearings([3.0, 0.0, 0.0]), [0.0, 180.0, 0.0]);
}
