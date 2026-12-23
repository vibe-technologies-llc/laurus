use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use xtask::{
    changes::{Graph, Scope, reached},
    inclusions::{Inclusion, found_in, read},
    lock::Difference,
    source::{files_under, read as text_of},
};

const METADATA: &str = r#"{
  "packages": [
    {"name": "wayland", "manifest_path": "/work/crates/wayland/Cargo.toml", "dependencies": []},
    {"name": "pipewire", "manifest_path": "/work/crates/pipewire/Cargo.toml", "dependencies": []},
    {"name": "atspi", "manifest_path": "/work/crates/atspi/Cargo.toml", "dependencies": []},
    {
      "name": "editor",
      "manifest_path": "/work/crates/editor/Cargo.toml",
      "dependencies": []
    },
    {
      "name": "runtime",
      "manifest_path": "/work/crates/runtime/Cargo.toml",
      "dependencies": [{"name": "pipewire", "path": "/work/crates/pipewire"}]
    },
    {"name": "xtask", "manifest_path": "/work/crates/xtask/Cargo.toml", "dependencies": []}
  ]
}"#;

fn graph() -> Graph {
    Graph::parsed(METADATA.as_bytes(), Path::new("/work")).expect("a graph")
}

fn sources(written: &[(&str, &str)]) -> BTreeMap<PathBuf, String> {
    written
        .iter()
        .map(|(path, text)| (PathBuf::from(path), (*text).to_owned()))
        .collect()
}

fn inclusion(by: &str, taken: &str) -> Inclusion {
    Inclusion {
        by: PathBuf::from(by),
        taken: PathBuf::from(taken),
    }
}

fn found(written: &[(&str, &str)]) -> Vec<Inclusion> {
    found_in(&sources(written), &graph())
}

fn crates(names: &[&str]) -> Scope {
    Scope::Crates(names.iter().map(|name| (*name).to_owned()).collect())
}

fn scope_of(changed: &str, inclusions: &[Inclusion]) -> Scope {
    let changed = [PathBuf::from(changed)];

    reached(&changed, &graph(), &Difference::Everything, inclusions).scope
}

fn taking_the_watched() -> Vec<Inclusion> {
    found(&[
        (
            "crates/pipewire/tests/served.rs",
            "#[path = \"../../wayland/tests/watched.rs\"]\nmod watched;\n",
        ),
        (
            "crates/atspi/tests/hosted.rs",
            "#[path = \"../../wayland/tests/watched.rs\"]\nmod watched;\n",
        ),
        (
            "crates/editor/src/editor/tests.rs",
            "mod git;\n#[path = \"../../../atspi/tests/hosted.rs\"]\nmod hosted;\n",
        ),
    ])
}

#[test]
fn a_path_is_worked_out_from_the_folder_of_the_source_that_spells_it() {
    assert_eq!(
        found(&[(
            "crates/editor/src/editor/tests.rs",
            "#[path = \"../../../atspi/tests/hosted.rs\"]\nmod hosted;\n\
             const A: &[u8] = include_bytes!(\"beside.bin\");\n\
             mod inner { const B: &str = include_str!(\n    \"./deeper/b.txt\",\n); }\n\
             include!(\"../../../../scenes/c.rs\");\n",
        )]),
        [
            inclusion(
                "crates/editor/src/editor/tests.rs",
                "crates/atspi/tests/hosted.rs"
            ),
            inclusion(
                "crates/editor/src/editor/tests.rs",
                "crates/editor/src/editor/beside.bin"
            ),
            inclusion(
                "crates/editor/src/editor/tests.rs",
                "crates/editor/src/editor/deeper/b.txt"
            ),
            inclusion("crates/editor/src/editor/tests.rs", "scenes/c.rs"),
        ]
    );
}

#[test]
fn a_path_under_the_manifest_is_of_every_crate_that_compiles_the_source() {
    let found = found(&[
        (
            "crates/wayland/tests/served.rs",
            "const A: &str = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/tests/\", \"answers\");",
        ),
        (
            "crates/editor/src/tests.rs",
            "#[path = \"../../wayland/tests/served.rs\"]\nmod served;",
        ),
    ]);

    assert_eq!(
        found,
        [
            inclusion(
                "crates/editor/src/tests.rs",
                "crates/wayland/tests/served.rs"
            ),
            inclusion(
                "crates/wayland/tests/served.rs",
                "crates/editor/tests/answers"
            ),
            inclusion(
                "crates/wayland/tests/served.rs",
                "crates/wayland/tests/answers"
            ),
        ]
    );
}

#[test]
fn a_path_spelled_in_a_string_or_a_comment_is_not_followed() {
    let spelled = r####"
        const INPUT: &str = "#[path = \"../../wayland/tests/watched.rs\"] mod watched;";
        const RAW: &str = r#"include_str!("../../wayland/tests/watched.rs")"#;
        // include!("../../wayland/tests/watched.rs")
        /* #[path = "../../wayland/tests/watched.rs"] */
        fn include_str(path: &str) -> bool { path == "../../wayland/tests/watched.rs" }
        const BUILT: &str = include_str!(concat!(env!("OUT_DIR"), "/made.rs"));
    "####;

    assert_eq!(found(&[("crates/xtask/tests/inputs.rs", spelled)]), []);
}

#[test]
fn a_change_to_a_file_others_take_reaches_them_and_what_depends_on_them() {
    assert_eq!(
        scope_of("crates/wayland/tests/watched.rs", &taking_the_watched()),
        crates(&["atspi", "editor", "pipewire", "runtime", "wayland", "xtask"])
    );
}

#[test]
fn a_change_to_a_file_nobody_takes_reaches_what_it_did() {
    let changed = "crates/wayland/tests/other.rs";

    assert_eq!(
        scope_of(changed, &taking_the_watched()),
        scope_of(changed, &[])
    );
}

#[test]
fn a_taken_file_outside_the_crates_reaches_who_takes_it_and_narrows_nothing() {
    let taking = found(&[(
        "crates/atspi/src/lib.rs",
        "const A: &str = include_str!(\"../../../docs/a.md\");\n\
         const B: &str = include_str!(\"../../../scenes/b.toml\");",
    )]);

    assert_eq!(scope_of("docs/a.md", &taking), crates(&["atspi"]));
    assert_eq!(scope_of("docs/other.md", &taking), Scope::Nothing);
    assert_eq!(scope_of("scenes/b.toml", &taking), Scope::Everything);
}

#[test]
fn every_path_a_source_of_the_tree_takes_names_what_is_there() {
    let root = crate::root();
    let graph = Graph::read(&root).expect("the workspace");

    let inclusions = read(&root, &graph).expect("the sources");
    let missing: Vec<&Inclusion> = inclusions
        .iter()
        .filter(|inclusion| !root.join(&inclusion.taken).exists())
        .collect();

    assert_eq!(missing, Vec::<&Inclusion>::new());
}

#[test]
fn every_inclusion_written_in_the_tree_is_found() {
    const OPENINGS: [&str; 3] = ["#[path = \"", "include_str!(", "include_bytes!("];

    let root = crate::root();
    let graph = Graph::read(&root).expect("the workspace");
    let checks = root.join("crates/xtask");

    let found: BTreeSet<Inclusion> = read(&root, &graph)
        .expect("the sources")
        .into_iter()
        .collect();
    let mut unfound = Vec::new();

    for path in files_under(&[root.join("crates")], &["target"]).expect("the tree") {
        if path.starts_with(&checks) || path.extension().is_none_or(|ending| ending != "rs") {
            continue;
        }

        let text = text_of(&path).expect("a source");
        let by = path.strip_prefix(&root).expect("inside the tree");
        let folder = path.parent().expect("a folder");

        for opening in OPENINGS {
            for (at, _) in text.match_indices(opening) {
                let after = text[at + opening.len()..].trim_start();

                if after.starts_with("concat!") {
                    continue;
                }

                let spelled = after.trim_start_matches('"');
                let spelled = &spelled[..spelled.find('"').expect("a closing quote")];
                let taken = fs::canonicalize(folder.join(spelled)).expect("a file");
                let taken = taken.strip_prefix(&root).expect("inside the tree");

                let wanted = Inclusion {
                    by: by.to_path_buf(),
                    taken: taken.to_path_buf(),
                };

                if !found.contains(&wanted) {
                    unfound.push(wanted);
                }
            }
        }
    }

    assert_eq!(unfound, []);
}

#[test]
fn the_files_of_wayland_that_other_suites_take_reach_them() {
    let root = crate::root();
    let graph = Graph::read(&root).expect("the workspace");

    let inclusions = read(&root, &graph).expect("the sources");

    for file in ["watched.rs", "killed.rs"] {
        let changed = [PathBuf::from("crates/laurus-wayland/tests").join(file)];

        let reach = reached(&changed, &graph, &Difference::Everything, &inclusions);
        let Scope::Crates(names) = reach.scope else {
            panic!("{file} reaches {:?}", reach.scope);
        };

        for name in ["laurus-pipewire", "laurus-atspi", "laurus-runtime"] {
            assert!(names.contains(name), "{file} does not reach {name}");
        }
    }
}
