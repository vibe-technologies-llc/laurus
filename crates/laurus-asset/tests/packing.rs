use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read as _, Seek as _, SeekFrom},
    path::PathBuf,
    sync::Arc,
};

use laurus_asset::{
    Error, Kind, Library, Made, Model, Pack, Packing, Plain, Shipped, Step,
    files::{self, Beneath, Laying, Lies, Overlaid},
    imported, links_of, write_stored,
};

use crate::{
    BYTES_OF_NO_CHIPS, BYTES_OF_NO_DIALS, BYTES_OF_NO_PAGES, BYTES_OF_NO_VARIANTS,
    BYTES_SINCE_ANYTHING_STOOD_BESIDE, BYTES_SINCE_EDGES, BYTES_SINCE_HIERARCHIES,
    BYTES_SINCE_MORPHS, Scratch, in_no_hierarchies,
};

const LONGER_THAN_A_CHUNK: usize = (2 << 20) + 77;

fn counted() -> Vec<u8> {
    (0..LONGER_THAN_A_CHUNK)
        .map(|at| (at % 251) as u8)
        .collect()
}

fn packing(scratch: &Scratch, name: &str, bytes: &[u8]) -> Packing {
    Packing {
        name: name.to_owned(),
        from: scratch.write(&name.replace('/', "-"), bytes),
    }
}

fn where_the_index_begins(pack: &[u8]) -> usize {
    let bytes = pack[16..24].try_into().expect("how long the index is");

    pack.len() - u64::from_le_bytes(bytes) as usize
}

#[test]
fn a_pack_is_a_folder_to_whoever_reads_what_is_in_it() {
    let scratch = Scratch::made();
    let path = scratch.path("game.laurus");
    let long = counted();

    let written = Pack::written(
        &path,
        &[
            packing(&scratch, "project.toml", b"name"),
            packing(&scratch, "sounds/long.wav", &long),
            packing(&scratch, "empty", b""),
        ],
    )
    .expect("a pack");

    assert_eq!(fs::metadata(&path).expect("it is there").len(), written);

    let within = path.join("sounds/./long.wav");
    let mut file = files::opened(&within).expect("a file");
    let mut three = [0; 3];

    file.seek(SeekFrom::Start((1 << 20) - 1)).expect("a place");
    file.read_exact(&mut three).expect("three bytes");

    assert_eq!(three, long[(1 << 20) - 1..(1 << 20) + 2]);
    assert!(files::is_file(&within) && !files::is_file(&path.join("sounds")));
    assert!(files::read(&within).expect("it is read") == long);
    assert_eq!(files::bytes_of(&within).ok(), Some(long.len() as u64));
    assert_eq!(files::read(&path.join("empty")).ok(), Some(Vec::new()));
    assert_eq!(
        files::read_to_string(&path.join("project.toml"))
            .ok()
            .as_deref(),
        Some("name")
    );
    assert!(files::read(&path.join("../sounds-long.wav")).is_err());
    assert!(files::read(&path.join("sounds/short.wav")).is_err());
}

#[test]
fn what_a_program_carries_is_a_folder_to_whoever_reads_what_is_in_it() {
    const PRESSED: &[u8] = &[0x1e, b'a', 0x01, 0x00, 0x50, b'a', b'a', b'a', b'a', b'a'];
    const UNPRESSED: usize = 24;

    let at = PathBuf::from("/carried by a test/scenes");

    let carried = [
        ("yard.toml", 4, b"yard".as_slice()),
        ("scripts/far/long.rhai", UNPRESSED, PRESSED),
        ("scripts/torn.rhai", UNPRESSED + 1, PRESSED),
    ]
    .map(|(name, bytes, stored)| Shipped {
        name,
        bytes,
        stored,
    });

    files::carry(&at, carried);

    let long = at.join("scripts/./far/long.rhai");
    let mut file = files::opened(&long).expect("a file");
    let mut two = [0; 2];

    file.seek(SeekFrom::Start(3)).expect("a place");
    file.read_exact(&mut two).expect("two bytes");

    assert_eq!(&two, b"aa");
    assert_eq!(file.length().ok(), Some(UNPRESSED as u64));
    assert_eq!(files::read(&long).ok(), Some(vec![b'a'; UNPRESSED]));
    assert_eq!(files::bytes_of(&long).ok(), Some(UNPRESSED as u64));
    assert_eq!(
        files::read_to_string(&at.join("yard.toml")).ok().as_deref(),
        Some("yard")
    );
    assert!(files::is_file(&long) && !files::is_file(&at.join("scripts")));
    assert!(files::read(&at.join("scripts/torn.rhai")).is_err());
    assert!(files::read(&at.join("lane.toml")).is_err());
    assert!(!at.exists());
}

#[test]
fn what_was_changed_in_a_pack_never_reaches_whoever_reads_it() {
    let scratch = Scratch::made();
    let path = scratch.path("whole.laurus");
    let packed = [
        packing(&scratch, "first", &counted()),
        packing(&scratch, "second", b"as it was"),
    ];

    Pack::written(&path, &packed).expect("a pack");

    let whole = fs::read(&path).expect("its bytes");
    let altered = |name: &str, alter: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = whole.clone();

        alter(&mut bytes);

        scratch.write(name, &bytes)
    };
    let last = whole.len() - 1;
    let index_at = where_the_index_begins(&whole);

    let of_another_byte = altered("byte.laurus", &|bytes| bytes[index_at - 1] ^= 1);
    let of_another_index = altered("index.laurus", &|bytes| bytes[index_at + 10] ^= 1);
    let cut_short = altered("short.laurus", &|bytes| bytes.truncate(last));
    let no_pack = scratch.write(
        "no.laurus",
        b"something else entirely, and long enough to look",
    );

    assert!(files::read(&of_another_byte.join("first")).is_ok());
    assert!(files::read(&of_another_byte.join("second")).is_err());

    for damaged in [&of_another_index, &cut_short] {
        assert!(matches!(Pack::opened(damaged), Err(Error::Damaged { .. })));
        assert!(!files::is_file(&damaged.join("second")));
    }

    assert!(Pack::opened(&no_pack).is_err());
}

#[test]
fn a_name_that_leads_out_of_a_pack_or_is_there_twice_is_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("wrong.laurus");

    for names in [&["../out"][..], &["/out"], &["a//b"], &["twice", "twice"]] {
        let packed: Vec<Packing> = names
            .iter()
            .map(|name| Packing {
                name: (*name).to_owned(),
                from: scratch.write("plain", b"plain"),
            })
            .collect();

        assert!(
            matches!(
                Pack::written(&path, &packed),
                Err(Error::Unreadable { kind: Kind::Pack })
            ),
            "{names:?}"
        );
        assert!(!path.exists());
    }
}

fn is_read_as_it_is_now(steps: &[Step], older: impl FnOnce(&Model) -> Vec<u8>) {
    let scratch = Scratch::made();
    let source = scratch.write("box.glb", &Plain::Box.as_glb());
    let library = Library::in_folder(scratch.path("library"));

    let cooked = imported(&source, &library).expect("a model").it;
    let now = in_no_hierarchies(&cooked);

    let stored = scratch.path("older");
    let path = scratch.path("game.laurus");

    write_stored(&stored, Kind::Model, steps, &older(&now)).expect("a stored file");
    Pack::written(
        &path,
        &[Packing {
            name: "models/box.glb".to_owned(),
            from: stored,
        }],
    )
    .expect("a pack");

    let packed = imported(
        &path.join("models/box.glb"),
        &Library::in_folder(path.join("cooked")),
    )
    .expect("a model");

    assert!(packed.it == now && now != cooked);
}

fn without_the_last(bytes: usize, mut packed: Vec<u8>) -> Vec<u8> {
    packed.truncate(packed.len() - bytes);

    packed
}

#[test]
fn a_model_packed_before_meshes_had_clumps_is_read_all_the_same() {
    is_read_as_it_is_now(&[], |now| {
        let bytes_of_the_clumps = 4 + now.meshes.len() * (4 + 8);

        without_the_last(
            bytes_of_the_clumps + BYTES_SINCE_ANYTHING_STOOD_BESIDE,
            now.packed(),
        )
    });
}

#[test]
fn a_model_packed_before_anything_stood_beside_its_corners_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [5, 5];

    is_read_as_it_is_now(&[Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [
            says_how,
            without_the_last(BYTES_SINCE_ANYTHING_STOOD_BESIDE, now.packed()),
        ]
        .concat()
    });
}

#[test]
fn a_model_packed_before_meshes_had_hierarchies_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [6, 5];

    is_read_as_it_is_now(&[Ok, Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [
            says_how,
            without_the_last(BYTES_SINCE_HIERARCHIES, now.packed()),
        ]
        .concat()
    });
}

#[test]
fn a_model_packed_before_textures_had_edges_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [7, 5];

    is_read_as_it_is_now(&[Ok, Ok, Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [says_how, without_the_last(BYTES_SINCE_EDGES, now.packed())].concat()
    });
}

#[test]
fn a_model_packed_before_meshes_had_morphs_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [9, 5];

    is_read_as_it_is_now(&[Ok, Ok, Ok, Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [says_how, without_the_last(BYTES_SINCE_MORPHS, now.packed())].concat()
    });
}

#[test]
fn a_model_packed_before_any_was_cut_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [10, 5];

    is_read_as_it_is_now(&[Ok, Ok, Ok, Ok, Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [says_how, without_the_last(BYTES_OF_NO_CHIPS, now.packed())].concat()
    });
}

#[test]
fn a_model_packed_before_any_had_variants_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [11, 5];

    is_read_as_it_is_now(&[Ok, Ok, Ok, Ok, Ok, Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [
            says_how,
            without_the_last(BYTES_OF_NO_VARIANTS, now.packed()),
        ]
        .concat()
    });
}

#[test]
fn a_model_packed_before_any_had_dials_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [12, 5];

    is_read_as_it_is_now(&[Ok, Ok, Ok, Ok, Ok, Ok, Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [says_how, without_the_last(BYTES_OF_NO_DIALS, now.packed())].concat()
    });
}

#[test]
fn a_model_packed_before_its_meshes_were_pressed_is_read_all_the_same() {
    const COOKED_AS: [u32; 2] = [12, 5];

    is_read_as_it_is_now(&[Ok, Ok, Ok, Ok, Ok, Ok, Ok, Ok, Ok], |now| {
        let says_how = COOKED_AS.map(u32::to_le_bytes).concat();

        [says_how, without_the_last(BYTES_OF_NO_PAGES, now.packed())].concat()
    });
}

#[test]
fn a_model_in_a_pack_is_the_cooked_one() {
    let scratch = Scratch::made();
    let source = scratch.write("box.glb", &Plain::Box.as_glb());
    let library = Library::in_folder(scratch.path("library"));

    let loose = imported(&source, &library).expect("a model");

    let path = scratch.path("game.laurus");
    let texture = library.path_of_texture(&loose.it.textures[0]);
    let hash = texture
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a name");

    Pack::written(
        &path,
        &[
            Packing {
                name: "models/box.glb".to_owned(),
                from: library.path_of_model(&loose.name),
            },
            Packing {
                name: format!("cooked/textures/{hash}"),
                from: texture.clone(),
            },
        ],
    )
    .expect("a pack");

    let of_the_pack = Library::in_folder(path.join("cooked"));
    let packed = imported(&path.join("models/box.glb"), &of_the_pack).expect("a model");

    assert_eq!(packed.made, Made::Before);
    assert!(packed.it == loose.it);
    assert_eq!(
        of_the_pack.texture(&packed.it.textures[0]).ok(),
        library.texture(&loose.it.textures[0]).ok()
    );
    assert!(links_of(&source).expect("its links").is_empty());
}

#[test]
fn a_pack_without_stored_lengths_is_read_at_its_original_offsets() {
    let scratch = Scratch::made();
    let path = scratch.path("original.laurus");
    let bytes = counted();
    let mut index = Vec::new();

    index.extend_from_slice(&1u32.to_le_bytes());
    index.extend_from_slice(&4u64.to_le_bytes());
    index.extend_from_slice(b"long");
    index.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    index.extend_from_slice(&(3u64 * 32).to_le_bytes());

    for chunk in bytes.chunks(1 << 20) {
        index.extend_from_slice(blake3::hash(chunk).as_bytes());
    }

    write_stored(&path, Kind::Pack, &[], &index).expect("a first version index");

    let mut original = fs::read(&path).expect("header and index");

    original.extend_from_slice(&bytes);
    fs::write(&path, original).expect("the original pack");

    assert!(files::read(&path.join("long")).expect("all three chunks") == bytes);
}

#[test]
fn a_damaged_compressed_chunk_leaves_the_others_seekable() {
    let scratch = Scratch::made();
    let path = scratch.path("small.laurus");
    let long = counted();

    let written = Pack::written(&path, &[packing(&scratch, "long", &long)]).expect("a pack");

    assert!(written < (long.len() / 10) as u64);

    let mut bytes = fs::read(&path).expect("the pack");

    bytes[written as usize / 2] ^= 1;
    fs::write(&path, bytes).expect("one damaged chunk");

    let mut file = files::opened(&path.join("long")).expect("the index is still whole");
    let mut last = [0; 77];

    file.seek(SeekFrom::End(-77)).expect("the last chunk");
    file.read_exact(&mut last).expect("a short tail");

    assert_eq!(last, long[2 << 20..]);

    file.rewind().expect("the beginning");

    assert!(file.read_to_end(&mut Vec::new()).is_err());
}

#[test]
fn packs_laid_one_over_another_are_read_the_later_first_and_what_neither_holds_from_beneath() {
    let scratch = Scratch::made();
    let game = scratch.path("game.laurus");
    let earlier = scratch.path("earlier.laurus");
    let later = scratch.path("later.laurus");

    Pack::written(
        &game,
        &[
            packing(&scratch, "scenes/start.toml", b"of the game"),
            packing(&scratch, "models/tree.glb", b"the game's tree"),
        ],
    )
    .expect("a pack");
    Pack::written(
        &earlier,
        &[
            packing(&scratch, "models/tree.glb", b"an earlier tree"),
            packing(&scratch, "models/rock.glb", b"an earlier rock"),
        ],
    )
    .expect("a pack");
    Pack::written(
        &later,
        &[packing(&scratch, "models/tree.glb", b"a later tree")],
    )
    .expect("a pack");

    let laid = |pack: &PathBuf| Laying {
        under: PathBuf::new(),
        pack: pack.clone(),
    };
    let read = |file: &str| files::read_to_string(&game.join(file)).ok();

    assert_eq!(read("models/tree.glb").as_deref(), Some("the game's tree"));
    assert!(files::lay(&game, &[laid(&earlier), laid(&later)]).is_empty());
    assert_eq!(read("models/tree.glb").as_deref(), Some("a later tree"));
    assert_eq!(read("models/rock.glb").as_deref(), Some("an earlier rock"));
    assert_eq!(read("scenes/start.toml").as_deref(), Some("of the game"));
    assert_eq!(
        files::pack_around(&game.join("models/rock.glb")),
        Some(game.clone())
    );
    assert_eq!(read("models/bush.glb"), None);
    assert_eq!(files::laid_over(&game).len(), 2);
    assert_eq!(
        files::names_in(&game.join("models")),
        ["rock.glb", "tree.glb"].map(str::to_owned).into()
    );
    assert!(files::names_in(&game.join("models/tree.glb")).is_empty());
    assert_eq!(
        files::names_under(&game),
        ["models/rock.glb", "models/tree.glb", "scenes/start.toml"]
            .map(str::to_owned)
            .into()
    );
    assert_eq!(
        files::names_under(&game.join("models")),
        ["rock.glb", "tree.glb"].map(str::to_owned).into()
    );

    let refused = files::lay(&game, &[laid(&later), laid(&scratch.path("gone.laurus"))]);

    assert!(matches!(refused[..], [Error::Reading { .. }]));
    assert_eq!(read("models/rock.glb"), None);
    assert!(files::lay(&game, &[]).is_empty());
    assert_eq!(read("models/tree.glb").as_deref(), Some("the game's tree"));
    assert!(files::laid_over(&game).is_empty());
}

#[test]
fn a_pack_laid_under_a_name_is_read_as_a_folder_of_that_name_and_nowhere_else() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let forest = scratch.path("forest.laurus");

    fs::create_dir_all(project.join("models")).expect("a folder");
    fs::write(project.join("models/tree.glb"), b"the project's tree").expect("a file");
    Pack::written(
        &forest,
        &[packing(&scratch, "models/tree.glb", b"the forest's tree")],
    )
    .expect("a pack");

    let tree = project.join("packs/forest/models/tree.glb");

    assert!(!files::is_file(&tree));
    assert!(
        files::lay(
            &project,
            &[Laying {
                under: PathBuf::from("packs/forest"),
                pack: forest.clone(),
            }],
        )
        .is_empty()
    );
    assert_eq!(
        files::read_to_string(&tree).ok().as_deref(),
        Some("the forest's tree")
    );
    assert_eq!(
        files::read_to_string(&project.join("models/tree.glb"))
            .ok()
            .as_deref(),
        Some("the project's tree")
    );
    assert_eq!(
        files::pack_around(&tree),
        Some(project.join("packs/forest"))
    );
    assert_eq!(files::pack_around(&project.join("models/tree.glb")), None);

    fs::create_dir_all(project.join("packs/forest/models/deeper")).expect("a folder");
    fs::write(project.join("packs/forest/models/own.toml"), b"beside it").expect("a file");

    assert_eq!(
        files::names_in(&project.join("packs/forest/models")),
        ["own.toml", "tree.glb"].map(str::to_owned).into()
    );
    assert_eq!(
        files::names_in(&project.join("models")),
        ["tree.glb"].map(str::to_owned).into()
    );
    assert_eq!(
        files::names_under(&project),
        [
            "models/tree.glb",
            "packs/forest/models/own.toml",
            "packs/forest/models/tree.glb",
        ]
        .map(str::to_owned)
        .into()
    );
    assert_eq!(files::when_written(&tree), None);
    assert!(!files::is_file(
        &project.join("packs/forest/models/rock.glb")
    ));
    assert!(!files::is_file(
        &project.join("packs/forest/../forest/models/tree.glb")
    ));

    files::lay(&project, &[]);

    assert!(!files::is_file(&tree));
}

#[test]
fn what_lies_at_the_root_of_a_pack_is_listed_as_what_lies_deeper_is() {
    let scratch = Scratch::made();
    let pack = scratch.path("game.laurus");

    Pack::written(
        &pack,
        &[
            packing(&scratch, "voice.ogg", b"a voice"),
            packing(&scratch, "voice.de.ogg", b"a voice in German"),
            packing(&scratch, "sounds/bell.ogg", b"a bell"),
        ],
    )
    .expect("a pack");

    assert_eq!(
        files::names_in(&pack),
        ["voice.de.ogg", "voice.ogg"].map(str::to_owned).into()
    );
    assert_eq!(
        files::names_in(&pack.join("sounds")),
        ["bell.ogg"].map(str::to_owned).into()
    );
    assert_eq!(
        files::names_under(&pack),
        ["sounds/bell.ogg", "voice.de.ogg", "voice.ogg"]
            .map(str::to_owned)
            .into()
    );
}

#[test]
fn what_is_made_lies_over_every_pack_and_what_a_pack_is_laid_without_is_not_there() {
    let scratch = Scratch::made();
    let game = scratch.path("game.laurus");
    let over = scratch.path("over.laurus");

    for (pack, files) in [
        (
            &game,
            &[("a.toml", "the game's a"), ("b.toml", "the game's b")][..],
        ),
        (
            &over,
            &[
                ("a.toml", "a laid over"),
                ("b.toml", "b laid over"),
                ("code.slang", "code"),
            ],
        ),
    ] {
        let packed: Vec<Packing> = files
            .iter()
            .map(|(name, text)| packing(&scratch, name, text.as_bytes()))
            .collect();

        Pack::written(pack, &packed).expect("a pack");
    }

    let overlaid = || {
        vec![Overlaid {
            under: PathBuf::new(),
            pack: over.clone(),
            without: ["b.toml", "code.slang"].map(str::to_owned).into(),
        }]
    };
    let made = [("a.toml", "a made"), ("new.toml", "new")]
        .map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec()))
        .into();
    let read = |file: &str| files::read_to_string(&game.join(file)).ok();

    assert!(files::lay_with(&game, overlaid(), made).is_empty());
    assert_eq!(read("a.toml").as_deref(), Some("a made"));
    assert_eq!(read("b.toml").as_deref(), Some("the game's b"));
    assert_eq!(read("new.toml").as_deref(), Some("new"));
    assert_eq!(read("code.slang"), None);
    assert!(!files::is_file(&game.join("code.slang")));
    assert_eq!(
        files::names_under(&game),
        ["a.toml", "b.toml", "new.toml"].map(str::to_owned).into()
    );
    assert_eq!(files::bytes_of(&game.join("a.toml")).ok(), Some(6));

    assert!(files::lay_with(&game, overlaid(), [].into()).is_empty());
    assert_eq!(read("a.toml").as_deref(), Some("a laid over"));
    assert_eq!(read("new.toml"), None);
}

#[test]
fn packs_are_alike_by_what_counts_of_them_and_by_nothing_else() {
    let scratch = Scratch::made();

    let digest = |pack: &str, files: &[(&str, &str)]| {
        let path = scratch.path(pack);
        let packed: Vec<Packing> = files
            .iter()
            .map(|(name, text)| packing(&scratch, name, text.as_bytes()))
            .collect();

        Pack::written(&path, &packed).expect("a pack");

        Pack::opened(&path)
            .expect("a pack")
            .digest_of_all(|name| name != "wind.ogg")
    };

    let plain = digest("plain.laurus", &[("a.toml", "a")]);

    assert!(plain.is_some());
    assert_eq!(
        digest("heard.laurus", &[("a.toml", "a"), ("wind.ogg", "wind")]),
        plain
    );
    assert_ne!(digest("other.laurus", &[("a.toml", "b")]), plain);
    assert_ne!(digest("named.laurus", &[("b.toml", "a")]), plain);
    assert_eq!(digest("sound.laurus", &[("wind.ogg", "wind")]), None);
}

#[test]
fn a_folder_over_a_game_reads_what_it_lacks_from_the_game_and_its_own_first() {
    let scratch = Scratch::made();
    let game = scratch.path("beneath/game.laurus");
    let folder = scratch.path("a mod");

    Pack::written(
        &game,
        &[
            packing(&scratch, "project.toml", b"the game's"),
            packing(&scratch, "first.toml", b"as it is"),
            packing(&scratch, "scenes/yard.toml", b"a yard"),
            packing(&scratch, "scenes/lane.toml", b"a lane"),
        ],
    )
    .expect("a pack");

    for name in ["a mod/scenes", "beneath"] {
        fs::create_dir_all(scratch.path(name)).expect("a folder");
    }

    scratch.write("a mod/scenes/lane.toml", b"its own lane");
    scratch.write("a mod/project.toml", b"never heard of");

    let changes = scratch.write("a mod/first.changes.toml", b"changes");

    let made = BTreeMap::from([("first.toml".to_owned(), b"as changed".to_vec())]);

    files::lay_beneath(
        &folder,
        Some(Beneath {
            root: game.clone(),
            never_its_own: BTreeSet::from(["project.toml".to_owned()]),
            made: Arc::new(made),
            made_from: BTreeMap::from([("first.toml".to_owned(), changes)]),
        }),
    );

    let read = |name: &str| files::read_to_string(&folder.join(name)).ok();
    let lies = |name: &str| files::lies(&folder.join(name));
    let is_packed = |name: &str| files::pack_around(&folder.join(name)).is_some();
    let under = BTreeSet::from(
        [
            "first.changes.toml",
            "first.toml",
            "project.toml",
            "scenes/lane.toml",
            "scenes/yard.toml",
        ]
        .map(str::to_owned),
    );

    assert_eq!(read("project.toml").as_deref(), Some("the game's"));
    assert_eq!(read("first.toml").as_deref(), Some("as changed"));
    assert_eq!(read("scenes/yard.toml").as_deref(), Some("a yard"));
    assert_eq!(read("scenes/lane.toml").as_deref(), Some("its own lane"));
    assert_eq!(read("scenes/none.toml"), None);
    assert_eq!(read("../a mod/scenes/none.toml"), None);

    assert_eq!(lies("project.toml"), Some(Lies::Beneath));
    assert_eq!(lies("first.toml"), Some(Lies::Made));
    assert_eq!(lies("scenes/yard.toml"), Some(Lies::Beneath));
    assert_eq!(lies("scenes/lane.toml"), Some(Lies::InTheFolder));
    assert_eq!(lies("scenes/none.toml"), None);
    assert!(is_packed("scenes/yard.toml") && !is_packed("scenes/lane.toml"));
    assert!(!is_packed("first.toml") && !is_packed("") && !is_packed("scenes"));

    assert!(files::when_written(&folder.join("first.toml")).is_some());
    assert_eq!(files::when_written(&folder.join("scenes/yard.toml")), None);
    assert_eq!(files::names_under(&folder), under);
    assert_eq!(
        files::names_in(&folder.join("scenes")),
        BTreeSet::from(["lane.toml", "yard.toml"].map(str::to_owned))
    );

    assert_eq!(files::what_lies_beneath(&folder), Some(game.clone()));
    assert_eq!(
        files::folder_over_another(&folder.join("scenes/yard.toml")),
        Some(folder.clone())
    );
    assert_eq!(
        files::path_beneath(&folder.join("first.toml")),
        Some(game.join("first.toml"))
    );
    assert_eq!(files::path_beneath(&folder.join("none.toml")), None);

    files::lay_beneath(&folder, None);

    assert_eq!(read("first.toml"), None);
    assert_eq!(read("project.toml").as_deref(), Some("never heard of"));
}
