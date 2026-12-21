use laurus_git::{Diff, Hunk, Line};

use crate::{SCENE, Scratch, committed, made_in, written};

fn kept(text: &str) -> Line {
    Line::Kept(text.to_owned())
}

#[test]
fn a_changed_scene_reads_as_the_lines_taken_out_and_put_in_with_those_around_them() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "800.0"));

    assert_eq!(
        repository.diff("scene.toml").expect("a diff"),
        Diff::Text(vec![Hunk {
            before: 3,
            after: 3,
            lines: vec![
                kept(""),
                kept("[entities.lamp]"),
                kept("place.at = [0.0, 1.0, 0.0]"),
                Line::TakenOut("lamp.lumens = 500.0".to_owned()),
                Line::PutIn("lamp.lumens = 800.0".to_owned()),
            ],
        }])
    );
}

#[test]
fn a_new_file_is_all_put_in_and_a_deleted_one_all_taken_out() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "kept.toml", "a\n");
    committed(&repository, &["kept.toml"], "Begin");
    written(&folder, "new.rhai", "one\ntwo\n");
    std::fs::remove_file(folder.join("kept.toml")).expect("removed");

    let new = repository.diff("new.rhai").expect("a diff");
    let gone = repository.diff("kept.toml").expect("a diff");

    assert_eq!(
        new,
        Diff::Text(vec![Hunk {
            before: 1,
            after: 1,
            lines: vec![Line::PutIn("one".to_owned()), Line::PutIn("two".to_owned())],
        }])
    );
    assert_eq!(
        gone,
        Diff::Text(vec![Hunk {
            before: 1,
            after: 1,
            lines: vec![Line::TakenOut("a".to_owned())],
        }])
    );
}

#[test]
fn changes_far_apart_are_hunks_of_their_own_and_near_ones_one() {
    let before: String = (1..=30).map(|line| format!("{line}\n")).collect();
    let after = before
        .replace("\n2\n", "\ntwo\n")
        .replace("\n5\n", "\nfive\n")
        .replace("\n25\n", "\ntwenty-five\n");

    let Diff::Text(hunks) = Diff::between(before.as_bytes(), after.as_bytes()) else {
        panic!("text reads as text");
    };

    assert_eq!(hunks.len(), 2);
    assert_eq!([hunks[0].before, hunks[1].before], [1, 22]);
    assert_eq!(hunks[0].lines.len(), 10);
    assert_eq!(hunks[1].lines.len(), 8);
}

#[test]
fn what_is_not_text_is_told_by_its_size() {
    assert_eq!(
        Diff::between(&[0, 1, 2], &[0, 1, 2, 3]),
        Diff::Binary {
            before: 3,
            after: 4
        }
    );
}

#[test]
fn a_file_as_it_was_committed_has_no_diff() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");

    assert!(repository.diff("scene.toml").expect("a diff").is_empty());
}
