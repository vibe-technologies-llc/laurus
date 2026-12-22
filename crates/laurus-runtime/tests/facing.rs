use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With, world::World};
use glam::{DVec3, Vec3};
use laurus_physics::Walking;
use laurus_runtime::{Game, Motion, Scenario, Stage};
use laurus_scene::{Id, Model, Standing};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FRAMES_PLAYED: usize = 30 * 60;
const FRAMES_SEEN_GOING_AT_LEAST: usize = 60;
const METRES_A_SECOND_OF_WHO_GOES: f64 = 0.5;
const SHARE_OF_THE_WAY_FACED_AT_LEAST: f64 = 0.9;

#[derive(Default)]
struct Going {
    frames: usize,
    faced: usize,
}

#[derive(Default)]
struct Seen(BTreeMap<Id, Going>);

fn the_sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scenes")
        .join(name)
}

fn way_of_its_walker(world: &World, figure: Entity) -> Option<DVec3> {
    let mut above = Some(figure);

    while let Some(entity) = above {
        if let Some(walking) = world.get::<Walking>(entity) {
            return Some(walking.goes().with_y(0.0))
                .filter(|goes| goes.length() > METRES_A_SECOND_OF_WHO_GOES);
        }

        above = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    None
}

impl Seen {
    fn looks_at(&mut self, world: &mut World) {
        let mut figures =
            world.query_filtered::<(Entity, &Id, &Standing), (With<Model>, With<Motion>)>();

        for (figure, id, standing) in figures.iter(world) {
            if let Some(goes) = way_of_its_walker(world, figure) {
                let going = self.0.entry(id.clone()).or_default();
                let faces = standing.toward(Vec3::Z).as_dvec3();

                going.frames += 1;
                going.faced += usize::from(faces.dot(goes) > 0.0);
            }
        }
    }

    fn all_faced_where_they_went(&self, sample: &str, figures: usize) {
        let went: Vec<(&Id, &Going)> = self
            .0
            .iter()
            .filter(|(_, going)| going.frames >= FRAMES_SEEN_GOING_AT_LEAST)
            .collect();

        assert_eq!(went.len(), figures, "{sample}: {:?}", self.0.keys());

        for (id, Going { frames, faced }) in went {
            let share = *faced as f64 / *frames as f64;

            assert!(
                share > SHARE_OF_THE_WAY_FACED_AT_LEAST,
                "{sample}: {id} faced where it went {share} of the way"
            );
        }
    }
}

#[test]
fn every_figure_of_the_samples_faces_where_its_walker_goes() {
    for (sample, figures) in [
        ("crowd.toml", 10),
        ("watch.toml", 3),
        ("cape.toml", 1),
        ("roams.toml", 1),
    ] {
        let scratch = Scratch::with_a_scene();
        let mut scenario = Scenario::open(&the_sample(sample), &scratch.folders(), Game::default())
            .expect("the sample plays");
        let mut seen = Seen::default();

        for _ in 0..FRAMES_PLAYED {
            scenario.advance(A_SIXTIETH, &[]);
            seen.looks_at(&mut scenario.game.world);
        }

        seen.all_faced_where_they_went(sample, figures);
    }
}

#[test]
fn every_figure_that_walks_on_a_terrain_of_the_samples_faces_where_its_walker_goes() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    let scratch = Scratch::with_a_scene();
    let mut stage = Stage::open(
        &gpu,
        &the_sample("climbs.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("the sample plays");
    let mut seen = Seen::default();

    stage.play_for(Duration::from_millis(50));

    for _ in 0..FRAMES_PLAYED {
        stage.play_for(A_SIXTIETH);
        seen.looks_at(&mut stage.game.world);
    }

    seen.all_faced_where_they_went("climbs.toml", 5);
}
