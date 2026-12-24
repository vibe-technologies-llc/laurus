use std::{
    env,
    ffi::OsStr,
    fs,
    os::unix::{ffi::OsStrExt as _, fs::symlink, net::UnixListener},
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use laurus_asset::{Error as Failed, Plain};
use parking_lot::Mutex;

use super::{Brought, Hands, NotTaken, Roots, brought};
use crate::files::{Found, Kind};

struct Scratch {
    folder: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);

        let folder = env::temp_dir().join(format!(
            "laurus-bringing-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        for within in ["game/scenes", "sources", "elsewhere"] {
            fs::create_dir_all(folder.join(within)).expect("a folder");
        }

        Self {
            folder: folder.canonicalize().expect("a folder"),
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

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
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
