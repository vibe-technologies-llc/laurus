use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

use laurus_runtime::SAMPLES;

const PROGRAM: &str = env!("CARGO_BIN_EXE_laurus-editor");
const CACHES: &str = "XDG_CACHE_HOME";
const HOME: &str = "HOME";
const BARE: &str = "laurus = \"scene\"\nversion = 1\n";
const SIZE: &str = "1100x700";
const ON_THE_FIRST_SAMPLE: &str = "156,480";

struct Scratch(PathBuf);

impl Scratch {
    fn made() -> Self {
        let folder =
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("shipped-{}", process::id()));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn where_drivers_keep_what_they_compiled() -> Option<PathBuf> {
    env::var_os(CACHES)
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&env::var_os(HOME)?).join(".cache")))
}

#[test]
fn the_program_copied_alone_to_an_empty_folder_opens_its_samples() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let program = scratch.0.join("laurus-editor");
    let home = scratch.0.join("home");
    let first = SAMPLES.first().expect("a sample");

    fs::copy(PROGRAM, &program).expect("a copy of the program");
    fs::create_dir(&home).expect("a home");
    fs::write(scratch.0.join("bare.toml"), BARE).expect("a scene");

    let said = Command::new(&program)
        .args(["bare.toml", "--hub", "--size", SIZE])
        .args(["--picture", "hub.png", "--clicks", ON_THE_FIRST_SAMPLE])
        .current_dir(&scratch.0)
        .env(HOME, &home)
        .env("XDG_DATA_HOME", scratch.0.join("data"))
        .env("XDG_CONFIG_HOME", scratch.0.join("config"))
        .envs(where_drivers_keep_what_they_compiled().map(|kept| (CACHES, kept)))
        .output()
        .expect("the editor");

    let copy = home.join(first.name);

    assert!(
        said.status.success(),
        "{}",
        String::from_utf8_lossy(&said.stderr)
    );
    assert!(scratch.0.join("hub.png").is_file());
    assert!(copy.join("project.toml").is_file());
    assert!(copy.join(first.scene()).is_file());
}
