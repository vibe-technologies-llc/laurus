use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::component::Component;
use glam::DVec3;
use laurus_input::{Input, Now};
use laurus_runtime::{Folders, Game, Scenario, Taped};
use laurus_scene::{At, Id, Known, Lattice, Place, Tilemap};
use laurus_script::Faults;

const A_STEP: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const STEPS_OF_A_ROUND: usize = 60 * 60;
const STEPS_ALONG_A_WALL: usize = 60 * 4;
const PLACES_OF_THE_GARDENER: [At; 4] = [[15, 8], [8, 15], [3, 9], [8, 3]];

struct Court(Scenario);

fn folders() -> Folders {
    let nowhere = Path::new(env!("CARGO_TARGET_TMPDIR")).join("court");

    Folders {
        sources: nowhere.join("sources"),
        library: nowhere.join("library"),
        saves: nowhere.join("saves"),
        packs: nowhere.join("packs"),
        settings: nowhere.join("settings"),
        upscalers: nowhere,
    }
}

fn the_court() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/court.toml")
}

impl Court {
    fn begun() -> Self {
        let mut scenario =
            Scenario::open(&the_court(), &folders(), Game::default()).expect("the court opens");

        scenario.advance(A_STEP, &[]);
        Self(scenario)
    }

    fn has<T: Component>(&self, id: &str) -> &T {
        let world = &self.0.game.world;
        let entity = world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("known");

        world.get(entity).expect("what has one")
    }

    fn cell_of(&self, id: &str) -> At {
        let at = DVec3::from(self.has::<Place>(id).at);

        Lattice::of(self.has::<Tilemap>("walls")).cell_at(at.truncate())
    }

    fn is_in_a_wall(&self, id: &str) -> bool {
        let tiles = self.has::<Tilemap>("walls").tiles.grid().expect("a grid");
        let [column, row] = self
            .cell_of(id)
            .map(|at| usize::try_from(at).expect("within the hedge"));

        tiles.at(column, row).is_some()
    }

    fn walks(&mut self, by: [f32; 2]) {
        let walks = Input::default().with(
            "walk",
            Now {
                held: true,
                by,
                ..Now::default()
            },
        );

        self.0.replay(&[Taped {
            passed: A_STEP,
            steps: vec![walks; 2],
            ..Taped::default()
        }]);

        for id in ["visitor", "gardener"] {
            assert!(!self.is_in_a_wall(id), "{id} {:?}", self.cell_of(id));
        }

        let faults = &self.0.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }
}

#[test]
fn the_gardener_of_the_court_goes_all_round_its_walls_and_through_none() {
    let mut court = Court::begun();
    let mut left: BTreeSet<At> = PLACES_OF_THE_GARDENER.into();

    for _ in 0..STEPS_OF_A_ROUND {
        court.walks([0.0; 2]);
        left.remove(&court.cell_of("gardener"));

        if left.is_empty() {
            break;
        }
    }

    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn the_visitor_of_the_court_slides_along_its_walls_whichever_way_they_are_pushed() {
    for by in [
        [1.0, 0.0],
        [-1.0, 0.0],
        [0.0, 1.0],
        [0.0, -1.0],
        [0.7, 0.7],
        [-0.7, 0.7],
    ] {
        let mut court = Court::begun();

        let began = court.cell_of("visitor");

        for _ in 0..STEPS_ALONG_A_WALL {
            court.walks(by);
        }

        assert_ne!(court.cell_of("visitor"), began, "{by:?}");
    }
}
