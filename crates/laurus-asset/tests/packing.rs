use std::{
    fs,
    io::{Read as _, Seek as _, SeekFrom},
};

use laurus_asset::{
    Error, Kind, Library, Made, Model, Pack, Packing, Plain, Step, files, imported, links_of,
    write_stored,
};

use crate::{
    BYTES_SINCE_ANYTHING_STOOD_BESIDE, BYTES_SINCE_EDGES, BYTES_SINCE_HIERARCHIES, Scratch,
    in_no_hierarchies,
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

    let of_another_byte = altered("byte.laurus", &|bytes| bytes[last] ^= 1);
    let of_another_index = altered("index.laurus", &|bytes| bytes[70] ^= 1);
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
