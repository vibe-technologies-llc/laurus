use std::{path::Path, time::Duration};

use laurus_platform::Size;
use laurus_render::{Area, Aspect};
use laurus_runtime::{
    Around, Capture, Filming, Folders, Game, Overseer as _, Stage, Validation, Watched,
    captured_under, scene_asked_for, without_a_window,
};

use crate::{
    editor::Editor,
    error::{Error, Result},
    log::Messages,
};

const FRAMES_BEFORE_IT_SETTLES: usize = 4;
const FRAMES_OF_A_PICTURE: u32 = 128;
const FRAME: Duration = Duration::from_millis(16);

pub fn taken(
    messages: Messages,
    scene: &Path,
    [width, height]: [u32; 2],
    (selects, shows): (Option<&str>, Option<Aspect>),
    into: &Path,
) -> Result<()> {
    let runtime = |source| Error::Runtime { source };
    let folders = Folders::of_this_person().map_err(runtime)?;
    let scene = &scene_asked_for(scene).map_err(runtime)?;
    let gpu = without_a_window(Validation::of_this_build()).map_err(runtime)?;
    let size = Size { width, height };

    let mut stage = Stage::open_to_edit(&gpu, scene, &folders, Game::default()).map_err(runtime)?;
    let mut editor = Editor::new(messages, folders);

    editor.opens(scene);
    editor.shows(shows);

    let mut view = stage.waits_for_all_seen_from(None, size).map_err(runtime)?;
    let mut world_in = Area::whole(size);

    for frame in 0..FRAMES_BEFORE_IT_SETTLES {
        let overseen = editor
            .oversees(Around {
                gpu: &gpu,
                events: &[],
                size,
                points_a_pixel: 1.0,
                passed: FRAME,
                opens_for: None,
                spells: &|_| None,
                pasted: None,
                watched: Some(Watched {
                    stage: &mut stage,
                    view,
                    found: None,
                }),
            })
            .map_err(runtime)?;

        world_in = overseen.world_in;
        view = overseen.stands_at.unwrap_or(view);
        stage.looks_from(view.position);
        stage.advance(FRAME);

        if let (0, Some(word)) = (frame, selects) {
            editor.choose(word)?;
        }
    }

    captured_under(
        &gpu,
        &mut stage,
        view,
        &Capture {
            view: None,
            size,
            frames: FRAMES_OF_A_PICTURE,
            filming: Filming::Settled,
            hdr: false,
            upscaler: None,
            into,
        },
        (world_in, editor.overlay()),
    )
    .map_err(runtime)?;

    Ok(())
}
