use std::collections::BTreeSet;

use xtask::rules::{Gone, Reading, name_of, names_in, reading, words_of};

fn written(words: &[&str]) -> BTreeSet<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn rule(text: &str) -> Vec<(String, String)> {
    vec![("render.md".to_owned(), text.to_owned())]
}

#[test]
fn a_name_is_told_from_a_word() {
    let spans = [
        ("foo_bar", Some("foo_bar")),
        ("foo_bar()", Some("foo_bar")),
        ("Shelf::lists_every_item", Some("lists_every_item")),
        ("foo", None),
        ("Foo_bar", None),
        ("foo_bar.rs", None),
        ("--foo_bar", None),
        ("foo_bar(x)", None),
        ("THE_BEST_COPY", Some("THE_BEST_COPY")),
        ("Error::ToolMissing", Some("ToolMissing")),
        ("RenderGraph", Some("RenderGraph")),
        ("Mirror", None),
        ("UTF", None),
        ("_HIDDEN", None),
        ("VK_KHR_ray_query", None),
        ("cargo xtask check", None),
        ("crates/xtask", None),
    ];

    for (span, expected) in spans {
        assert_eq!(name_of(span), expected, "{span}");
    }
}

#[test]
fn only_what_sits_between_backticks_is_read() {
    let text = "The graph_order outside is prose; `frame_graph` and `Pass::records_once()` are named, `cargo` is a word.";

    assert_eq!(names_in(text), written(&["frame_graph", "records_once"]));
}

#[test]
fn source_is_cut_into_whole_identifiers() {
    let words: Vec<&str> =
        words_of("fn comments_of(source: &str) -> Vec<Comment> { r#type }").collect();

    assert_eq!(
        words,
        [
            "fn",
            "comments_of",
            "source",
            "str",
            "Vec",
            "Comment",
            "r",
            "type"
        ]
    );
}

#[test]
fn a_rule_naming_code_that_is_written_passes() {
    let read = reading(
        &rule("Barriers come from `frame_graph`."),
        &written(&["frame_graph"]),
        &[],
    );

    assert_eq!(read, Reading::default());
}

#[test]
fn a_rule_naming_code_that_is_gone_is_reported_with_its_file() {
    let read = reading(
        &rule("Barriers come from `frame_graph`."),
        &written(&["frame_graphs"]),
        &[],
    );

    assert_eq!(
        read.gone,
        [Gone {
            rule: "render.md".to_owned(),
            name: "frame_graph".to_owned(),
        }]
    );
}

#[test]
fn a_name_that_belongs_to_another_program_is_set_aside() {
    let read = reading(
        &rule("The surface speaks `wp_color_manager_v1`."),
        &written(&[]),
        &["wp_color_manager_v1"],
    );

    assert_eq!(read, Reading::default());
}

#[test]
fn a_name_set_aside_that_no_rule_uses_is_reported() {
    let read = reading(
        &rule("The surface speaks `wp_color_manager_v1`."),
        &written(&[]),
        &["wp_color_manager_v1", "wp_fifo_manager_v1"],
    );

    assert_eq!(read.gone, []);
    assert_eq!(read.set_aside_for_nothing, ["wp_fifo_manager_v1"]);
}
