use std::sync::Arc;

use laurus_scene::Scene;

use super::{
    middle::FAIR,
    played::{Played, entity, shown},
};
use crate::{
    game::Game,
    motion::{Motion, Rigs, tests::landing::vaulting},
};

const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const A_LANDING: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 400.0]

[entities.someone-1]
place.at = [20.0, 0.0, 0.0]
walker = {}
person.is_played = true

[entities.someone-2]
place.at = [23.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.climber]
place.at = [0.0, 0.01, 0.0]
walker = {}

[entities.figure]
parent = "climber"
place.bearing = 180.0
model.file = "climber.glb"
motion = { clip = "vault", carries = "hips", plays = false, loops = false, blends_over = 0.0 }

[entities.lands]
parent = "figure"
landing = { to = [0.7, 1.0, -1.4], bearing = 25.0, ends = 1.5, through = true }

[entities.ledge]
place.at = [0.7, 0.49, -1.4]
solid.size = [1.0, 1.0, 1.0]
"#;

fn a_world() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("climber.glb", &mut Arc::new(vaulting()));

    let scene = Scene::read(A_LANDING, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

#[test]
fn who_joined_sees_a_body_land_where_the_host_lands_it() {
    for frames in FRAMES_A_SECOND {
        let mut played = Played::by(a_world(), a_world(), FAIR).at_frames_a_second(frames);

        played.is_seated();

        let figure = entity(&played.host, "figure").expect("known");

        played
            .host
            .world
            .get_mut::<Motion>(figure)
            .expect("a motion")
            .plays = true;

        let mut farthest: f64 = 0.0;

        for _ in 0..frames * 3 {
            let before = shown(&played.guest, "climber");

            played.frame();
            farthest = farthest.max(shown(&played.guest, "climber").distance(before));
        }

        let [host, guest] = [&played.host, &played.guest].map(|game| shown(game, "climber"));

        assert!(host.y > 0.9 && host.z < -1.3, "{host}");
        assert!(host.distance(guest) < 0.01, "{frames}: {host} {guest}");
        assert!(farthest < 0.3, "{frames}: {farthest}");
    }
}
