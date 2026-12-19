use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use laurus_runtime::{
    Error as Failed, Extent, Folders, Game, Opened, Request, Session, Step, Validation,
};

use crate::{
    editor::Editor,
    error::{Error, Result},
    log::Messages,
};

const WIDTH: NonZeroU32 = NonZeroU32::new(1600).unwrap();
const HEIGHT: NonZeroU32 = NonZeroU32::new(900).unwrap();

fn runtime(source: Failed) -> Error {
    Error::Runtime { source }
}

pub fn shown(messages: Messages, scene: Option<PathBuf>) -> Result<()> {
    let request = Request {
        title: "Laurus editor".to_owned(),
        application: "laurus-editor".to_owned(),
        extent: Extent::new(WIDTH, HEIGHT),
        fills_the_screen: false,
    };
    let folders = Folders::of_this_person().map_err(runtime)?;

    let mut editor = Editor::new(messages, folders.clone()).remembering();
    let mut session = Session::open(&request, Validation::of_this_build(), &folders)
        .and_then(|session| session.upscaled_by(None, &folders))
        .map_err(runtime)?
        .with_sound(&request.title);
    let here = Path::new(".");

    let mut to_open = scene
        .or_else(|| Opened::is_at(here).then(|| here.to_owned()))
        .map(|asked_for| editor.scene_to_open(&asked_for))
        .transpose()?
        .or_else(|| editor.last_open());

    if to_open.is_none() {
        editor.asks_what_to_open();
    }

    while !editor.leaves() {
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
                return Err(runtime(source));
            }

            Err(source) => editor.complain(&runtime(source)),
        }

        to_open = editor.take_what_to_open();
    }

    Ok(())
}
