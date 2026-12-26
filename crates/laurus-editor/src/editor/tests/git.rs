use std::{
    fs::{self, File},
    net::TcpListener,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use laurus_git::{Kind, Repository, Tracks};
use laurus_platform::Key;
use laurus_scene::{Lamp, Whose};
use tracing::Level;

use super::{Driven, SCENE, id};
use crate::{
    bench::Ask,
    dialog::{COMMITS_WHOLE, COMMITS_WITH_LFS, Dialog},
    dock::Pane,
    panels::{
        conflicts::{SETTLES, all_of},
        git::{ABORTS, COMMITS, FETCHES, FINISHES, LARGE_FILES, MAKES_A_REPOSITORY, MERGES, STOPS},
    },
    versions::Of,
};

const FRAMES_UNTIL_GIT_ANSWERS: usize = 1000;
const BETWEEN_FRAMES: Duration = Duration::from_millis(5);
const BYTES_OF_A_HEAVY_FILE: u64 = 60 << 20;
const POINTS_AT_A_LARGE_FILE: &str = "version https://git-lfs.github.com/spec/v1\n";
const A_ROCK: &[u8] = &[7; 5000];
const LEFT_OUT: &str = "settings/\nlibrary/\nsaves/\n";
const SCRIPT: &str = "fn ready() {\n    lamp(500.0);\n}\n";

pub(super) fn a_repository_in(folder: &Path) -> Repository {
    let repository = Repository::made(folder).expect("a repository");

    let mut config = fs::read_to_string(folder.join(".git/config")).expect("its config");

    config.push_str(
        "[user]\n\tname = Ada Lovelace\n\temail = ada@example.org\n[credential]\n\thelper =\n",
    );
    fs::write(folder.join(".git/config"), config).expect("a config");

    drop(repository);

    Repository::open(folder)
        .expect("a repository")
        .expect("one is there")
}

fn committed_and_changed(named: &str) -> Option<Driven> {
    Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join(".gitignore"), LEFT_OUT).expect("what is left out");

        let repository = a_repository_in(folder);

        repository
            .commit_files(&["scene.toml".to_owned(), ".gitignore".to_owned()], "Begin")
            .expect("a commit");
        fs::write(folder.join("scene.toml"), SCENE.replace("500.0", "800.0")).expect("a scene");
        fs::write(folder.join("lamp.rhai"), "fn ready() {}\n").expect("a script");
    })
}

fn with_a_heavy_film(named: &str) -> Option<Driven> {
    let mut driven = committed_and_changed(named)?;

    File::create(driven.folder.join("film.bin"))
        .and_then(|film| film.set_len(BYTES_OF_A_HEAVY_FILE))
        .expect("a heavy file");
    driven.editor.bench.versions.looks_again();
    driven.shows_git();
    driven.click_on("Message of the commit");
    driven.types("Add the film");
    driven.click_on(&format!("{COMMITS} 3 files"));
    driven.frame(&[]);

    Some(driven)
}

fn lacking_a_rock(named: &str, elsewhere: Option<&str>) -> Option<Driven> {
    Driven::with(named, |folder| {
        let rock = folder.join("rock.glb");
        let remote = folder.join("library/remote");
        let kept = folder.join(".git/lfs/objects");

        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join(".gitignore"), LEFT_OUT).expect("what is left out");

        let repository = a_repository_in(folder);

        repository
            .track(&[Tracks::Extension("glb".to_owned())])
            .expect("tracked");
        fs::write(&rock, A_ROCK).expect("a rock");
        repository
            .commit_files(
                &["rock.glb", "scene.toml", ".gitignore", ".gitattributes"].map(str::to_owned),
                "Begin",
            )
            .expect("a commit");

        let object = the_only_file_under(&kept);
        let digest = object.file_name().expect("a name").to_string_lossy();
        let there = remote
            .join(".git/lfs/objects")
            .join(object.strip_prefix(&kept).expect("one it keeps"));

        Repository::made(&remote).expect("a remote");
        fs::create_dir_all(there.parent().expect("a folder")).expect("a folder");
        fs::rename(&object, there).expect("only there");
        fs::write(
            &rock,
            format!(
                "{POINTS_AT_A_LARGE_FILE}oid sha256:{digest}\nsize {}\n",
                A_ROCK.len()
            ),
        )
        .expect("a pointer");

        let mut config = fs::read_to_string(folder.join(".git/config")).expect("its config");

        config.push_str(&format!(
            "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
            elsewhere.map_or_else(|| remote.join(".git").display().to_string(), str::to_owned)
        ));
        fs::write(folder.join(".git/config"), config).expect("a config");
    })
}

fn the_only_file_under(folder: &Path) -> PathBuf {
    let mut at = folder.to_owned();

    while at.is_dir() {
        at = fs::read_dir(&at)
            .expect("a folder")
            .next()
            .expect("something in it")
            .expect("read")
            .path();
    }

    at
}

fn in_conflict(named: &str) -> Option<Driven> {
    diverged(
        named,
        [
            "lamp.rhai",
            &SCRIPT.replace("500.0", "300.0"),
            &SCRIPT.replace("500.0", "800.0"),
        ],
    )
}

fn diverged(named: &str, [file, ours, theirs]: [&str; 3]) -> Option<Driven> {
    Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join(".gitignore"), LEFT_OUT).expect("what is left out");
        fs::write(folder.join("lamp.rhai"), SCRIPT).expect("a script");

        let repository = a_repository_in(folder);
        let first = || {
            repository
                .head()
                .expect("a head")
                .branch()
                .expect("a branch")
                .to_owned()
        };
        let files = ["scene.toml", ".gitignore", "lamp.rhai"].map(str::to_owned);

        repository.commit_files(&files, "Begin").expect("a commit");

        let first = first();

        repository.make_branch("brighter").expect("a branch");
        fs::write(folder.join(file), theirs).expect("a file");
        repository
            .commit_files(&[file.to_owned()], "Brighten")
            .expect("a commit");
        repository.switch_to(&first).expect("switched");
        fs::write(folder.join(file), ours).expect("a file");
        repository
            .commit_files(&[file.to_owned()], "Dim")
            .expect("a commit");
    })
}

impl Driven {
    pub(super) fn waits_for_git(&mut self) {
        for _ in 0..FRAMES_UNTIL_GIT_ANSWERS {
            self.frame(&[]);

            if !self.editor.bench.versions.is_waiting()
                && self.editor.bench.versions.going.is_none()
            {
                self.frame(&[]);

                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("git never answered");
    }

    fn merges_the_other_branch(&mut self) {
        self.shows_git();
        self.click_on(MERGES);
        self.click_on("brighter");
        self.waits_for_git();
    }

    fn opens_the_conflict_in(&mut self, file: &str) {
        self.click_on(file);
        self.waits_for_git();
    }

    fn scene_on_disk(&self) -> String {
        fs::read_to_string(self.folder.join("scene.toml")).expect("a scene")
    }

    fn kind_shown_of(&self, file: &str) -> Option<Kind> {
        self.editor.bench.versions.kind_of(&self.folder.join(file))
    }

    fn attributes(&self) -> String {
        fs::read_to_string(self.folder.join(".gitattributes")).unwrap_or_default()
    }

    fn objects_beside_the_history(&self) -> bool {
        self.folder.join(".git/lfs/objects").is_dir()
    }

    fn files_in_conflict(&self) -> Vec<String> {
        self.editor
            .bench
            .versions
            .look
            .as_ref()
            .and_then(|look| look.merging.as_ref())
            .map(|merging| merging.conflicts.clone())
            .expect("a merge underway")
    }

    pub(super) fn shows_git(&mut self) {
        self.editor.brings_up(Some(Pane::Git));
        self.waits_for_git();
    }
}

#[test]
fn what_changed_since_the_last_commit_is_shown_marked_and_committed_from_the_git_pane() {
    let Some(mut driven) = committed_and_changed("git-commits") else {
        return;
    };

    driven.shows_git();

    let versions = &driven.editor.bench.versions;
    let changes = &versions.look.as_ref().expect("a look").changes;

    assert_eq!(
        changes
            .iter()
            .map(|change| (change.file.as_str(), change.kind))
            .collect::<Vec<_>>(),
        [
            ("lamp.rhai", Kind::Untracked),
            ("scene.toml", Kind::Modified)
        ]
    );
    assert_eq!(
        versions.kind_of(&driven.folder.join("scene.toml")),
        Some(Kind::Modified)
    );
    assert!(driven.finds("scene.toml").is_some(), "{:?}", driven.said());

    driven.click_on("Message of the commit");
    driven.types("Brighten the lamp");
    driven.click_on(&format!("{COMMITS} 2 files"));
    driven.waits_for_git();

    let versions = &driven.editor.bench.versions;
    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO);
    assert!(
        last.said.starts_with("Committed 2 files as "),
        "{}",
        last.said
    );
    assert_eq!(versions.look.as_ref().expect("a look").changes, []);
    assert_eq!(versions.history[0].summary, "Brighten the lamp");
    assert_eq!(versions.history[0].author.name, "Ada Lovelace");
    assert_eq!(versions.kind_of(&driven.folder.join("scene.toml")), None);
    assert!(driven.editor.panels.git.message.is_empty());
}

#[test]
fn a_project_in_no_repository_is_offered_one_and_it_is_made() {
    let Some(mut driven) = Driven::new("git-makes") else {
        return;
    };

    driven.shows_git();

    assert!(!driven.editor.bench.versions.is_a_repository());

    driven.click_on(MAKES_A_REPOSITORY);
    driven.waits_for_git();

    assert!(driven.folder.join(".git").is_dir());
    assert!(driven.editor.bench.versions.is_a_repository());
    assert_eq!(
        driven
            .editor
            .bench
            .versions
            .kind_of(&driven.folder.join("scene.toml")),
        Some(Kind::Untracked)
    );
}

#[test]
fn a_switch_with_changes_not_committed_is_refused_and_says_why() {
    let Some(mut driven) = committed_and_changed("git-switch") else {
        return;
    };

    let repository = Repository::open(&driven.folder)
        .expect("a repository")
        .expect("one is there");
    let first = repository
        .head()
        .expect("a head")
        .branch()
        .expect("a branch")
        .to_owned();

    repository.make_branch("other").expect("a branch");
    driven.waits_for_git();
    driven.editor.bench.asks.push(Ask::SwitchTo(first));
    driven.waits_for_git();

    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::ERROR);
    assert!(last.said.contains("commit them first"), "{}", last.said);
    assert!(
        fs::read_to_string(driven.folder.join("scene.toml"))
            .expect("a scene")
            .contains("800.0")
    );
}

#[test]
fn a_merge_in_conflict_is_shown_settled_and_finished_from_the_git_pane() {
    let Some(mut driven) = in_conflict("git-merges") else {
        return;
    };

    driven.shows_git();
    driven.click_on(MERGES);
    driven.click_on("brighter");
    driven.waits_for_git();

    let merging = driven
        .editor
        .bench
        .versions
        .look
        .as_ref()
        .and_then(|look| look.merging.clone())
        .expect("a merge underway");

    assert_eq!(merging.conflicts, ["lamp.rhai"]);
    assert_eq!(merging.message, "Merge branch 'brighter'");
    assert!(
        fs::read_to_string(driven.folder.join("lamp.rhai"))
            .expect("a script")
            .contains("<<<<<<<")
    );

    driven.click_on("lamp.rhai");
    driven.waits_for_git();

    assert!(matches!(
        &driven.editor.bench.versions.diff,
        Some((Of::Conflicted(file), _)) if file == "lamp.rhai"
    ));
    assert!(
        driven.finds("+     lamp(800.0);").is_some(),
        "{:?}",
        driven.said()
    );
    assert!(
        driven.finds("-     lamp(300.0);").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on("Theirs");
    driven.waits_for_git();

    assert_eq!(
        driven
            .editor
            .bench
            .versions
            .look
            .as_ref()
            .and_then(|look| look.merging.as_ref())
            .map(|merging| merging.conflicts.len()),
        Some(0)
    );

    driven.click_on(FINISHES);
    driven.waits_for_git();

    let versions = &driven.editor.bench.versions;
    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO);
    assert!(
        last.said.starts_with("Finished the merge as "),
        "{}",
        last.said
    );
    assert_eq!(
        versions.look.as_ref().and_then(|look| look.merging.clone()),
        None
    );
    assert_eq!(versions.history[0].summary, "Merge branch 'brighter'");
    assert_eq!(
        fs::read_to_string(driven.folder.join("lamp.rhai")).expect("a script"),
        SCRIPT.replace("500.0", "800.0")
    );
}

#[test]
fn a_merge_in_conflict_is_aborted_from_the_git_pane_and_the_files_come_back() {
    let Some(mut driven) = in_conflict("git-aborts") else {
        return;
    };

    driven.shows_git();
    driven
        .editor
        .bench
        .asks
        .push(Ask::Merge("brighter".to_owned()));
    driven.waits_for_git();
    driven.click_on(ABORTS);
    driven.waits_for_git();

    let versions = &driven.editor.bench.versions;
    let look = versions.look.as_ref().expect("a look");

    assert_eq!(look.merging, None);
    assert_eq!(look.changes, []);
    assert_eq!(versions.history[0].summary, "Dim");
    assert_eq!(
        fs::read_to_string(driven.folder.join("lamp.rhai")).expect("a script"),
        SCRIPT.replace("500.0", "300.0")
    );
}

#[test]
fn a_scene_in_conflict_is_settled_entity_by_entity_and_finished_from_the_git_pane() {
    let ours = SCENE
        .replace("[0.0, 1.0, 0.0]", "[1.0, 1.0, 0.0]")
        .replace("500.0", "300.0");
    let theirs = SCENE
        .replace("[0.0, 1.0, 0.0]", "[5.0, 1.0, 0.0]")
        .replace("500.0", "800.0")
        .replace("[2.0, 1.0, 0.0]", "[2.0, 1.0, 9.0]");

    let Some(mut driven) = diverged("git-entities", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");

    assert_eq!(driven.files_in_conflict(), ["scene.toml"]);
    assert!(
        driven.finds("2 in question").is_some() && driven.finds("1 merged").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(SETTLES);
    driven.click_on("lamp: ours");
    driven.click_on("lamp, Place at: theirs");
    driven.waits_for_git();

    assert!(driven.scene_on_disk().contains("<<<<<<<"));

    driven.click_on("1 merged");

    assert!(driven.finds("2, 1, 9").is_some(), "{:?}", driven.said());

    driven.click_on(SETTLES);
    driven.waits_for_git();

    let settled = driven.scene_on_disk();

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert!(settled.contains("lumens = 300.0"), "{settled}");
    assert!(settled.contains("[5.0, 1.0, 0.0]"), "{settled}");
    assert!(settled.contains("[2.0, 1.0, 9.0]"), "{settled}");

    driven.click_on(FINISHES);
    driven.waits_for_git();

    let look = driven.editor.bench.versions.look.as_ref().expect("a look");

    assert_eq!(look.merging, None);
    assert_eq!(look.changes, []);
    assert_eq!(driven.scene_on_disk(), settled);
}

#[test]
fn a_scene_where_each_side_changed_something_else_asks_nothing_and_is_settled_at_once() {
    let ours = SCENE.replace("lumens = 500.0", "lumens = 300.0");
    let theirs = SCENE.replace(
        "lamp.lumens = 500.0",
        "lamp.lumens = 500.0\nlamp.kelvin = 2100.0",
    );

    let Some(mut driven) = diverged("git-asks-nothing", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();

    assert_eq!(driven.files_in_conflict(), ["scene.toml"]);

    driven.opens_the_conflict_in("scene.toml");

    assert!(
        driven.finds("0 in question").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(SETTLES);
    driven.waits_for_git();

    let lit = |driven: &Driven| -> Lamp {
        driven.document().scene().entities[&id("lamp")]
            .part()
            .expect("a lamp")
    };
    let merged = Lamp {
        lumens: 300.0,
        kelvin: 2100.0,
        ..Lamp::default()
    };

    for _ in 0..FRAMES_UNTIL_GIT_ANSWERS {
        if lit(&driven) == merged {
            break;
        }

        driven.frame(&[]);
        thread::sleep(BETWEEN_FRAMES);
    }

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert_eq!(lit(&driven), merged);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn every_question_is_answered_at_once_and_forgotten_when_the_merge_is_aborted() {
    let moved = |to: &str| SCENE.replace("[0.0, 1.0, 0.0]", to).replace("500.0", "9.0");
    let ours = moved("[1.0, 1.0, 0.0]");
    let theirs = moved("[5.0, 1.0, 0.0]") + "\n[sky]\nlux = 5.0\n";

    let Some(mut driven) = diverged("git-at-once", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");
    driven.click_on(all_of(Whose::Theirs));

    assert!(
        driven.finds("1 of 1 answered").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(ABORTS);
    driven.waits_for_git();
    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");

    assert!(
        driven.finds("0 of 1 answered").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(all_of(Whose::Theirs));
    driven.click_on(SETTLES);
    driven.waits_for_git();

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert!(driven.scene_on_disk().contains("[5.0, 1.0, 0.0]"));
    assert!(driven.scene_on_disk().contains("lux = 5.0"));
}

#[test]
fn a_side_that_does_not_read_as_a_scene_is_settled_whole_and_says_why() {
    let ours = SCENE.replace("500.0", "300.0");
    let theirs = SCENE
        .replace("500.0", "800.0")
        .replace("version = 1", "version = 9");

    let Some(mut driven) = diverged("git-later", ["scene.toml", &ours, &theirs]) else {
        return;
    };

    driven.merges_the_other_branch();
    driven.opens_the_conflict_in("scene.toml");

    let says_why = driven
        .said()
        .iter()
        .any(|said| said.contains("theirs does not read as a scene"));

    assert!(says_why, "{:?}", driven.said());
    assert!(driven.finds(SETTLES).is_none());
    assert!(
        driven.finds("- version = 1").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on("Ours");
    driven.waits_for_git();

    assert_eq!(driven.files_in_conflict(), [""; 0]);
    assert_eq!(driven.scene_on_disk(), ours);
}

#[test]
fn a_kind_of_file_is_tracked_from_the_git_pane_and_its_files_are_kept_beside_the_history() {
    let Some(mut driven) = committed_and_changed("git-tracks") else {
        return;
    };

    fs::write(driven.folder.join("rock.glb"), A_ROCK).expect("a rock");
    driven.editor.bench.versions.looks_again();
    driven.shows_git();
    driven.click_on(LARGE_FILES);
    driven.click_on("*.glb   1 file, 0.1 MB");
    driven.waits_for_git();

    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO, "{}", last.said);
    assert_eq!(
        driven.attributes(),
        "*.glb filter=lfs diff=lfs merge=lfs -text\n"
    );
    assert_eq!(
        driven.kind_shown_of(".gitattributes"),
        Some(Kind::Untracked)
    );

    driven.press(Key::Escape);
    driven.click_on("Message of the commit");
    driven.types("Add a rock");
    driven.click_on(&format!("{COMMITS} 4 files"));
    driven.waits_for_git();

    assert_eq!(driven.kind_shown_of("rock.glb"), None);
    assert!(driven.objects_beside_the_history());
}

#[test]
fn a_heavy_file_is_asked_about_before_it_is_committed_and_goes_into_git_lfs() {
    let Some(mut driven) = with_a_heavy_film("git-heavy") else {
        return;
    };

    assert!(matches!(
        driven.editor.dialog.as_ref(),
        Some(Dialog::Heavy { files, .. }) if files.len() == 1 && files[0].file == "film.bin"
    ));
    assert_eq!(driven.kind_shown_of("film.bin"), Some(Kind::Untracked));

    driven.click_on(COMMITS_WITH_LFS);
    driven.waits_for_git();

    let last = driven.editor.bench.messages.last().expect("a message");

    assert!(last.said.starts_with("Committed "), "{}", last.said);
    assert_eq!(
        driven.attributes(),
        "*.bin filter=lfs diff=lfs merge=lfs -text\n"
    );
    assert_eq!(driven.kind_shown_of("film.bin"), None);
    assert_eq!(driven.kind_shown_of(".gitattributes"), None);
    assert!(driven.objects_beside_the_history());
    assert!(driven.editor.panels.git.message.is_empty());
}

#[test]
fn a_heavy_file_is_committed_whole_only_when_a_person_says_so() {
    let Some(mut driven) = with_a_heavy_film("git-whole") else {
        return;
    };

    driven.click_on("Cancel");
    driven.waits_for_git();

    assert_eq!(driven.kind_shown_of("film.bin"), Some(Kind::Untracked));
    assert_eq!(driven.editor.panels.git.message, "Add the film");

    driven.click_on(&format!("{COMMITS} 3 files"));
    driven.frame(&[]);
    driven.click_on(COMMITS_WHOLE);
    driven.waits_for_git();

    assert_eq!(driven.kind_shown_of("film.bin"), None);
    assert_eq!(driven.attributes(), "");
    assert!(!driven.objects_beside_the_history());
}

#[test]
fn a_large_file_that_is_not_here_is_told_and_fetched_from_the_git_pane() {
    let Some(mut driven) = lacking_a_rock("git-fetches", None) else {
        return;
    };

    driven.shows_git();

    let messages = &driven.editor.bench.messages;
    let is_told = messages
        .among(0..messages.count())
        .iter()
        .any(|message| message.level == Level::WARN && message.said.contains("large file"));

    assert!(is_told);
    assert!(
        driven.finds("1 large file is not here, 0.1 MB").is_some(),
        "{:?}",
        driven.said()
    );
    assert_eq!(driven.kind_shown_of("rock.glb"), None);

    driven.click_on(FETCHES);
    driven.waits_for_git();

    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO, "{}", last.said);
    assert_eq!(
        fs::read(driven.folder.join("rock.glb")).expect("a rock"),
        A_ROCK
    );
    assert!(driven.finds(FETCHES).is_none(), "{:?}", driven.said());
    assert_eq!(driven.kind_shown_of("rock.glb"), None);
}

#[test]
fn a_fetch_from_a_host_that_never_answers_is_stopped_from_the_git_pane() {
    let silent = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!(
        "http://{}/rocks.git",
        silent.local_addr().expect("an address")
    );

    let Some(mut driven) = lacking_a_rock("git-stops", Some(&url)) else {
        return;
    };

    driven.shows_git();

    assert!(driven.finds(STOPS).is_none(), "{:?}", driven.said());

    driven.click_on(FETCHES);
    driven.click_on(STOPS);
    driven.waits_for_git();

    assert!(driven.finds(STOPS).is_none(), "{:?}", driven.said());
    assert!(driven.finds(FETCHES).is_some(), "{:?}", driven.said());
    assert!(
        driven
            .editor
            .bench
            .versions
            .look
            .as_ref()
            .is_some_and(|look| look.large.missing.len() == 1 && look.changes.is_empty())
    );
}
