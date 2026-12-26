use std::path::{Path, PathBuf};

use xtask::manifests::{Fault, Workspace, faults};

use crate::{CORE_MANIFEST, ROOT_MANIFEST, VK_MANIFEST, sound, workspace};

pub const UNSAFE_EXCEPTIONS: [&str; 2] = ["laurus-pe", "laurus-vk"];

fn core_path() -> PathBuf {
    PathBuf::from("crates/laurus-core/Cargo.toml")
}

fn vk_path() -> PathBuf {
    PathBuf::from("crates/laurus-vk/Cargo.toml")
}

fn found_in(root: &str, core: &str, vk: &str) -> Vec<Fault> {
    faults(&workspace(root, core, vk), &UNSAFE_EXCEPTIONS)
}

#[test]
fn every_manifest_of_the_workspace_keeps_the_rules() {
    let workspace = Workspace::read(&crate::root()).expect("the workspace's manifests");

    let found: Vec<String> = faults(&workspace, &UNSAFE_EXCEPTIONS)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(
        found.is_empty(),
        "manifests breaking the rules:\n{}",
        found.join("\n")
    );
}

#[test]
fn every_unsafe_exception_is_a_member() {
    let workspace = Workspace::read(&crate::root()).expect("the workspace's manifests");
    let names = workspace.member_names();

    for exception in UNSAFE_EXCEPTIONS {
        assert!(names.contains(exception), "{exception}");
    }
}

#[test]
fn a_sound_workspace_has_no_fault() {
    assert_eq!(faults(&sound(), &UNSAFE_EXCEPTIONS), []);
}

#[test]
fn a_version_short_of_three_parts_is_refused() {
    for loose in ["2", "2.0", "^2.0", "*", "2.0.x"] {
        let root = ROOT_MANIFEST.replace("\"2.0.21\"", &format!("\"{loose}\""));

        assert_eq!(
            found_in(&root, CORE_MANIFEST, VK_MANIFEST),
            [Fault::LooseVersion {
                manifest: PathBuf::from("Cargo.toml"),
                dependency: "thiserror".to_owned(),
                version: loose.to_owned(),
            }],
            "{loose}"
        );
    }
}

#[test]
fn a_whole_version_may_carry_a_pre_release_a_build_or_an_exact_mark() {
    for whole in ["2.0.21", "=2.0.21", "0.31.0-beta.5", "1.2.3+spec-1.1.0"] {
        let root = ROOT_MANIFEST.replace("\"2.0.21\"", &format!("\"{whole}\""));

        assert_eq!(found_in(&root, CORE_MANIFEST, VK_MANIFEST), [], "{whole}");
    }
}

#[test]
fn a_bare_version_string_is_held_to_the_same_rule() {
    let root = ROOT_MANIFEST.replace(
        "thiserror = { version = \"2.0.21\", default-features = false }",
        "thiserror = \"2\"",
    );

    assert!(matches!(
        found_in(&root, CORE_MANIFEST, VK_MANIFEST).as_slice(),
        [Fault::LooseVersion { version, .. }] if version == "2"
    ));
}

#[test]
fn a_dependency_pinned_to_nothing_is_refused_and_a_git_revision_is_a_pin() {
    let floating = ROOT_MANIFEST.replace(
        "thiserror = { version = \"2.0.21\", default-features = false }",
        "thiserror = { git = \"https://example.org/thiserror\" }",
    );
    let pinned = ROOT_MANIFEST.replace(
        "thiserror = { version = \"2.0.21\", default-features = false }",
        "thiserror = { git = \"https://example.org/thiserror\", rev = \"0123abc\" }",
    );

    assert_eq!(
        found_in(&floating, CORE_MANIFEST, VK_MANIFEST),
        [Fault::Unpinned {
            manifest: PathBuf::from("Cargo.toml"),
            dependency: "thiserror".to_owned(),
        }]
    );
    assert_eq!(found_in(&pinned, CORE_MANIFEST, VK_MANIFEST), []);
}

#[test]
fn a_member_pinning_a_dependency_itself_is_refused_in_every_table() {
    let tables = [
        "[dependencies]\nthiserror.workspace = true\nrayon = \"1.12.0\"\n",
        "[dependencies]\nthiserror.workspace = true\n\n[dev-dependencies]\nrayon = \"1.12.0\"\n",
        "[dependencies]\nthiserror.workspace = true\n\n[build-dependencies]\nrayon = { version = \"1.12.0\" }\n",
        "[dependencies]\nthiserror.workspace = true\n\n[target.'cfg(unix)'.dependencies]\nrayon = \"1.12.0\"\n",
    ];

    for table in tables {
        let core = CORE_MANIFEST.replace("[dependencies]\nthiserror.workspace = true\n", table);

        assert_eq!(
            found_in(ROOT_MANIFEST, &core, VK_MANIFEST),
            [Fault::PinnedByAMember {
                manifest: core_path(),
                dependency: "rayon".to_owned(),
            }],
            "{table}"
        );
    }
}

#[test]
fn a_shared_dependency_nothing_asks_for_is_refused() {
    let core = CORE_MANIFEST.replace("[dependencies]\nthiserror.workspace = true\n\n", "");

    assert_eq!(
        found_in(ROOT_MANIFEST, &core, VK_MANIFEST),
        [Fault::SharedByNoMember {
            dependency: "thiserror".to_owned(),
        }]
    );
}

#[test]
fn the_members_listed_are_the_folders_of_crates_and_no_others() {
    let elsewhere = ROOT_MANIFEST.replace("\"crates/laurus-vk\"", "\"tools/laurus-vk\"");
    let unlisted = ROOT_MANIFEST.replace(", \"crates/laurus-vk\"", "");

    assert_eq!(
        found_in(&elsewhere, CORE_MANIFEST, VK_MANIFEST),
        [
            Fault::MemberWithoutAFolder {
                member: "tools/laurus-vk".to_owned(),
            },
            Fault::FolderNotAMember {
                folder: "laurus-vk".to_owned(),
            },
        ]
    );
    assert_eq!(
        found_in(&unlisted, CORE_MANIFEST, VK_MANIFEST),
        [Fault::FolderNotAMember {
            folder: "laurus-vk".to_owned(),
        }]
    );
}

#[test]
fn a_member_stating_its_own_version_edition_or_licence_is_refused() {
    let stated = [
        ("version", "version.workspace = true", "version = \"0.2.0\""),
        ("edition", "edition.workspace = true", "edition = \"2021\""),
        ("license", "license.workspace = true", "license = \"MIT\""),
    ];

    for (field, inherited, own) in stated {
        assert_eq!(
            found_in(
                ROOT_MANIFEST,
                &CORE_MANIFEST.replace(inherited, own),
                VK_MANIFEST
            ),
            [Fault::NotInherited {
                manifest: core_path(),
                field,
            }]
        );
    }
}

#[test]
fn a_member_outside_the_workspace_lints_is_refused_unless_it_is_an_exception() {
    let bare = CORE_MANIFEST.replace("[lints]\nworkspace = true\n", "");
    let own = CORE_MANIFEST.replace(
        "[lints]\nworkspace = true\n",
        "[lints.rust]\nunsafe_code = \"allow\"\n\n[lints.clippy]\nresult_large_err = \"deny\"\ndisallowed_types = \"deny\"\n",
    );

    for core_manifest in [bare, own] {
        assert_eq!(
            found_in(ROOT_MANIFEST, &core_manifest, VK_MANIFEST),
            [Fault::LintsNotInherited {
                manifest: core_path()
            }]
        );
    }
}

#[test]
fn an_exception_keeps_every_clippy_lint_the_workspace_sets() {
    let dropped = VK_MANIFEST.replace("disallowed_types = \"deny\"\n", "");
    let softened =
        VK_MANIFEST.replace("result_large_err = \"deny\"", "result_large_err = \"warn\"");

    assert_eq!(
        found_in(ROOT_MANIFEST, CORE_MANIFEST, &dropped),
        [Fault::LintDropped {
            manifest: vk_path(),
            lint: "disallowed_types".to_owned(),
        }]
    );
    assert_eq!(
        found_in(ROOT_MANIFEST, CORE_MANIFEST, &softened),
        [Fault::LintDropped {
            manifest: vk_path(),
            lint: "result_large_err".to_owned(),
        }]
    );
}

#[test]
fn a_minimum_toolchain_is_refused_wherever_it_is_set() {
    let member = CORE_MANIFEST.replace(
        "license.workspace = true\n",
        "license.workspace = true\nrust-version = \"1.85\"\n",
    );
    let shared = ROOT_MANIFEST.replace(
        "edition = \"2024\"\n",
        "edition = \"2024\"\nrust-version = \"1.85\"\n",
    );

    assert_eq!(
        found_in(ROOT_MANIFEST, &member, VK_MANIFEST),
        [Fault::MinimumToolchain {
            manifest: core_path()
        }]
    );
    assert_eq!(
        found_in(&shared, CORE_MANIFEST, VK_MANIFEST),
        [Fault::MinimumToolchain {
            manifest: PathBuf::from("Cargo.toml"),
        }]
    );
}

#[test]
fn a_library_that_would_run_doctests_is_refused() {
    let silent = CORE_MANIFEST.replace("[lib]\ndoctest = false\n\n", "");
    let asked = CORE_MANIFEST.replace("doctest = false", "doctest = true");

    for core_manifest in [silent, asked] {
        assert_eq!(
            found_in(ROOT_MANIFEST, &core_manifest, VK_MANIFEST),
            [Fault::Doctests {
                manifest: core_path()
            }]
        );
    }
}

#[test]
fn a_program_handed_on_that_keeps_paths_of_who_built_it_is_refused() {
    let untrimmed = ROOT_MANIFEST.replace("trim-paths = \"all\"\n", "");
    let partly = ROOT_MANIFEST.replace("trim-paths = \"all\"", "trim-paths = \"macro\"");
    let undone = format!("{ROOT_MANIFEST}\n[profile.quick]\ntrim-paths = false\n");

    for (root, profile) in [
        (untrimmed, "release"),
        (partly, "release"),
        (undone, "quick"),
    ] {
        assert_eq!(
            found_in(&root, CORE_MANIFEST, VK_MANIFEST),
            [Fault::PathsKept {
                profile: profile.to_owned()
            }]
        );
    }
}

#[test]
fn a_profile_that_turns_incremental_builds_off_is_refused() {
    let with = |incremental: bool| {
        format!("{ROOT_MANIFEST}\n[profile.quick]\nincremental = {incremental}\n")
    };

    assert_eq!(found_in(&with(true), CORE_MANIFEST, VK_MANIFEST), []);
    assert_eq!(
        found_in(&with(false), CORE_MANIFEST, VK_MANIFEST),
        [Fault::IncrementalOff {
            profile: "quick".to_owned(),
        }]
    );
}

#[test]
fn a_manifest_that_is_not_toml_is_an_error_naming_it() {
    let refused =
        xtask::manifests::Manifest::parsed("crates/broken/Cargo.toml", "[package\n", true);

    assert!(matches!(
        refused,
        Err(xtask::Error::Manifest { path, .. }) if path == Path::new("crates/broken/Cargo.toml")
    ));
}
