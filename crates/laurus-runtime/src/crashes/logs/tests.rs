use std::{
    fs::{self, File},
    path::PathBuf,
    sync::Arc,
};

use tracing::Level;

use super::{Bounded, Log, Logged, MOST_LOGS, STARTED, Teller, Writer};
use crate::crashes::{Private, tests::Scratch};

fn a_line(said: &str) -> Logged {
    Logged {
        at: STARTED.elapsed(),
        level: Level::WARN,
        said: said.to_owned(),
    }
}

fn the_logs_in(folder: &PathBuf) -> Vec<PathBuf> {
    let mut logs: Vec<PathBuf> = fs::read_dir(folder)
        .expect("the logs")
        .flatten()
        .map(|entry| entry.path())
        .collect();

    logs.sort();

    logs
}

#[test]
fn a_log_too_long_keeps_its_beginning_and_its_end_and_says_what_is_missing() {
    let scratch = Scratch::new("bounded");
    let path = scratch.path("run.log");
    let most = 4000;
    let said = 1000;

    let mut kept = Bounded::over(File::create(&path).expect("a log"), most);

    for turn in 0..said {
        kept.writes(&format!("turn {turn:04} of the run\n"))
            .expect("a line");
    }

    std::io::Write::flush(&mut kept.file).expect("a flush");

    let text = fs::read_to_string(&path).expect("the log");
    let present = text
        .lines()
        .filter(|line| line.starts_with("turn "))
        .count();
    let missing = said - present;
    let told = format!(
        "... {missing} lines of {} bytes are missing here",
        missing * 21
    );

    assert!(text.len() as u64 <= most, "{}", text.len());
    assert!(text.starts_with("turn 0000 of the run\n"), "{text}");
    assert!(text.ends_with("turn 0999 of the run\n"), "{text}");
    assert!(text.contains(&told), "{text}");
}

#[test]
fn a_full_queue_counts_what_it_drops_and_the_log_says_it() {
    let scratch = Scratch::new("queued");
    let path = scratch.path("run.log");

    let (teller, told) = Teller::over(3);

    for turn in 0..10 {
        teller.tells(a_line(&format!("turn {turn}")));
    }

    let writer = Writer::of(
        File::create(&path).expect("a log"),
        1 << 20,
        Private::default(),
        Arc::clone(&teller.lost),
        path.clone(),
    );

    drop(teller);
    writer.works(&told);

    let text = fs::read_to_string(&path).expect("the log");

    assert!(
        text.contains("7 lines did not fit the queue and are lost"),
        "{text}"
    );
    assert!(text.contains("turn 0") && text.contains("turn 2"), "{text}");
    assert!(!text.contains("turn 3"), "{text}");
}

#[test]
fn runs_at_once_have_logs_of_their_own_and_only_the_newest_ten_stay() {
    let scratch = Scratch::new("newest");
    let folder = scratch.path("logs/valley");

    fs::create_dir_all(&folder).expect("a folder");

    for second in 0..MOST_LOGS + 3 {
        fs::write(
            folder.join(format!("2000-01-01T00-00-{second:02}.000.log")),
            "",
        )
        .expect("an old log");
    }

    let first = Log::begun(&folder, "valley", Private::default(), 1).expect("a log");
    let second = Log::begun(&folder, "valley", Private::default(), 2).expect("another log");

    let logs = the_logs_in(&folder);

    assert_ne!(first.path(), second.path());
    assert_eq!(logs.len(), MOST_LOGS);
    assert!(logs.contains(&first.path().to_owned()));
    assert!(logs.contains(&second.path().to_owned()));
    assert!(!folder.join("2000-01-01T00-00-04.000.log").exists());
    assert!(folder.join("2000-01-01T00-00-05.000.log").exists());
}
