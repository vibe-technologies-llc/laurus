use std::{env, path::PathBuf, time::Instant};

use laurus_render::{Brand, Overlay, parts_of, parts_that_generate_frames};
use laurus_runtime::{
    Around, EngineWords, Folders, Game, Nobody, Overseer, Oversight,
    settings::{Change, GENERATED, QUALITY, UPSCALER},
    upscaler_taken_in,
};

use crate::{
    gpu_is_skipped,
    hosted::Compositor,
    presenting::{SETTLES_WITHIN, session_in},
    staging::Scratch,
};

const FOLDER: &str = "LAURUS_FSR";
const GENERATED_ENOUGH: u64 = 30;

fn folder() -> Option<PathBuf> {
    let folder = env::var_os(FOLDER)
        .map(PathBuf::from)
        .or_else(|| Some(Folders::of_this_person().ok()?.upscalers.join("fsr")))?;

    parts_of(Brand::Fsr)
        .chain(parts_that_generate_frames())
        .all(|part| folder.join(part).is_file())
        .then_some(folder)
}

const PLACE_OF_FSR: f32 = 1.0;

#[derive(Default)]
struct Generating {
    asked: bool,
    refused: Option<EngineWords>,
}

impl Overseer for Generating {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        if let Some(watched) = &mut around.watched {
            let stage = &mut watched.stage;

            if !self.asked {
                stage.adjust(Change::Set(QUALITY, 2.0));
                stage.adjust(Change::Set(UPSCALER, PLACE_OF_FSR));
                stage.adjust(Change::Set(GENERATED, 1.0));
                self.asked = true;
            } else if let Some(reason) = stage.unavailable(GENERATED) {
                self.refused = Some(reason);
            }
        }

        Nobody.oversees(around)
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}

#[test]
fn a_frame_generated_between_each_two_is_presented_and_validation_hears_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let Some(folder) = folder() else {
        eprintln!(
            "passed over: AMD's FSR frame generation is in neither {FOLDER} nor the person's data folder"
        );

        return;
    };

    let scratch = Scratch::with_a_scene();
    let folders = scratch.folders();

    upscaler_taken_in(Brand::Fsr, &folder, &folders).expect("FSR taken in");

    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("its own"),
            folders,
            || Ok(Game::default()),
        )
        .expect("a scene");

    let began = Instant::now();
    let mut generating = Generating::default();

    while generating.refused.is_none() && session.frames_generated() < GENERATED_ENOUGH {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame_under(&mut generating).expect("a frame");
    }

    if let Some(reason) = generating.refused {
        eprintln!("passed over: {reason}");

        return;
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}
