use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};

use laurus_asset::{
    Pack, Packing,
    files::{self, Laying},
};

use super::{Asked, Bounds, Replacing, Searched, Stopped, ToReplace, searched};
use crate::scripts::{Scripts, finding::Words};

static FOLDERS: AtomicU64 = AtomicU64::new(0);

fn folder() -> PathBuf {
    let turn = FOLDERS.fetch_add(1, Ordering::Relaxed);
    let folder = env::temp_dir().join(format!("laurus-across-{}-{turn}", process::id()));

    fs::create_dir_all(folder.join("scripts")).expect("a folder");

    folder
}

fn writes(folder: &Path, name: &str, text: &str) -> PathBuf {
    let path = folder.join(name);

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(&path, text).expect("a file");

    path
}

fn lamp() -> Words {
    Words {
        sought: "lamp".to_owned(),
        ..Words::default()
    }
}

fn asked(folder: &Path, open: &[(PathBuf, &str)], bounds: Bounds) -> Asked {
    Asked {
        root: folder.to_owned(),
        words: lamp(),
        open: open
            .iter()
            .map(|(path, text)| (path.clone(), (*text).to_owned()))
            .collect(),
        bounds,
    }
}

fn found(asked: &Asked) -> Searched {
    searched(asked, &AtomicBool::new(false)).expect("not given up")
}

fn names(found: &Searched) -> Vec<&str> {
    found.files.iter().map(|file| file.named.as_str()).collect()
}

#[test]
fn every_script_and_slang_file_is_searched_and_what_the_files_pane_leaves_out_is_not() {
    let folder = folder();

    writes(
        &folder,
        "scripts/b.rhai",
        "let lamp = 1;\n\n  lamp + Lamp;\n",
    );
    writes(&folder, "shaders/a.slang", "float lamp;\n");
    writes(&folder, "scripts/quiet.rhai", "let x = 1;\n");
    writes(&folder, ".hidden/c.rhai", "lamp\n");
    writes(&folder, "scripts/.d.rhai", "lamp\n");
    writes(&folder, "scene.toml", "lamp = 1\n");

    let found = found(&asked(&folder, &[], Bounds::default()));

    assert_eq!(names(&found), ["scripts/b.rhai", "shaders/a.slang"]);
    assert_eq!(found.stopped, None);

    let of_b = &found.files[0];
    let lines: Vec<(usize, &str)> = of_b
        .matches
        .iter()
        .map(|found| (found.line, &found.shown[found.bright.clone()]))
        .collect();

    assert_eq!(of_b.all, 3);
    assert_eq!(lines, [(1, "lamp"), (3, "lamp"), (3, "Lamp")]);
    assert_eq!(of_b.matches[1].shown, "lamp + Lamp;");

    fs::remove_dir_all(&folder).ok();
}

#[test]
fn unsaved_texts_of_open_tabs_are_searched_as_they_stand() {
    let folder = folder();
    let path = writes(&folder, "scripts/a.rhai", "nothing\n");
    let gone = folder.join("scripts/gone.rhai");

    let found = found(&asked(
        &folder,
        &[(path, "typed lamp\n"), (gone, "lamp lamp\n")],
        Bounds::default(),
    ));

    assert_eq!(names(&found), ["scripts/a.rhai", "scripts/gone.rhai"]);
    assert_eq!(&*found.files[0].searched, "typed lamp\n");

    fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_long_line_is_shown_around_its_match() {
    let folder = folder();
    let line = format!("{}lamp{}", "ż".repeat(300), "ó".repeat(300));

    writes(&folder, "scripts/a.rhai", &line);

    let found = found(&asked(&folder, &[], Bounds::default()));
    let first = &found.files[0].matches[0];

    assert_eq!(&first.shown[first.bright.clone()], "lamp");
    assert!(first.shown.starts_with('…'));
    assert!(first.shown.ends_with('…'));
    assert!(first.shown.chars().count() < 170);

    fs::remove_dir_all(&folder).ok();
}

#[test]
fn the_search_says_where_it_stopped_in_files_bytes_and_matches() {
    let folder = folder();

    for name in ["a.rhai", "b.rhai", "c.rhai"] {
        writes(&folder, name, "lamp lamp lamp\n");
    }

    let stops = |bounds| found(&asked(&folder, &[], bounds));
    let by_files = stops(Bounds {
        files: 2,
        ..Bounds::default()
    });
    let by_bytes = stops(Bounds {
        bytes: 20,
        ..Bounds::default()
    });
    let by_matches = stops(Bounds {
        matches: 4,
        ..Bounds::default()
    });

    assert_eq!(by_files.stopped, Some(Stopped::Files(2)));
    assert_eq!(names(&by_files), ["a.rhai", "b.rhai"]);
    assert_eq!(by_bytes.stopped, Some(Stopped::Bytes(20)));
    assert_eq!(names(&by_bytes), ["a.rhai"]);

    assert_eq!(by_matches.stopped, Some(Stopped::Matches(4)));
    assert_eq!(names(&by_matches), ["a.rhai", "b.rhai"]);
    assert_eq!(by_matches.files[1].matches.len(), 1);
    assert_eq!(by_matches.files[1].all, 3);

    fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_search_given_up_tells_nothing() {
    let folder = folder();

    writes(&folder, "a.rhai", "lamp\n");

    let asked = asked(&folder, &[], Bounds::default());

    assert!(searched(&asked, &AtomicBool::new(true)).is_none());

    fs::remove_dir_all(&folder).ok();
}

#[test]
fn what_is_of_a_pack_is_shown_and_never_replaced_in() {
    let folder = folder();
    let from = writes(&folder, "made.rhai", "lamp\n");
    let pack = folder.join("packs/forest.laurus");

    fs::create_dir_all(folder.join("packs")).expect("a folder");
    Pack::written_with(
        &pack,
        &[Packing {
            name: "scripts/pine.rhai".to_owned(),
            from,
        }],
        &[("pack.toml", b"laurus = \"pack\"\nversion = 1\n")],
    )
    .expect("a pack");
    files::lay(
        &folder,
        &[Laying {
            under: "packs/forest".into(),
            pack,
        }],
    );

    let found = found(&asked(&folder, &[], Bounds::default()));
    let of_the_pack = found
        .files
        .iter()
        .find(|file| file.named == "packs/forest/scripts/pine.rhai")
        .expect("the one of the pack");

    assert!(of_the_pack.is_only_read);

    let replacing = Replacing {
        words: lamp(),
        with: "sun".to_owned(),
        files: vec![ToReplace {
            path: of_the_pack.path.clone(),
            named: of_the_pack.named.clone(),
            searched: of_the_pack.searched.clone(),
        }],
        matches: 1,
        stopped: None,
    };
    let done = replacing.does(&mut Scripts::default(), 0.0);

    assert_eq!(done.matches, 0);
    assert!(done.written.is_empty() && done.failed.is_empty());

    files::lay(&folder, &[]);
    fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_replacement_writes_closed_files_changes_open_tabs_and_leaves_what_changed_meanwhile() {
    let folder = folder();
    let closed = writes(&folder, "scripts/closed.rhai", "lamp; lamp;\n");
    let changed = writes(&folder, "scripts/changed.rhai", "lamp\n");
    let open = writes(&folder, "scripts/open.rhai", "lamp\n");

    let mut scripts = Scripts::default();

    scripts.opens(&open).expect("a tab");

    let found = found(&asked(&folder, &[], Bounds::default()));
    let replacing = Replacing {
        words: lamp(),
        with: "lamps".to_owned(),
        matches: 4,
        files: found
            .files
            .iter()
            .map(|file| ToReplace {
                path: file.path.clone(),
                named: file.named.clone(),
                searched: file.searched.clone(),
            })
            .collect(),
        stopped: None,
    };

    fs::write(&changed, "lamp // by another\n").expect("changed");

    let done = replacing.does(&mut scripts, 0.0);
    let tab = scripts.front().expect("the tab");

    assert_eq!(done.matches, 3);
    assert_eq!(done.written, ["scripts/closed.rhai"]);
    assert_eq!(done.in_tabs, ["scripts/open.rhai"]);
    assert_eq!(done.changed_meanwhile, ["scripts/changed.rhai"]);

    assert_eq!(
        fs::read_to_string(&closed).expect("read"),
        "lamps; lamps;\n"
    );
    assert_eq!(
        fs::read_to_string(&changed).expect("read"),
        "lamp // by another\n"
    );
    assert_eq!(fs::read_to_string(&open).expect("read"), "lamp\n");

    assert_eq!(tab.text, "lamps\n");
    assert!(tab.is_unsaved());
    assert!(tab.can_undo());
    assert_eq!(scripts.times_rewritten, 1);

    fs::remove_dir_all(&folder).ok();
}
