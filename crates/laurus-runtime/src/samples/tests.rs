use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process,
};

use laurus_asset::Shipped;

use super::{PICTURES_OF_SAMPLES, SAMPLES, Sample, Samples};
use crate::{
    error::Error, game::Game, gathered::Gathered, project::Opened, scenario::Scenario,
    stage::Folders, voices::languages_within,
};

const LEFT_OUT: [&str; 8] = [
    "boat", "car", "lantern", "looks", "menu", "point", "struck", "touches",
];
const WAITS_FOR_A_PICTURE: [&str; 4] = ["court", "plates", "puppet", "soft"];
const WITH_MODELS_OF_THE_PERSON: [&str; 8] = [
    "bistro",
    "bistro-day",
    "bistro-fog",
    "intel-sponza",
    "sponza",
    "sponza-night",
    "valley",
    "valley-night",
];
const MOST_BYTES_OF_A_PICTURE: u64 = 64 << 10;

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-samples-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.path("sources"),
            library: self.path("library"),
            settings: self.path("settings"),
            saves: self.path("saves"),
            upscalers: self.path("upscalers"),
            packs: self.path("packs"),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn unfound(copy: &Opened, sources: &Path) -> BTreeSet<String> {
    Gathered::of(copy, sources, None)
        .expect("what the copy names")
        .missing
}

fn scenes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes")
}

fn files_in(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];

    while let Some(within) = folders.pop() {
        for entry in fs::read_dir(within).expect("a folder") {
            let path = entry.expect("an entry").path();

            if path.is_dir() {
                folders.push(path);
                continue;
            }

            let name = path
                .strip_prefix(folder)
                .expect("within the folder")
                .to_str()
                .expect("a name")
                .to_owned();

            found.insert(name, fs::read(path).expect("a file"));
        }
    }

    found
}

fn shipped() -> Samples {
    let files = files_in(&scenes()).into_iter().map(|(name, bytes)| {
        let stored: &'static [u8] = bytes.leak();

        Shipped {
            name: name.leak(),
            bytes: stored.len(),
            stored,
        }
    });

    Samples::shipped(files)
}

fn named(name: &str) -> &'static Sample {
    SAMPLES
        .iter()
        .find(|sample| sample.name == name)
        .expect("a sample")
}

fn has_its_models_here(sample: &Sample) -> bool {
    !WITH_MODELS_OF_THE_PERSON.contains(&sample.name)
}

#[test]
fn every_scene_is_a_sample_with_a_picture_or_is_left_out_by_name() {
    let alone = fs::read_dir(scenes()).expect("the scenes");
    let there: BTreeSet<String> = alone
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| Opened::is_at(path) || path.extension().is_some_and(|is| is == "toml"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    let listed: BTreeSet<String> = SAMPLES
        .iter()
        .map(|sample| sample.name)
        .chain(LEFT_OUT)
        .map(str::to_owned)
        .collect();

    assert_eq!(there, listed);
    assert_eq!(listed.len(), SAMPLES.len() + LEFT_OUT.len());

    for sample in SAMPLES {
        let picture = scenes()
            .join(PICTURES_OF_SAMPLES)
            .join(sample.name)
            .with_extension("webp");

        if WAITS_FOR_A_PICTURE.contains(&sample.name) {
            assert!(!picture.exists(), "{} is there", picture.display());

            continue;
        }

        let bytes = fs::metadata(&picture)
            .unwrap_or_else(|_| panic!("{} is not there", picture.display()))
            .len();

        assert!(bytes <= MOST_BYTES_OF_A_PICTURE, "{}", picture.display());
    }
}

#[test]
fn a_copy_of_each_sample_holds_all_it_names_and_opens_without_what_was_shipped() {
    let scratch = Scratch::new("whole");
    let folders = scratch.folders();
    let samples = shipped();
    let there = files_in(&scenes());
    let within = scratch.path("copies");

    for sample in SAMPLES.iter().filter(|sample| has_its_models_here(sample)) {
        let copy = samples
            .copied(sample, &within, &folders.sources)
            .unwrap_or_else(|error| panic!("{}: {error}", sample.name));
        let begun_in = if scenes().join(sample.name).join("project.toml").is_file() {
            format!("{}/", sample.name)
        } else {
            String::new()
        };

        for (name, bytes) in files_in(&copy.folder) {
            if name != "project.toml" && !name.starts_with("definitions/") {
                assert!(
                    there.get(&format!("{begun_in}{name}")) == Some(&bytes),
                    "{} has {name} otherwise than it was shipped",
                    sample.name
                );
            }
        }

        assert_eq!(copy.folder, within.join(sample.name));
        assert_eq!(unfound(&copy, &folders.sources), BTreeSet::new());

        let first = copy.first_scene().expect("a scene");

        Scenario::open(&first, &folders, Game::default())
            .unwrap_or_else(|error| panic!("{}: {error}", sample.name));
    }
}

#[test]
fn a_copy_holds_only_what_its_sample_needs() {
    let scratch = Scratch::new("needs");
    let samples = shipped();

    let copy = samples
        .copied(
            named("tunes"),
            &scratch.path("copies"),
            &scratch.path("none"),
        )
        .expect("a copy");
    let held: BTreeSet<String> = files_in(&copy.folder)
        .into_keys()
        .filter(|name| !name.starts_with("definitions/"))
        .collect();

    let needed = [
        "models/crate.glb",
        "models/ground.glb",
        "models/post.glb",
        "project.toml",
        "scripts/tunes.rhai",
        "sounds/tunes/calm-bass.ogg",
        "sounds/tunes/calm-bells.ogg",
        "sounds/tunes/calm-pad.ogg",
        "sounds/tunes/calm-plucks.ogg",
        "sounds/tunes/storm-drums.ogg",
        "sounds/tunes/storm-strings.ogg",
        "sounds/tunes/strike.ogg",
        "tunes.toml",
    ];

    assert_eq!(held, needed.map(str::to_owned).into());
    assert_eq!(copy.project.name, named("tunes").called);
}

#[test]
fn a_sample_whose_voice_is_there_in_two_languages_is_copied_with_both() {
    let scratch = Scratch::new("voiced");

    let copy = shipped()
        .copied(
            named("speaks"),
            &scratch.path("copies"),
            &scratch.path("none"),
        )
        .expect("a copy");
    let held = files_in(&copy.folder);

    assert!(held.contains_key("sounds/voice.ogg"));
    assert!(held.contains_key("sounds/voice.de.ogg"));
    assert_eq!(languages_within(&copy.folder), BTreeSet::from(["de"]));
}

#[test]
fn a_sample_copied_again_goes_beside_the_first_and_never_over_anything() {
    let scratch = Scratch::new("again");
    let samples = shipped();
    let within = scratch.path("copies");
    let nowhere = scratch.path("none");

    fs::create_dir_all(within.join("figure-2")).expect("a folder of the person");
    fs::write(within.join("figure-2/mine.txt"), "mine").expect("a file of the person");

    let first = samples
        .copied(named("figure"), &within, &nowhere)
        .expect("a copy");
    let scene = first.first_scene().expect("a scene");

    fs::write(&scene, "changed").expect("the scene is the person's");

    let second = samples
        .copied(named("figure"), &within, &nowhere)
        .expect("another copy");

    assert_eq!(first.folder, within.join("figure"));
    assert_eq!(second.folder, within.join("figure-3"));
    assert_eq!(fs::read_to_string(scene).ok().as_deref(), Some("changed"));
    assert_eq!(
        files_in(&within.join("figure-2"))
            .into_keys()
            .collect::<Vec<_>>(),
        ["mine.txt"]
    );
    assert_eq!(
        fs::read(second.first_scene().expect("a scene")).ok(),
        fs::read(scenes().join("figure.toml")).ok()
    );
}

#[test]
fn a_sample_whose_models_are_not_there_says_which_and_leaves_nothing_behind() {
    let scratch = Scratch::new("refused");
    let samples = shipped();
    let within = scratch.path("copies");
    let sources = scratch.path("sources");

    for sample in SAMPLES {
        let missing = samples.missing(sample, &sources).expect("what is missing");

        assert_eq!(
            missing.is_empty(),
            has_its_models_here(sample),
            "{missing:?}"
        );
    }

    let refused = samples.copied(named("sponza-night"), &within, &sources);

    let Err(Error::SampleWithoutItsFiles { missing, .. }) = refused else {
        panic!("{refused:?}");
    };

    assert_eq!(missing, ["Sponza/Sponza.gltf"]);
    assert!(!within.exists());
}

#[test]
fn a_sample_whose_models_are_among_the_sources_is_copied_without_them() {
    let scratch = Scratch::new("sources");
    let samples = shipped();
    let sources = scratch.path("sources");
    let model = sources.join("Sponza/Sponza.gltf");

    fs::create_dir_all(model.parent().expect("a folder")).expect("a folder");
    fs::write(&model, "{}").expect("a model");

    let copy = samples
        .copied(named("sponza-night"), &scratch.path("copies"), &sources)
        .expect("a copy");
    let held = files_in(&copy.folder);

    assert!(!held.contains_key("Sponza/Sponza.gltf"));
    assert!(held.contains_key("lantern.toml") && held.contains_key("scripts/menu.rhai"));
    assert_eq!(unfound(&copy, &sources), BTreeSet::new());
}
