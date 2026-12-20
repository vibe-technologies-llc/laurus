use std::collections::BTreeSet;

use xtask::{
    Error,
    lock::{Difference, Lock, difference},
};

const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn members(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn crates(names: &[&str]) -> Difference {
    Difference::Crates(members(names))
}

fn lock(packages: &str) -> String {
    format!("version = 4\n{packages}")
}

fn member(name: &str, dependencies: &[&str]) -> String {
    package(name, "0.1.0", None, dependencies)
}

fn third_party(name: &str, version: &str, dependencies: &[&str]) -> String {
    package(name, version, Some(REGISTRY), dependencies)
}

fn package(name: &str, version: &str, source: Option<&str>, dependencies: &[&str]) -> String {
    let source = source.map_or_else(String::new, |source| {
        format!("source = \"{source}\"\nchecksum = \"{name}{version}\"\n")
    });
    let dependencies = if dependencies.is_empty() {
        String::new()
    } else {
        format!(
            "dependencies = [\n{}]\n",
            dependencies
                .iter()
                .map(|word| format!(" \"{word}\",\n"))
                .collect::<String>()
        )
    };

    format!("\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n{source}{dependencies}")
}

fn workspace(leaf: &str, edge: &[&str]) -> String {
    lock(
        &[
            member("core", &["serde", "thiserror"]),
            member("render", &["core", "thiserror"]),
            member("probe", &["tiny"]),
            third_party("serde", "1.0.1", &["serde_derive"]),
            third_party("serde_derive", "1.0.1", &[]),
            third_party("thiserror", leaf, edge),
            third_party("tiny", "0.3.0", &[]),
            third_party("helper", "2.0.0", &[]),
        ]
        .concat(),
    )
}

fn between(before: &str, now: &str) -> Difference {
    difference(Some(before), now, &members(&["core", "render", "probe"]))
}

#[test]
fn a_leaf_crate_bumped_reaches_the_members_that_reach_it() {
    let before = workspace("1.0.0", &[]);
    let now = workspace("1.0.1", &[]);

    assert_eq!(between(&before, &now), crates(&["core", "render"]));
}

#[test]
fn a_changed_edge_between_third_party_packages_counts() {
    let before = workspace("1.0.0", &[]);
    let now = workspace("1.0.0", &["helper"]);

    assert_eq!(between(&before, &now), crates(&["core", "render"]));
}

#[test]
fn a_dependency_spelled_the_other_way_is_the_same_dependency() {
    let short = lock(&[member("a", &["b"]), third_party("b", "1.0.0", &[])].concat());
    let long = lock(&[member("a", &["b 1.0.0"]), third_party("b", "1.0.0", &[])].concat());
    let longest = lock(
        &[
            member("a", &[&format!("b 1.0.0 ({REGISTRY})")]),
            third_party("b", "1.0.0", &[]),
        ]
        .concat(),
    );

    assert_eq!(
        difference(Some(&short), &long, &members(&["a"])),
        crates(&[])
    );
    assert_eq!(
        difference(Some(&short), &longest, &members(&["a"])),
        crates(&[])
    );
    assert_eq!(
        difference(Some(&long), &longest, &members(&["a"])),
        crates(&[])
    );
}

#[test]
fn a_spelling_that_grew_because_a_second_version_came_is_still_the_same_dependency() {
    let before = lock(&[member("a", &["b"]), third_party("b", "1.0.0", &[])].concat());
    let now = lock(
        &[
            member("a", &["b 1.0.0"]),
            member("c", &["b 2.0.0"]),
            third_party("b", "1.0.0", &[]),
            third_party("b", "2.0.0", &[]),
        ]
        .concat(),
    );

    assert_eq!(
        difference(Some(&before), &now, &members(&["a"])),
        crates(&[])
    );
}

#[test]
fn a_lock_that_differs_in_nothing_a_member_reaches_reaches_no_crate() {
    let before = workspace("1.0.0", &[]);
    let now = format!("{before}{}", third_party("unused", "9.9.9", &["helper"]));

    assert_eq!(between(&before, &now), crates(&[]));
    assert_eq!(between(&before, &before), crates(&[]));
}

#[test]
fn two_versions_of_one_name_are_told_apart() {
    let lock_of = |one: &str, two: &str| {
        lock(
            &[
                member("old", &["syn 1.0.0"]),
                member("new", &["syn 2.0.0"]),
                third_party("syn", "1.0.0", &[]),
                third_party("syn", "2.0.0", &[]),
            ]
            .concat()
            .replace("1.0.0", one)
            .replace("2.0.0", two),
        )
    };

    let before = lock_of("1.0.0", "2.0.0");
    let now = lock_of("1.0.0", "2.0.1");

    assert_eq!(
        difference(Some(&before), &now, &members(&["old", "new"])),
        crates(&["new"])
    );
}

#[test]
fn a_member_missing_from_either_lock_is_changed() {
    let before = lock(&member("a", &[]));
    let now = lock(&[member("a", &[]), member("b", &[])].concat());

    assert_eq!(
        difference(Some(&before), &now, &members(&["a", "b"])),
        crates(&["b"])
    );
    assert_eq!(
        difference(Some(&now), &before, &members(&["a", "b"])),
        crates(&["b"])
    );
}

#[test]
fn a_changed_checksum_is_a_changed_package() {
    let before = workspace("1.0.0", &[]);
    let now = before.replace("thiserror1.0.0", "other");

    assert_ne!(before, now);
    assert_eq!(between(&before, &now), crates(&["core", "render"]));
}

#[test]
fn a_member_reaches_through_the_members_it_depends_on() {
    let before = lock(
        &[
            member("top", &["middle"]),
            member("middle", &["leaf"]),
            third_party("leaf", "1.0.0", &[]),
        ]
        .concat(),
    );
    let now = before.replace("1.0.0", "1.0.1");

    assert_eq!(
        difference(Some(&before), &now, &members(&["top", "middle"])),
        crates(&["top", "middle"])
    );
}

#[test]
fn a_cycle_between_packages_does_not_loop() {
    let text = lock(
        &[
            member("a", &["b"]),
            third_party("b", "1.0.0", &["c"]),
            third_party("c", "1.0.0", &["b"]),
        ]
        .concat(),
    );

    assert_eq!(
        difference(Some(&text), &text, &members(&["a"])),
        crates(&[])
    );
}

#[test]
fn no_lock_at_the_base_reaches_everything() {
    assert_eq!(
        difference(None, &workspace("1.0.0", &[]), &members(&["core"])),
        Difference::Everything
    );
}

#[test]
fn a_lock_that_cannot_be_read_reaches_everything() {
    let sound = workspace("1.0.0", &[]);
    let unresolved = lock(&member("a", &["missing"]));
    let ambiguous = lock(
        &[
            member("a", &["b"]),
            third_party("b", "1.0.0", &[]),
            third_party("b", "2.0.0", &[]),
        ]
        .concat(),
    );

    for broken in [
        "not = [toml",
        "",
        "version = 9\n",
        "[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n",
        &unresolved,
        &ambiguous,
    ] {
        assert_eq!(
            difference(Some(broken), &sound, &members(&["core"])),
            Difference::Everything,
            "{broken}"
        );
        assert_eq!(
            difference(Some(&sound), broken, &members(&["core"])),
            Difference::Everything,
            "{broken}"
        );
    }
}

#[test]
fn a_lock_says_why_it_was_not_read() {
    assert!(matches!(
        Lock::parsed("not = [toml"),
        Err(Error::LockNotToml { .. })
    ));
    assert!(matches!(
        Lock::parsed("version = 2\n"),
        Err(Error::LockVersion { version: Some(2) })
    ));
    assert!(matches!(
        Lock::parsed("[[package]]\nname = \"a\"\n"),
        Err(Error::LockVersion { version: None })
    ));
    assert!(matches!(
        Lock::parsed("version = 4\n[[package]]\nname = \"a\"\n"),
        Err(Error::LockShape { field: "version" })
    ));
    assert!(matches!(
        Lock::parsed(&lock(&member("a", &["missing"]))),
        Err(Error::LockDependencyUnresolved { .. })
    ));
}

#[test]
fn the_lock_of_this_workspace_is_read() {
    let text = std::fs::read_to_string(super::root().join("Cargo.lock")).expect("a lock");

    assert!(Lock::parsed(&text).is_ok());
}
