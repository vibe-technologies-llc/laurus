#[cfg(target_os = "linux")]
mod along;
#[cfg(target_os = "linux")]
mod aloud;
mod asked;
#[cfg(target_os = "linux")]
mod bar;
#[cfg(target_os = "linux")]
mod bench;
mod bending;
#[cfg(target_os = "linux")]
mod bringing;
#[cfg(target_os = "linux")]
mod camera;
mod catching;
#[cfg(target_os = "linux")]
mod checking;
#[cfg(target_os = "linux")]
mod clipping;
#[cfg(target_os = "linux")]
mod coding;
#[cfg(target_os = "linux")]
mod colour;
mod commands;
#[cfg(target_os = "linux")]
mod corners;
#[cfg(target_os = "linux")]
mod curves;
#[cfg(target_os = "linux")]
mod decorations;
#[cfg(target_os = "linux")]
mod deeds;
#[cfg(target_os = "linux")]
mod deleting;
#[cfg(all(test, target_os = "linux"))]
mod device;
#[cfg(target_os = "linux")]
mod dialog;
#[cfg(target_os = "linux")]
mod dock;
#[cfg(target_os = "linux")]
mod document;
#[cfg(target_os = "linux")]
mod doubling;
mod dragging;
#[cfg(target_os = "linux")]
mod editor;
#[cfg(target_os = "linux")]
mod error;
#[cfg(target_os = "linux")]
mod exporting;
#[cfg(target_os = "linux")]
mod face;
mod felt;
#[cfg(target_os = "linux")]
mod fetching;
#[cfg(target_os = "linux")]
mod figuring;
mod files;
#[cfg(target_os = "linux")]
mod filing;
mod filming;
mod following;
#[cfg(target_os = "linux")]
mod glyph;
#[cfg(target_os = "linux")]
mod graphing;
#[cfg(target_os = "linux")]
mod handles;
#[cfg(target_os = "linux")]
mod hub;
#[cfg(target_os = "linux")]
mod in_the_game;
mod in_the_plane;
#[cfg(target_os = "linux")]
mod kept_back;
mod keys;
#[cfg(target_os = "linux")]
mod layout;
#[cfg(target_os = "linux")]
mod lettering;
#[cfg(target_os = "linux")]
mod log;
#[cfg(target_os = "linux")]
mod look;
#[cfg(target_os = "linux")]
mod looking_back;
#[cfg(target_os = "linux")]
mod making_files;
#[cfg(target_os = "linux")]
mod mcp;
mod memory;
#[cfg(target_os = "linux")]
mod minding;
#[cfg(target_os = "linux")]
mod moving;

mod noding;
mod offering;
mod outlining;
mod over_a_game;

#[cfg(target_os = "linux")]
mod one_for_another;
mod palette;
mod panels;
mod parts_copied;
#[cfg(target_os = "linux")]
mod passed;
#[cfg(target_os = "linux")]
mod pen;
#[cfg(target_os = "linux")]
mod picked;
mod picture;
#[cfg(target_os = "linux")]
mod pictured;
#[cfg(target_os = "linux")]
mod placed;
#[cfg(target_os = "linux")]
mod places;
mod played;
#[cfg(target_os = "linux")]
mod popup;
#[cfg(target_os = "linux")]
mod portraying;

mod profiling;
mod project_settings;
#[cfg(target_os = "linux")]
mod respelling;
#[cfg(target_os = "linux")]
mod rooms;
#[cfg(target_os = "linux")]
mod samples;
#[cfg(target_os = "linux")]
mod scripts;
#[cfg(target_os = "linux")]
mod senses;
#[cfg(target_os = "linux")]
mod setting_down;
mod settings;
#[cfg(target_os = "linux")]
mod shaping;
mod sharing;
#[cfg(target_os = "linux")]
mod shortcuts;
#[cfg(target_os = "linux")]
mod shown;
mod speaking;
mod status;
mod storying;
#[cfg(target_os = "linux")]
mod tailoring;
#[cfg(target_os = "linux")]
mod testing;
mod tiling;
#[cfg(target_os = "linux")]
mod timing;
#[cfg(target_os = "linux")]
mod together;
mod tooling;
#[cfg(target_os = "linux")]
mod trash;
#[cfg(target_os = "linux")]
mod unsaved;
#[cfg(target_os = "linux")]
mod versions;
#[cfg(target_os = "linux")]
mod views;
#[cfg(target_os = "linux")]
mod window;

#[cfg(target_os = "linux")]
#[inline(never)]
fn run() -> error::Result<()> {
    use crate::asked::{Asked, HELP};

    let asked = Asked::by(std::env::args().skip(1))?;
    let messages = log::heard(match asked {
        Asked::Mcp { .. } => log::WHAT_SCRIPTS_SAY_TOO,
        _ => log::WHAT_IS_WRONG,
    })?;

    match asked {
        Asked::Help => println!("{HELP}"),
        Asked::Mcp { project, over } => mcp::served(messages, &project, over.as_deref())?,
        Asked::Window { scene } => window::shown(messages, scene)?,

        Asked::Picture {
            scene,
            size,
            scale,
            stands,
            into,
        } => picture::taken(messages, &scene, (size, scale), &stands, &into)?,
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    use std::{error::Error as _, process::ExitCode};

    if let Some(refused) = laurus_runtime::refused_by_the_processor("laurus-editor") {
        return refused;
    }

    let Err(error) = run() else {
        return ExitCode::SUCCESS;
    };

    eprintln!("laurus-editor: {error}");

    let mut cause = error.source();

    while let Some(because) = cause {
        eprintln!("  because {because}");
        cause = because.source();
    }

    ExitCode::FAILURE
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    eprintln!("laurus-editor: the editor does not run on this system yet");

    std::process::ExitCode::FAILURE
}
