use std::{
    fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use xtask::source::{comments_in, files_under};

const ROOTS: [&str; 5] = ["crates", ".cargo", ".config", ".claude", ".github"];
const ROOT_FILES: [&str; 4] = [
    "Cargo.toml",
    "clippy.toml",
    "rust-formatter.toml",
    "rust-toolchain.toml",
];
const NOT_SOURCE: [&str; 3] = ["target", ".git", "worktrees"];

static FOLDERS_MADE: AtomicUsize = AtomicUsize::new(0);

fn scratch_folder() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "comments-{}-{}",
        process::id(),
        FOLDERS_MADE.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

#[test]
fn no_source_in_the_workspace_carries_a_comment() {
    let root = crate::root();
    let roots: Vec<PathBuf> = ROOTS
        .iter()
        .chain(&ROOT_FILES)
        .map(|name| root.join(name))
        .filter(|path| path.exists())
        .collect();

    let found = comments_in(&roots, &NOT_SOURCE).expect("the workspace is readable");

    let written: Vec<String> = found
        .iter()
        .flat_map(|(path, comments)| {
            let named = path.strip_prefix(&root).unwrap_or(path).to_owned();

            comments.iter().map(move |comment| {
                format!("{}:{} {}", named.display(), comment.line, comment.text)
            })
        })
        .collect();

    assert!(
        written.is_empty(),
        "comments written in the code:\n{}",
        written.join("\n")
    );
}

#[test]
fn a_comment_in_any_walked_file_is_reported_under_that_file() {
    let folder = scratch_folder();
    let clean = folder.join("clean.rs");
    let marked = folder.join("deeper").join("marked.rs");
    let manifest = folder.join("Cargo.toml");
    let prose = folder.join("notes.md");

    fs::create_dir_all(folder.join("deeper")).expect("a folder");
    fs::write(&clean, "fn main() {}\n").expect("a file");
    fs::write(&marked, "fn main() {}\n\n// left behind\n").expect("a file");
    fs::write(&manifest, "[package] # here too\n").expect("a file");
    fs::write(&prose, "// prose is not source\n").expect("a file");

    let found = comments_in(std::slice::from_ref(&folder), &[]).expect("a readable folder");

    assert_eq!(found.keys().collect::<Vec<_>>(), [&manifest, &marked]);
    assert_eq!(found[&marked][0].line, 3);
    assert_eq!(found[&marked][0].text, "// left behind");
    assert_eq!(found[&manifest][0].text, "# here too");
}

#[test]
fn a_folder_that_is_not_source_is_never_opened() {
    let folder = scratch_folder();
    let built = folder.join("target").join("generated.rs");
    let kept = folder.join("src").join("kept.rs");

    fs::create_dir_all(folder.join("target")).expect("a folder");
    fs::create_dir_all(folder.join("src")).expect("a folder");
    fs::write(&built, "// generated\n").expect("a file");
    fs::write(&kept, "fn kept() {}\n").expect("a file");

    let walked =
        files_under(std::slice::from_ref(&folder), &["target"]).expect("a readable folder");
    let found = comments_in(std::slice::from_ref(&folder), &["target"]).expect("a readable folder");

    assert_eq!(walked, [kept]);
    assert!(found.is_empty());
}

#[test]
fn a_root_that_is_missing_is_an_error_naming_it() {
    let missing = scratch_folder().join("nowhere");

    let refused = comments_in(std::slice::from_ref(&missing), &[]);

    assert!(matches!(refused, Err(xtask::Error::Read { path, .. }) if path == missing));
}
