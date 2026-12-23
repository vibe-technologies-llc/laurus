use glam::DVec3;
use laurus_scene::Scene;

use super::{
    middle::Weather,
    played::{Played, entity, shown},
};
use crate::{driving::standing, game::Game};

const TWO_IN_A_GALE: &str = r#"
laurus = "scene"
version = 1

[wind]
toward = 90.0
speed = 9.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [4000.0, 1.0, 4000.0]

[entities.someone-1]
place.at = [0.0, 0.0, 6.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [3.0, 0.0, 6.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.barrel]
place = { at = [-6.0, 0.31, 0.0], pitch = 90.0 }
solid = { shape = "cylinder", size = [0.6, 0.9, 0.6] }
body = { kilograms = 9.0, spin_drag = 1.0 }

[entities.hinge]
place = { at = [2.0, 3.0, 0.0], pitch = 90.0 }
hinge = {}

[entities.sign]
parent = "hinge"
place = { at = [0.0, 0.0, 0.45], pitch = -90.0 }
solid.size = [0.06, 0.7, 1.1]
body = { kilograms = 9.0, spin_drag = 0.4 }
"#;
const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const FRAMES_IT_MAY_BE_TOLD_LATE: usize = 40;

fn begun(blown: &str) -> Game {
    let mut game = Game::default();

    let text = TWO_IN_A_GALE
        .replace("spin_drag = 1.0", &format!("spin_drag = 1.0{blown}"))
        .replace("spin_drag = 0.4", &format!("spin_drag = 0.4{blown}"));
    let scene = Scene::read(&text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn stand(game: &Game) -> [DVec3; 2] {
    ["barrel", "sign"].map(|name| standing(&game.world, entity(game, name).expect("known")).at)
}

fn went_by(blown: &str, frames_a_second: u32) -> (Vec<[DVec3; 2]>, Vec<[DVec3; 2]>) {
    let mut played = Played::by(begun(blown), begun(blown), Weather::FAR_OFF)
        .at_frames_a_second(frames_a_second);

    played.is_seated();

    (0..frames_a_second * 3)
        .map(|_| {
            played.frame();
            (
                stand(&played.host),
                ["barrel", "sign"].map(|name| shown(&played.guest, name)),
            )
        })
        .unzip()
}

#[test]
fn who_joined_sees_what_the_wind_blows_go_as_it_goes_where_it_is_hosted() {
    for frames_a_second in FRAMES_A_SECOND {
        let (hosted, seen) = went_by(", blown = 1.0", frames_a_second);
        let (calm, _) = went_by("", frames_a_second);

        let last = hosted[hosted.len() - 1];
        let swung: f64 = hosted
            .windows(2)
            .map(|two| two[0][1].distance(two[1][1]))
            .sum();

        let farthest_astray = seen
            .iter()
            .enumerate()
            .skip(FRAMES_IT_MAY_BE_TOLD_LATE)
            .flat_map(|(frame, seen)| {
                let lately = &hosted[frame - FRAMES_IT_MAY_BE_TOLD_LATE..=frame];

                [0, 1].map(|what| {
                    lately
                        .iter()
                        .map(|at| at[what].distance(seen[what]))
                        .fold(f64::INFINITY, f64::min)
                })
            })
            .fold(0.0, f64::max);

        assert!(last[0].x > -3.0, "{last:?}");
        assert!(swung > 0.2, "{swung}");
        assert!(
            farthest_astray < 0.12,
            "{frames_a_second}: {farthest_astray}"
        );
        assert_eq!(calm[0], calm[calm.len() - 1]);
    }
}
