use std::{io, path::PathBuf};

use bevy_ecs::schedule::ScheduleBuildError;

use crate::backend;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the window failed")]
    Window {
        #[source]
        source: backend::Error,
    },
    #[error("the renderer failed")]
    Render {
        #[source]
        source: laurus_render::Error,
    },
    #[error("an asset could not be brought in")]
    Asset {
        #[source]
        source: laurus_asset::Error,
    },
    #[error("the scene {} could not be read", path.display())]
    ReadingAScene {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the scene {} is {bytes} bytes long, which no scene is", path.display())]
    SceneTooLarge { path: PathBuf, bytes: u64 },
    #[error("the scene {} makes no sense", path.display())]
    Scene {
        path: PathBuf,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("the bindings in {} could not be read", path.display())]
    ReadingBindings {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the bindings in {} make no sense", path.display())]
    Bindings {
        path: PathBuf,
        #[source]
        source: laurus_input::Error,
    },
    #[error("the scene could not be brought to life")]
    Spawning {
        #[source]
        source: laurus_scene::Error,
    },
    #[error("systems that touch the same thing are left to run in either order")]
    OrderLeftOpen {
        #[source]
        source: Box<ScheduleBuildError>,
    },
    #[error("the model {} is neither beside its scene nor among the sources", path.display())]
    NoSuchModel { path: PathBuf },
    #[error("the model path {} leads out of the folders models are read from", path.display())]
    ModelOutsideItsFolders { path: PathBuf },
    #[error("the scene has no view named {name}")]
    NoSuchView { name: String },
    #[error("a capture could not be encoded")]
    EncodingACapture {
        #[source]
        source: Box<png::EncodingError>,
    },
    #[error("no thread could be started to open a scene on")]
    NoThreadToOpenASceneOn {
        #[source]
        source: io::Error,
    },
    #[error("neither HOME nor the XDG folders say where models and settings are kept")]
    NoDataFolder,
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
