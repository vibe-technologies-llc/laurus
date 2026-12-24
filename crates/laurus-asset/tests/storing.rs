use std::{fs, io, path::Path};

use laurus_asset::{Error, Kind, Result, Step, read_stored, write_a_folder_through, write_stored};

use crate::Scratch;

fn one_more(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    bytes.push(1);

    Ok(bytes)
}

fn doubled(bytes: Vec<u8>) -> Result<Vec<u8>> {
    Ok(bytes.repeat(2))
}

const ORIGINAL: &[Step] = &[];
const LATER: &[Step] = &[one_more];
const LATEST: &[Step] = &[one_more, doubled];

#[test]
fn each_older_shape_goes_through_every_step_since_and_the_newest_through_none() {
    let scratch = Scratch::made();
    let path = scratch.path("kept");

    for (written_with, wanted) in [
        (ORIGINAL, vec![7, 1, 7, 1]),
        (LATER, vec![7, 7]),
        (LATEST, vec![7]),
    ] {
        write_stored(&path, Kind::Model, written_with, &[7]).expect("a stored file");

        assert_eq!(
            read_stored(&path, Kind::Model, LATEST).expect("what was stored"),
            wanted
        );
    }
}

#[test]
fn what_is_not_what_was_stored_is_said_to_be_so() {
    let scratch = Scratch::made();
    let path = scratch.path("kept");

    write_stored(&path, Kind::Texture, LATER, &[1, 2, 3]).expect("a stored file");

    let stored = fs::read(&path).expect("the bytes of it");

    assert!(matches!(
        read_stored(&path, Kind::Model, LATER),
        Err(Error::OfAnotherKind { .. })
    ));
    assert!(matches!(
        read_stored(&path, Kind::Texture, ORIGINAL),
        Err(Error::FromTheFuture {
            held: 2,
            known: 1,
            ..
        })
    ));

    for at in 0..stored.len() {
        let mut damaged = stored.clone();

        damaged[at] ^= 0x10;

        let path = scratch.write("damaged", &damaged);

        assert!(
            read_stored(&path, Kind::Texture, LATER).is_err(),
            "byte {at}"
        );
        assert!(read_stored(&scratch.write("short", &stored[..at]), Kind::Texture, LATER).is_err());
    }
}

#[test]
fn nothing_is_left_beside_what_is_written() {
    let scratch = Scratch::made();
    let path = scratch.path("kept");

    write_stored(&path, Kind::Model, ORIGINAL, &[1]).expect("a stored file");
    write_stored(&path, Kind::Model, ORIGINAL, &[2]).expect("one over it");

    let beside = fs::read_dir(scratch.path("")).expect("the folder").count();

    assert_eq!(beside, 1);
    assert_eq!(
        read_stored(&path, Kind::Model, ORIGINAL).expect("the later one"),
        [2]
    );
}

#[test]
fn a_folder_is_there_whole_or_not_at_all() {
    let scratch = Scratch::made();
    let path = scratch.path("kept");
    let one_of_two = |folder: &Path| fs::write(folder.join("one"), [1]);

    let broken = write_a_folder_through(&path, |folder| {
        one_of_two(folder).and(Err(io::ErrorKind::StorageFull.into()))
    });
    let left = fs::read_dir(scratch.path("")).expect("the folder").count();

    assert!(matches!(broken, Err(Error::Writing { path: of, .. }) if of == path));
    assert_eq!(left, 0);

    write_a_folder_through(&path, |folder| {
        one_of_two(folder)?;
        fs::write(folder.join("other"), [2])
    })
    .expect("a whole folder");

    let beside = fs::read_dir(scratch.path("")).expect("the folder").count();

    assert_eq!(beside, 1);
    assert_eq!(fs::read_dir(&path).expect("what was written").count(), 2);
}
