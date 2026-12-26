use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use laurus_runtime::{
    Decorations, Error as Failed, Extent, Folders, Game, Opened, Request, Session, Step,
    Validation, ends_the_run, mark,
};

use crate::{
    editor::Editor,
    error::{Error, Result},
    log::Messages,
};

const WIDTH: NonZeroU32 = NonZeroU32::new(1600).unwrap();
const HEIGHT: NonZeroU32 = NonZeroU32::new(900).unwrap();
const LEAST_WIDTH: NonZeroU32 = NonZeroU32::new(960).unwrap();
const LEAST_HEIGHT: NonZeroU32 = NonZeroU32::new(600).unwrap();

fn runtime(source: Failed) -> Error {
    Error::Runtime {
        source: Box::new(source),
    }
}

fn request() -> Request {
    Request {
        title: "Laurus editor".to_owned(),
        application: "laurus-editor".to_owned(),
        extent: Extent::new(WIDTH, HEIGHT),
        least: Some(Extent::new(LEAST_WIDTH, LEAST_HEIGHT)),
        fills_the_screen: false,
        screen: None,
        is_a_game: false,
        icon: mark(),
        decorations: Decorations::ByTheWindow,
        letters: None,
    }
}

pub fn shown(messages: Messages, scene: Option<PathBuf>) -> Result<()> {
    let request = request();
    let folders = Folders::of_this_person().map_err(runtime)?;

    let mut editor = Editor::new(messages, folders.clone()).remembering();

    let looked_out_for = editor.looks_out_for_crashes();
    let mut session = Session::open(&request, Validation::of_this_build(), &folders)
        .and_then(|session| session.upscaled_by(None, &folders))
        .map_err(runtime)?
        .with_sound(&request.title)
        .told_to_a_screen_reader(&request.title);
    let here = Path::new(".");

    let mut to_open = scene
        .or_else(|| Opened::is_at(here).then(|| here.to_owned()))
        .map(|asked_for| editor.begins_with(&asked_for))
        .transpose()?
        .flatten();

    while !editor.leaves() {
        if editor.takes_the_wish_to_close() {
            session.closes();
        }

        if let Some(snapshot) = session.take_the_snapshot() {
            editor.keeps_the_snapshot(snapshot);
        }

        if let Some(path) = to_open.take() {
            editor.opens(&path);
            session
                .edit(&path, folders.clone(), || Ok(Game::default()))
                .map_err(runtime)?;
        }

        match session.frame_under(&mut editor) {
            Ok(Step::Drew(_)) => {}
            Ok(Step::Closed) => editor.is_asked_to_leave(),

            Err(source @ (Failed::Window { .. } | Failed::Render { .. })) => {
                ends_the_run(looked_out_for.as_ref(), &source);

                return Err(runtime(source));
            }

            Err(source) => editor.complain(&runtime(source)),
        }

        to_open = editor.take_what_to_open();
    }

    session.closes();

    if let Some(snapshot) = session.take_the_snapshot() {
        editor.keeps_the_snapshot(snapshot);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use laurus_runtime::Decorations;

    use super::request;

    #[test]
    fn the_editor_is_no_game_draws_its_own_title_bar_and_may_be_made_smaller_than_it_opens() {
        let request = request();
        let least = request.least.expect("a least size");

        assert!(!request.is_a_game && !request.icon.is_empty());
        assert_eq!(request.decorations, Decorations::ByTheWindow);
        assert!(least.width < request.extent.width && least.height < request.extent.height);
    }
}
