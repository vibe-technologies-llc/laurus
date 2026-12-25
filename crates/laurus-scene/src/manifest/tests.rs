use super::{Credit, Item, Licence, Manifest, Sort, is_a_name_within};
use crate::error::Error;

const FOREST: &str = r#"laurus = "pack"
version = 1

name = "Forest floor"
release = "1.2.0"
picture = "picture.png"
from = "https://example.org/forest"
by = "A maker of trees"
licence = "CC0-1.0"
kept = "as it was"

[files."models/tree.glb"]
is = "model"
licence = "CC-BY-4.0"
text = "licences/CC-BY-4.0.txt"
by = "Someone else"

[files."sounds/wind.ogg"]
from = "https://example.org/wind"
mood = "calm"

[files."licences/CC-BY-4.0.txt"]
"#;

#[test]
fn a_manifest_is_read_as_it_was_written_with_what_is_not_known_of_it() {
    let manifest = Manifest::read(FOREST).expect("a manifest");

    let tree = &manifest.files["models/tree.glb"];
    let wind = &manifest.files["sounds/wind.ogg"];

    assert_eq!(manifest.name, "Forest floor");
    assert_eq!(manifest.release.as_deref(), Some("1.2.0"));
    assert_eq!(manifest.picture.as_deref(), Some("picture.png"));
    assert_eq!(tree.is, Sort::Model);
    assert_eq!(wind.is, Sort::Sound);
    assert_eq!(manifest.files["licences/CC-BY-4.0.txt"].is, Sort::Other);
    assert_eq!(
        tree.credit.licence.as_ref().map(Licence::as_str),
        Some("CC-BY-4.0")
    );
    assert_eq!(
        Manifest::read(&manifest.written()).expect("a manifest"),
        manifest
    );
    assert!(manifest.written().contains("kept = \"as it was\""));
    assert!(manifest.written().contains("mood = \"calm\""));
    assert_eq!(manifest.how_many(Sort::Model), 1);
    assert_eq!(
        manifest.licence_texts().collect::<Vec<_>>(),
        ["licences/CC-BY-4.0.txt"]
    );
}

#[test]
fn what_a_file_leaves_unsaid_of_where_it_came_from_is_the_packs() {
    let manifest = Manifest::read(FOREST).expect("a manifest");

    let of_the_tree = manifest.credit_of("models/tree.glb");
    let of_the_wind = manifest.credit_of("sounds/wind.ogg");
    let of_what_is_unlisted = manifest.credit_of("scripts/sway.rhai");

    assert_eq!(
        of_the_tree,
        Credit {
            from: Some("https://example.org/forest".to_owned()),
            by: Some("Someone else".to_owned()),
            licence: Licence::read("CC-BY-4.0"),
            text: Some("licences/CC-BY-4.0.txt".to_owned()),
        }
    );
    assert_eq!(
        of_the_wind.from.as_deref(),
        Some("https://example.org/wind")
    );
    assert_eq!(of_the_wind.licence, Licence::read("CC0-1.0"));
    assert_eq!(of_what_is_unlisted, manifest.credit);
}

#[test]
fn a_manifest_that_says_what_it_cannot_or_leads_out_of_its_pack_is_refused() {
    let read = |text: &str| Manifest::read(&format!("laurus = \"pack\"\nversion = 1\n{text}"));

    assert!(matches!(
        Manifest::read("laurus = \"project\"\nversion = 1"),
        Err(Error::NotOfItsKind { kind: "pack" })
    ));
    assert!(matches!(
        Manifest::read("laurus = \"pack\"\nversion = 2"),
        Err(Error::FromTheFuture { .. })
    ));

    for (wrong, of) in [
        ("name = 4", "name"),
        ("release = 1", "release"),
        ("licence = \"MIT OR\"", "licence"),
        ("licence = \"(MIT\"", "licence"),
        ("licence = \"MIT GPL-2.0\"", "licence"),
        ("licence = \"AND\"", "licence"),
        ("licence = \"MIT;\"", "licence"),
        ("files = 3", "files"),
        ("files.\"a.glb\" = 3", "files"),
        ("files.\"a.glb\".is = \"tree\"", "is"),
    ] {
        assert!(
            matches!(read(wrong), Err(Error::SaysWrong { key, .. }) if key == of),
            "{wrong}"
        );
    }

    for (wrong, path) in [
        ("picture = \"../picture.png\"", "../picture.png"),
        ("text = \"/etc/passwd\"", "/etc/passwd"),
        ("files.\"../a.glb\" = {}", "../a.glb"),
        ("files.\"a//b.glb\" = {}", "a//b.glb"),
        ("files.\"./a.glb\" = {}", "./a.glb"),
        ("files.\"a.glb\".text = \"x/../../y\"", "x/../../y"),
    ] {
        assert!(
            matches!(read(wrong), Err(Error::LeadsOut { path: said }) if said == path),
            "{wrong}"
        );
    }

    assert!(Licence::read(&"A".repeat(257)).is_none());
}

#[test]
fn a_licence_is_an_spdx_expression() {
    for (text, is) in [
        ("CC0-1.0", true),
        ("MIT OR Apache-2.0", true),
        ("(MIT OR Apache-2.0) AND CC-BY-4.0", true),
        ("GPL-2.0-or-later WITH Classpath-exception-2.0", true),
        ("LicenseRef-mine", true),
        ("DocumentRef-x:LicenseRef-y", true),
        ("GPL-2.0+", true),
        ("", false),
        ("()", false),
        ("MIT AND", false),
        ("OR MIT", false),
        ("MIT)", false),
        ("Free for all", false),
    ] {
        assert_eq!(Licence::read(text).is_some(), is, "{text}");
    }
}

#[test]
fn a_file_is_known_by_its_extension_unless_the_manifest_says_otherwise() {
    for (file, is) in [
        ("models/tree.GLB", Sort::Model),
        ("tree.gltf", Sort::Model),
        ("scans/rock.OBJ", Sort::Model),
        ("people/walk.fbx", Sort::Model),
        ("wind.opus", Sort::Sound),
        ("lantern.toml", Sort::Prefab),
        ("sway.rhai", Sort::Script),
        ("bark.ktx2", Sort::Picture),
        ("hero.aseprite", Sort::Picture),
        ("words.otf", Sort::Font),
        ("LICENCE", Sort::Other),
        ("rock.mtl", Sort::Other),
    ] {
        assert_eq!(Item::of(file).is, is, "{file}");
    }

    let said =
        Manifest::read("laurus = \"pack\"\nversion = 1\n[files.\"bark.glb\"]\nis = \"material\"\n")
            .expect("a manifest");

    assert_eq!(said.files["bark.glb"].is, Sort::Material);

    for (file, is) in [
        ("a/b.glb", true),
        ("a", true),
        ("", false),
        ("/a", false),
        ("a/", false),
        ("a/../b", false),
    ] {
        assert_eq!(is_a_name_within(file), is, "{file}");
    }
}

#[test]
fn a_mod_says_its_game_the_releases_it_suits_and_whom_it_stands_with() {
    let text = "laurus = \"pack\"\nversion = 1\nname = \"More lamps\"\n\n[mod]\ngame = \"Night walk\"\nfrom_release = \"1.2\"\nto_release = \"2\"\nneeds = [\"Lamp kit\"]\ncannot_be_with = [\"No lamps\"]\nkeeps = 3\n";

    let manifest = Manifest::read(text).expect("a manifest");
    let modifies = manifest.modifies.as_ref().expect("a mod");

    assert_eq!(modifies.game, "Night walk");
    assert_eq!(modifies.needs, ["Lamp kit"]);
    assert_eq!(modifies.cannot_be_with, ["No lamps"]);
    assert!(manifest.written().contains("keeps = 3"));
    assert_eq!(
        Manifest::read(&manifest.written()).expect("a manifest"),
        manifest
    );
}

#[test]
fn a_mod_that_says_something_wrong_is_refused() {
    let read = |name: &str, said: &str| {
        Manifest::read(&format!(
            "laurus = \"pack\"\nversion = 1\nname = \"{name}\"\n{said}"
        ))
    };

    for (name, wrong, of) in [
        ("Lamps", "mod = 3", "mod"),
        ("Lamps", "[mod]", "game"),
        ("Lamps", "[mod]\ngame = \"\"", "game"),
        (
            "Lamps",
            "[mod]\ngame = \"Walk\"\nfrom_release = \"new\"",
            "from_release",
        ),
        (
            "Lamps",
            "[mod]\ngame = \"Walk\"\nto_release = 2",
            "to_release",
        ),
        (
            "Lamps",
            "[mod]\ngame = \"Walk\"\nfrom_release = \"3\"\nto_release = \"2\"",
            "to_release",
        ),
        ("Lamps", "[mod]\ngame = \"Walk\"\nneeds = \"Kit\"", "needs"),
        (
            "Lamps",
            "[mod]\ngame = \"Walk\"\ncannot_be_with = [1]",
            "cannot_be_with",
        ),
        ("", "[mod]\ngame = \"Walk\"", "name"),
    ] {
        assert!(
            matches!(read(name, wrong), Err(Error::SaysWrong { key, .. }) if key == of),
            "{wrong}"
        );
    }

    assert!(read("", "").is_ok());
}
