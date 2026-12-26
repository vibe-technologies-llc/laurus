use gix::{
    protocol::transport::packetline::{PacketLineRef, blocking_io::StreamingPeekableIter},
    refs::FullName,
};
use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    diff::{Diff, Line},
    error::Error,
    pushing::heard,
    stashing::without_line,
};

const BRANCH: &str = "master";
const SCENE_BEFORE: &str = "[entities.flame]\nparent = \"hook\"\nlamp = { lumens = 1100.0 }\n";
const SCENE_AFTER: &str =
    "[entities.flame]\nparent = \"hook\"\nlamp = { lumens = 1400.0 }\r\n\nsound = 1\n";
const ENDS_THE_REPORT: [PacketLineRef<'static>; 1] = [PacketLineRef::Flush];
const LENGTH_OF_A_LENGTH: usize = 4;
const NEVER_IN_TEXT: u8 = 0xff;
const HEX_OF_AN_ID: usize = 40;

fn cut(bytes: &[u8]) -> (&[u8], &[u8]) {
    bytes
        .iter()
        .position(|&byte| byte == NEVER_IN_TEXT)
        .map_or((bytes, &[]), |at| (&bytes[..at], &bytes[at + 1..]))
}

fn uncut(before: &[u8], after: &[u8]) -> Vec<u8> {
    [before, &[NEVER_IN_TEXT], after].concat()
}

fn said(text: &str) -> Vec<String> {
    text.split_inclusive('\n')
        .map(|line| line.trim_end_matches(['\n', '\r']).to_owned())
        .collect()
}

fn is_a_slice_of(lines: &[String], from: u32, of: &[String]) -> bool {
    let from = (from as usize).saturating_sub(1);

    of.get(from..from + lines.len())
        .is_some_and(|slice| slice == lines)
}

fn told(line: &str) -> Vec<u8> {
    format!("{:04x}{line}\n", line.len() + 1 + LENGTH_OF_A_LENGTH).into_bytes()
}

fn report(lines: &[&str]) -> Vec<u8> {
    let mut bytes: Vec<u8> = lines.iter().flat_map(|line| told(line)).collect();

    bytes.extend_from_slice(b"0000");
    bytes
}

#[test]
fn a_diff_of_any_two_files_gives_back_each_as_it_was_around_what_changed() {
    let seeds = [
        uncut(SCENE_BEFORE.as_bytes(), SCENE_AFTER.as_bytes()),
        uncut(b"", SCENE_AFTER.as_bytes()),
        uncut(b"a\0b", b"a"),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let (before, after) = cut(bytes);

        let diff = Diff::between(before, after);

        if let Diff::Text(hunks) = &diff {
            let (old, new) = (
                said(str::from_utf8(before).expect("text before")),
                said(str::from_utf8(after).expect("text after")),
            );

            for hunk in hunks {
                let was: Vec<String> = hunk
                    .lines
                    .iter()
                    .filter_map(|line| match line {
                        Line::Kept(line) | Line::TakenOut(line) => Some(line.clone()),
                        Line::PutIn(_) => None,
                    })
                    .collect();
                let is: Vec<String> = hunk
                    .lines
                    .iter()
                    .filter_map(|line| match line {
                        Line::Kept(line) | Line::PutIn(line) => Some(line.clone()),
                        Line::TakenOut(_) => None,
                    })
                    .collect();

                assert!(is_a_slice_of(&was, hunk.before, &old));
                assert!(is_a_slice_of(&is, hunk.after, &new));
            }

            assert_eq!(hunks.is_empty(), before == after);
        }

        Verdict::Taken
    });
}

fn logged(before: &str, after: &str) -> String {
    let [before, after] = [before, after].map(|digit| digit.repeat(HEX_OF_AN_ID));

    format!("{before} {after} a <a@b> 0 +0000\tOn master: said\n")
}

#[test]
fn a_line_is_taken_out_of_any_log_of_what_is_put_aside_and_no_more() {
    let seeds = [
        uncut(
            [logged("0", "1"), logged("1", "2")].concat().as_bytes(),
            "1".repeat(HEX_OF_AN_ID).as_bytes(),
        ),
        uncut(
            logged("0", "1").as_bytes(),
            "2".repeat(HEX_OF_AN_ID).as_bytes(),
        ),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let (log, id) = cut(bytes);

        if let Some((rest, _)) = without_line(log, id) {
            let lines = |of: &[u8]| of.split_inclusive(|&byte| byte == b'\n').count();

            assert_eq!(lines(&rest) + 1, lines(log));
            assert!(rest.len() < log.len());
        }

        Verdict::Taken
    });
}

#[test]
fn what_a_remote_reports_of_any_push_is_read_whole_or_refused() {
    let full = FullName::try_from(format!("refs/heads/{BRANCH}")).expect("a branch's full name");

    let seeds = [
        report(&["unpack ok", "ok refs/heads/master"]),
        report(&["unpack ok", "ng refs/heads/master non-fast-forward"]),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let mut lines = StreamingPeekableIter::new(bytes, &ENDS_THE_REPORT, false);

        let mut answer = lines.as_read();

        match heard(&mut answer, &full, BRANCH) {
            Ok(()) | Err(Error::Refused { .. }) => Verdict::Taken,
            Err(reason) => Verdict::refused_for(&reason),
        }
    });
}
