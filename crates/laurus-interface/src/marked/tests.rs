use super::{
    Colours, DEEPEST_MARKS, MOST_COLOURS, Marking, Named, but_for_marks, letters_but_for_marks,
    marks_in, marks_not_understood,
};
use crate::emphasis::{Emphasis, Tint};

const WARN: [f32; 3] = [1.0, 0.25, 0.0];

fn warning() -> Colours {
    Colours::read("warn = [1, 0.25, 0]").expect("colours")
}

fn read(says: &str) -> (Vec<(String, Emphasis)>, Vec<String>) {
    let colours = warning();
    let mut marking = Marking::over(Named::These(&colours));
    let mut pieces: Vec<(String, Emphasis)> = Vec::new();

    marking.reads(says, |text, style| match pieces.last_mut() {
        Some((before, last)) if *last == style => before.push_str(text),
        _ => pieces.push((text.to_owned(), style)),
    });

    (pieces, marking.wrong.into_iter().collect())
}

fn shown(says: &str) -> String {
    read(says).0.into_iter().map(|(text, _)| text).collect()
}

#[test]
fn marks_make_words_heavy_slanted_underlined_and_coloured_and_are_not_shown() {
    let (pieces, wrong) = read("a <b>b<i>c</i></b> <u><c warn>d</c></u>");

    let heavy = Emphasis {
        is_heavy: true,
        ..Emphasis::PLAIN
    };
    let coloured = Emphasis {
        is_underlined: true,
        colour: Some(Tint::of(WARN)),
        ..Emphasis::PLAIN
    };

    assert_eq!(wrong, Vec::<String>::new());
    assert_eq!(
        pieces,
        [
            ("a ".to_owned(), Emphasis::PLAIN),
            ("b".to_owned(), heavy),
            (
                "c".to_owned(),
                Emphasis {
                    leans: true,
                    ..heavy
                }
            ),
            (" ".to_owned(), Emphasis::PLAIN),
            ("d".to_owned(), coloured),
        ]
    );
}

#[test]
fn a_sign_written_twice_is_the_sign_itself() {
    assert_eq!(shown("1 << 2 and <<b>"), "1 < 2 and <b>");
    assert_eq!(read("<<b>").1, Vec::<String>::new());
}

#[test]
fn what_is_not_understood_is_shown_as_written_and_told() {
    for (says, told) in [
        ("<x>a", "<x>"),
        ("a < b", "<"),
        ("</b>a", "</b>"),
        ("<c blue>a", "<c blue>"),
        ("<c>a", "<c>"),
        ("<b loud>a", "<b loud>"),
        ("a <", "<"),
    ] {
        assert_eq!(shown(says), says, "{says}");
        assert_eq!(read(says).1, [told], "{says}");
    }

    assert_eq!(shown("<i>a</b></i>"), "a</b>");
}

#[test]
fn marks_nest_no_deeper_than_their_limit() {
    let deep = |deep: usize| format!("{}a{}", "<b>".repeat(deep), "</b>".repeat(deep));

    assert_eq!(shown(&deep(DEEPEST_MARKS)), "a");
    assert_eq!(shown(&deep(DEEPEST_MARKS + 1)), "<b>a</b>");
}

#[test]
fn colours_are_a_name_and_three_parts_and_no_more_than_their_limit() {
    let table = |count: usize| {
        (0..count)
            .map(|index| format!("c{index} = [0, 0, 1]\n"))
            .collect::<String>()
    };

    assert_eq!(warning().named("warn"), Some(WARN));
    assert_eq!(Colours::read(""), Some(Colours::default()));
    assert!(Colours::read(&table(MOST_COLOURS)).is_some());
    assert_eq!(Colours::read(&table(MOST_COLOURS + 1)), None);

    for wrong in [
        "warn = [1, 0]",
        "warn = [2, 0, 0]",
        "warn = [nan, 0, 0]",
        "warn = 1",
        "WARN = [0, 0, 0]",
        "warn",
    ] {
        assert_eq!(Colours::read(wrong), None, "{wrong}");
    }
}

#[test]
fn marks_are_told_apart_from_words_and_kept_whole_where_words_are_changed() {
    let says = "<c warn>Go</c> <<now>";

    let loud = but_for_marks(says, str::to_uppercase);

    assert_eq!(loud, "<c warn>GO</c> <<NOW>");
    assert_eq!(letters_but_for_marks(says), 7);
    assert_eq!(
        marks_in(says).into_iter().collect::<Vec<_>>(),
        ["</c>", "<c warn>"]
    );
    assert_eq!(
        marks_not_understood("<c gold>a</c>", Named::Unknown).len(),
        0
    );
}
