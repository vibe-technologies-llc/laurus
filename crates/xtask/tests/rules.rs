use std::{
    collections::{BTreeSet, HashSet},
    path::PathBuf,
};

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

const RULES: &str = ".claude/rules";
const MAP: &str = "CLAUDE.md";
const SOURCE_ROOTS: [&str; 4] = ["crates", ".cargo", ".config", ".github"];
const ROOT_FILES: [&str; 4] = [
    "Cargo.toml",
    "clippy.toml",
    "rust-formatter.toml",
    "rust-toolchain.toml",
];
const SOURCE_EXTENSIONS: [&str; 5] = ["rs", "toml", "slang", "sh", "yml"];
const NOT_SOURCE: [&str; 2] = ["target", ".git"];
const WRITTEN_BY_OTHERS: [&str; 12] = [
    "AHashMap",
    "AHashSet",
    "NonZero",
    "StdExternalCrate",
    "VK_COLOR_SPACE_PASS_THROUGH_EXT",
    "catch_unwind",
    "local_support_feature",
    "wl_compositor",
    "wp_color_management_surface_feedback_v1",
    "wp_color_management_surface_v1",
    "wp_color_manager_v1",
    "xdg_wm_base",
];

fn written_in_the_source(wanted: &HashSet<String>) -> BTreeSet<String> {
    let root = crate::root();
    let roots: Vec<PathBuf> = SOURCE_ROOTS
        .iter()
        .chain(&ROOT_FILES)
        .map(|name| root.join(name))
        .filter(|path| path.exists())
        .collect();

    let files: Vec<PathBuf> = xtask::source::files_under(&roots, &NOT_SOURCE)
        .expect("a readable workspace")
        .into_iter()
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| SOURCE_EXTENSIONS.iter().any(|known| extension == *known))
        })
        .collect();

    let mut found = BTreeSet::new();

    for file in &files {
        if let Some(stem) = file.file_stem().and_then(|stem| stem.to_str())
            && wanted.contains(stem)
        {
            found.insert(stem.to_owned());
        }

        let text = xtask::source::read(file).expect("a readable source");

        for word in words_of(&text) {
            if wanted.contains(word) {
                found.insert(word.to_owned());
            }
        }
    }

    found
}

fn rules_and_the_map() -> Vec<(String, String)> {
    let root = crate::root();

    xtask::source::files_under(&[root.join(RULES), root.join(MAP)], &[])
        .expect("the rules folder and the map")
        .into_iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "md"))
        .map(|file| {
            let named = file
                .strip_prefix(&root)
                .unwrap_or(&file)
                .display()
                .to_string();

            (named, xtask::source::read(&file).expect("a readable rule"))
        })
        .collect()
}

#[test]
fn every_name_a_rule_spells_as_code_is_written_in_the_source() {
    let rules = rules_and_the_map();
    let wanted: HashSet<String> = rules.iter().flat_map(|(_, text)| names_in(text)).collect();

    let read = reading(&rules, &written_in_the_source(&wanted), &WRITTEN_BY_OTHERS);

    let gone: Vec<String> = read
        .gone
        .iter()
        .map(|gone| format!("{} names {}", gone.rule, gone.name))
        .collect();

    assert!(rules.len() > 1, "the rules were not found");
    assert!(
        read.set_aside_for_nothing.is_empty(),
        "names set aside as other programs' that no rule names:\n{}",
        read.set_aside_for_nothing.join("\n")
    );
    assert!(
        gone.is_empty(),
        "rules name code that is gone:\n{}",
        gone.join("\n")
    );
}
