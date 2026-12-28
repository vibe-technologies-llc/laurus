use std::{
    ffi::OsStr,
    fs,
    os::unix::{
        ffi::OsStrExt as _,
        fs::{PermissionsExt as _, symlink},
        net::UnixListener,
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use laurus_asset::{Error as Failed, Plain};
use laurus_fuzz::Scratch as FuzzScratch;
use laurus_scene::{MOST_MADE_AFTER, MaterialFile};
use parking_lot::Mutex;

use super::{Brought, Hands, NotTaken, Roots, brought};
use crate::files::{Found, Kind};

struct Scratch {
    folder: PathBuf,
    _inner: FuzzScratch,
}

impl Scratch {
    fn new() -> Self {
        let inner = FuzzScratch::named("laurus-bringing");

        for within in ["game/scenes", "sources", "elsewhere"] {
            fs::create_dir_all(inner.path(within)).expect("a folder");
        }

        Self {
            folder: inner.folder().canonicalize().expect("a folder"),
            _inner: inner,
        }
    }

    fn put(&self, file: &str, bytes: &[u8]) -> PathBuf {
        let path = self.folder.join(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(&path, bytes).expect("a file");

        path
    }

    fn read(&self, file: &str) -> Vec<u8> {
        fs::read(self.folder.join(file)).expect("a file")
    }

    fn roots(&self) -> Roots {
        Roots {
            beside: self.folder.join("game/scenes"),
            project: Some(self.folder.join("game")),
            sources: self.folder.join("sources"),
        }
    }

    fn brings(&self, file: &Path) -> Result<Brought, NotTaken> {
        brought(file, &self.roots(), None, &hands())
    }

    fn holds(&self, folder: &str) -> Vec<String> {
        let mut left = vec![self.folder.join(folder)];

        let before = format!("{}/", left[0].display());
        let mut held = Vec::new();

        while let Some(path) = left.pop() {
            if path.is_dir() {
                let entries = fs::read_dir(&path).expect("a folder");

                held.push(format!("{}/", path.display()));
                left.extend(entries.map(|entry| entry.expect("an entry").path()));
            } else {
                held.push(path.display().to_string());
            }
        }

        let mut held: Vec<String> = held
            .into_iter()
            .filter_map(|path| path.strip_prefix(&before).map(str::to_owned))
            .filter(|path| !path.is_empty())
            .collect();

        held.sort();

        held
    }
}

fn hands() -> Hands {
    Hands {
        give_up: Arc::new(AtomicBool::new(false)),
        copying: Arc::new(Mutex::new(None)),
    }
}

fn model_linking_to(links: &[&str]) -> Vec<u8> {
    let images = links
        .iter()
        .map(|link| format!("{{ \"uri\": \"{link}\" }}"))
        .collect::<Vec<_>>()
        .join(", ");

    format!("{{ \"asset\": {{ \"version\": \"2.0\" }}, \"images\": [{images}] }}").into_bytes()
}

fn copied(kind: Kind, file: &str) -> Brought {
    Brought {
        found: Found {
            kind,
            file: file.to_owned(),
        },
        is_copied: true,
        lacking: Vec::new(),
    }
}

fn named(kind: Kind, file: &str) -> Brought {
    Brought {
        is_copied: false,
        ..copied(kind, file)
    }
}

#[test]
fn a_file_the_scene_can_name_already_is_named_where_it_is() {
    let scratch = Scratch::new();

    let there = [
        ("game/scenes/sounds/a.ogg", Kind::Sound, "sounds/a.ogg"),
        ("game/props/b.png", Kind::Picture, "props/b.png"),
        ("game/scenes/c.toml", Kind::Scene, "c.toml"),
        ("sources/d e.GLB", Kind::Model, "d e.GLB"),
    ]
    .map(|(file, kind, name)| (scratch.put(file, b"anything"), named(kind, name)));
    let held = scratch.holds("");

    for (path, named) in there {
        assert_eq!(scratch.brings(&path).expect("taken"), named);
    }

    assert_eq!(scratch.holds(""), held, "nothing was copied");
}

#[test]
fn a_file_from_elsewhere_is_copied_by_its_kind_and_never_over_another() {
    let scratch = Scratch::new();

    let chair = Plain::Reed.as_glb();
    let first = scratch.put("elsewhere/chair.glb", &chair);
    let second = scratch.put("elsewhere/other/chair.glb", &Plain::Figure.as_glb());
    let hum = scratch.put("elsewhere/hum.ogg", b"hums");
    let badge = scratch.put("elsewhere/badge.png", b"a badge");
    let turns = scratch.put("elsewhere/turns.rhai", b"turns");
    let film = scratch.put("elsewhere/film.webm", b"a film");

    let model = |name| copied(Kind::Model, name);

    assert_eq!(
        scratch.brings(&first).expect("taken"),
        model("models/chair.glb")
    );
    assert_eq!(
        scratch.brings(&second).expect("taken"),
        model("models/chair-2.glb")
    );
    assert_eq!(
        scratch.brings(&second).expect("taken"),
        named(Kind::Model, "models/chair-2.glb")
    );
    assert_eq!(
        scratch.brings(&hum).expect("taken"),
        copied(Kind::Sound, "sounds/hum.ogg")
    );
    assert_eq!(
        scratch.brings(&badge).expect("taken"),
        copied(Kind::Picture, "pictures/badge.png")
    );
    assert_eq!(
        scratch.brings(&turns).expect("taken"),
        copied(Kind::Script, "scripts/turns.rhai")
    );
    assert_eq!(
        scratch.brings(&film).expect("taken"),
        copied(Kind::Video, "videos/film.webm")
    );
    assert_eq!(scratch.read("game/models/chair.glb"), chair);
    assert_eq!(
        scratch.holds("game/models"),
        ["chair-2.glb", "chair.glb"],
        "nothing half written is left"
    );
}

#[test]
fn a_copy_is_named_so_that_the_scene_finds_it_and_not_another_beside_it() {
    let scratch = Scratch::new();

    scratch.put("game/scenes/sounds/hum.ogg", b"another");

    let hum = scratch.put("elsewhere/hum.ogg", b"hums");

    assert_eq!(
        scratch.brings(&hum).expect("taken"),
        copied(Kind::Sound, "sounds/hum-2.ogg")
    );
}

#[test]
fn what_a_model_links_to_comes_with_it_into_a_folder_of_their_own() {
    let scratch = Scratch::new();
    let document = model_linking_to(&["textures/red%20wood.png", "./scene.bin"]);

    let first = scratch.put("elsewhere/scene.gltf", &document);

    scratch.put("elsewhere/scene.bin", b"corners");
    scratch.put("elsewhere/textures/red wood.png", b"red");
    scratch.put("elsewhere/unrelated.png", b"unrelated");

    assert_eq!(
        scratch.brings(&first).expect("taken"),
        copied(Kind::Model, "models/scene/scene.gltf")
    );

    let held = [
        "scene.bin",
        "scene.gltf",
        "textures/",
        "textures/red wood.png",
    ];

    assert_eq!(scratch.holds("game/models/scene"), held);
    assert_eq!(scratch.read("game/models/scene/scene.gltf"), document);

    scratch.put("elsewhere/scene.bin", b"others!");

    assert_eq!(
        scratch.brings(&first).expect("taken"),
        copied(Kind::Model, "models/scene-2/scene.gltf"),
        "the document is the same and what it links to is not"
    );
    assert_eq!(scratch.holds("game/models/scene-2"), held);
    assert_eq!(scratch.read("game/models/scene/scene.bin"), b"corners");
    assert!(!scratch.brings(&first).expect("taken").is_copied);
}

#[test]
fn an_obj_comes_with_its_materials_and_their_pictures_wherever_beside_it_they_lie() {
    let scratch = Scratch::new();
    let chair = scratch.put(
        "elsewhere/chair.obj",
        b"mtllib C:\\work\\Chair.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl oak\nf 1 2 3\n",
    );

    scratch.put(
        "elsewhere/Chair.mtl",
        b"newmtl oak\nmap_Kd C:\\work\\oak.tif\nmap_Bump gone.png\nmap_Pr ../secret.png\n",
    );
    scratch.put("elsewhere/textures/oak.png", b"oak");
    scratch.put("elsewhere/unrelated.png", b"unrelated");
    scratch.put("secret.png", b"secret");

    assert_eq!(
        scratch.brings(&chair).expect("taken"),
        copied(Kind::Model, "models/chair/chair.obj")
    );
    assert_eq!(
        scratch.holds("game/models/chair"),
        ["Chair.mtl", "chair.obj", "textures/", "textures/oak.png"]
    );
}

#[test]
fn an_fbx_comes_with_the_pictures_it_does_not_hold_and_one_that_cannot_be_walked_over_stays() {
    let scratch = Scratch::new();
    let walk = scratch.put(
        "elsewhere/walk.fbx",
        b"; FBX 7.4.0 project file\nObjects:  {\n\
          Video: 1, \"Video::skin\", \"Clip\" {\nFilename: \"C:\\work\\skin.png\"\n}\n\
          Video: 2, \"Video::held\", \"Clip\" {\nFilename: \"C:\\work\\held.png\"\n\
          Content: \"aGVsZA==\"\n}\n}\n",
    );
    let old = scratch.put("elsewhere/old.fbx", b"; FBX 4.0.0 project file\n");

    scratch.put("elsewhere/walk.fbm/skin.png", b"skin");
    scratch.put("elsewhere/held.png", b"held");

    assert_eq!(
        scratch.brings(&walk).expect("taken"),
        copied(Kind::Model, "models/walk/walk.fbx")
    );
    assert_eq!(
        scratch.holds("game/models/walk"),
        ["walk.fbm/", "walk.fbm/skin.png", "walk.fbx"]
    );
    assert!(scratch.brings(&old).is_err());
}

#[test]
fn a_link_that_leads_out_of_its_folder_refuses_the_model() {
    let scratch = Scratch::new();
    let secret = scratch.put("secret.png", b"secret");

    symlink(&secret, scratch.folder.join("elsewhere/in.png")).expect("a link");
    fs::create_dir(scratch.folder.join("elsewhere/folder.png")).expect("a folder");

    let brings = |link: &str| {
        let model = scratch.put("elsewhere/scene.gltf", &model_linking_to(&[link]));

        scratch.brings(&model).expect_err("refused")
    };

    for link in ["../secret.png", "/etc/passwd", "a/%2e%2e/%2e%2e/secret.png"] {
        let why = brings(link);

        assert!(
            matches!(
                why,
                NotTaken::Links {
                    source: Failed::LeavesTheFolder { .. }
                }
            ),
            "{link}: {why:?}"
        );
    }

    for link in ["in.png", "folder.png"] {
        let why = brings(link);

        assert!(
            matches!(why, NotTaken::LinkLeadsAway { .. }),
            "{link}: {why:?}"
        );
    }

    assert!(matches!(
        brings("gone.png"),
        NotTaken::LinkIsNotThere { .. }
    ));
    assert!(matches!(
        brings("https://example.org/a.png"),
        NotTaken::Links { .. }
    ));
    assert_eq!(scratch.holds("game"), ["scenes/"]);
}

#[test]
fn what_no_scene_could_take_is_refused_by_what_it_is() {
    let scratch = Scratch::new();

    let chair = scratch.put("elsewhere/chair.glb", &Plain::Reed.as_glb());
    let folder = scratch.folder.join("elsewhere/folder.glb");
    let link = scratch.folder.join("elsewhere/link.glb");
    let pipe = scratch.folder.join("elsewhere/talks.glb");
    let nameless = scratch
        .folder
        .join("elsewhere")
        .join(OsStr::from_bytes(b"\xff.ogg"));
    let nonsense = scratch.put("elsewhere/nonsense.glb", b"nonsense");
    let notes = scratch.put("elsewhere/notes.txt", b"notes");
    let scene = scratch.put("elsewhere/scene.toml", b"");

    fs::create_dir(&folder).expect("a folder");
    symlink(&chair, &link).expect("a link");
    fs::write(&nameless, b"hums").expect("a file");

    let _listens = UnixListener::bind(&pipe).expect("a socket");
    let why = |file: &Path| scratch.brings(file).expect_err("refused");

    assert!(matches!(why(&folder), NotTaken::IsAFolder));
    assert!(matches!(why(&link), NotTaken::IsALink));
    assert!(matches!(why(&pipe), NotTaken::IsNoFile));
    assert!(matches!(why(&nameless), NotTaken::IsNotNamedInText));
    assert!(matches!(why(&nonsense), NotTaken::Links { .. }));
    assert!(matches!(why(&notes), NotTaken::OfNoKind));
    assert!(matches!(why(&scene), NotTaken::IsASceneOfAnotherPlace));
    assert!(matches!(
        why(&scratch.folder.join("elsewhere/gone.glb")),
        NotTaken::Unseen { .. }
    ));
    assert_eq!(scratch.holds("game"), ["scenes/"]);
}

#[test]
fn without_a_project_or_inside_a_pack_only_what_can_be_named_is_taken() {
    let scratch = Scratch::new();

    let chair = scratch.put("elsewhere/chair.glb", &Plain::Reed.as_glb());
    let known = scratch.put("sources/known.glb", &Plain::Reed.as_glb());
    let pack = scratch.put("game.laurus", b"");

    let alone = Roots {
        project: None,
        ..scratch.roots()
    };
    let packed = Roots {
        beside: pack.join("scenes"),
        project: Some(pack),
        ..scratch.roots()
    };

    for (roots, chair_is_refused) in [
        (
            &alone,
            (|why| matches!(why, NotTaken::NoProjectToCopyItInto)) as fn(NotTaken) -> bool,
        ),
        (&packed, |why| matches!(why, NotTaken::TheGameIsPacked)),
    ] {
        let why = brought(&chair, roots, None, &hands()).expect_err("refused");

        assert!(chair_is_refused(why));
    }

    assert_eq!(
        brought(&known, &alone, None, &hands()).expect("taken"),
        named(Kind::Model, "known.glb")
    );
}

#[test]
fn a_copy_that_fails_leaves_nothing_of_itself() {
    let scratch = Scratch::new();

    let model = scratch.put(
        "elsewhere/scene.gltf",
        &model_linking_to(&["a.png", "b/c.png"]),
    );

    scratch.put("elsewhere/a.png", b"a");
    scratch.put("elsewhere/b/c.png", b"c");

    let blocked = scratch.folder.join("game/models");

    fs::create_dir_all(blocked.join("kept")).expect("a folder");

    let given_up = hands();

    given_up.give_up.store(true, Ordering::Relaxed);

    assert!(brought(&model, &scratch.roots(), None, &given_up).is_err());

    let parts = super::parts_of(
        &model,
        &super::linked_by(&model).expect("links"),
        &blocked,
        1,
    )
    .expect("parts");

    fs::remove_file(scratch.folder.join("elsewhere/b/c.png")).expect("gone");

    let why = super::copied(&parts, &hands()).expect_err("it is gone");

    assert!(matches!(why, NotTaken::Copying { .. }), "{why:?}");
    assert_eq!(scratch.holds("game/models"), ["kept/"]);

    fs::remove_dir_all(&blocked).expect("removed");
    fs::write(&blocked, b"no folder").expect("a file in the way");

    scratch.put("elsewhere/b/c.png", b"c");

    assert!(matches!(
        scratch.brings(&model).expect_err("no name is free"),
        NotTaken::NoNameIsLeft { .. }
    ));
}

#[test]
fn a_copy_given_up_takes_the_folders_it_made_and_leaves_those_that_were_there() {
    let scratch = Scratch::new();

    let sound = scratch.put("elsewhere/step.wav", b"a step");
    let given_up = hands();
    let into = scratch.folder.join("game/sounds/steps/left");

    let parts = super::parts_of(&sound, &Default::default(), &into, 1).expect("parts");

    given_up.give_up.store(true, Ordering::Relaxed);

    assert!(super::copied(&parts, &given_up).is_err());
    assert_eq!(scratch.holds("game"), ["scenes/"]);

    fs::create_dir(scratch.folder.join("game/sounds")).expect("a folder");

    assert!(super::copied(&parts, &given_up).is_err());
    assert_eq!(scratch.holds("game"), ["scenes/", "sounds/"]);
}

#[test]
fn a_folder_made_for_a_copy_stays_once_something_is_put_in_it() {
    let scratch = Scratch::new();

    let made = super::Missing::down_to(&scratch.folder.join("game/sounds/steps"));

    scratch.put("game/sounds/kept.wav", b"kept");
    fs::create_dir(scratch.folder.join("game/sounds/steps")).expect("a folder");
    made.taken_away();

    assert_eq!(
        scratch.holds("game"),
        ["scenes/", "sounds/", "sounds/kept.wav"]
    );
}

const HEADER: &str = "laurus = \"material\"\nversion = 1\n";
const A_PROJECT: &str =
    "laurus = \"project\"\nversion = 1\n\nname = \"Other\"\nopens = \"scene.toml\"\n";

fn material(says: &str) -> Vec<u8> {
    format!("{HEADER}\n{says}\n").into_bytes()
}

fn pictured(file: &str) -> Vec<u8> {
    material(&format!("colour_picture = \"{file}\""))
}

impl Scratch {
    fn names_of(&self, file: &str) -> Vec<String> {
        let text = String::from_utf8(self.read(file)).expect("text");

        MaterialFile::read(&text)
            .expect("a material")
            .files()
            .collect()
    }

    fn lacks(&self, file: &Path) -> Vec<String> {
        self.brings(file).expect("taken").lacking
    }
}

#[test]
fn a_material_from_elsewhere_brings_its_pictures_and_is_written_with_their_names_here() {
    let scratch = Scratch::new();

    let steel = scratch.put("elsewhere/steel.toml", &pictured("wood/oak.png"));

    scratch.put("elsewhere/wood/oak.png", b"oak");

    assert_eq!(
        scratch.brings(&steel).expect("taken"),
        copied(Kind::Material, "materials/steel.toml")
    );
    assert_eq!(scratch.holds("game/pictures"), ["oak.png"]);
    assert_eq!(scratch.read("game/pictures/oak.png"), b"oak");
    assert_eq!(
        scratch.names_of("game/materials/steel.toml"),
        ["pictures/oak.png"]
    );
}

#[test]
fn a_material_whose_names_need_no_change_is_copied_byte_for_byte() {
    let scratch = Scratch::new();
    let text = format!("{HEADER}\ncolour_picture    =    \"pictures/oak.png\"\n\n\n");

    let steel = scratch.put("elsewhere/steel.toml", text.as_bytes());

    scratch.put("elsewhere/pictures/oak.png", b"oak");

    scratch.brings(&steel).expect("taken");

    assert_eq!(scratch.read("game/materials/steel.toml"), text.as_bytes());
    assert_eq!(scratch.read("game/pictures/oak.png"), b"oak");
}

#[test]
fn a_picture_whose_bytes_are_there_already_is_used_and_not_copied_again() {
    let scratch = Scratch::new();

    let steel = scratch.put("elsewhere/steel.toml", &pictured("wood/oak.png"));
    let iron = scratch.put("elsewhere/iron.toml", &pictured("wood/elm.png"));

    scratch.put("elsewhere/wood/oak.png", b"oak");
    scratch.put("elsewhere/wood/elm.png", b"elm");
    scratch.put("game/pictures/oak.png", b"oak");
    scratch.put("game/wood/elm.png", b"elm");

    scratch.brings(&steel).expect("taken");
    scratch.brings(&iron).expect("taken");

    assert_eq!(scratch.holds("game/pictures"), ["oak.png"]);
    assert_eq!(
        scratch.names_of("game/materials/steel.toml"),
        ["pictures/oak.png"]
    );
    assert_eq!(
        scratch.read("game/materials/iron.toml"),
        pictured("wood/elm.png")
    );
}

#[test]
fn a_name_another_picture_has_is_never_written_over_and_a_turn_is_taken() {
    let scratch = Scratch::new();

    let two = scratch.put(
        "elsewhere/two.toml",
        &material("colour_picture = \"red/oak.png\"\nfinish_picture = \"blue/oak.png\""),
    );

    scratch.put("elsewhere/red/oak.png", b"red");
    scratch.put("elsewhere/blue/oak.png", b"blue");
    scratch.put("game/pictures/oak.png", b"ours");

    scratch.brings(&two).expect("taken");

    assert_eq!(scratch.read("game/pictures/oak.png"), b"ours");
    assert_eq!(scratch.read("game/pictures/oak-2.png"), b"blue");
    assert_eq!(scratch.read("game/pictures/oak-3.png"), b"red");
    assert_eq!(
        scratch.names_of("game/materials/two.toml"),
        ["pictures/oak-3.png", "pictures/oak-2.png"]
    );
}

#[test]
fn the_project_a_material_lies_in_is_looked_in_first_and_nothing_above_it() {
    let scratch = Scratch::new();

    let steel = scratch.put(
        "elsewhere/theirs/materials/steel.toml",
        &material("colour_picture = \"wood/oak.png\"\nfinish_picture = \"above.png\""),
    );

    scratch.put("elsewhere/theirs/project.toml", A_PROJECT.as_bytes());
    scratch.put("elsewhere/theirs/wood/oak.png", b"of the project");
    scratch.put("elsewhere/theirs/materials/wood/oak.png", b"beside");
    scratch.put("elsewhere/above.png", b"above");

    assert_eq!(scratch.lacks(&steel), ["above.png"]);
    assert_eq!(scratch.holds("game/pictures"), ["oak.png"]);
    assert_eq!(scratch.read("game/pictures/oak.png"), b"of the project");
}

#[test]
fn without_a_project_four_folders_up_are_looked_in_and_not_a_fifth() {
    let scratch = Scratch::new();

    let steel = scratch.put(
        "elsewhere/a/b/c/d/e/steel.toml",
        &material("colour_picture = \"fourth.png\"\nfinish_picture = \"fifth.png\""),
    );

    scratch.put("elsewhere/a/fourth.png", b"fourth");
    scratch.put("elsewhere/fifth.png", b"fifth");

    assert_eq!(scratch.lacks(&steel), ["fifth.png"]);
    assert_eq!(scratch.holds("game/pictures"), ["fourth.png"]);
}

#[test]
fn the_materials_it_is_made_after_come_too_each_with_what_it_names() {
    let scratch = Scratch::new();

    let mine = scratch.put(
        "elsewhere/mine.toml",
        &material("after = \"base/oak.toml\""),
    );

    scratch.put(
        "elsewhere/base/oak.toml",
        &material("after = \"root.toml\"\ncolour_picture = \"oak.png\""),
    );
    scratch.put("elsewhere/base/root.toml", &pictured("root.png"));
    scratch.put("elsewhere/base/oak.png", b"oak");
    scratch.put("elsewhere/base/root.png", b"root");

    assert_eq!(scratch.lacks(&mine), Vec::<String>::new());
    assert_eq!(
        scratch.holds("game/materials"),
        ["mine.toml", "oak.toml", "root.toml"]
    );
    assert_eq!(scratch.holds("game/pictures"), ["oak.png", "root.png"]);
    assert_eq!(
        scratch.names_of("game/materials/mine.toml"),
        ["materials/oak.toml"]
    );
    assert_eq!(
        scratch.names_of("game/materials/oak.toml"),
        ["materials/root.toml", "pictures/oak.png"]
    );
    assert_eq!(
        scratch.names_of("game/materials/root.toml"),
        ["pictures/root.png"]
    );
}

#[test]
fn a_ring_of_materials_brings_each_once() {
    let scratch = Scratch::new();

    let one = scratch.put("elsewhere/one.toml", &material("after = \"two.toml\""));

    scratch.put("elsewhere/two.toml", &material("after = \"one.toml\""));

    assert_eq!(scratch.lacks(&one), Vec::<String>::new());
    assert_eq!(scratch.holds("game/materials"), ["one.toml", "two.toml"]);
}

#[test]
fn a_chain_is_followed_no_deeper_than_a_material_can_be_made_after() {
    let scratch = Scratch::new();
    let link = |number: usize| material(&format!("after = \"{}.toml\"", number + 1));

    let first = scratch.put("elsewhere/0.toml", &link(0));

    for number in 1..=MOST_MADE_AFTER + 1 {
        scratch.put(&format!("elsewhere/{number}.toml"), &link(number));
    }

    let lacking = scratch.lacks(&first);

    assert_eq!(lacking, [format!("{}.toml", MOST_MADE_AFTER + 1)]);
    assert_eq!(scratch.holds("game/materials").len(), MOST_MADE_AFTER + 1);
}

#[test]
fn a_link_that_leads_out_of_the_folder_looked_from_is_not_taken() {
    let scratch = Scratch::new();

    let steel = scratch.put(
        "elsewhere/a/b/c/d/e/steel.toml",
        &material("colour_picture = \"out.png\"\nfinish_picture = \"in.png\""),
    );

    let secret = scratch.put("secret.png", b"secret");
    let held = scratch.put("elsewhere/a/b/c/d/e/held/real.png", b"within");

    symlink(&secret, scratch.folder.join("elsewhere/a/b/c/d/e/out.png")).expect("a link");
    symlink(&held, scratch.folder.join("elsewhere/a/b/c/d/e/in.png")).expect("a link");

    assert_eq!(scratch.lacks(&steel), ["out.png"]);
    assert_eq!(scratch.holds("game/pictures"), ["real.png"]);
}

#[test]
fn nothing_is_looked_for_by_an_absolute_name_or_by_one_that_goes_up() {
    let scratch = Scratch::new();

    let secret = scratch.put("elsewhere/secret.png", b"secret");
    let steel = scratch.put(
        "elsewhere/a/steel.toml",
        &material(&format!(
            "colour_picture = \"{}\"\nfinish_picture = \"../secret.png\"\n\
             relief_picture = \"../a/own.png\"",
            secret.display()
        )),
    );

    scratch.put("elsewhere/a/own.png", b"own");

    assert_eq!(
        scratch.lacks(&steel),
        [
            "../a/own.png".to_owned(),
            "../secret.png".to_owned(),
            secret.display().to_string(),
        ]
    );
    assert_eq!(
        scratch.holds("game"),
        ["materials/", "materials/steel.toml", "scenes/"]
    );
}

#[test]
fn what_is_not_found_is_said_and_the_material_comes_all_the_same() {
    let scratch = Scratch::new();

    let steel = scratch.put(
        "elsewhere/steel.toml",
        &material(
            "after = \"gone.toml\"\ncolour_picture = \"gone.png\"\nfinish_picture = \"ours.png\"\n\
             relief_picture = \"/shipped with laurus/grid/grid.png\"",
        ),
    );

    scratch.put("game/ours.png", b"ours");

    assert_eq!(scratch.lacks(&steel), ["gone.png", "gone.toml"]);
    assert!(scratch.folder.join("game/materials/steel.toml").is_file());
}

#[test]
fn code_is_left_behind_and_said_while_the_pictures_come() {
    let scratch = Scratch::new();

    let mine = scratch.put(
        "elsewhere/mine.toml",
        &material("after = \"moss.toml\"\ncolour_picture = \"oak.png\""),
    );

    scratch.put(
        "elsewhere/moss.toml",
        &material("code = \"looks/moss.slang\""),
    );
    scratch.put("elsewhere/looks/moss.slang", b"code");
    scratch.put("elsewhere/oak.png", b"oak");

    assert_eq!(scratch.lacks(&mine), ["looks/moss.slang"]);
    assert_eq!(scratch.holds("game/pictures"), ["oak.png"]);
    assert!(!scratch.folder.join("game/looks").exists());
    assert!(!scratch.folder.join("game/shaders").exists());

    scratch.put("game/looks/moss.slang", b"ours");

    assert_eq!(scratch.lacks(&mine), Vec::<String>::new());
}

#[test]
fn a_font_a_value_and_the_picture_of_a_node_come_by_their_kinds() {
    let scratch = Scratch::new();

    let mine = scratch.put(
        "elsewhere/mine.toml",
        &material(
            "[values]\nletters = \"a.ttf\"\n\n[nodes.end]\nis = \"end\"\nsurface = \"look\"\n\n\
             [nodes.look]\nis = \"surface\"\ncolour = \"wood\"\n\n\
             [nodes.wood]\nis = \"picture\"\nfile = \"wood.png\"",
        ),
    );

    scratch.put("elsewhere/a.ttf", b"a font");
    scratch.put("elsewhere/wood.png", b"wood");

    assert_eq!(scratch.lacks(&mine), Vec::<String>::new());
    assert_eq!(scratch.holds("game/fonts"), ["a.ttf"]);
    assert_eq!(scratch.holds("game/pictures"), ["wood.png"]);
    assert_eq!(
        scratch.names_of("game/materials/mine.toml"),
        ["fonts/a.ttf", "pictures/wood.png"]
    );
}

#[test]
fn a_failure_half_way_takes_away_all_that_was_written() {
    let scratch = Scratch::new();

    let steel = scratch.put("elsewhere/steel.toml", &pictured("oak.png"));
    let materials = scratch.folder.join("game/materials");

    scratch.put("elsewhere/oak.png", b"oak");
    fs::create_dir(&materials).expect("a folder");
    fs::set_permissions(&materials, fs::Permissions::from_mode(0o500)).expect("no writing");

    let why = scratch.brings(&steel).expect_err("it cannot be written");

    fs::set_permissions(&materials, fs::Permissions::from_mode(0o700)).expect("writing");

    assert!(matches!(why, NotTaken::Copying { .. }), "{why:?}");
    assert_eq!(scratch.holds("game"), ["materials/", "scenes/"]);
}

#[test]
fn a_bringing_given_up_half_way_takes_away_all_that_was_written() {
    let scratch = Scratch::new();

    let steel = scratch.put(
        "elsewhere/steel.toml",
        &material("colour_picture = \"small.png\"\nfinish_picture = \"large.png\""),
    );
    let large = fs::File::create(scratch.folder.join("elsewhere/large.png")).expect("a file");

    scratch.put("elsewhere/small.png", b"small");
    large.set_len(256 << 20).expect("room");

    let hands = hands();
    let why = thread::scope(|scope| {
        let brought = scope.spawn(|| brought(&steel, &scratch.roots(), None, &hands));

        while !brought.is_finished() {
            let is_within_the_large_one = hands
                .copying
                .lock()
                .as_ref()
                .is_some_and(|copying| copying.copied > 5);

            if is_within_the_large_one {
                hands.give_up.store(true, Ordering::Relaxed);
            }
        }

        brought.join().expect("a thread").expect_err("given up")
    });
    let copying = hands.copying.lock().clone().expect("it was told");

    assert!(matches!(why, NotTaken::Copying { .. }), "{why:?}");
    assert!(copying.copied < copying.of);
    assert_eq!(scratch.holds("game"), ["scenes/"]);
}

#[test]
fn the_bytes_counted_are_those_of_every_file_of_the_bringing() {
    let scratch = Scratch::new();
    let mine = scratch.put(
        "elsewhere/mine.toml",
        &material("after = \"oak.toml\"\ncolour_picture = \"oak.png\""),
    );

    scratch.put("elsewhere/oak.toml", &pictured("elm.png"));
    scratch.put("elsewhere/oak.png", b"oak");
    scratch.put("elsewhere/elm.png", b"an elm");

    let hands = hands();

    brought(&mine, &scratch.roots(), None, &hands).expect("taken");

    let written: u64 = [
        "materials/mine.toml",
        "materials/oak.toml",
        "pictures/oak.png",
        "pictures/elm.png",
    ]
    .iter()
    .map(|file| scratch.read(&format!("game/{file}")).len() as u64)
    .sum();
    let copying = hands.copying.lock().clone().expect("it was told");

    assert_eq!([copying.copied, copying.of], [written; 2]);
}

#[test]
fn a_material_the_scene_can_name_already_is_named_where_it_is_and_nothing_it_names_is_looked_for() {
    let scratch = Scratch::new();

    let steel = scratch.put("game/materials/steel.toml", &pictured("gone.png"));

    assert_eq!(
        scratch.brings(&steel).expect("taken"),
        named(Kind::Material, "materials/steel.toml")
    );
    assert_eq!(scratch.holds("game/materials"), ["steel.toml"]);
}
