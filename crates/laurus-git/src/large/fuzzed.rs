use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    committing::leads_out,
    large::{
        batch::{Bound, Way, answered},
        door::{addressed, headed, let_in, said_by_the_project},
        lockable::held_in,
        locks::{lock_in, page_of},
        pointer::{Oid, Pointer},
    },
};

const WORDS: [&str; 18] = [
    "version https://git-lfs.github.com/spec/v1",
    "oid sha256:",
    "size ",
    "ext-0-",
    "\"objects\"",
    "\"actions\"",
    "\"download\"",
    "\"upload\"",
    "\"verify\"",
    "\"header\"",
    "\"error\":{\"code\":404}",
    "\"href\":\"https://example.org\"",
    "\"ours\"",
    "\"theirs\"",
    "\"locks\"",
    "\"next_cursor\"",
    "\"owner\":{\"name\":\"ada\"}",
    "../",
];
const ASKED: [Pointer; 2] = [
    Pointer {
        oid: Oid::of([0x11; 32]),
        bytes: 5,
    },
    Pointer {
        oid: Oid::of([0x22; 32]),
        bytes: 7,
    },
];

fn answer(actions: [&str; 2]) -> String {
    let objects: Vec<String> = ASKED
        .iter()
        .zip(actions)
        .map(|(pointer, action)| {
            format!(
                "{{\"oid\":\"{}\",\"size\":{},{action}}}",
                pointer.oid, pointer.bytes
            )
        })
        .collect();

    format!(
        "{{\"transfer\":\"basic\",\"objects\":[{}]}}",
        objects.join(",")
    )
}

#[test]
fn a_pointer_of_any_bytes_is_written_as_the_same_or_refused() {
    let seeds = ASKED.map(|pointer| pointer.written());

    Fuzzer::of_text(seeds, WORDS).each(|bytes| match Pointer::read(bytes) {
        Ok(pointer) => {
            let written = pointer.written();

            if pointer.bytes > 0 {
                assert_eq!(Pointer::read(written.as_bytes()), Ok(pointer));
            }

            Verdict::Taken
        }

        Err(broken) => Verdict::refused_for(&broken),
    });
}

#[test]
fn what_a_remote_answers_of_large_files_is_of_those_asked_for_or_refused() {
    let given = "\"actions\":{\"download\":{\"href\":\"https://example.org/a\",\"header\":{\"X-Key\":\"b\"}}}";
    let taken = "\"actions\":{\"upload\":{\"href\":\"https://example.org/a\"},\"verify\":{\"href\":\"https://example.org/b\"}}";
    let gone = "\"error\":{\"code\":404,\"message\":\"gone\"}";

    let seeds = [
        answer([given, gone]),
        answer([taken, given]),
        answer([taken, "\"actions\":null"]),
    ];

    Fuzzer::of_text(seeds, WORDS).each(|bytes| {
        let mut verdict = Verdict::Taken;

        for bound in [Bound::Here, Bound::There] {
            match answered(bytes, &ASKED, bound) {
                Ok(ways) => {
                    assert_eq!(ways.len(), ASKED.len());
                    assert!(ASKED.iter().all(|asked| {
                        ways.iter().filter(|(pointer, _)| pointer == asked).count() == 1
                    }));

                    for (_, way) in ways {
                        if let Way::Carried { by, confirmed } = way {
                            assert!(bound == Bound::There || confirmed.is_none());

                            if let Ok(address) = addressed(&by.href, false) {
                                assert_eq!(address.scheme(), "https");
                                assert!(address.username().is_empty());
                            }

                            headed(by.header.as_ref()).ok();
                        }
                    }
                }

                Err(reason) => verdict = Verdict::refused_for(&reason),
            }
        }

        verdict
    });
}

#[test]
fn where_large_files_are_said_to_be_in_any_bytes_is_a_safe_address_or_refused() {
    let seeds = [
        "[lfs]\n\turl = https://example.org/game.git/info/lfs\n",
        "{\"href\":\"https://example.org/lfs\",\"header\":{\"Authorization\":\"RemoteAuth a\"}}",
    ];

    Fuzzer::of_text(seeds, WORDS).each(|bytes| {
        let configured = said_by_the_project(bytes).map(|project| {
            project
                .string("lfs.url")
                .map(|said| addressed(&said.to_string(), false))
        });

        match (configured, let_in(bytes, false)) {
            (Ok(Some(Ok(address))), _) | (_, Ok(Some((address, _)))) => {
                assert_eq!(address.scheme(), "https");
                assert!(address.has_host() && address.password().is_none());

                Verdict::Taken
            }

            (Ok(Some(Err(reason))), _) | (_, Err(reason)) => Verdict::refused_for(&reason),
            (Err(reason), _) => Verdict::refused_for(&reason),
            (Ok(None), Ok(None)) => Verdict::Taken,
        }
    });
}

#[test]
fn what_a_remote_says_of_locks_names_files_inside_the_repository_or_nothing() {
    let lock = "{\"id\":\"1\",\"path\":\"models/rock.glb\",\"locked_at\":\"2026-12-22T10:00:00Z\",\"owner\":{\"name\":\"ada\"}}";
    let seeds = [
        format!("{{\"ours\":[{lock}],\"theirs\":[{lock}],\"next_cursor\":\"2\"}}"),
        format!("{{\"locks\":[{lock},{lock}]}}"),
        format!("{{\"lock\":{lock},\"message\":\"held\"}}"),
    ];

    Fuzzer::of_text(seeds, WORDS).each(|bytes| {
        let page = page_of(bytes);
        let lock = lock_in(bytes, true);

        let told = page
            .iter()
            .flat_map(|page| &page.locks)
            .chain(lock.iter().flatten());

        for lock in told {
            assert!(!lock.file.is_empty() && !leads_out(&lock.file));
            assert!(!lock.id.is_empty() && lock.id != "." && lock.id != "..");
            assert!(!lock.owner.to_string().chars().any(char::is_control));
        }

        page.map_or_else(|reason| Verdict::refused_for(&reason), |_| Verdict::Taken)
    });
}

#[test]
fn what_is_kept_of_the_locks_held_names_files_inside_the_repository_or_is_not_read() {
    let seeds = ["{\"version\":1,\"files\":[\"models/rock.glb\",\"../out\"]}".to_owned()];

    Fuzzer::of_text(seeds, ["\"version\"", "\"files\"", "../"]).each(|bytes| {
        let Some(held) = held_in(bytes) else {
            return Verdict::REFUSED;
        };

        assert!(held.iter().all(|file| !file.is_empty() && !leads_out(file)));

        Verdict::Taken
    });
}
