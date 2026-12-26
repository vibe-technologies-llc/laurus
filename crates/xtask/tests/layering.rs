use xtask::{
    layering::{Allowed, Stray, shipped_though_for_tests, strays},
    manifests::Workspace,
};

use crate::{CORE_MANIFEST, ROOT_MANIFEST, VK_MANIFEST, sound, workspace};

const ALLOWED: Allowed<'static> = &[
    (
        "laurus",
        &[
            "laurus-core",
            "laurus-asset",
            "laurus-scene",
            "laurus-runtime",
            "laurus-fuzz",
        ],
    ),
    (
        "laurus-editor",
        &[
            "laurus-core",
            "laurus-color",
            "laurus-platform",
            "laurus-input",
            "laurus-asset",
            "laurus-scene",
            "laurus-script",
            "laurus-render",
            "laurus-runtime",
            "laurus-git",
            "laurus-fetch",
            "laurus-fuzz",
        ],
    ),
    (
        "laurus-runtime",
        &[
            "laurus-core",
            "laurus-color",
            "laurus-platform",
            "laurus-wayland",
            "laurus-vk",
            "laurus-evdev",
            "laurus-input",
            "laurus-interface",
            "laurus-navigation",
            "laurus-net",
            "laurus-audio",
            "laurus-pipewire",
            "laurus-atspi",
            "laurus-video",
            "laurus-script",
            "laurus-asset",
            "laurus-scene",
            "laurus-physics",
            "laurus-render",
            "laurus-shader",
            "laurus-fuzz",
        ],
    ),
    ("laurus-net", &["laurus-fuzz"]),
    ("laurus-navigation", &[]),
    ("laurus-physics", &["laurus-core", "laurus-scene"]),
    (
        "laurus-interface",
        &["laurus-core", "laurus-asset", "laurus-scene", "laurus-fuzz"],
    ),
    (
        "laurus-scene",
        &["laurus-core", "laurus-asset", "laurus-fuzz"],
    ),
    (
        "laurus-asset",
        &["laurus-core", "laurus-color", "laurus-fuzz"],
    ),
    (
        "laurus-render",
        &[
            "laurus-core",
            "laurus-color",
            "laurus-platform",
            "laurus-vk",
            "laurus-shader",
            "laurus-fuzz",
        ],
    ),
    (
        "laurus-vk",
        &[
            "laurus-core",
            "laurus-platform",
            "laurus-pe",
            "laurus-shader",
            "laurus-fuzz",
        ],
    ),
    ("laurus-pe", &["laurus-fuzz"]),
    ("laurus-shader", &["laurus-core", "laurus-fuzz"]),
    ("laurus-color", &["laurus-core"]),
    ("laurus-platform", &["laurus-core", "laurus-color"]),
    (
        "laurus-wayland",
        &[
            "laurus-core",
            "laurus-color",
            "laurus-platform",
            "laurus-fuzz",
        ],
    ),
    (
        "laurus-evdev",
        &["laurus-core", "laurus-platform", "laurus-fuzz"],
    ),
    (
        "laurus-input",
        &["laurus-core", "laurus-platform", "laurus-fuzz"],
    ),
    ("laurus-audio", &["laurus-core", "laurus-fuzz"]),
    (
        "laurus-pipewire",
        &["laurus-core", "laurus-audio", "laurus-fuzz"],
    ),
    (
        "laurus-atspi",
        &["laurus-core", "laurus-platform", "laurus-fuzz"],
    ),
    (
        "laurus-video",
        &["laurus-color", "laurus-core", "laurus-fuzz"],
    ),
    (
        "laurus-script",
        &["laurus-core", "laurus-scene", "laurus-fuzz"],
    ),
    ("laurus-git", &["laurus-fuzz"]),
    ("laurus-fetch", &["laurus-fuzz"]),
    ("laurus-core", &[]),
    ("laurus-fuzz", &[]),
    ("xtask", &[]),
];
const FOR_TESTS: [&str; 1] = ["laurus-fuzz"];
const SMALL: Allowed<'static> = &[("laurus-core", &[]), ("laurus-vk", &["laurus-core"])];

#[test]
fn no_crate_reaches_one_the_graph_keeps_from_it() {
    let workspace = Workspace::read(&crate::root()).expect("the workspace's manifests");

    let found: Vec<String> = strays(&workspace, ALLOWED)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(
        found.is_empty(),
        "the crate graph is broken:\n{}",
        found.join("\n")
    );
}

#[test]
fn nothing_that_ships_carries_what_is_for_tests() {
    let workspace = Workspace::read(&crate::root()).expect("the workspace's manifests");

    assert_eq!(shipped_though_for_tests(&workspace, &FOR_TESTS), []);
}

#[test]
fn a_crate_for_tests_is_refused_in_any_table_of_what_ships() {
    let tables = [
        ("dependencies", true),
        ("build-dependencies", true),
        ("target.'cfg(unix)'.dependencies", true),
        ("dev-dependencies", false),
    ];

    for (table, is_refused) in tables {
        let core = format!("{CORE_MANIFEST}\n[{table}]\nlaurus-vk.workspace = true\n")
            .replace("[dependencies]\nthiserror.workspace = true\n\n", "");
        let found = shipped_though_for_tests(
            &workspace(ROOT_MANIFEST, &core, VK_MANIFEST),
            &["laurus-vk"],
        );

        let refused = Stray::Shipped {
            from: "laurus-core".to_owned(),
            to: "laurus-vk".to_owned(),
        };

        assert_eq!(found.contains(&refused), is_refused, "{table}");
    }
}

#[test]
fn the_graph_reaches_only_crates_it_places() {
    let placed: Vec<&str> = ALLOWED.iter().map(|(placed, _)| *placed).collect();

    for (from, reachable) in ALLOWED {
        for to in *reachable {
            assert!(
                placed.contains(to),
                "{from} may reach {to}, which the graph does not place"
            );
            assert_ne!(from, to);
        }
    }
}

#[test]
fn the_renderer_is_blind_to_the_scene_and_the_runtime() {
    let (_, reachable) = ALLOWED
        .iter()
        .find(|(placed, _)| *placed == "laurus-render")
        .expect("the renderer is placed");

    for kept_away in [
        "laurus-scene",
        "laurus-runtime",
        "laurus-asset",
        "laurus-editor",
    ] {
        assert!(!reachable.contains(&kept_away), "{kept_away}");
    }
}

#[test]
fn an_allowed_edge_and_a_crate_from_outside_both_pass() {
    assert_eq!(strays(&sound(), SMALL), []);
}

#[test]
fn an_edge_outside_the_graph_is_refused_whatever_table_declares_it() {
    let tables = [
        "dependencies",
        "dev-dependencies",
        "build-dependencies",
        "target.'cfg(unix)'.dependencies",
    ];

    for table in tables {
        let core = format!("{CORE_MANIFEST}\n[{table}]\nlaurus-vk.workspace = true\n")
            .replace("[dependencies]\nthiserror.workspace = true\n\n", "");

        assert_eq!(
            strays(&workspace(ROOT_MANIFEST, &core, VK_MANIFEST), SMALL),
            [Stray::Edge {
                from: "laurus-core".to_owned(),
                to: "laurus-vk".to_owned(),
            }],
            "{table}"
        );
    }
}

#[test]
fn a_member_the_graph_does_not_place_is_refused() {
    let without_vk: Allowed<'static> = &[("laurus-core", &[])];

    assert_eq!(
        strays(&sound(), without_vk),
        [Stray::Unplanned {
            member: "laurus-vk".to_owned(),
        }]
    );
}

#[test]
fn a_crate_the_graph_places_that_is_not_built_is_refused() {
    let with_one_more: Allowed<'static> = &[
        ("laurus-core", &[]),
        ("laurus-vk", &["laurus-core"]),
        ("laurus-win32", &[]),
    ];

    assert_eq!(
        strays(&sound(), with_one_more),
        [Stray::Unbuilt {
            planned: "laurus-win32".to_owned(),
        }]
    );
}
