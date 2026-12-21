use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    sync::mpsc::{Sender, channel},
    time::Duration,
};

use bevy_ecs::{entity::Entity, query::With, world::World};
use glam::DVec3;
use laurus_asset::Plain;
use laurus_runtime::{
    Capture, Filming, Game, Phase, Placing, Plugin, Result, Size, Stage, captured,
};
use laurus_scene::{Id, Known, Model, Place, Standing};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const A_FRAME: Duration = Duration::from_millis(16);
const MANY: u32 = 60;
const FRAMES_UNTIL_THE_STAIR_COMES: usize = 90;

const A_FIGURE_HELD_STILL: &str = r#"laurus = "scene"
version = 1

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.stair]
place.at = [10.5, 0.08, 0.0]
solid.size = [1.0, 0.16, 1.0]

[entities.someone]
model.file = "models/figure.glb"
motion = { clip = "stand", pace = 0.0 }

[entities.left]
parent = "someone"
foot.joint = "left foot"

[entities.right]
parent = "someone"
foot.joint = "right foot"
"#;

type Wanted = BTreeMap<u64, DVec3>;

struct Shuffling(Sender<Wanted>);

struct Stepping;

struct Dice(u64);

impl Dice {
    fn under(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 33) as usize % most
    }
}

fn shuffles(world: &mut World, dice: &mut Dice, hidden: &mut Vec<(Entity, Model)>) {
    let mut all = world.query_filtered::<Entity, With<Model>>();

    let standing: Vec<Entity> = all.iter(world).collect();

    for entity in standing {
        match dice.under(12) {
            0 => {
                world.despawn(entity);
            }

            1 => {
                let model = world.entity_mut(entity).take::<Model>();

                hidden.extend(model.map(|model| (entity, model)));
            }

            2 => {
                let model = world.get::<Model>(entity).cloned().expect("a model");
                let place = Place {
                    at: [dice.under(1000) as f64, 1.0, 0.0],
                    ..Place::default()
                };

                world.spawn((model, place, Standing::default()));
            }

            3 | 4 => {
                let mut place = world.get_mut::<Place>(entity).expect("a place");

                place.at[2] += 1.5;
            }

            _ => {}
        }
    }

    if dice.under(3) == 0 {
        for (entity, model) in hidden.drain(..) {
            world.entity_mut(entity).insert(model);
        }
    }
}

impl Plugin for Shuffling {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        let wants = self.0.clone();
        let mut dice = Dice(11);
        let mut hidden = Vec::new();

        into.every_frame(Phase::Move, move |world: &mut World| {
            shuffles(world, &mut dice, &mut hidden);

            let mut all = world.query_filtered::<(Entity, &Place), With<Model>>();

            let wanted = all
                .iter(world)
                .map(|(entity, place)| (u64::from(entity.index_u32()), DVec3::from(place.at)))
                .collect();

            wants.send(wanted).ok();
        });

        Ok(())
    }
}

impl Plugin for Stepping {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        let mut frame = 0;

        into.every_frame(Phase::Move, move |world: &mut World| {
            frame += 1;

            if frame == FRAMES_UNTIL_THE_STAIR_COMES {
                let stair = world
                    .resource::<Known>()
                    .entity(&Id::new("stair").expect("an id"))
                    .expect("a stair");

                world.get_mut::<Place>(stair).expect("a place").at = [0.5, 0.08, 0.0];
            }
        });

        Ok(())
    }
}

fn a_scene_of_many() -> String {
    let mut scene = String::from("laurus = \"scene\"\nversion = 1\n[sky]\nlux = 0.0\n");

    for number in 0..MANY {
        writeln!(
            scene,
            "[entities.thing-{number}]\nplace.at = [{number}, 0.0, 0.0]\nmodel.file = \"models/square.gltf\"",
        )
        .expect("a line");
    }

    scene
}

#[test]
fn what_a_game_moves_takes_away_and_brings_back_is_what_is_placed() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let (wants, wanted) = channel();

    fs::write(scratch.path("many.toml"), a_scene_of_many()).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("many.toml"),
        &scratch.folders(),
        Game::with(&[&Shuffling(wants)]).expect("a game"),
    )
    .expect("a stage");

    let _ = wanted.try_iter().count();

    for frame in 0..60 {
        stage.advance(A_FRAME);

        let placed: Wanted = stage
            .placings()
            .all()
            .map(|(_, Placing { whose, at, .. })| (whose >> 32, *at))
            .collect();

        assert_eq!(
            placed,
            wanted.recv().expect("what is wanted"),
            "frame {frame}"
        );
        assert_eq!(placed.len(), stage.placings().all().count());
    }
}

#[test]
fn a_scene_that_stands_still_sends_nothing_after_its_first_frame() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("many.toml"), a_scene_of_many()).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("many.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");
    let into = scratch.path("shown.png");
    let capture = Capture {
        view: None,
        size: Size {
            width: 33,
            height: 33,
        },
        frames: 12,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: &into,
    };

    let spent = captured(&gpu, &mut stage, &capture).expect("a capture");

    assert!(spent.sent <= MANY / 10, "{}", spent.sent);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn what_is_in_a_region_is_placed_only_while_one_is_near_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let land = "laurus = \"scene\"\nversion = 1\n[entities.village]\nfrom = \"many.toml\"\nregion.reach = 100.0";

    fs::write(scratch.path("many.toml"), a_scene_of_many()).expect("a scene");
    fs::write(scratch.path("land.toml"), land).expect("a scene");

    let mut stage = Stage::open_to_edit(
        &gpu,
        &scratch.path("land.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    stage.looks_from(DVec3::ZERO);
    stage.wait_for_what_is_coming();

    let seen = [0.0, 900.0, 900.0, 0.0, 0.0].map(|x| {
        stage.looks_from(DVec3::X * x);
        stage.advance(A_FRAME);

        stage.placings().all().count()
    });

    let many = MANY as usize;

    assert_eq!(seen, [many, 0, 0, many, many]);
}

#[test]
fn a_figure_whose_feet_alone_find_other_ground_is_placed_as_it_now_stands() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("models/figure.glb"), Plain::Figure.as_glb()).expect("a model");
    fs::write(scratch.path("figure.toml"), A_FIGURE_HELD_STILL).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("figure.toml"),
        &scratch.folders(),
        Game::with(&[&Stepping]).expect("a game"),
    )
    .expect("a stage");

    stage.looks_from(DVec3::ZERO);

    let mut posed_after = |frames: usize| {
        for _ in 0..frames {
            stage.advance(A_FRAME);
        }

        let posed: Vec<_> = stage
            .placings()
            .all()
            .filter_map(|(_, placing)| placing.pose.clone())
            .collect();

        assert!(!posed.is_empty());

        posed
    };

    let on_flat_ground = posed_after(FRAMES_UNTIL_THE_STAIR_COMES - 10);
    let still_there = posed_after(5);
    let on_the_stair = posed_after(60);

    assert_eq!(on_flat_ground, still_there);
    assert_ne!(on_flat_ground, on_the_stair);
}
