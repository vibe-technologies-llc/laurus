use std::fs;

use laurus_git::{Error, Kind, Repository, Tracks};

use crate::{SCENE, Scratch, change, committed, made_in, opened, read, written};

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn thrown(repository: &Repository, names: &[&str]) -> usize {
    repository.throws_away(&files(names)).expect("thrown away")
}

#[test]
fn what_is_thrown_away_goes_back_to_the_last_commit_and_what_git_never_had_is_deleted() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "scene.toml", SCENE);
    written(&folder, "scripts/lamp.rhai", "fn ready() {}\n");
    written(&folder, "kept.rhai", "fn kept() {}\n");
    committed(
        &repository,
        &["scene.toml", "scripts/lamp.rhai", "kept.rhai"],
        "Begin",
    );

    written(&folder, "scene.toml", &SCENE.replace("500.0", "1800.0"));
    fs::remove_file(folder.join("scripts/lamp.rhai")).expect("removed");
    written(&folder, "new/deep/note.md", "new\n");
    written(&folder, "kept.rhai", "fn all_mine() {}\n");

    let count = thrown(
        &repository,
        &["scene.toml", "scripts/lamp.rhai", "new/deep/note.md"],
    );

    assert_eq!(count, 3);
    assert_eq!(read(&folder, "scene.toml"), SCENE);
    assert_eq!(read(&folder, "scripts/lamp.rhai"), "fn ready() {}\n");
    assert!(!folder.join("new").exists());
    assert_eq!(read(&folder, "kept.rhai"), "fn all_mine() {}\n");
    assert_eq!(
        repository.changes().expect("changes"),
        [change("kept.rhai", Kind::Modified)]
    );
}

#[cfg(unix)]
#[test]
fn links_and_whether_a_file_runs_come_back_and_what_a_link_leads_to_is_left() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let outside = scratch.path("outside.txt");
    let repository = made_in(&folder);
    let runs = |file: &str| {
        fs::metadata(folder.join(file))
            .expect("there")
            .permissions()
            .mode()
            & 0o111
            != 0
    };
    let set_mode = |file: &str, mode: u32| {
        fs::set_permissions(folder.join(file), fs::Permissions::from_mode(mode)).expect("set");
    };

    fs::write(&outside, "outside\n").expect("written");
    written(&folder, "run.sh", "true\n");
    set_mode("run.sh", 0o755);
    symlink("run.sh", folder.join("link")).expect("a link");
    committed(&repository, &["run.sh", "link"], "Begin");

    set_mode("run.sh", 0o644);
    fs::remove_file(folder.join("link")).expect("removed");
    symlink(&outside, folder.join("link")).expect("a link");
    symlink(&outside, folder.join("stray")).expect("a link");

    thrown(&repository, &["run.sh", "link", "stray"]);

    assert!(runs("run.sh"));
    assert_eq!(
        fs::read_link(folder.join("link")).expect("a link"),
        std::path::PathBuf::from("run.sh")
    );
    assert!(folder.join("stray").symlink_metadata().is_err());
    assert_eq!(fs::read_to_string(&outside).expect("still"), "outside\n");
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_large_file_thrown_away_comes_back_whole() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let rock = vec![7_u8; 9000];

    repository
        .track(&[Tracks::Extension("glb".to_owned())])
        .expect("tracked");
    fs::write(folder.join("rock.glb"), &rock).expect("a rock");
    committed(&repository, &["rock.glb", ".gitattributes"], "Begin");

    fs::write(folder.join("rock.glb"), vec![9_u8; 100]).expect("another rock");

    thrown(&repository, &["rock.glb"]);

    assert_eq!(fs::read(folder.join("rock.glb")).expect("a rock"), rock);
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn a_file_where_a_folder_was_and_a_folder_where_a_file_was_go_back_only_when_all_in_the_way_is_chosen()
 {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, "a", "file\n");
    written(&folder, "b/c", "in a folder\n");
    committed(&repository, &["a", "b/c"], "Begin");

    fs::remove_file(folder.join("a")).expect("removed");
    written(&folder, "a/inside", "mine\n");
    fs::remove_dir_all(folder.join("b")).expect("removed");
    written(&folder, "b", "mine\n");

    for names in [&["a"][..], &["b/c"]] {
        assert!(matches!(
            repository.throws_away(&files(names)),
            Err(Error::WouldWriteOver { .. })
        ));
    }

    assert_eq!(read(&folder, "a/inside"), "mine\n");
    assert_eq!(read(&folder, "b"), "mine\n");

    thrown(&repository, &["a", "a/inside", "b", "b/c"]);

    assert_eq!(read(&folder, "a"), "file\n");
    assert_eq!(read(&folder, "b/c"), "in a folder\n");
    assert_eq!(repository.changes().expect("changes"), []);
}

#[test]
fn nothing_outside_the_projects_folder_is_thrown_away_and_the_folder_stays_however_empty() {
    let scratch = Scratch::made();
    let folder = scratch.path("repository");

    made_in(&folder);
    written(&folder, "outside.txt", "theirs\n");
    fs::create_dir_all(folder.join("game")).expect("a folder");

    let project = opened(&folder.join("game"));

    written(&folder, "game/new.txt", "new\n");

    assert!(matches!(
        project.throws_away(&files(&["outside.txt"])),
        Err(Error::OutsideTheProject { .. })
    ));
    assert!(matches!(
        project.throws_away(&files(&["../outside.txt"])),
        Err(Error::LeadsOut { .. })
    ));

    thrown(&project, &["game/new.txt"]);

    assert!(folder.join("game").is_dir());
    assert_eq!(read(&folder, "outside.txt"), "theirs\n");
}

#[test]
fn a_file_git_does_not_tell_of_is_never_deleted_by_being_named() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);

    written(&folder, ".gitignore", "secret\n");
    committed(&repository, &[".gitignore"], "Begin");
    written(&folder, "secret", "mine\n");

    assert!(matches!(
        repository.throws_away(&files(&["secret", ".gitignore"])),
        Err(Error::NothingChanged)
    ));
    assert!(matches!(
        repository.throws_away(&[]),
        Err(Error::NothingChosen)
    ));
    assert_eq!(read(&folder, "secret"), "mine\n");
}

#[test]
fn a_write_that_fails_while_throwing_away_loses_nothing_and_can_be_tried_again() {
    let scratch = Scratch::made();
    let folder = scratch.path("project");
    let repository = made_in(&folder);
    let mine = SCENE.replace("500.0", "1800.0");

    written(&folder, "scene.toml", SCENE);
    committed(&repository, &["scene.toml"], "Begin");
    written(&folder, "scene.toml", &mine);
    fs::create_dir(folder.join("scene.toml.laurus-git")).expect("in the way");

    assert!(matches!(
        repository.throws_away(&files(&["scene.toml"])),
        Err(Error::Write { .. })
    ));
    assert_eq!(read(&folder, "scene.toml"), mine);

    fs::remove_dir(folder.join("scene.toml.laurus-git")).expect("removed");
    thrown(&repository, &["scene.toml"]);

    assert_eq!(read(&folder, "scene.toml"), SCENE);
}
