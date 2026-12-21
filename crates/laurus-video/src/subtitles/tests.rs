use std::time::Duration;

use super::{MOST_CUES, MOST_LETTERS_OF_A_CUE, Span, Style, Subtitles};
use crate::error::Error;

const SPOKEN: &str = "\u{feff}WEBVTT - a test\r\nKind: captions\r\n\r\nNOTE written by hand\r\nacross two lines\r\n\r\nSTYLE\r\n::cue { color: yellow }\r\n\r\nREGION\r\nid:fred width:40%\r\n\r\nfirst\r\n00:00.500 --> 00:02.000 position:10% align:start\r\nThe first words\r\n\r\n00:00:02.000 --> 00:00:04.250\r\n<v Ann>Two lines</v>\r\n<i>said</i> &amp; <b>shouted</b>\r\n\r\n01:00:00.000 --> 01:00:01.000\r\nAn hour on\r\n";

fn read(text: &str) -> Subtitles {
    Subtitles::read(text).expect("subtitles")
}

fn plain(subtitles: &Subtitles, seconds: f64) -> Vec<String> {
    subtitles
        .at(seconds)
        .into_iter()
        .map(|cue| cue.plain())
        .collect()
}

#[test]
fn cues_are_read_with_their_times_and_what_is_not_needed_is_passed_over() {
    let subtitles = read(SPOKEN);

    let times: Vec<(Duration, Duration)> = subtitles
        .cues()
        .iter()
        .map(|cue| (cue.from, cue.to))
        .collect();

    assert_eq!(
        times,
        [
            (Duration::from_millis(500), Duration::from_secs(2)),
            (Duration::from_secs(2), Duration::from_millis(4250)),
            (Duration::from_secs(3600), Duration::from_secs(3601)),
        ]
    );
    assert_eq!(subtitles.cues()[0].plain(), "The first words");
}

#[test]
fn a_cue_is_said_from_its_start_until_its_end_and_not_after() {
    let subtitles = read(SPOKEN);

    assert!(plain(&subtitles, 0.25).is_empty());
    assert_eq!(plain(&subtitles, 0.5), ["The first words"]);
    assert_eq!(plain(&subtitles, 1.999), ["The first words"]);
    assert_eq!(plain(&subtitles, 2.0), ["Two lines\nsaid & shouted"]);
    assert!(plain(&subtitles, 4.25).is_empty());
    assert_eq!(plain(&subtitles, 3600.5), ["An hour on"]);
    assert!(plain(&subtitles, 1e12).is_empty());

    for nonsense in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(plain(&subtitles, nonsense).is_empty());
    }
}

#[test]
fn cues_that_overlap_are_said_together_in_the_order_they_begin() {
    let subtitles = read(
        "WEBVTT\n\n00:05.000 --> 00:06.000\nlater\n\n00:00.000 --> 00:10.000\nlong\n\n00:04.000 --> 00:05.500\nshort\n",
    );

    assert_eq!(plain(&subtitles, 5.25), ["long", "short", "later"]);
    assert_eq!(plain(&subtitles, 7.0), ["long"]);
}

#[test]
fn italic_bold_and_underlined_words_are_kept_apart_and_other_tags_are_read_through() {
    let subtitles = read(
        "WEBVTT\n\n00:01.000 --> 00:02.000\n<c.loud>plain</c> <i>leaning <b>and heavy</b></i>\n<u>under</u>&lt;&gt;&nbsp;&unknown;\n",
    );

    let plainly = |text: &str| Span {
        text: text.to_owned(),
        style: Style::default(),
    };

    assert_eq!(
        subtitles.cues()[0].spans,
        [
            plainly("plain "),
            Span {
                text: "leaning ".to_owned(),
                style: Style {
                    italic: true,
                    ..Style::default()
                },
            },
            Span {
                text: "and heavy".to_owned(),
                style: Style {
                    italic: true,
                    bold: true,
                    underlined: false,
                },
            },
            Span {
                text: "\nunder".to_owned(),
                style: Style {
                    underlined: true,
                    ..Style::default()
                },
            },
            plainly("<>\u{a0}&unknown;"),
        ]
    );
}

#[test]
fn a_line_with_an_arrow_begins_the_next_cue_and_a_broken_timing_is_passed_over() {
    let subtitles = read(
        "WEBVTT\n\n00:01.000 --> 00:02.000\nsaid\n00:03.000 --> 00:04.000\nnext\n\n00:61.000 --> 00:62.000\nno such second\n\n00:05.000 --> 00:04.000\nends before it begins\n\n1:2:3:04.000 --> 00:06.000\ntoo many parts\n\nan id alone\nand words\n\n00:07.000 --> 00:08.000\nlast\n",
    );

    let said: Vec<String> = subtitles.cues().iter().map(|cue| cue.plain()).collect();

    assert_eq!(said, ["said", "next", "last"]);
}

#[test]
fn what_is_not_webvtt_is_refused() {
    for text in [
        "",
        "WEBVTTX\n",
        "SRT\n\n00:01.000 --> 00:02.000\nno\n",
        "webvtt\n",
    ] {
        assert!(
            matches!(Subtitles::read(text), Err(Error::NotSubtitles)),
            "{text:?}"
        );
    }
}

#[test]
fn too_many_cues_and_too_long_a_text_are_refused_and_too_long_a_cue_is_cut() {
    let cue = "00:01.000 --> 00:02.000\nx\n\n";
    let many = format!("WEBVTT\n\n{}", cue.repeat(MOST_CUES + 1));
    let long = format!("WEBVTT\n\n{}", " ".repeat(super::MOST_BYTES_OF_SUBTITLES));
    let wordy = format!(
        "WEBVTT\n\n00:01.000 --> 00:02.000\n{}\n",
        "ab\n".repeat(MOST_LETTERS_OF_A_CUE)
    );

    let cut = read(&wordy).cues()[0].plain();

    assert!(matches!(
        Subtitles::read(&many),
        Err(Error::TooManyCues { most: MOST_CUES })
    ));
    assert!(matches!(
        Subtitles::read(&long),
        Err(Error::SubtitlesTooLong { .. })
    ));
    assert!(cut.chars().count() <= MOST_LETTERS_OF_A_CUE);
    assert!(!cut.ends_with('\n'));
}

#[test]
fn lines_that_say_nothing_leave_no_empty_line_behind() {
    let subtitles = read("WEBVTT\n\n00:01.000 --> 00:02.000\n<i>\nwords\n</i>\n\u{7}\nmore\n");

    assert_eq!(subtitles.cues()[0].plain(), "words\nmore");
}
