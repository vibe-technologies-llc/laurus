use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    slice,
};

use laurus_asset::{Library, Made, Pack, Packing, Plain, files, imported};
use laurus_runtime::{
    ADDED, Error, LICENCES, MANIFEST, Opened, exported, manifest_of, pack_made, packed_beside,
    packs_in,
};
use laurus_scene::{Licence, Sort};

use crate::staging::{Scratch, exported_past_what_is_broken};

const SAID_OF_THE_PACK: &str = r#"laurus = "pack"
version = 1

name = "Forgotten"
release = "1.0.0"
licence = "CC-BY-4.0"
by = "A maker of trees"
text = "LICENCE.txt"

[files."sounds/wind.ogg"]
from = "https://example.org/wind"
licence = "CC0-1.0"

[files."sounds/gone.ogg"]
licence = "CC0-1.0"
"#;
const SAID_OF_A_CHAIR: &str = r#"laurus = "pack"
version = 1

name = "Arm Chair"
from = "https://example.org/chair"
by = "A joiner"
licence = "CC0-1.0"
text = "TERMS.txt"

[files."chair.glb"]
is = "model"
"#;
const THE_TERMS: &str = "Take it, it is yours.";
const THE_LICENCE: &str = "Attribution 4.0 International, as its text says.";
const WIND: &[u8] = b"a sound of the wind";
const PROJECT: &str =
    "laurus = \"project\"\nversion = 1\nname = \"Walk\"\nopens = \"first.toml\"\n";
const NAMES_THE_WIND: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.wind]\nsound.file = \"packs/forest-floor/sounds/wind.ogg\"\n";

fn a_folder_to_pack(scratch: &Scratch) -> PathBuf {
    let folder = scratch.path("forest");

    fs::create_dir_all(folder.join("models")).expect("a folder");
    fs::create_dir_all(folder.join("sounds")).expect("a folder");
    fs::create_dir_all(folder.join("scripts")).expect("a folder");
    fs::write(folder.join("models/box.glb"), Plain::Box.as_glb()).expect("a model");
    fs::write(folder.join("sounds/wind.ogg"), WIND).expect("a sound");
    fs::write(folder.join("scripts/sway.rhai"), "fn sways() { 1 }").expect("a script");
    fs::write(folder.join("LICENCE.txt"), THE_LICENCE).expect("a licence");
    fs::write(folder.join(MANIFEST), SAID_OF_THE_PACK).expect("a manifest");

    folder
}

fn a_project(scratch: &Scratch) -> PathBuf {
    let project = scratch.path("project");

    fs::create_dir_all(&project).expect("a project folder");
    fs::write(project.join("project.toml"), PROJECT).expect("a project");
    fs::write(project.join("first.toml"), NAMES_THE_WIND).expect("a scene");
    fs::write(scratch.path("program"), "a program").expect("a program");

    project
}

#[test]
fn a_pack_made_from_a_folder_reads_back_as_the_folder_with_what_is_said_of_each_file() {
    let scratch = Scratch::with_a_scene();
    let folder = a_folder_to_pack(&scratch);
    let folders = scratch.folders();

    let made = pack_made(&folder, Some("Forest floor"), None, &folders).expect("a pack");
    let pack = &made.path;
    let names: Vec<String> = Pack::opened(pack)
        .expect("a pack")
        .names()
        .map(str::to_owned)
        .collect();
    let model = imported(
        &pack.join("models/box.glb"),
        &Library::in_folder(pack.join("cooked")),
    )
    .expect("the model, cooked");

    assert_eq!(made.path, folders.packs.join("forest-floor.laurus"));
    assert_eq!(packs_in(&folders.packs), slice::from_ref(&made.path));
    assert_eq!(
        files::read(&pack.join("sounds/wind.ogg")).ok().as_deref(),
        Some(WIND)
    );
    assert_eq!(
        files::read_to_string(&pack.join("LICENCE.txt"))
            .ok()
            .as_deref(),
        Some(THE_LICENCE)
    );
    assert_eq!(model.made, Made::Before);
    assert!(
        names
            .iter()
            .any(|name| name.starts_with("cooked/textures/")),
        "{names:?}"
    );
    assert_eq!(manifest_of(pack).expect("its manifest"), made.manifest);
    assert_eq!(made.manifest.name, "Forest floor");
    assert_eq!(
        made.manifest.files.keys().collect::<Vec<_>>(),
        [
            "LICENCE.txt",
            "models/box.glb",
            "scripts/sway.rhai",
            "sounds/wind.ogg"
        ]
    );
    assert_eq!(made.manifest.files["models/box.glb"].is, Sort::Model);
    assert_eq!(made.manifest.how_many(Sort::Sound), 1);
    assert_eq!(
        made.manifest.credit_of("sounds/wind.ogg").licence,
        Licence::read("CC0-1.0")
    );
    assert_eq!(
        made.manifest.credit_of("models/box.glb").licence,
        Licence::read("CC-BY-4.0")
    );

    fs::write(
        folder.join(MANIFEST),
        SAID_OF_THE_PACK.replace("LICENCE.txt", "LICENSE.md"),
    )
    .expect("a manifest that names what is not there");

    assert!(matches!(
        pack_made(&folder, None, Some(&scratch.path("other.laurus")), &folders),
        Err(Error::NotInThePack { file }) if file == "LICENSE.md"
    ));
    assert!(!scratch.path("other.laurus").exists());
}

#[test]
fn a_project_reads_its_packs_under_their_names_and_a_scene_says_what_is_gone_once_one_is_taken_out()
{
    let scratch = Scratch::with_a_scene();
    let folder = a_folder_to_pack(&scratch);
    let project = a_project(&scratch);
    let folders = scratch.folders();
    let wind = project.join("packs/forest-floor/sounds/wind.ogg");

    let made = pack_made(&folder, Some("Forest floor"), None, &folders).expect("a pack");
    let mut opened = Opened::at(&project).expect("a project");

    let name = opened.brings_in_a_pack(&made.path).expect("the pack, kept");

    assert_eq!(name, "forest-floor");
    assert!(project.join("packs/forest-floor.laurus").is_file());
    assert!(!files::is_file(&wind));

    opened.uses_packs(vec![name]).expect("the pack, used");

    assert_eq!(files::read(&wind).ok().as_deref(), Some(WIND));
    assert_eq!(
        Opened::at(&project).expect("a project").project.packs,
        ["forest-floor"]
    );

    let into = scratch.path("export");
    let made_with =
        exported(&project, &into, &folders, &scratch.path("program")).expect("an export");
    let game = Pack::opened(&into.join("game.laurus")).expect("the game");
    let names: Vec<&str> = game.names().collect();
    let licences = fs::read_to_string(into.join(LICENCES)).expect("the licences");

    assert!(
        licences.find("Inter:") < licences.find(", in packs/"),
        "{licences}"
    );

    assert!(made_with.missing.is_empty(), "{:?}", made_with.missing);
    assert!(
        names.contains(&"packs/forest-floor/sounds/wind.ogg"),
        "{names:?}"
    );
    assert!(
        names.contains(&"packs/forest-floor/models/box.glb"),
        "{names:?}"
    );
    assert!(names.contains(&"packs/forest-floor/pack.toml"), "{names:?}");
    assert!(
        names
            .iter()
            .any(|name| name.starts_with("cooked/textures/")),
        "{names:?}"
    );
    assert!(
        !names.iter().any(|name| name.ends_with(".laurus")),
        "{names:?}"
    );
    assert!(
        licences.contains(
            "Forest floor 1.0.0, in packs/forest-floor: under CC-BY-4.0, by A maker of trees\n"
        ),
        "{licences}"
    );
    assert!(
        licences.contains("  packs/forest-floor/sounds/wind.ogg: under CC0-1.0, by A maker of trees, from https://example.org/wind\n"),
        "{licences}"
    );
    assert!(
        licences.contains(&format!("packs/forest-floor/LICENCE.txt:\n\n{THE_LICENCE}")),
        "{licences}"
    );

    let packed_model = into.join("game.laurus/packs/forest-floor/models/box.glb");
    let of_the_game = Library::in_folder(into.join("game.laurus/cooked"));

    let model = imported(&packed_model, &of_the_game).expect("the model of the pack");

    assert!(of_the_game.texture(&model.it.textures[0]).is_ok());

    let in_the_project = project.join("packs/forest-floor/models/box.glb");
    let of_the_person = Library::in_folder(folders.library.clone());

    let of_the_pack = of_the_person
        .of_the_pack_around(&in_the_project)
        .expect("the library of the pack");
    let model = imported(&in_the_project, &of_the_pack).expect("the model of the pack");

    assert_eq!(
        of_the_pack.folder(),
        project.join("packs/forest-floor/cooked")
    );
    assert!(of_the_pack.texture(&model.it.textures[0]).is_ok());

    opened.uses_packs(Vec::new()).expect("the pack, taken out");

    let made_without =
        exported_past_what_is_broken(&project, &into, &folders, &scratch.path("program"))
            .expect("an export");

    assert!(!files::is_file(&wind));
    assert_eq!(
        made_without.missing.iter().collect::<Vec<_>>(),
        ["packs/forest-floor/sounds/wind.ogg"]
    );

    let licences = fs::read_to_string(into.join(LICENCES)).expect("the licences");

    assert!(licences.contains("Inter:"), "{licences}");
    assert!(!licences.contains("packs/forest-floor"), "{licences}");
}

#[test]
fn a_pack_is_kept_in_a_project_once_and_never_over_another_of_its_name() {
    let scratch = Scratch::with_a_scene();
    let folder = a_folder_to_pack(&scratch);
    let project = a_project(&scratch);
    let folders = scratch.folders();

    let made = pack_made(&folder, Some("Forest floor"), None, &folders).expect("a pack");
    let opened = Opened::at(&project).expect("a project");

    opened.brings_in_a_pack(&made.path).expect("the pack, kept");

    assert_eq!(
        opened.brings_in_a_pack(&made.path).ok().as_deref(),
        Some("forest-floor")
    );

    fs::write(folder.join("sounds/wind.ogg"), "another wind").expect("another sound");

    let other = pack_made(
        &folder,
        Some("Forest floor"),
        Some(&scratch.path("forest-floor.laurus")),
        &folders,
    )
    .expect("another pack");

    assert!(matches!(
        opened.brings_in_a_pack(&other.path),
        Err(Error::AnotherPackOfThatName { .. })
    ));
    assert!(matches!(
        opened.brings_in_a_pack(&scratch.path("scene.toml")),
        Err(Error::NotAPackName { .. })
    ));
}

#[test]
fn a_pack_that_cannot_be_linked_is_copied_told_of_as_it_goes_and_left_out_when_stopped() {
    let scratch = Scratch::with_a_scene();
    let folder = a_folder_to_pack(&scratch);
    let project = a_project(&scratch);
    let folders = scratch.folders();

    let made = pack_made(&folder, Some("Forest floor"), None, &folders).expect("a pack");
    let opened = Opened::at(&project).expect("a project");
    let elsewhere = scratch.path("elsewhere");
    let pack = elsewhere.join("forest-floor.laurus");
    let kept = opened.pack_file("forest-floor");

    fs::create_dir_all(&elsewhere).expect("a folder");
    symlink(&made.path, &pack).expect("a link");

    assert_eq!(opened.links_a_pack(&pack).expect("a pack"), None);
    assert!(!kept.exists());

    let stopped = opened.brings_in_a_pack_told(&pack, &mut |_| Err(ErrorKind::TimedOut.into()));

    assert!(matches!(stopped, Err(Error::Asset { .. })));
    assert!(opened.packs_kept().is_empty() && !kept.exists());
    assert_eq!(
        fs::read_dir(opened.packs_folder()).map_or(0, Iterator::count),
        0
    );

    for _ in 0..2 {
        let mut told = 0;

        let name = opened.brings_in_a_pack_told(&pack, &mut |bytes| {
            told += bytes;

            Ok(())
        });

        assert_eq!(name.expect("the pack, kept"), "forest-floor");
        assert_eq!(told, made.bytes);
        assert!(fs::symlink_metadata(&kept).is_ok_and(|about| about.is_file()));
    }

    assert_eq!(
        fs::read(&kept).expect("the copy"),
        fs::read(&made.path).expect("the pack")
    );
}

#[test]
fn an_exported_game_reads_what_is_added_to_it_later_over_its_own_pack() {
    let scratch = Scratch::with_a_scene();
    let project = a_project(&scratch);
    let into = scratch.path("export");

    fs::write(
        project.join("first.toml"),
        "laurus = \"scene\"\nversion = 1\n",
    )
    .expect("a scene");
    fs::write(project.join("words.txt"), "of the game").expect("a file");
    fs::write(project.join("more.txt"), "of the game").expect("a file");
    exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let added = |name: &str, holds: &[(&str, &str)]| {
        let packed: Vec<Packing> = holds
            .iter()
            .map(|(file, said)| {
                let from = scratch.path(&format!("{name}-{file}"));

                fs::write(&from, said).expect("a file");

                Packing {
                    name: (*file).to_owned(),
                    from,
                }
            })
            .collect();

        Pack::written(&into.join(ADDED).join(format!("{name}.laurus")), &packed).expect("a pack");
    };

    added(
        "1-patch",
        &[
            ("words.txt", "of the patch"),
            ("new.txt", "new in the patch"),
        ],
    );
    added("2-more", &[("words.txt", "of what came after")]);

    let game = packed_beside(&into.join("walk")).expect("the game's pack");
    let read = |file: &str| files::read_to_string(&game.join(file)).ok();

    assert_eq!(read("words.txt").as_deref(), Some("of what came after"));
    assert_eq!(read("more.txt").as_deref(), Some("of the game"));
    assert_eq!(
        read("first.toml").as_deref(),
        Some("laurus = \"scene\"\nversion = 1\n")
    );
    assert_eq!(read("new.txt").as_deref(), Some("new in the patch"));
    assert_eq!(read("gone.txt"), None);
}

fn with_a_chair(folder: &Path) {
    let beside = folder.join("models/chair");

    fs::create_dir_all(&beside).expect("a folder");
    fs::write(beside.join("chair.glb"), Plain::Box.as_glb()).expect("a model");
    fs::write(beside.join("TERMS.txt"), THE_TERMS).expect("terms");
    fs::write(beside.join(MANIFEST), SAID_OF_A_CHAIR).expect("a manifest");
}

#[test]
fn what_lies_in_a_project_with_word_of_where_it_came_from_is_credited_without_any_pack() {
    let scratch = Scratch::with_a_scene();
    let project = a_project(&scratch);
    let into = scratch.path("export");

    let export = || {
        exported_past_what_is_broken(
            &project,
            &into,
            &scratch.folders(),
            &scratch.path("program"),
        )
    };

    with_a_chair(&project);
    fs::create_dir_all(project.join("rooms")).expect("a folder");
    fs::write(
        project.join("rooms").join(MANIFEST),
        "laurus = \"scene\"\nversion = 1\n",
    )
    .expect("a scene of the name of a manifest");
    export().expect("an export");

    let licences = fs::read_to_string(into.join(LICENCES)).expect("the licences");

    assert!(
        licences.contains(
            "Arm Chair, in models/chair: under CC0-1.0, by A joiner, from https://example.org/chair\n"
        ),
        "{licences}"
    );
    assert!(licences.contains(THE_TERMS), "{licences}");
    assert!(!licences.contains("rooms"), "{licences}");

    fs::write(
        project.join("models/chair").join(MANIFEST),
        SAID_OF_A_CHAIR.replace("CC0-1.0", "whatever one likes"),
    )
    .expect("a manifest that says what is no licence");

    export().expect("an export");

    let licences = fs::read_to_string(into.join(LICENCES)).expect("the licences");

    assert!(
        licences.contains("models/chair: says nothing of where its files came from"),
        "{licences}"
    );
    assert!(matches!(
        pack_made(&project, None, None, &scratch.folders()),
        Err(Error::Manifest { .. })
    ));

    fs::remove_dir_all(project.join("models/chair")).expect("the chair, taken out");
    export().expect("an export");

    let licences = fs::read_to_string(into.join(LICENCES)).expect("the licences");

    assert!(!licences.contains("models/chair"), "{licences}");
}

#[test]
fn a_pack_says_of_each_file_what_was_said_nearest_to_it() {
    let scratch = Scratch::with_a_scene();
    let folder = a_folder_to_pack(&scratch);

    with_a_chair(&folder);

    let made = pack_made(&folder, None, None, &scratch.folders()).expect("a pack");
    let chair = made.manifest.credit_of("models/chair/chair.glb");
    let other = made.manifest.credit_of("models/box.glb");

    assert_eq!(chair.licence, Licence::read("CC0-1.0"));
    assert_eq!(chair.by.as_deref(), Some("A joiner"));
    assert_eq!(chair.from.as_deref(), Some("https://example.org/chair"));
    assert_eq!(chair.text.as_deref(), Some("models/chair/TERMS.txt"));
    assert_eq!(other.licence, Licence::read("CC-BY-4.0"));
    assert_eq!(other.by.as_deref(), Some("A maker of trees"));
    assert!(!files::is_file(
        &made.path.join("models/chair").join(MANIFEST)
    ));
}
