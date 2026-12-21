use laurus_git::{Diff, Kind, Line};

use crate::{SCENE, Scratch, change, committed, made_in, written};

#[test]
fn the_history_is_newest_first_with_what_each_commit_changed() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    assert_eq!(repository.history(10).expect("no history"), []);

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Add the scene");
    written(&folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    written(&folder, "script.rhai", "fn ready() {}\n");
    committed(
        &repository,
        &["scene.toml", "script.rhai"],
        "Brighten the lamp\n\nAnd script it.",
    );

    let history = repository.history(10).expect("a history");

    assert_eq!(
        history
            .iter()
            .map(|commit| commit.summary.as_str())
            .collect::<Vec<_>>(),
        ["Brighten the lamp", "Add the scene"]
    );
    assert_eq!(history[0].message, "Brighten the lamp\n\nAnd script it.");
    assert!(history[0].seconds >= history[1].seconds);
    assert_eq!(repository.history(1).expect("a history").len(), 1);

    assert_eq!(
        repository.changed_by(history[0].id).expect("its changes"),
        [
            change("scene.toml", Kind::Modified),
            change("script.rhai", Kind::Added),
        ]
    );
    assert_eq!(
        repository.changed_by(history[1].id).expect("its changes"),
        [change("scene.toml", Kind::Added)]
    );

    let Diff::Text(hunks) = repository
        .diff_in(history[0].id, "scene.toml")
        .expect("a diff")
    else {
        panic!("a scene is text");
    };

    assert!(
        hunks[0]
            .lines
            .contains(&Line::PutIn("lamp.lumens = 800.0".to_owned()))
    );
}
