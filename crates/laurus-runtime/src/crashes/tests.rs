use std::{
    env,
    fs::{self, File},
    panic,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use toml::{Table, Value};
use tracing::subscriber::with_default;
use tracing_subscriber::{layer::SubscriberExt as _, registry};

use super::{
    Crashes, Device, End, Ended, LATELY, Lately, MOST_BYTES_OF_A_LINE, MOST_LINES, MOST_REPORTS,
    Moment, NOTED, Private, Report, RunLog, a_frame_passed, ends_the_run, kept, notes_the_scene,
    reports_in,
};
use crate::{error::Error, stage::Folders};

const MOST_BYTES_OF_A_REPORT: usize = 256 << 10;
const A_DAY_IN_DECEMBER: u64 = 1_766_312_130;

pub(super) struct Scratch(PathBuf);

impl Scratch {
    pub(super) fn new(named: &str) -> Self {
        let scratch =
            Self(env::temp_dir().join(format!("laurus-crashes-{named}-{}", process::id())));

        fs::create_dir_all(&scratch.0).expect("a folder");

        scratch
    }

    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.path("sources"),
            library: self.path("library"),
            settings: self.path("settings"),
            saves: self.path("saves"),
            upscalers: self.path("data"),
            packs: self.path("packs"),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn a_device() -> Device {
    Device {
        name: "A Radeon".to_owned(),
        kind: "discrete".to_owned(),
        driver: "radv Mesa 26.0.0".to_owned(),
        vulkan: "1.4.335".to_owned(),
    }
}

fn the(report: &Table, section: &str, key: &str) -> Value {
    report[section][key].clone()
}

fn says_as_a_word(text: &str, word: &str) -> bool {
    text.split(|letter: char| !letter.is_alphanumeric())
        .any(|said| said == word)
}

#[test]
fn a_game_that_panics_leaves_a_report_beside_its_saves_that_names_nobody() {
    let scratch = Scratch::new("panics");
    let folders = scratch.folders();
    let scene = scratch.path("valley/scene.toml");
    let home = env::var("HOME").ok().filter(|home| home.len() > 1);
    let person = env::var("USER").ok().filter(|person| !person.is_empty());

    let (lookout, ended) = Crashes::of_the_game_of(&scene, &folders)
        .watched()
        .expect("a lookout");

    assert!(ended.is_empty());

    notes_the_scene(&scene, None);
    NOTED.lock().device = Some(a_device());
    with_default(registry().with(Lately), || {
        tracing::warn!(file = "ball.glb", "a model is missing");
    });

    for _ in 0..3 {
        a_frame_passed();
    }

    let message = format!(
        "nothing is at {}/valley for {}",
        home.as_deref().unwrap_or("/home/nobody"),
        person.as_deref().unwrap_or("nobody")
    );
    let caught = panic::catch_unwind(|| panic!("{message}"));

    drop(lookout);

    assert!(caught.is_err());

    let reports = reports_in(&folders.crashes().join("valley")).expect("the reports");

    assert_eq!(reports.len(), 1);

    let text = fs::read_to_string(&reports[0]).expect("a report");
    let report: Table = text.parse().expect("a report that is TOML");

    assert_eq!(report["laurus"].as_str(), Some("crash"));
    assert_eq!(report["version"].as_integer(), Some(1));
    assert_eq!(
        report["engine"].as_str(),
        Some(concat!("laurus ", env!("CARGO_PKG_VERSION")))
    );
    assert_eq!(report["game"].as_str(), Some("valley"));
    assert!(
        report["scene"]
            .as_str()
            .is_some_and(|scene| scene.ends_with("valley/scene.toml"))
    );
    assert_eq!(report["frames"].as_integer(), Some(3));
    assert!(
        report["played_seconds"]
            .as_float()
            .is_some_and(|seconds| seconds >= 0.0)
    );
    assert!(report["at"].as_str().is_some_and(|at| at.ends_with("UTC")));
    assert!(
        report["system"]
            .as_str()
            .is_some_and(|system| !system.is_empty())
    );
    assert!(
        the(&report, "panic", "message")
            .as_str()
            .is_some_and(|said| said.starts_with("nothing is at ") && said.contains("/valley"))
    );
    assert!(
        the(&report, "panic", "place")
            .as_str()
            .is_some_and(|place| place.contains("crashes/tests.rs"))
    );
    assert!(
        the(&report, "panic", "thread")
            .as_str()
            .is_some_and(|thread| !thread.is_empty())
    );
    assert_eq!(the(&report, "device", "name").as_str(), Some("A Radeon"));
    assert_eq!(
        the(&report, "device", "driver").as_str(),
        Some("radv Mesa 26.0.0")
    );
    assert!(
        the(&report, "log", "lines")
            .as_array()
            .is_some_and(|lines| lines.iter().any(|line| line
                .as_str()
                .is_some_and(|line| line.contains("a model is missing file=\"ball.glb\""))))
    );
    assert!(
        the(&report, "backtrace", "calls")
            .as_str()
            .is_some_and(|calls| !calls.is_empty())
    );

    if let Some(home) = &home {
        assert!(!text.contains(home.as_str()), "{text}");
        assert!(text.contains("nothing is at ~/valley"), "{text}");
    }

    if let Some(person) = &person {
        assert!(!says_as_a_word(&text, person), "{text}");
    }

    let (_lookout, ended) = Crashes::of_the_game_of(&scene, &folders)
        .watched()
        .expect("a lookout again");

    assert_eq!(
        ended,
        [Ended::Reported {
            game: "valley".to_owned(),
            report: reports[0].clone(),
        }]
    );
    assert!(
        ended[0]
            .to_string()
            .contains(&reports[0].display().to_string())
    );
}

#[test]
fn a_panic_is_still_told_to_the_hook_there_was_before() {
    let scratch = Scratch::new("chained");
    let told = Arc::new(AtomicBool::new(false));
    let telling = Arc::clone(&told);

    panic::set_hook(Box::new(move |_| telling.store(true, Ordering::SeqCst)));

    let (_lookout, _) = Crashes::of_the_editor(&scratch.folders())
        .watched()
        .expect("a lookout");

    panic::catch_unwind(|| panic!("the editor breaks")).ok();

    assert!(told.load(Ordering::SeqCst));
    assert_eq!(
        reports_in(&scratch.path("crashes/laurus-editor"))
            .expect("the reports")
            .len(),
        1
    );
}

#[test]
fn only_the_latest_reports_are_kept() {
    let scratch = Scratch::new("kept");
    let folder = scratch.path("crashes/valley");

    fs::create_dir_all(&folder).expect("a folder");

    for second in 0..MOST_REPORTS as u64 + 3 {
        kept(
            &folder,
            "laurus = \"crash\"\n",
            Duration::from_secs(A_DAY_IN_DECEMBER + second),
        )
        .expect("a report");
    }

    let reports = reports_in(&folder).expect("the reports");

    assert_eq!(reports.len(), MOST_REPORTS);
    assert_eq!(
        reports[0].file_name().and_then(|name| name.to_str()),
        Some("2025-12-21T10-15-33.000.toml")
    );
}

#[test]
fn a_log_too_long_is_cut_to_its_last_lines_and_a_report_stays_small() {
    let said = 3 * MOST_LINES;

    with_default(registry().with(Lately), || {
        for turn in 0..said {
            tracing::warn!("{turn} {}", "x".repeat(10_000));
        }
    });

    let lately: Vec<String> = LATELY.lock().iter().cloned().collect();

    assert_eq!(lately.len(), MOST_LINES);
    assert!(lately.iter().all(|line| line.len() <= MOST_BYTES_OF_A_LINE));
    assert!(
        lately
            .last()
            .is_some_and(|line| line.contains(&format!(": {} x", said - 1)))
    );

    let report = Report {
        game: "\"".repeat(10_000),
        scene: Some("\\".repeat(10_000)),
        at: Duration::from_secs(A_DAY_IN_DECEMBER),
        played: Duration::from_secs(60),
        frames: u64::MAX,
        system: "\u{7}".repeat(10_000),
        compositor: Some("\"".repeat(10_000)),
        device: Some(a_device()),
        thread: "\"".repeat(10_000),
        message: "\"".repeat(1 << 20),
        end: End::Panicked {
            place: Some("\\".repeat(10_000)),
            backtrace: "\"\n\\".repeat(1 << 20),
        },
        log: (0..10 * MOST_LINES)
            .map(|_| "\"\u{0}".repeat(10_000))
            .collect(),
        log_file: Some("\"".repeat(10_000)),
    };

    let written = report.written(&Private::default());

    let read: Table = written.parse().expect("a report that is TOML");

    assert!(
        written.len() <= MOST_BYTES_OF_A_REPORT,
        "{} bytes",
        written.len()
    );
    assert_eq!(
        the(&read, "log", "lines").as_array().map(Vec::len),
        Some(MOST_LINES)
    );
    assert_eq!(read["frames"].as_integer(), Some(i64::MAX));
}

#[test]
fn a_run_that_ended_without_a_report_is_told_and_one_still_running_is_not() {
    let scratch = Scratch::new("unreported");
    let folders = scratch.folders();
    let folder = folders.crashes().join("valley");
    let scene = scratch.path("valley/scene.toml");

    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("1.playing"), "").expect("a mark");
    fs::write(folder.join("3.playing"), "../../saves/elsewhere.toml").expect("a mark");

    let running = File::create(folder.join("2.playing")).expect("a mark");

    running.lock().expect("a lock");

    let (lookout, ended) = Crashes::of_the_game_of(&scene, &folders)
        .watched()
        .expect("a lookout");

    let unreported = Ended::Unreported {
        game: "valley".to_owned(),
    };

    assert_eq!(ended, [unreported.clone(), unreported]);
    assert!(!folder.join("1.playing").exists());
    assert!(folder.join("2.playing").exists());
    assert!(!folder.join("3.playing").exists());

    drop(lookout);

    let left: Vec<_> = fs::read_dir(&folder)
        .expect("the folder")
        .flatten()
        .map(|entry| entry.file_name())
        .collect();

    assert_eq!(left, ["2.playing"]);

    let (_lookout, ended) = Crashes::of_the_game_of(&scene, &folders)
        .watched()
        .expect("a lookout again");

    assert!(ended.is_empty());
}

#[test]
fn the_home_folder_the_person_and_the_machine_are_hidden_wherever_they_are_said() {
    let private = Private {
        home: Some("/home/ana".to_owned()),
        name: Some("ana".to_owned()),
        machine: Some("anas-box".to_owned()),
    };

    assert_eq!(
        private.hidden("/home/ana/.cargo/a.rs, ana_b on anas-box.lan: banana"),
        "~/.cargo/a.rs, someone_b on this-machine.lan: banana"
    );
    assert_eq!(Private::default().hidden("/home/ana"), "/home/ana");
}

#[test]
fn a_moment_is_named_by_its_date_and_time_in_utc() {
    let moment = Moment::of(Duration::from_millis(A_DAY_IN_DECEMBER * 1000 + 500));

    assert_eq!(moment.named(), "2025-12-21T10-15-30.500");
    assert_eq!(moment.said(), "2025-12-21 10:15:30 UTC");
    assert_eq!(
        Moment::of(Duration::from_secs(951_782_400)).said(),
        "2000-02-29 00:00:00 UTC"
    );
    assert_eq!(
        Moment::of(Duration::ZERO).named(),
        "1970-01-01T00-00-00.000"
    );
}

fn a_lost_card() -> Error {
    Error::Render {
        source: laurus_render::Error::Vulkan(laurus_vk::Error::lost_while(
            laurus_vk::Op::Submitting,
        )),
    }
}

fn the_logs_in(folder: &Path) -> Vec<PathBuf> {
    let mut logs: Vec<PathBuf> = fs::read_dir(folder)
        .expect("the logs")
        .flatten()
        .map(|entry| entry.path())
        .collect();

    logs.sort();

    logs
}

fn says_nobody(text: &str) {
    if let Some(home) = env::var("HOME").ok().filter(|home| home.len() > 1) {
        assert!(!text.contains(&home), "{text}");
    }

    if let Some(person) = env::var("USER").ok().filter(|person| !person.is_empty()) {
        assert!(!says_as_a_word(text, &person), "{text}");
    }
}

#[test]
fn a_lost_card_leaves_a_report_and_says_so_and_the_next_start_says_it_once() {
    let scratch = Scratch::new("lost");
    let folders = scratch.folders();
    let scene = scratch.path("valley/scene.toml");

    with_default(registry().with(RunLog), || {
        let (lookout, _) = Crashes::of_the_game_of(&scene, &folders)
            .watched()
            .expect("a lookout");

        let home = env::var("HOME").unwrap_or_default();
        let person = env::var("USER").unwrap_or_default();

        tracing::warn!("nothing is at {home}/valley for {person}");
        ends_the_run(Some(&lookout), &a_lost_card());
    });

    let reports = reports_in(&folders.crashes().join("valley")).expect("the reports");
    let logs = the_logs_in(&folders.logs().join("valley"));

    assert_eq!(reports.len(), 1);
    assert_eq!(logs.len(), 1);

    let report = fs::read_to_string(&reports[0]).expect("a report");
    let log = fs::read_to_string(&logs[0]).expect("a log");
    let read: Table = report.parse().expect("a report that is TOML");

    assert_eq!(
        the(&read, "error", "message").as_str(),
        Some("the renderer failed")
    );
    assert_eq!(
        the(&read, "error", "causes")
            .as_array()
            .and_then(|causes| causes[0].as_str()),
        Some("Vulkan failed while submitting commands")
    );
    assert!(!read.contains_key("panic") && !read.contains_key("backtrace"));
    assert!(
        the(&read, "log", "file")
            .as_str()
            .is_some_and(|file| file.ends_with(".log"))
    );
    assert!(
        log.contains("the graphics card stopped answering: try a newer driver"),
        "{log}"
    );
    assert!(log.contains(".toml, and is sent nowhere"), "{log}");
    assert!(
        log.contains("the run ends: the renderer failed, because"),
        "{log}"
    );

    says_nobody(&report);
    says_nobody(&log);

    let (lookout, ended) = Crashes::of_the_game_of(&scene, &folders)
        .watched()
        .expect("a lookout again");

    assert_eq!(
        ended,
        [Ended::Reported {
            game: "valley".to_owned(),
            report: reports[0].clone(),
        }]
    );

    drop(lookout);

    let (_lookout, ended) = Crashes::of_the_game_of(&scene, &folders)
        .watched()
        .expect("a third lookout");

    assert!(ended.is_empty());
}

#[test]
fn an_error_that_is_the_persons_leaves_no_report_and_no_mark() {
    let scratch = Scratch::new("ordinary");
    let folders = scratch.folders();

    let (lookout, _) = Crashes::of_the_editor(&folders)
        .watched()
        .expect("a lookout");

    ends_the_run(Some(&lookout), &Error::NoCutscene);
    drop(lookout);

    let reports = reports_in(&folders.crashes().join("laurus-editor")).expect("the reports");

    let (_lookout, ended) = Crashes::of_the_editor(&folders)
        .watched()
        .expect("a lookout again");

    assert!(reports.is_empty());
    assert!(ended.is_empty());
}

#[test]
fn a_run_left_cleanly_has_all_it_logged_in_its_log_and_leaves_no_mark() {
    let scratch = Scratch::new("clean");
    let folders = scratch.folders();
    let said = 2000;

    with_default(registry().with(RunLog), || {
        tracing::warn!("before the run");

        let (lookout, _) = Crashes::of_the_editor(&folders)
            .watched()
            .expect("a lookout");

        for turn in 0..said {
            tracing::warn!("turn {turn}.");
        }

        drop(lookout);
        tracing::warn!("after the run");
    });

    let logs = the_logs_in(&folders.logs().join("laurus-editor"));
    let log = fs::read_to_string(&logs[0]).expect("a log");

    assert!(log.starts_with(concat!(
        "laurus ",
        env!("CARGO_PKG_VERSION"),
        ", laurus-editor"
    )));
    assert!(log.contains("WARN laurus_runtime::crashes::tests: before the run"));
    assert!((0..said).all(|turn| log.contains(&format!("turn {turn}."))));
    assert!(!log.contains("after the run"));
    assert_eq!(
        fs::read_dir(folders.crashes().join("laurus-editor"))
            .expect("the folder")
            .count(),
        0
    );
}

#[test]
fn a_game_plays_on_where_no_log_can_be_kept() {
    let scratch = Scratch::new("unwritable");
    let folders = scratch.folders();

    fs::write(folders.logs(), "").expect("a file where the folder would be");

    let (_lookout, ended) = Crashes::of_the_editor(&folders)
        .watched()
        .expect("a lookout all the same");

    assert!(ended.is_empty());
}
