use std::{fs, path::Path, time::Duration};

use bevy_ecs::world::World;
use laurus_asset::Plain;
use laurus_render::Pose;
use laurus_runtime::{
    Capture, Filming, Game, Gpu, Lighting, Morph, Phase, Plugin, Result, Size, Stage, captured,
};

use crate::{
    gpu_is_skipped,
    staging::{GLOWING_SQUARE, Scratch, gpu, shown},
};

const A_FRAME: Duration = Duration::from_millis(16);
const WHEN_A_FACE_SMILES: &str = "0.8";
const PICTURE: Size = Size {
    width: 96,
    height: 96,
};
const LEVELS_NOISE_IS_WORTH: f32 = 1.0;

struct Growing(&'static [f32]);

impl Plugin for Growing {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        let mut weights = self.0.iter();

        into.every_frame(Phase::Move, move |world: &mut World| {
            let grows = world
                .query::<&mut Morph>()
                .single_mut(world)
                .expect("a shape");

            if let Some(weight) = weights.next() {
                grows.into_inner().weight = *weight;
            }
        });

        Ok(())
    }
}

fn a_square_that_grows() -> String {
    GLOWING_SQUARE
        .replace(
            r#""attributes": { "POSITION": 0 }"#,
            r#""attributes": { "POSITION": 0 }, "targets": [{ "POSITION": 0 }]"#,
        )
        .replace(
            r#""meshes": [{"#,
            r#""meshes": [{ "extras": { "targetNames": ["grows"] },"#,
        )
}

fn staged(scratch: &Scratch, gpu: &Gpu, entities: &str, game: Game) -> Stage {
    let path = scratch.path("shaped.toml");
    let text = format!("laurus = \"scene\"\nversion = 1\n\n[sky]\nlux = 0.0\n\n{entities}");

    fs::write(&path, text).expect("a scene");

    Stage::open(gpu, &path, &scratch.folders(), game).expect("a stage")
}

fn poses(stage: &Stage) -> Vec<Option<Pose>> {
    stage
        .placings()
        .all()
        .map(|(_, placing)| placing.pose.clone())
        .collect()
}

fn mean_apart(one: &Path, other: &Path) -> f32 {
    let [(_, one), (_, other)] = [one, other].map(shown);

    let apart: f32 = one
        .iter()
        .zip(&other)
        .map(|(one, other)| f32::from(one.abs_diff(*other)))
        .sum();

    apart / one.len() as f32
}

#[test]
fn a_shape_set_by_its_name_is_placed_as_the_clip_that_weighs_it_has_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("models/face.glb"), Plain::Face.as_glb()).expect("a model");

    let posed = |entities: &str| {
        let mut stage = staged(&scratch, &gpu, entities, Game::default());

        stage.advance(A_FRAME);
        poses(&stage)
    };
    let rests = posed("[entities.face]\nmodel.file = \"models/face.glb\"\n");
    let played = posed(&format!(
        "[entities.face]\nmodel.file = \"models/face.glb\"\nmotion = {{ clip = \"moods\", pace = 0.0, seconds = {WHEN_A_FACE_SMILES} }}\n",
    ));
    let is_set = posed(
        "[entities.face]\nmodel.file = \"models/face.glb\"\n\n[entities.smiles]\nparent = \"face\"\nmorph = { name = \"smile\", weight = 1.0 }\n",
    );
    let keeps_volume =
        posed("[entities.face]\nmodel = { file = \"models/face.glb\", keeps_volume = 1.0 }\n");

    assert!(rests.iter().all(Option::is_some));
    assert_eq!(is_set, played);
    assert_ne!(is_set, rests);
    assert_ne!(keeps_volume, rests);
}

#[test]
fn a_model_with_shapes_and_no_joints_is_posed_from_the_first_time_one_shows() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("models/grows.gltf"), a_square_that_grows()).expect("a model");

    let mut stage = staged(
        &scratch,
        &gpu,
        "[entities.square]\nmodel.file = \"models/grows.gltf\"\n\n[entities.grows]\nparent = \"square\"\nmorph.name = \"grows\"\n",
        Game::with(&[&Growing(&[0.0, 0.0, 0.5, 0.0])]).expect("a game"),
    );

    let [before, grown, after] = [(); 3].map(|()| {
        stage.advance(A_FRAME);
        poses(&stage)
    });

    assert_eq!(before, [None]);
    assert_eq!(grown, [Some(Pose::of([]).weighed([0.5]))]);
    assert_eq!(after, [Some(Pose::of([]).weighed([0.0]))]);
}

#[test]
fn a_shape_set_in_a_scene_is_drawn_as_a_model_made_in_it_traced_and_rasterized() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("models/grows.gltf"), a_square_that_grows()).expect("a model");

    let around = r#"
[entities.floor]
place = { at = [-2.0, -0.2, 2.0], pitch = 90.0, scale = 4.0 }
model = { file = "models/square.gltf", nits = 0.0 }

[entities.view]
place = { at = [1.0, 1.0, 5.0] }
view = { field = 50.0 }
"#;

    let grown = format!(
        "[entities.square]\nmodel = {{ file = \"models/grows.gltf\", nits = 100.0 }}\n\n[entities.grows]\nparent = \"square\"\nmorph = {{ name = \"grows\", weight = 1.0 }}\n{around}",
    );
    let ungrown = grown.replace("weight = 1.0", "weight = 0.0");
    let made_so = format!(
        "[entities.square]\nplace.scale = 2.0\nmodel = {{ file = \"models/square.gltf\", nits = 100.0 }}\n{around}",
    );

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        let taken = [
            ("grown.png", &grown),
            ("made.png", &made_so),
            ("ungrown.png", &ungrown),
        ]
        .map(|(name, scene)| {
            let into = scratch.path(name);
            let mut stage = staged(&scratch, &gpu, scene, Game::default());

            stage.lit_by(Some(lighting));

            let capture = Capture {
                view: None,
                size: PICTURE,
                frames: 16,
                filming: Filming::Settled,
                hdr: false,
                upscalers: None,
                accounts: false,
                counts_rays: false,
                peeks_at: None,
                into: &into,
            };

            captured(&gpu, &mut stage, &capture).expect("a capture");
            into
        });
        let [grown, made, ungrown] = &taken;

        let is_apart = mean_apart(grown, made);
        let would_be_apart = mean_apart(ungrown, made);

        assert!(is_apart < LEVELS_NOISE_IS_WORTH, "{lighting:?}: {is_apart}");
        assert!(
            would_be_apart > 4.0 * LEVELS_NOISE_IS_WORTH,
            "{lighting:?}: {would_be_apart}"
        );
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
