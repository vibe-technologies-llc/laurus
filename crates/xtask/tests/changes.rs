use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{self, Command},
    sync::atomic::{AtomicUsize, Ordering},
};

use xtask::{
    Error,
    changes::{Graph, Member, Reach, Scope, listed, reached, since_base},
    lock::Difference,
};

const METADATA: &str = r#"{
  "packages": [
    {
      "name": "core",
      "manifest_path": "/work/crates/core/Cargo.toml",
      "dependencies": [
        {"name": "thiserror", "path": null}
      ]
    },
    {
      "name": "render",
      "manifest_path": "/work/crates/render/Cargo.toml",
      "dependencies": [
        {"name": "core", "path": "/work/crates/core", "kind": null},
        {"name": "thiserror", "path": null, "kind": null}
      ]
    },
    {
      "name": "runtime",
      "manifest_path": "/work/crates/runtime/Cargo.toml",
      "dependencies": [
        {"name": "render", "path": "/work/crates/render", "kind": null},
        {"name": "probe", "path": "/work/crates/probe", "kind": "dev"}
      ]
    },
    {
      "name": "probe",
      "manifest_path": "/work/crates/probe/Cargo.toml",
      "dependencies": []
    },
    {
      "name": "xtask",
      "manifest_path": "/work/crates/xtask/Cargo.toml",
      "dependencies": []
    }
  ]
}"#;

static FOLDERS_MADE: AtomicUsize = AtomicUsize::new(0);

fn graph() -> Graph {
    Graph::parsed(METADATA.as_bytes(), Path::new("/work")).expect("a graph")
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

fn crates(names: &[&str]) -> Scope {
    Scope::Crates(names.iter().map(|name| (*name).to_owned()).collect())
}

fn scope_of(changed: &[&str]) -> Scope {
    scope_with_lock(changed, &Difference::Everything)
}

fn scope_with_lock(changed: &[&str], lock: &Difference) -> Scope {
    reached(&paths(changed), &graph(), lock, &[]).scope
}

fn lock_reaching(names: &[&str]) -> Difference {
    Difference::Crates(names.iter().map(|name| (*name).to_owned()).collect())
}

fn scratch_folder() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "changes-{}-{}",
        process::id(),
        FOLDERS_MADE.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn git(folder: &Path, args: &[&str]) {
    let done = Command::new("git")
        .current_dir(folder)
        .args([
            "-c",
            "user.name=scratch",
            "-c",
            "user.email=scratch@invalid",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .expect("git runs");

    assert!(
        done.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
}

fn write(folder: &Path, name: &str, text: &str) {
    let path = folder.join(name);

    fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    fs::write(path, text).expect("a file");
}

fn cloned_repository() -> PathBuf {
    cloned_repository_holding(&[])
}

fn cloned_repository_holding(files: &[(&str, &str)]) -> PathBuf {
    let folder = scratch_folder();
    let origin = folder.join("origin");
    let clone = folder.join("clone");

    fs::create_dir_all(&origin).expect("a folder");
    git(&origin, &["init"]);
    write(&origin, "kept.rs", "fn kept() {}\n");
    write(&origin, "staged.rs", "fn staged() {}\n");
    write(&origin, "edited.rs", "fn edited() {}\n");

    for (name, text) in files {
        write(&origin, name, text);
    }

    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-m", "first"]);
    git(
        &folder,
        &[
            "clone",
            origin.to_str().expect("utf-8"),
            clone.to_str().expect("utf-8"),
        ],
    );

    clone
}

#[test]
fn the_graph_is_read_from_what_cargo_metadata_says() {
    let graph = graph();
    let render = graph
        .members
        .iter()
        .find(|member| member.name == "render")
        .expect("a member");

    assert_eq!(graph.members.len(), 5);
    assert_eq!(
        render,
        &Member {
            name: "render".to_owned(),
            folder: PathBuf::from("crates/render"),
            depends_on: BTreeSet::from(["core".to_owned()]),
        }
    );
}

#[test]
fn a_dependency_from_outside_the_workspace_is_no_edge() {
    let graph = graph();
    let core = &graph.members[0];

    assert_eq!(core.depends_on, BTreeSet::new());
}

#[test]
fn metadata_that_is_not_json_or_lacks_packages_is_refused() {
    let root = Path::new("/work");

    assert!(matches!(
        Graph::parsed(b"not json", root),
        Err(Error::MetadataNotJson { .. })
    ));
    assert!(matches!(
        Graph::parsed(b"{}", root),
        Err(Error::MetadataShape { field: "packages" })
    ));
    assert!(matches!(
        Graph::parsed(
            br#"{"packages": [{"name": "a", "manifest_path": "/elsewhere/Cargo.toml", "dependencies": []}]}"#,
            root
        ),
        Err(Error::MetadataShape { .. })
    ));
}

#[test]
fn a_change_in_a_crate_reaches_it_and_every_crate_that_depends_on_it() {
    assert_eq!(
        scope_of(&["crates/core/src/lib.rs"]),
        crates(&["core", "render", "runtime", "xtask"])
    );
    assert_eq!(
        scope_of(&["crates/render/src/lib.rs"]),
        crates(&["render", "runtime", "xtask"])
    );
}

#[test]
fn a_dependency_of_a_test_alone_carries_the_change_to_what_tests_with_it() {
    assert_eq!(
        scope_of(&["crates/probe/src/lib.rs"]),
        crates(&["probe", "runtime", "xtask"])
    );
}

#[test]
fn a_crate_nothing_depends_on_reaches_only_itself() {
    assert_eq!(
        scope_of(&["crates/runtime/src/frame.rs"]),
        crates(&["runtime", "xtask"])
    );
}

#[test]
fn a_file_that_is_no_source_reaches_its_crate_and_not_xtask() {
    assert_eq!(
        scope_of(&["crates/render/shaders/sky.png"]),
        crates(&["render", "runtime"])
    );
}

#[test]
fn the_files_every_crate_sees_mean_everything() {
    for name in [
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "clippy.toml",
        ".cargo/config.toml",
        ".config/nextest.toml",
        "scenes/sponza.toml",
        "something/unforeseen.bin",
    ] {
        assert_eq!(scope_of(&[name]), Scope::Everything, "{name}");
    }
}

#[test]
fn a_manifest_of_a_crate_is_not_the_root_manifest() {
    assert_eq!(
        scope_of(&["crates/runtime/Cargo.toml"]),
        crates(&["runtime", "xtask"])
    );
}

#[test]
fn what_the_tests_of_xtask_read_reaches_xtask_alone() {
    for name in [
        "CLAUDE.md",
        "README.md",
        "rust-formatter.toml",
        ".claude/rules/build.md",
        ".claude/skills/run-laurus/SKILL.md",
        ".claude/settings.json",
        "crates/not-a-member/Cargo.toml",
    ] {
        assert_eq!(scope_of(&[name]), crates(&["xtask"]), "{name}");
    }
}

#[test]
fn what_no_crate_reads_reaches_nothing() {
    for name in [
        "docs/ROADMAP.md",
        "docs/TESTING.md",
        ".github/workflows/check.yml",
        "LICENSE",
        ".gitignore",
        "CONTRIBUTING.md",
        "CODE_OF_CONDUCT.md",
        "SECURITY.md",
    ] {
        assert_eq!(scope_of(&[name]), Scope::Nothing, "{name}");
    }

    assert_eq!(scope_of(&[]), Scope::Nothing);
}

#[test]
fn everything_outranks_a_narrower_change_beside_it() {
    assert_eq!(
        scope_of(&["crates/core/src/lib.rs", "Cargo.lock"]),
        Scope::Everything
    );
    assert_eq!(
        scope_of(&["docs/ROADMAP.md", "scenes/menu.toml"]),
        Scope::Everything
    );
}

#[test]
fn changes_in_two_crates_reach_what_each_reaches() {
    assert_eq!(
        scope_of(&["crates/probe/src/lib.rs", "crates/core/src/lib.rs"]),
        crates(&["core", "probe", "render", "runtime", "xtask"])
    );
}

#[test]
fn audit_is_wanted_only_where_a_manifest_or_the_lock_file_changed() {
    let graph = graph();

    for name in ["Cargo.toml", "Cargo.lock", "crates/render/Cargo.toml"] {
        assert!(
            reached(
                &paths(&[name]),
                &graph,
                &Difference::Crates(BTreeSet::new()),
                &[]
            )
            .audit,
            "{name}"
        );
    }

    for name in [
        "crates/render/src/lib.rs",
        "scenes/menu.toml",
        "README.md",
        "rust-toolchain.toml",
        ".cargo/config.toml",
    ] {
        assert!(
            !reached(
                &paths(&[name]),
                &graph,
                &Difference::Crates(BTreeSet::new()),
                &[]
            )
            .audit,
            "{name}"
        );
    }
}

#[test]
fn a_whole_run_reaches_everything_and_audits() {
    assert_eq!(
        Reach::whole(),
        Reach {
            scope: Scope::Everything,
            audit: true
        }
    );
}

#[test]
fn what_git_lists_between_nul_bytes_is_split_into_paths() {
    assert_eq!(
        listed(b"a.rs\0dir/b c.rs\0"),
        paths(&["a.rs", "dir/b c.rs"])
    );
    assert_eq!(listed(b""), Vec::<PathBuf>::new());
}

#[test]
fn a_change_committed_staged_unstaged_or_untracked_is_listed_against_the_upstream() {
    let clone = cloned_repository();

    write(&clone, "committed.rs", "fn committed() {}\n");
    git(&clone, &["add", "committed.rs"]);
    git(&clone, &["commit", "-m", "second"]);
    write(&clone, "staged.rs", "fn staged() { 1; }\n");
    git(&clone, &["add", "staged.rs"]);
    write(&clone, "edited.rs", "fn edited() { 1; }\n");
    write(&clone, "deeper/untracked.rs", "fn untracked() {}\n");

    let changes = since_base(&clone).expect("changes");

    assert_eq!(changes.base, "origin/main");
    assert_eq!(
        changes.files,
        paths(&[
            "committed.rs",
            "deeper/untracked.rs",
            "edited.rs",
            "staged.rs"
        ])
    );
}

#[test]
fn a_clean_clone_has_no_change() {
    let clone = cloned_repository();

    assert_eq!(
        since_base(&clone).expect("changes").files,
        Vec::<PathBuf>::new()
    );
}

#[test]
fn a_deleted_file_is_a_change() {
    let clone = cloned_repository();

    fs::remove_file(clone.join("kept.rs")).expect("a deleted file");

    assert_eq!(
        since_base(&clone).expect("changes").files,
        paths(&["kept.rs"])
    );
}

#[test]
fn what_the_upstream_gained_since_is_not_a_change() {
    let clone = cloned_repository();
    let origin = clone.parent().expect("a parent").join("origin");

    write(&origin, "upstream-only.rs", "fn up() {}\n");
    git(&origin, &["add", "."]);
    git(&origin, &["commit", "-m", "third"]);
    git(&clone, &["fetch"]);
    write(&clone, "mine.rs", "fn mine() {}\n");

    assert_eq!(
        since_base(&clone).expect("changes").files,
        paths(&["mine.rs"])
    );
}

#[test]
fn a_branch_with_nothing_to_compare_against_is_refused() {
    let folder = scratch_folder();

    git(&folder, &["init"]);
    write(&folder, "a.rs", "fn a() {}\n");
    git(&folder, &["add", "."]);
    git(&folder, &["commit", "-m", "first"]);

    assert!(matches!(since_base(&folder), Err(Error::NoBase)));
}

#[test]
fn a_lock_that_changed_for_some_crates_reaches_them_and_what_depends_on_them() {
    assert_eq!(
        scope_with_lock(&["Cargo.lock"], &lock_reaching(&["render"])),
        crates(&["render", "runtime"])
    );
    assert_eq!(
        scope_with_lock(&["Cargo.lock"], &lock_reaching(&["probe"])),
        crates(&["probe", "runtime"])
    );
    assert_eq!(
        scope_with_lock(&["Cargo.lock"], &lock_reaching(&["xtask"])),
        crates(&["xtask"])
    );
}

#[test]
fn a_lock_that_changed_for_no_crate_reaches_no_crate_and_still_audits() {
    let reach = reached(&paths(&["Cargo.lock"]), &graph(), &lock_reaching(&[]), &[]);

    assert_eq!(reach.scope, Scope::Nothing);
    assert!(reach.audit);
}

#[test]
fn a_lock_that_cannot_be_compared_reaches_everything() {
    let reach = reached(
        &paths(&["Cargo.lock"]),
        &graph(),
        &Difference::Everything,
        &[],
    );

    assert_eq!(reach.scope, Scope::Everything);
    assert!(reach.audit);
}

#[test]
fn the_root_manifest_beside_a_narrow_lock_reaches_everything() {
    assert_eq!(
        scope_with_lock(&["Cargo.toml", "Cargo.lock"], &lock_reaching(&["probe"])),
        Scope::Everything
    );
}

#[test]
fn a_lock_beside_a_source_reaches_both_what_the_lock_and_the_source_reach() {
    assert_eq!(
        scope_with_lock(
            &["Cargo.lock", "crates/core/src/lib.rs"],
            &lock_reaching(&["probe"])
        ),
        crates(&["core", "probe", "render", "runtime", "xtask"])
    );
}

#[test]
fn a_lock_inside_a_crate_is_no_lock_of_the_workspace() {
    assert_eq!(
        scope_with_lock(&["crates/probe/Cargo.lock"], &lock_reaching(&["core"])),
        crates(&["probe", "runtime"])
    );
}

#[test]
fn the_lock_before_is_read_from_the_merge_base_only_when_the_lock_changed() {
    let clone = cloned_repository_holding(&[("Cargo.lock", "version = 4\n")]);

    write(&clone, "Cargo.lock", "version = 4\n# edited\n");

    let changes = since_base(&clone).expect("changes");

    assert_eq!(changes.files, paths(&["Cargo.lock"]));
    assert_eq!(changes.lock_before.as_deref(), Some("version = 4"));

    write(&clone, "other.rs", "fn other() {}\n");
    git(&clone, &["checkout", "Cargo.lock"]);

    assert_eq!(since_base(&clone).expect("changes").lock_before, None);
}

#[test]
fn a_lock_new_to_the_branch_has_no_lock_before() {
    let clone = cloned_repository();

    write(&clone, "Cargo.lock", "version = 4\n");

    let changes = since_base(&clone).expect("changes");

    assert_eq!(changes.files, paths(&["Cargo.lock"]));
    assert_eq!(changes.lock_before, None);
    assert_eq!(
        changes.lock_difference(&clone, &graph()),
        Difference::Everything
    );
}

#[test]
fn a_lock_that_is_gone_from_the_tree_reaches_everything() {
    let clone = cloned_repository_holding(&[("Cargo.lock", "version = 4\n")]);

    fs::remove_file(clone.join("Cargo.lock")).expect("a deleted file");

    let changes = since_base(&clone).expect("changes");

    assert_eq!(
        changes.lock_difference(&clone, &graph()),
        Difference::Everything
    );
}

#[test]
fn a_change_that_is_no_lock_has_no_lock_difference() {
    let clone = cloned_repository_holding(&[("Cargo.lock", "version = 4\n")]);

    write(&clone, "other.rs", "fn other() {}\n");

    assert_eq!(
        since_base(&clone)
            .expect("changes")
            .lock_difference(&clone, &graph()),
        lock_reaching(&[])
    );
}
