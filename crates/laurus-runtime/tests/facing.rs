use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With, world::World};
use glam::{DVec3, Vec3};
use laurus_physics::Walking;
use laurus_render::Gpu;
use laurus_runtime::{Game, Motion, Scenario, Stage};
use laurus_scene::{Id, Known, Model, Standing};
use laurus_script::Faults;

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FRAMES_PLAYED: usize = 45 * 60;
const FRAMES_OF_A_ROUND: usize = 18 * 60;
const METRES_ACROSS_HIS_ROUND_AT_LEAST: f64 = 6.0;
const SECONDS_UNTIL_HE_IS_ON_HIS_WAY: u64 = 2;
const METRES_OFF_WHERE_A_ROUND_BEGAN: f64 = 0.5;
const FRAMES_THERE_AND_BACK: usize = 75 * 60;
const HALF_A_ROAD: f64 = 2.5;
const A_BORDER_IS_ROUNDED_BY: f64 = 0.5;
const METRES_BETWEEN_THE_ENDS_OF_BOTH: f64 = 55.0;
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
            return Some(walking.goes().with_y(0.0)).filter(|goes| {
                walking.on_a_rope().is_none() && goes.length() > METRES_A_SECOND_OF_WHO_GOES
            });
        }

        above = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    None
}

fn opened(gpu: &Gpu, sample: &str, scratch: &Scratch) -> Stage {
    let mut stage = Stage::open(
        gpu,
        &the_sample(sample),
        &scratch.folders(),
        Game::default(),
    )
    .expect("the sample plays");

    stage.play_for(Duration::from_millis(50));
    stage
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

    fn no_script_failed(sample: &str, world: &World) {
        let faults = &world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{sample}: {faults:?}");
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

        Seen::no_script_failed(sample, &scenario.game.world);
        seen.all_faced_where_they_went(sample, figures);
    }
}

#[test]
fn every_figure_that_walks_on_a_terrain_of_the_samples_faces_where_its_walker_goes() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    for (sample, figures) in [("climbs.toml", 6), ("lands.toml", 3)] {
        let scratch = Scratch::with_a_scene();
        let mut stage = opened(&gpu, sample, &scratch);
        let mut seen = Seen::default();

        for _ in 0..FRAMES_PLAYED {
            stage.play_for(A_SIXTIETH);
            seen.looks_at(&mut stage.game.world);
        }

        Seen::no_script_failed(sample, &stage.game.world);
        seen.all_faced_where_they_went(sample, figures);
    }
}

fn stands(stage: &Stage, id: &str) -> DVec3 {
    let world = &stage.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is there");

    world.get::<Standing>(entity).expect("it stands").at
}

#[test]
fn the_stroller_of_the_lands_goes_round_and_round_the_meadow() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let mut stage = opened(&gpu(), "lands.toml", &scratch);

    stage.play_for(Duration::from_secs(SECONDS_UNTIL_HE_IS_ON_HIS_WAY));

    for _ in 0..2 {
        let began = stands(&stage, "stroller");
        let away: Vec<f64> = (0..FRAMES_OF_A_ROUND)
            .map(|_| {
                stage.play_for(A_SIXTIETH);

                stands(&stage, "stroller").distance(began)
            })
            .collect();

        let farthest = away.iter().copied().fold(0.0, f64::max);
        let comes_back_to = away.last().copied().expect("a round was gone");

        assert!(farthest > METRES_ACROSS_HIS_ROUND_AT_LEAST, "{farthest}");
        assert!(
            comes_back_to < METRES_OFF_WHERE_A_ROUND_BEGAN,
            "{comes_back_to}"
        );
    }

    Seen::no_script_failed("lands.toml", &stage.game.world);
}

fn metres_from_the_road(points: &[DVec3], at: DVec3) -> f64 {
    points
        .windows(2)
        .map(|ends| {
            let [from, to] = [ends[0], ends[1]].map(|end| end.with_y(0.0));

            let along = to - from;
            let share = (at.with_y(0.0) - from).dot(along) / along.length_squared();

            (from + along * share.clamp(0.0, 1.0)).distance(at.with_y(0.0))
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn the_carter_of_the_lands_keeps_to_the_road_and_the_herder_off_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let mut stage = opened(&gpu(), "lands.toml", &scratch);

    stage.play_for(Duration::from_secs(SECONDS_UNTIL_HE_IS_ON_HIS_WAY));

    let road: Vec<DVec3> = (0..=8)
        .map(|nth| stands(&stage, &format!("track-{nth}")))
        .collect();
    let seen: Vec<[DVec3; 2]> = (0..FRAMES_THERE_AND_BACK)
        .map(|_| {
            stage.play_for(A_SIXTIETH);

            ["carter", "herder"].map(|who| stands(&stage, who))
        })
        .collect();
    let from_the_road = |who: usize| {
        let (seen, road) = (&seen, &road);

        seen.iter()
            .map(move |at| metres_from_the_road(road, at[who]))
    };
    let gone = |who: usize| {
        let along = seen.iter().map(|at| at[who].z);

        along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min)
    };

    let farthest_of_the_carter = from_the_road(0).fold(0.0, f64::max);
    let nearest_of_the_herder = from_the_road(1).fold(f64::INFINITY, f64::min);

    assert!(gone(0) > METRES_BETWEEN_THE_ENDS_OF_BOTH, "{}", gone(0));
    assert!(gone(1) > METRES_BETWEEN_THE_ENDS_OF_BOTH, "{}", gone(1));
    assert!(
        farthest_of_the_carter < HALF_A_ROAD + A_BORDER_IS_ROUNDED_BY,
        "{farthest_of_the_carter}"
    );
    assert!(
        nearest_of_the_herder > HALF_A_ROAD - A_BORDER_IS_ROUNDED_BY,
        "{nearest_of_the_herder}"
    );

    Seen::no_script_failed("lands.toml", &stage.game.world);
}
