use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{component::Component, entity::Entity};
use glam::{DVec2, DVec3, Vec3Swizzles};
use laurus_input::{Input, Now};
use laurus_physics::{Doing, Walking};
use laurus_runtime::{Folders, Game, Scenario, Taped};
use laurus_scene::{Id, Known, Model, Place};
use laurus_script::Faults;

const STEPS_A_SECOND: usize = 60;
const A_STEP: Duration = Duration::from_nanos(16_666_667);
const LETTER: &str = "sign-hotel-t";
const UP_THE_KERB: f64 = 0.1;

fn street() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/street/street.toml")
}

fn folders() -> Folders {
    let nowhere = Path::new(env!("CARGO_TARGET_TMPDIR")).join("street");

    Folders {
        sources: nowhere.join("sources"),
        library: nowhere.join("library"),
        saves: nowhere.join("saves"),
        packs: nowhere.join("packs"),
        settings: nowhere.join("settings"),
        upscalers: nowhere,
    }
}

struct Played {
    scenario: Scenario,
}

impl Played {
    fn begun() -> Self {
        let mut scenario =
            Scenario::open(&street(), &folders(), Game::default()).expect("the street opens");

        scenario.advance(A_STEP, &[]);

        Self { scenario }
    }

    fn entity(&self, id: &str) -> Entity {
        self.scenario
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("known")
    }

    fn has<T: Component>(&self, id: &str) -> &T {
        self.scenario
            .game
            .world
            .get(self.entity(id))
            .expect("what has one")
    }

    fn at(&self) -> DVec3 {
        DVec3::from(self.has::<Place>("person").at)
    }

    fn walks_for(&mut self, seconds: usize, toward: DVec2) {
        let bearing = f64::from(self.has::<Place>("eyes").bearing);
        let (sine, cosine) = bearing.to_radians().sin_cos();

        for _ in 0..seconds * STEPS_A_SECOND {
            let way = (toward - self.at().xz()).normalize_or_zero();
            let across = way.dot(DVec2::new(cosine, sine));
            let ahead = way.dot(DVec2::new(sine, -cosine));

            let walks = Input::default().with(
                "walk",
                Now {
                    held: true,
                    by: [across as f32, ahead as f32],
                    ..Now::default()
                },
            );

            self.scenario.replay(&[Taped {
                passed: A_STEP,
                steps: vec![walks; 2],
                ..Taped::default()
            }]);
        }
    }

    fn nothing_is_amiss(&self) {
        let faults = &self.scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }
}

#[test]
fn a_letter_of_the_hotel_of_the_street_fails_and_comes_back_and_faults_nowhere() {
    let mut played = Played::begun();
    let mut shone = Vec::new();

    for _ in 0..40 * STEPS_A_SECOND {
        played.scenario.advance(A_STEP, &[]);
        shone.push(played.has::<Model>(LETTER).nits);
    }

    let dark = shone.iter().filter(|nits| **nits < 0.2).count();
    let whole = shone.iter().filter(|nits| **nits == 1.0).count();

    assert!(dark > 0 && dark < shone.len() / 10, "{dark}");
    assert!(whole > shone.len() * 8 / 10, "{whole}");

    played.nothing_is_amiss();
}

#[test]
fn whoever_walks_the_street_climbs_its_kerb_and_is_kept_by_its_walls_and_ends() {
    let mut played = Played::begun();

    played.walks_for(4, DVec2::new(3.9, 9.0));

    let on_the_pavement = played.at();

    assert!(
        on_the_pavement.y > UP_THE_KERB && on_the_pavement.y < 0.3,
        "{on_the_pavement}"
    );

    played.walks_for(4, DVec2::new(20.0, 9.0));

    let at_the_wall = played.at();

    assert!(at_the_wall.x > 4.5 && at_the_wall.x < 5.4, "{at_the_wall}");

    played.walks_for(6, DVec2::new(0.0, 40.0));

    let at_the_near_end = played.at();

    assert!(
        at_the_near_end.z > 11.0 && at_the_near_end.z < 13.2,
        "{at_the_near_end}"
    );

    played.walks_for(60, DVec2::new(0.0, -100.0));

    let at_the_far_end = played.at();

    assert!(
        at_the_far_end.z < -50.0 && at_the_far_end.z > -56.5,
        "{at_the_far_end}"
    );
    assert_eq!(played.has::<Walking>("person").does(), Doing::OnFoot);

    played.nothing_is_amiss();
}
