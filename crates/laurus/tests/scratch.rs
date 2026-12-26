use std::{
    path::{Path, PathBuf},
    process::Command,
};

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_laurus");

pub struct Scratch(pub PathBuf, laurus_fuzz::Scratch);

impl Scratch {
    pub fn made() -> Self {
        let scratch = laurus_fuzz::Scratch::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "game");
        let folder = scratch.folder().to_path_buf();

        Self(folder, scratch)
    }

    pub fn program(&self, path: impl AsRef<Path>) -> Command {
        let mut command = Command::new(path.as_ref());

        command
            .current_dir(self.1.folder())
            .env("XDG_DATA_HOME", self.1.path("data"))
            .env("XDG_CONFIG_HOME", self.1.path("config"))
            .env("PIPEWIRE_REMOTE", self.1.path("no-sound"))
            .env_remove("WAYLAND_SOCKET");

        command
    }
}
