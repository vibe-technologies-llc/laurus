use super::{
    Caret, Composed, Written, after, as_much_as_fits, before, on_one_line, put_in, take_back,
    word_after, word_at, word_before,
};
use crate::{
    emphasis::UNEMPHASISED,
    faces::{Faces, Line as Asked, Shaped, Span},
    parts::{Field, Words},
};

const FAMILY: &str = "👨‍👩‍👧";
const MIXED: &str = "abאבגcd";

fn shaped(written: &Written) -> std::sync::Arc<Shaped> {
    Faces::default().shaped(&Asked {
        says: &written.words.says,
        font: "",
        size: 24.0,
        within: None,
        across: 0.0,
        emphasised: &UNEMPHASISED,
    })
}

fn written(says: &str, composed: Option<(usize, &Composed)>) -> Written {
    let words = Words {
        says: says.to_owned(),
        ..Words::default()
    };

    Written::of(&Field::default(), Some(&words), composed)
}

#[test]
fn a_letter_is_all_that_is_seen_as_one() {
    let text = format!("a{FAMILY}e\u{301}🇵🇱z");
    let mut stops = vec![0];

    while let Some(last) = stops.last().filter(|last| **last < text.len()) {
        stops.push(after(&text, *last));
    }

    assert_eq!(stops.len(), 6);

    for pair in stops.windows(2) {
        assert_eq!(before(&text, pair[1]), pair[0]);
        assert_eq!(Caret::standing(pair[1] - 1).held_in(&text).at, pair[0]);
    }

    assert_eq!(after(&text, usize::MAX), text.len());
    assert_eq!(before("", 7), 0);
}

#[test]
fn words_are_gone_over_by_their_outer_ends() {
    let text = "one,  two żółw";

    assert_eq!(word_after(text, 0), 3);
    assert_eq!(word_after(text, 3), 9);
    assert_eq!(word_after(text, 9), text.len());
    assert_eq!(word_after(text, text.len()), text.len());
    assert_eq!(word_before(text, text.len()), 10);
    assert_eq!(word_before(text, 10), 6);
    assert_eq!(word_before(text, 2), 0);
    assert_eq!(word_at(text, 7), 6..9);
    assert_eq!(word_at(text, text.len()), 10..text.len());
    assert_eq!(word_at("", 0), 0..0);
}

#[test]
fn what_comes_from_outside_is_made_one_line_and_cut_between_letters() {
    assert_eq!(on_one_line("a\r\nb\tc\0\u{2029}d\u{7}"), "a b c d");
    assert_eq!(as_much_as_fits("ab", 0), "");
    assert_eq!(as_much_as_fits(&format!("a{FAMILY}b"), 4), "a");
    assert_eq!(
        as_much_as_fits(&format!("a{FAMILY}b"), 6),
        format!("a{FAMILY}")
    );
}

#[test]
fn what_is_put_in_takes_the_place_of_what_was_chosen_and_no_more_room_than_there_is() {
    let mut text = "zażółć".to_owned();

    let caret = put_in(&mut text, Caret { at: 5, from: 2 }, "śśśśśś", 8);

    assert_eq!(text, "zaśśśółć");
    assert_eq!(caret, Caret::standing(8));

    let mut text = "e".to_owned();

    let caret = put_in(&mut text, Caret::standing(1), "\u{301}", 8);

    assert_eq!(caret, Caret::standing(text.len()));

    let caret = put_in(&mut text, Caret::standing(0), "a", 8);

    assert_eq!(caret, Caret::standing(1));
}

#[test]
fn a_caret_goes_across_what_runs_both_ways_one_place_at_a_time() {
    let written = written(MIXED, None);
    let shaped = shaped(&written);

    let line = written.lines(&shaped, [10.0, 0.0]);
    let [end, letters] = [MIXED.len(), MIXED.chars().count()];

    let mut gone_over = vec![0];

    for _ in 0..letters {
        gone_over.push(line.right_of(*gone_over.last().expect("a place")));
    }

    assert_eq!(gone_over, [0, 1, 6, 4, 2, 8, 9, end]);
    assert_eq!(line.right_of(end), end);
    assert_eq!(line.left_of(0), 0);

    for pair in gone_over.windows(2) {
        assert!(line.x_of(pair[0]) <= line.x_of(pair[1]), "{pair:?}");
        assert_eq!(line.left_of(pair[1]), pair[0]);
    }

    for said in [0, 1, 4, 6, 9] {
        assert_eq!(line.nearest_to([line.x_of(said), 0.0]), said);
    }
}

#[test]
fn what_is_chosen_across_two_directions_is_lit_where_its_letters_are() {
    let written = written(MIXED, None);
    let shaped = shaped(&written);

    let line = written.lines(&shaped, [0.0; 2]);

    let lit = written.lit(&shaped, Caret { at: 4, from: 0 });

    assert_eq!(lit.len(), 2, "{lit:?}");
    assert_eq!(lit[0].ends[0], 0.0);
    assert!(lit[0].ends[1] > line.x_of(1) && lit[0].ends[1] < line.x_of(6));
    assert_eq!(lit[1].ends, [line.x_of(4), line.x_of(2)]);
    assert_eq!(
        written.lit(
            &shaped,
            Caret {
                at: 0,
                from: MIXED.len()
            }
        ),
        [Span {
            row: 0,
            ends: [0.0, line.x_of(MIXED.len())]
        }]
    );
    assert!(written.lit(&shaped, Caret::standing(4)).is_empty());
}

#[test]
fn what_is_composed_stands_at_the_caret_and_is_not_yet_said() {
    let composed = Composed::of("にほ", Some([3, 6])).expect("something");
    let written = written("ab", Some((1, &composed)));
    let shaped = shaped(&written);

    let line = written.lines(&shaped, [0.0; 2]);

    assert_eq!(written.words.says, "aにほb");

    let [under] = written.underlined(&shaped)[..] else {
        panic!("one line");
    };
    let (caret, lit) = written.caret_of(&shaped, &composed).expect("a caret");

    assert_eq!(under.ends, [shaped.starts_at("aにほb", 1), line.x_of(1)]);
    assert_eq!(caret, line.at(1));
    assert_eq!(lit.len(), 1);
    assert_eq!(lit[0].ends, [shaped.starts_at("aにほb", 4), caret.x]);
    assert_eq!(Composed::of("", Some([0, 0])), None);
    assert_eq!(
        Composed::of("に\nほ", Some([1, 900])).map(|composed| composed.caret),
        Some(Some([0, 7]))
    );
}

#[test]
fn a_secret_is_shown_as_dots_whatever_is_composed_in_it() {
    let field = Field {
        is_secret: true,
        ..Field::default()
    };
    let words = Words {
        says: format!("a{FAMILY}"),
        ..Words::default()
    };
    let composed = Composed::of("xy", Some([2, 2])).expect("something");

    let written = Written::of(&field, Some(&words), Some((1, &composed)));
    let shaped = shaped(&written);

    assert_eq!(written.words.says, "••••");
    assert_eq!(written.underlined(&shaped).len(), 1);
    assert!(written.caret_of(&shaped, &composed).is_some());
}

#[test]
fn letters_taken_back_leave_the_caret_between_graphemes_whatever_is_asked() {
    let after = |text: &str, caret: Caret, taken: [usize; 2]| {
        let mut text = text.to_owned();

        let caret = take_back(&mut text, caret, taken);

        (text, caret)
    };

    assert_eq!(
        after("日本語", Caret::standing(6), [1, 1]),
        ("日".to_owned(), Caret::standing(3))
    );
    assert_eq!(
        after("abcd", Caret { at: 3, from: 1 }, [9, 0]),
        ("bcd".to_owned(), Caret { at: 2, from: 0 })
    );
    assert_eq!(
        after("abe\u{301}", Caret::standing(2), [1, 1]),
        ("a\u{301}".to_owned(), Caret::standing(0))
    );
    assert_eq!(
        after("", Caret::standing(9), [usize::MAX; 2]),
        (String::new(), Caret::default())
    );
}
