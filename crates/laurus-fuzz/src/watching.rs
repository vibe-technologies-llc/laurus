use std::{
    env,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::{
    budget::{SEED, seed_asked},
    clocks::{STALLED_AFTER, processor_time_of, taken_of, waits_for_what_sleeps},
    kept::Kept,
    scratch::Scratch,
    shrinking::shrunk,
};

pub const WITHIN: &str = "LAURUS_FUZZ_WITHIN";
pub const INPUT: &str = "LAURUS_FUZZ_INPUT";

const LOOKED_AT_LEAST_EVERY: Duration = Duration::from_millis(50);
const STARTS_WITHIN: Duration = Duration::from_secs(60);
const SHRUNK_WITHIN: Duration = Duration::from_secs(30);
const LETTERS_SHOWN: usize = 1200;
const BYTES_SHOWN: usize = 160;
const LINES_OF_WHAT_IS_SAID: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ending {
    Passed,
    Stalled,
    Slept,
    Died { status: ExitStatus, said: String },
}

impl Ending {
    fn is_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Died { status, said }, Self::Died { status: s, said: t }) => {
                status == s && letters(said).eq(letters(t))
            }

            _ => self == other,
        }
    }
}

pub fn watched(target: &str, longest: Duration) {
    let kept = Kept::fresh(target);
    let scratch = Scratch::made();
    let seed = seed_asked();

    let mut run = again(target, &kept, &scratch);

    run.env(WITHIN, kept.folder()).env(SEED, seed.to_string());

    let ending = ending_of(run, &kept, longest * STALLED_AFTER);

    let told = kept.told();

    if let (Ending::Passed, Some(told)) = (&ending, &told) {
        println!("{target}: {told}, from the seed {seed}");
        kept.let_go();
        return;
    }

    let (input, failure) = match (kept.failure(), kept.broken(), kept.tried()) {
        (Some(failure), Some(broken), _) => (broken, failure),
        (_, _, Some(tried)) => died_of(&kept, &scratch, target, tried.input, &ending, longest),
        _ => panic!("{target} never came to be tried\n{}", kept.said()),
    };

    let shown = shown(&input);
    let length = input.len();
    let path = kept.left_behind(&input);

    panic!(
        "{target} is broken by an input of {length} bytes, from the seed {seed}\n{failure}\n\n\
         {shown}\n\nleft in {path}\nplayed back by: cargo xtask fuzz {target} --play {path}",
        path = path.display()
    );
}

fn died_of(
    kept: &Kept,
    scratch: &Scratch,
    target: &str,
    input: Vec<u8>,
    ending: &Ending,
    longest: Duration,
) -> (Vec<u8>, String) {
    let played = |input: &[u8]| {
        let mut run = again(target, kept, scratch);

        kept.forgets_what_was_tried();
        run.env(INPUT, kept.to_play(input))
            .env(WITHIN, kept.folder());

        ending_of(run, kept, longest * 2)
    };

    let first = played(&input);

    if first == Ending::Passed {
        return (
            input,
            format!(
                "{}\nbut not when it was played alone",
                words_for(ending, longest * STALLED_AFTER)
            ),
        );
    }

    let smallest = shrunk(input, SHRUNK_WITHIN, |bytes| played(bytes).is_as(&first));

    (smallest, words_for(&first, longest * 2))
}

fn words_for(ending: &Ending, waited: Duration) -> String {
    match ending {
        Ending::Passed => "the run ended without saying how it went".to_owned(),
        Ending::Stalled => format!("was not done after {:.0} s", waited.as_secs_f64()),
        Ending::Slept => format!(
            "was not done after {:.0} s, asleep for most of them",
            waits_for_what_sleeps(waited).as_secs_f64()
        ),
        Ending::Died { status, said } => format!("ended the process ({status})\n{said}"),
    }
}

fn again(target: &str, kept: &Kept, scratch: &Scratch) -> Command {
    let binary = env::current_exe().expect("the test's own binary");
    let mut command = Command::new(binary);

    command
        .args([target, "--exact", "--nocapture"])
        .env("RUST_BACKTRACE", "0")
        .env("TMPDIR", scratch.folder())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(kept.for_what_is_said());
    command
}

fn ending_of(mut run: Command, kept: &Kept, patience: Duration) -> Ending {
    let mut child = run.spawn().expect("the test's own binary starts again");
    let mut wait = Duration::from_millis(1);
    let mut last = None;
    let mut since = Instant::now();
    let mut had_by_then = processor_time_of(child.id());

    loop {
        if let Some(status) = child.try_wait().expect("a child of our own") {
            return if status.success() {
                Ending::Passed
            } else {
                Ending::Died {
                    status,
                    said: last_of(&kept.said()),
                }
            };
        }

        let now = kept.tried().map(|tried| tried.count);

        if now != last {
            last = now;
            since = Instant::now();
            had_by_then = processor_time_of(child.id());
        }

        let wall = since.elapsed();

        let stalled = if last.is_none() {
            (wall >= patience.max(STARTS_WITHIN)).then_some(Ending::Stalled)
        } else {
            let processor = had_by_then
                .zip(processor_time_of(child.id()))
                .map(|(before, now)| now.saturating_sub(before));

            (taken_of(wall, processor, patience) >= patience).then(|| {
                if processor.is_some_and(|processor| processor < patience) {
                    Ending::Slept
                } else {
                    Ending::Stalled
                }
            })
        };

        if let Some(ending) = stalled {
            ended(&mut child);
            return ending;
        }

        thread::sleep(wait);
        wait = (wait * 2).min(LOOKED_AT_LEAST_EVERY);
    }
}

fn ended(child: &mut Child) {
    child.kill().expect("a child of our own");
    child.wait().expect("a child of our own");
}

fn last_of(said: &str) -> String {
    let lines: Vec<&str> = said.lines().filter(|line| !line.is_empty()).collect();

    lines[lines.len().saturating_sub(LINES_OF_WHAT_IS_SAID)..].join("\n")
}

fn letters(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter(|letter| letter.is_alphabetic())
}

fn shown(input: &[u8]) -> String {
    match std::str::from_utf8(input) {
        Ok(text) => format!("{:?}", &text[..text.floor_char_boundary(LETTERS_SHOWN)]),
        Err(_) => format!("{:02x?}", &input[..input.len().min(BYTES_SHOWN)]),
    }
}
