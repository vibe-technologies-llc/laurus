use std::{
    cell::Cell,
    env,
    ffi::OsStr,
    path::Path,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use parking_lot::Mutex;

use crate::net::SEED_OF_A_BAD_NETWORK;

const SEED_ASKED_FOR: &str = "LAURUS_SEED_OF_A_BAD_NETWORK";
const SEEDS_ASKED_FOR: &str = "LAURUS_SEEDS_OF_A_BAD_NETWORK";
const SEEDS_WHERE_NONE_ARE_ASKED_FOR: u64 = 32;
const THESE_TESTS: &str = "net::tests::";
const THIS_FILE: &str = "net::tests::seeds::";
const LINES_SHOWN_OF_A_FAILURE: usize = 3;

thread_local! {
    static TRIED: Cell<Option<u64>> = const { Cell::new(None) };
}

fn asked_for(name: &str) -> Option<u64> {
    env::var(name)
        .ok()
        .map(|asked| asked.parse().expect("it is asked for by a whole number"))
}

pub fn seed() -> u64 {
    TRIED
        .get()
        .or_else(|| asked_for(SEED_ASKED_FOR))
        .unwrap_or(SEED_OF_A_BAD_NETWORK)
}

pub fn over_seeds(count: u64, holds: impl Fn()) {
    if asked_for(SEED_ASKED_FOR).is_some() {
        holds();

        return;
    }

    for tried in 0..count.min(1) {
        eprintln!("over a bad network by the seed {tried}");
        TRIED.set(Some(tried));
        holds();
    }

    TRIED.set(None);
}

fn says(
    these_tests: &Path,
    asked: impl IntoIterator<Item = impl AsRef<OsStr>>,
    seed: u64,
) -> Output {
    Command::new(these_tests)
        .args(asked)
        .env(SEED_ASKED_FOR, seed.to_string())
        .output()
        .expect("the tests run")
}

fn all_tests_of_the_network(these_tests: &Path) -> Vec<String> {
    let listed = says(these_tests, ["--list", "--format", "terse"], 0);

    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .filter(|name| name.starts_with(THESE_TESTS) && !name.starts_with(THIS_FILE))
        .map(str::to_owned)
        .collect()
}

fn why_it_failed(said: &Output) -> String {
    String::from_utf8_lossy(&said.stdout)
        .lines()
        .skip_while(|line| !line.contains("panicked"))
        .take(LINES_SHOWN_OF_A_FAILURE)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
#[ignore = "it takes minutes and is run by whoever changes what is told"]
fn every_test_of_the_network_holds_over_as_many_seeds_as_one_likes() {
    let these_tests = env::current_exe().expect("the tests are a program");
    let seeds = asked_for(SEEDS_ASKED_FOR).unwrap_or(SEEDS_WHERE_NONE_ARE_ASKED_FOR);
    let names = all_tests_of_the_network(&these_tests);

    let runs: Vec<(&String, u64)> = (0..seeds)
        .flat_map(|seed| names.iter().map(move |name| (name, seed)))
        .collect();
    let next = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());

    thread::scope(|scope| {
        for _ in 0..thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(|| {
                while let Some((name, seed)) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let said = says(&these_tests, ["--exact", name], *seed);

                    if !said.status.success() {
                        let why = why_it_failed(&said);

                        eprintln!("{name} by the seed {seed}: {why}");
                        failed.lock().push((name, seed));
                    }
                }
            });
        }
    });

    let failed = failed.into_inner();

    eprintln!(
        "{} tests over {seeds} seeds, {} runs",
        names.len(),
        runs.len()
    );

    assert!(!names.is_empty());
    assert!(failed.is_empty(), "{} failed: {failed:?}", failed.len());
}
