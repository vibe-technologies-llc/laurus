use std::{path::Path, time::Duration};

use laurus_color::ImageDescription;
use laurus_platform::{Event, Position, Size};
use laurus_render::{Area, Effort};
use laurus_runtime::{
    Around, Capture, Filming, Folders, Game, Overseer as _, Spent, Stage, Validation, Watched,
    captured_under, scene_asked_for, without_a_window_beside,
};

use crate::{
    asked::Stands,
    dock::Pane,
    editor::Editor,
    error::{Error, Result},
    log::Messages,
};

const FRAMES_BEFORE_IT_SETTLES: usize = 4;
const FRAMES_PLAYED: usize = 60;
const FRAMES_A_DIALOG_COMES_IN: usize = 16;
const FRAMES_OF_A_PICTURE: u32 = 128;
const FRAMES_TO_TIME: u32 = 32;
const AS_PLAYED: Filming = Filming::Walking {
    metres_a_second: 0.0,
    effort: Effort::LIVE,
};
const FRAME: Duration = Duration::from_millis(16);

fn points_at_the_middle(of: Area) -> Event {
    let [x, y] = [of.at[0] + of.size.width / 2, of.at[1] + of.size.height / 2].map(f64::from);

    Event::PointerMoved {
        to: Position { x, y },
    }
}

pub fn taken(
    messages: Messages,
    scene: &Path,
    [width, height]: [u32; 2],
    stands: &Stands,
    into: &Path,
) -> Result<()> {
    let runtime = |source| Error::Runtime { source };
    let folders = Folders::of_this_person().map_err(runtime)?;
    let scene = &scene_asked_for(scene).map_err(runtime)?;

    let gpu = without_a_window_beside(&folders, Validation::of_this_build()).map_err(runtime)?;
    let size = Size { width, height };

    let mut stage = Stage::open_to_edit(&gpu, scene, &folders, Game::default()).map_err(runtime)?;
    let mut editor = Editor::new(messages, folders);

    editor.opens(scene);
    editor.shows(stands.shows);
    editor.holds_a_brush(stands.shapes);
    editor.brings_up(stands.pane);

    let mut view = stage.waits_for_all_seen_from(None, size).map_err(runtime)?;
    let mut world_in = Area::whole(size);
    let mut points_at = None;
    let mut spent = Spent::default();
    let mut peeks_at = None;

    let is_timed = matches!(stands.pane, Some(Pane::Costs | Pane::Graph));

    let taken_as = |filming, frames| Capture {
        view: None,
        size,
        frames,
        filming,
        hdr: false,
        upscaler: None,
        accounts: stands.pane == Some(Pane::Graph),
        peeks_at: None,
        into,
    };

    let frames = [
        (true, FRAMES_BEFORE_IT_SETTLES),
        (stands.plays, FRAMES_PLAYED),
        (
            stands.project || stands.picks.is_some(),
            FRAMES_A_DIALOG_COMES_IN,
        ),
    ]
    .into_iter()
    .filter_map(|(is_asked, frames)| is_asked.then_some(frames))
    .sum::<usize>();

    for frame in 0..frames {
        let overseen = editor
            .oversees(Around {
                gpu: &gpu,
                timed: &spent.timed,
                culled: spent.culled,
                account: spent.account.as_ref(),
                events: points_at.as_slice(),
                size,
                points_a_pixel: 1.0,
                display: ImageDescription::UNDESCRIBED,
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
        peeks_at = overseen.peeks_at;
        view = overseen.stands_at.unwrap_or(view);
        stage.looks_from(view.position);
        stage.advance(FRAME);

        points_at = stands
            .shapes
            .is_some()
            .then(|| points_at_the_middle(world_in));

        if let (0, Some(word)) = (frame, &stands.selects) {
            editor.choose(word)?;
        }

        if let (0, Some(word)) = (frame, &stands.picks) {
            editor.picks(word)?;
        }

        if frame == 0 {
            editor.is_asked_first(stands);
        }

        if frame + 2 == frames && is_timed {
            spent = captured_under(
                &gpu,
                &mut stage,
                view,
                &taken_as(AS_PLAYED, FRAMES_TO_TIME),
                (world_in, None),
            )
            .map_err(runtime)?;

            if let Some(word) = &stands.peeks {
                editor.peeks(word, spent.account.as_ref())?;
            }
        }
    }

    let filming = if peeks_at.is_some() {
        taken_as(AS_PLAYED, FRAMES_TO_TIME)
    } else {
        taken_as(Filming::Settled, FRAMES_OF_A_PICTURE)
    };

    captured_under(
        &gpu,
        &mut stage,
        view,
        &Capture {
            peeks_at,
            ..filming
        },
        (world_in, editor.overlay()),
    )
    .map_err(runtime)?;

    Ok(())
}
