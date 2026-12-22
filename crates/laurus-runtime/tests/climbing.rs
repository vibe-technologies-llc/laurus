use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{entity::Entity, world::Mut};
use glam::DVec3;
use laurus_physics::{Doing, Walking};
use laurus_runtime::{Capture, Filming, Game, Gpu, Motion, Size, Stage, captured};
use laurus_scene::{Clock, Id, Known, Place, Registry, Scene};
use laurus_script::Faults;

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const WALKERS: [&str; 5] = ["messenger", "porter-1", "porter-2", "porter-3", "elder"];
const LOOKED_AT: Size = Size {
    width: 320,
    height: 180,
};
const PLENTY: usize = 100;

fn the_sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/climbs.toml")
}

fn entity(stage: &Stage, id: &str) -> Entity {
    stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn at(stage: &Stage, id: &str) -> DVec3 {
    DVec3::from(
        stage
            .game
            .world
            .get::<Place>(entity(stage, id))
            .expect("a place")
            .at,
    )
}

fn does(stage: &Stage, id: &str) -> Doing {
    stage
        .game
        .world
        .get::<Walking>(entity(stage, id))
        .map_or(Doing::OnFoot, Walking::does)
}

#[test]
fn the_sample_walkers_go_through_the_wood_up_the_ladder_and_over_the_gap_and_the_wall() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let mut stage =
        Stage::open(&gpu, &the_sample(), &scratch.folders(), Game::default()).expect("the sample");

    let mut done = [[false; 4]; WALKERS.len()];
    let mut on_the_rungs = [false; WALKERS.len()];
    let mut both_ways = false;
    let mut elder_climbs = false;
    let mut vaults = false;
    let mut leaps = false;

    stage.play_for(Duration::from_millis(50));

    while stage.game.world.resource::<Clock>().steps < 100 * 60 {
        stage
            .game
            .advance(Duration::from_nanos(1_000_000_000 / 60 + 1));

        for (id, done) in WALKERS.iter().zip(&mut done) {
            let now = at(&stage, id);

            done[0] |= now.y > 2.9;
            done[1] |= done[0] && now.y < 0.2;
            done[2] |= now.x < -13.0;
            done[3] |= done[2] && now.x > 8.0 && now.y > 2.9;
        }

        let climbing: Vec<f64> = WALKERS
            .iter()
            .filter(|id| does(&stage, id) == Doing::Climbing)
            .map(|id| {
                stage
                    .game
                    .world
                    .get::<Walking>(entity(&stage, id))
                    .map_or(0.0, |walking| walking.goes().y)
            })
            .collect();

        for (id, on_the_rungs) in WALKERS.iter().zip(&mut on_the_rungs) {
            let figure = entity(&stage, &format!("{id}/figure"));
            let state = stage
                .game
                .world
                .get::<Motion>(figure)
                .map(|motion| &motion.state);

            *on_the_rungs |= state.is_some_and(|state| state == "climbs");
        }

        both_ways |= climbing.iter().any(|up| *up > 0.1) && climbing.iter().any(|up| *up < -0.1);
        elder_climbs |= does(&stage, "elder") == Doing::Climbing;
        vaults |= does(&stage, "messenger") == Doing::Vaulting;
        leaps |= does(&stage, "messenger") == Doing::InTheAir && at(&stage, "messenger").y > 3.05;
    }

    let faults = &stage.game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(done.iter().all(|done| done[0] && done[1]), "{done:?}");
    assert!(done[0].iter().all(|done| *done), "{done:?}");
    assert_eq!(on_the_rungs, [true, true, true, true, false]);
    assert!(vaults && leaps, "{vaults} {leaps}");
    assert!(!elder_climbs && !both_ways);
}

fn written(stage: &mut Stage) -> Scene {
    stage
        .game
        .world
        .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry))
}

fn seen(gpu: &Gpu, stage: &mut Stage, into: &Path, shows: bool) -> Vec<[u8; 3]> {
    let capture = Capture {
        view: Some("view"),
        size: LOOKED_AT,
        frames: 4,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    stage.shows_where_one_walks(shows).expect("it is shown");
    captured(gpu, stage, &capture).expect("a capture");

    shown(into).1.as_chunks::<3>().0.to_vec()
}

#[test]
fn where_one_walks_is_shown_over_a_scene_that_plays_and_one_that_is_edited_and_changes_neither() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    let mut played =
        Stage::open(&gpu, &the_sample(), &scratch.folders(), Game::default()).expect("the sample");
    let mut edited = Stage::open_to_edit(&gpu, &the_sample(), &scratch.folders(), Game::default())
        .expect("the sample");

    played.play_for(Duration::from_millis(500));

    for stage in [&mut played, &mut edited] {
        let before = written(stage);

        let plain = seen(&gpu, stage, &into, false);
        let with_it = seen(&gpu, stage, &into, true);
        let without_again = seen(&gpu, stage, &into, false);
        let is_a_leap = |[red, green, blue]: &[u8; 3]| {
            *red > 170 && *blue > 130 && i32::from(*green) < i32::from(*blue) - 60
        };
        let leaps = |pixels: &[[u8; 3]]| pixels.iter().filter(|pixel| is_a_leap(pixel)).count();

        assert_eq!(leaps(&plain), 0);
        assert!(leaps(&with_it) > PLENTY, "{}", leaps(&with_it));
        assert_eq!(leaps(&without_again), 0);
        assert_eq!(before, written(stage));
    }
}
