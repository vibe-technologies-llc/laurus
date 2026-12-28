use std::{
    env, fs,
    ops::Range,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use laurus_asset::{Picture, decoded};
use laurus_fuzz::Scratch as FuzzScratch;
use laurus_runtime::SAMPLES;

const PROGRAM: &str = env!("CARGO_BIN_EXE_laurus-editor");
const CACHES: &str = "XDG_CACHE_HOME";
const HOME: &str = "HOME";
const BARE: &str = "laurus = \"scene\"\nversion = 1\n";
const DUSK: &str =
    "laurus = \"scene\"\nversion = 1\n\n[sky]\nsun_height = 2.0\nsun_bearing = 0.0\n";
const UNREADABLE: &str = "nonsense [[";
const SIZE: &str = "1100x700";
const ON_THE_FIRST_SAMPLE: &str = "156,615";
const ACROSS_THE_VIEW: Range<u32> = 180..830;
const DOWN_THE_VIEW: Range<u32> = 90..400;
const TIMES_NEARER_THE_SCENE_THAN_THE_EMPTY_EDITOR_IS: u64 = 4;

struct Scratch(FuzzScratch);

impl Scratch {
    fn made() -> Self {
        let scratch = Self(FuzzScratch::under(
            Path::new(env!("CARGO_TARGET_TMPDIR")),
            "shipped",
        ));

        fs::create_dir(scratch.0.path("home")).expect("a home");
        scratch.0.write("bare.toml", BARE.as_bytes());

        scratch
    }

    fn run(&self, program: &Path, arguments: &[&str]) -> Output {
        Command::new(program)
            .args(arguments)
            .args(["--size", SIZE])
            .current_dir(self.0.folder())
            .env(HOME, self.0.path("home"))
            .env("XDG_DATA_HOME", self.0.path("data"))
            .env("XDG_CONFIG_HOME", self.0.path("config"))
            .envs(where_drivers_keep_what_they_compiled().map(|kept| (CACHES, kept)))
            .output()
            .expect("the editor")
    }

    fn draws(&self, program: &Path, picture: &str, arguments: &[&str]) -> Picture {
        let said = self.run(program, &[arguments, &["--picture", picture]].concat());

        assert!(
            said.status.success(),
            "{}",
            String::from_utf8_lossy(&said.stderr)
        );

        let written = fs::read(self.0.path(picture)).expect("a picture");

        decoded(&written).expect("a picture that reads")
    }
}

fn is_without_a_gpu() -> bool {
    env::var("LAURUS_GPU").as_deref() == Ok("skip")
}

fn where_drivers_keep_what_they_compiled() -> Option<PathBuf> {
    env::var_os(CACHES)
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(&env::var_os(HOME)?).join(".cache")))
}

fn apart_in_the_view(one: &Picture, other: &Picture) -> u64 {
    DOWN_THE_VIEW
        .flat_map(|y| ACROSS_THE_VIEW.map(move |x| (y * one.width + x) as usize))
        .flat_map(|at| one.pixels[at].into_iter().zip(other.pixels[at]))
        .map(|(mine, theirs)| u64::from(mine.abs_diff(theirs)))
        .sum()
}

fn assert_shows_the_scene(opened: &Picture, directly: &Picture, empty: &Picture) {
    let from_the_scene = apart_in_the_view(opened, directly);
    let empty_from_the_scene = apart_in_the_view(empty, directly);

    assert!(
        from_the_scene * TIMES_NEARER_THE_SCENE_THAN_THE_EMPTY_EDITOR_IS < empty_from_the_scene,
        "{from_the_scene} from the scene, where the empty editor is {empty_from_the_scene}"
    );
}

#[test]
fn the_program_copied_alone_to_an_empty_folder_opens_its_samples() {
    if is_without_a_gpu() {
        return;
    }

    let scratch = Scratch::made();
    let program = scratch.0.path("laurus-editor");
    let first = SAMPLES.first().expect("a sample");

    fs::copy(PROGRAM, &program).expect("a copy of the program");

    let clicked = scratch.draws(
        &program,
        "hub.png",
        &["bare.toml", "--hub", "--clicks", ON_THE_FIRST_SAMPLE],
    );

    let copy = scratch.0.path("home").join(first.name);
    let scene = copy.join(first.scene());

    assert!(copy.join("project.toml").is_file());
    assert!(scene.is_file());

    let scene = scene.to_str().expect("a path in words");
    let directly = scratch.draws(&program, "directly.png", &[scene]);
    let empty = scratch.draws(&program, "empty.png", &["bare.toml"]);

    assert_shows_the_scene(&clicked, &directly, &empty);
}

#[test]
fn a_scene_opened_while_the_picture_is_taken_is_the_one_it_shows() {
    if is_without_a_gpu() {
        return;
    }

    let scratch = Scratch::made();
    let program = Path::new(PROGRAM);

    scratch.0.write("dusk.toml", DUSK.as_bytes());

    let opened = scratch.draws(
        program,
        "opened.png",
        &[
            "bare.toml",
            "--hub",
            "--presses",
            "Control+KeyO",
            "--types",
            "dusk.toml",
            "--presses",
            "Enter",
        ],
    );
    let directly = scratch.draws(program, "directly.png", &["dusk.toml"]);
    let empty = scratch.draws(program, "empty.png", &["bare.toml"]);

    assert_shows_the_scene(&opened, &directly, &empty);
}

#[test]
fn a_scene_that_does_not_open_is_an_error_and_no_picture_is_written() {
    if is_without_a_gpu() {
        return;
    }

    let scratch = Scratch::made();

    scratch.0.write("broken.toml", UNREADABLE.as_bytes());

    let said = scratch.run(
        Path::new(PROGRAM),
        &[
            "bare.toml",
            "--picture",
            "never.png",
            "--presses",
            "Control+KeyO",
            "--types",
            "broken.toml",
            "--presses",
            "Enter",
        ],
    );
    let told = String::from_utf8_lossy(&said.stderr);

    assert!(!said.status.success(), "{told}");
    assert!(told.contains("broken.toml makes no sense"), "{told}");
    assert!(!scratch.0.path("never.png").exists());
}
