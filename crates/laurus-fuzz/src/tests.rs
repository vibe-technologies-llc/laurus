use std::{
    fs, hint,
    panic::{self, AssertUnwindSafe},
    path::PathBuf,
    thread,
    time::Duration,
};

use crate::{Fuzzer, Verdict};

const PLAYED_BY: &str = "--play ";

struct Found {
    said: String,
    input: Vec<u8>,
}

fn found_by(fuzzed: impl FnOnce()) -> Option<Found> {
    let ended = panic::catch_unwind(AssertUnwindSafe(fuzzed)).err()?;
    let said = ended.downcast::<String>().expect("words");

    let (_, path) = said.rsplit_once(PLAYED_BY).expect("a way to play it back");
    let path = PathBuf::from(path);
    let input = fs::read(&path).expect("what was left behind");

    fs::remove_dir_all(path.parent().expect("a folder of its own")).expect("what was left behind");
    Some(Found { said: *said, input })
}

#[test]
fn what_holds_whatever_it_is_given_passes() {
    Fuzzer::of_bytes([b"whole"]).each(|bytes| {
        if bytes.len() > 3 {
            Verdict::Taken
        } else {
            Verdict::REFUSED
        }
    });
}

#[test]
fn a_panic_is_found_shrunk_and_left_behind() {
    let found = found_by(|| {
        Fuzzer::of_bytes([b"a fairly long seed".to_vec()]).each(|bytes| {
            assert!(!bytes.contains(&0xFF), "a byte too high");
            Verdict::Taken
        });
    });

    let Some(found) = found else { return };

    assert_eq!(found.input, [0xFF]);
    assert!(found.said.contains("a byte too high"), "{}", found.said);
}

#[cfg(target_os = "linux")]
#[test]
fn a_child_that_is_watched_asks_for_no_core_dump() {
    use rustix::process::{DumpableBehavior, dumpable_behavior};

    Fuzzer::of_bytes([b"seed"]).each(|_| {
        assert_eq!(
            dumpable_behavior().expect("its own state"),
            DumpableBehavior::NotDumpable
        );

        Verdict::Taken
    });
}

#[test]
fn an_index_past_a_list_is_found_in_text() {
    let found = found_by(|| {
        let numbers = [0; 100];

        Fuzzer::of_text(["at = 5\nname = a\n"], ["name"]).texts(|text| {
            let asked = text
                .lines()
                .find_map(|line| line.strip_prefix("at = "))
                .and_then(|word| word.parse::<usize>().ok());

            match asked {
                Some(at) if numbers[at] == 0 => Verdict::Taken,
                _ => Verdict::REFUSED,
            }
        });
    });

    let Some(found) = found else { return };

    assert!(found.said.contains("out of bounds"), "{}", found.said);
    assert!(found.input.starts_with(b"at = "));
    assert!(found.input.len() < 12, "{}", found.said);
}

#[test]
fn a_panic_in_another_thread_and_one_that_was_caught_are_found_too() {
    let found = found_by(|| {
        Fuzzer::of_bytes([[1]]).each(|bytes| {
            let sum = bytes.iter().map(|byte| u32::from(*byte)).sum::<u32>();

            drop(panic::catch_unwind(|| assert!(sum < 200, "too much")));
            Verdict::Taken
        });
    });

    let Some(found) = found else { return };

    assert!(found.said.contains("too much"), "{}", found.said);
}

#[test]
fn a_stack_that_overflows_is_found_though_the_process_ends() {
    fn deep(left: u64) -> u64 {
        let page = hint::black_box([left; 512]);

        if left == 0 {
            0
        } else {
            deep(left - 1) + page[7]
        }
    }

    let found = found_by(|| {
        Fuzzer::of_text(["1"], ["200000"]).texts(|text| match text.parse() {
            Ok(depth) if depth <= 1 << 20 => {
                hint::black_box(deep(depth));
                Verdict::Taken
            }

            _ => Verdict::REFUSED,
        });
    });

    let Some(found) = found else { return };

    assert!(
        found.said.contains("overflowed its stack"),
        "{}",
        found.said
    );
}

#[cfg(target_os = "linux")]
#[test]
fn an_allocation_out_of_proportion_is_found() {
    let found = found_by(|| {
        Fuzzer::of_bytes([4_u32.to_le_bytes()])
            .within(64 << 20)
            .each(|bytes| {
                let Some(length) = bytes.first_chunk() else {
                    return Verdict::REFUSED;
                };

                hint::black_box(Vec::<u8>::with_capacity(
                    u32::from_le_bytes(*length) as usize
                ));
                Verdict::Taken
            });
    });

    let Some(found) = found else { return };

    assert!(found.said.contains("memory allocation"), "{}", found.said);
}

fn never_ends_past_four_bytes(starts_after: Duration) {
    let found = found_by(|| {
        thread::sleep(starts_after);

        Fuzzer::of_bytes([[1]])
            .no_longer_than(Duration::from_millis(40))
            .each(|bytes| {
                while bytes.len() > 4 {
                    hint::spin_loop();
                }

                Verdict::Taken
            });
    });

    let Some(found) = found else { return };

    assert!(found.said.contains("was not done after"), "{}", found.said);
    assert_eq!(found.input.len(), 5);
}

#[test]
fn a_run_that_never_ends_is_found() {
    never_ends_past_four_bytes(Duration::ZERO);
}

#[test]
fn a_slow_start_is_not_taken_for_a_run_that_never_ends() {
    never_ends_past_four_bytes(Duration::from_millis(200));
}

#[cfg(target_os = "linux")]
#[test]
fn an_input_that_waits_without_a_processor_is_not_said_to_hang() {
    Fuzzer::of_bytes([b"seed"])
        .no_longer_than(Duration::from_millis(40))
        .each(|bytes| {
            if bytes == b"seed" {
                thread::sleep(Duration::from_secs(1));
            }

            Verdict::Taken
        });
}

#[test]
fn a_run_that_sleeps_for_ever_is_found() {
    let found = found_by(|| {
        Fuzzer::of_bytes([[1]])
            .no_longer_than(Duration::from_millis(40))
            .each(|bytes| {
                while bytes.len() > 4 {
                    thread::sleep(Duration::from_secs(1));
                }

                Verdict::Taken
            });
    });

    let Some(found) = found else { return };

    assert!(found.said.contains("was not done after"), "{}", found.said);
    assert!(found.input.len() > 4, "{}", found.said);
}

#[test]
fn a_seed_that_is_refused_is_a_failure() {
    let found = found_by(|| Fuzzer::of_bytes([b"seed"]).each(|_| Verdict::REFUSED));

    let Some(found) = found else { return };

    assert!(found.said.contains("a seed was refused"), "{}", found.said);
}

#[test]
fn what_is_sealed_is_whole_but_now_and_then() {
    let sealed = |bytes: &[u8]| [&[7], bytes].concat();

    let found = found_by(|| {
        Fuzzer::of_bytes([[7, 1, 2, 3]])
            .sealed_by(sealed)
            .each(|bytes| match bytes {
                [7, rest @ ..] => {
                    assert!(!rest.contains(&0), "a zero");
                    Verdict::Taken
                }

                _ => Verdict::REFUSED,
            });
    });

    let Some(found) = found else { return };

    assert_eq!(found.input, [7, 0]);
}
