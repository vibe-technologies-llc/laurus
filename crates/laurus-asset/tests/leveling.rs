use std::{fs, path::Path};

use laurus_asset::{Error, Kind, Levels, Library, Role, Since, Step, Texture, write_stored};
use laurus_core::Coding;

use crate::{Scratch, importing::picture, in_one_piece};

const BYTES_OF_A_HEADER: usize = 56;
const VERSION_AT: usize = 12;
const COOKED_AS_AT: usize = BYTES_OF_A_HEADER;
const OF_TODAY: u32 = 3;
const NOT_SAID: [u8; 4] = [0; 4];
const SAID: [u8; 4] = [5, 0, 0, 0];
const NAME: [u8; 32] = [7; 32];

fn texture() -> Texture {
    Texture::from_source(&picture(|at| at as u8), Role::Colour).expect("a texture")
}

fn unstepped(bytes: Vec<u8>) -> laurus_asset::Result<Vec<u8>> {
    Ok(bytes)
}

fn version_of(path: &Path) -> u32 {
    let stored = fs::read(path).expect("a stored texture");

    u32::from_le_bytes(
        stored[VERSION_AT..VERSION_AT + 4]
            .try_into()
            .expect("four bytes"),
    )
}

fn cooked_as(path: &Path) -> [u8; 4] {
    let stored = fs::read(path).expect("a stored texture");

    stored[COOKED_AS_AT..COOKED_AS_AT + 4]
        .try_into()
        .expect("four bytes")
}

fn since(texture: &Texture, level: u32) -> Levels {
    texture.clone().since(Since::Level(level))
}

#[test]
fn a_texture_kept_in_one_piece_is_read_by_its_levels_and_kept_so_from_then_on() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let path = library.path_of_texture(&NAME);
    let texture = texture();
    let in_one_piece = in_one_piece(&texture);

    let shapes: [(&[Step], Vec<u8>, [u8; 4]); 2] = [
        (&[], in_one_piece.clone(), NOT_SAID),
        (&[unstepped], [&SAID, &in_one_piece[..]].concat(), SAID),
    ];

    for (steps, payload, said) in shapes {
        write_stored(&path, Kind::Texture, steps, &payload).expect("an older texture");

        let read = library
            .texture_since(&NAME, Since::Level(2))
            .expect("its coarser levels");

        assert_eq!(read, since(&texture, 2));
        assert_eq!(version_of(&path), OF_TODAY);
        assert_eq!(cooked_as(&path), said);

        for level in 0..texture.levels.len() as u32 {
            assert_eq!(
                library
                    .texture_since(&NAME, Since::Level(level))
                    .expect("its levels since"),
                since(&texture, level)
            );
        }

        assert_eq!(library.texture(&NAME).expect("all of it"), texture);
    }
}

#[test]
fn the_coarse_levels_are_read_whatever_became_of_the_finest() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let texture = texture();
    let path = library.path_of_texture(&NAME);

    write_stored(&path, Kind::Texture, &[], &in_one_piece(&texture)).expect("a texture");
    library.texture(&NAME).expect("a texture");

    let mut stored = fs::read(&path).expect("the bytes of it");

    *stored.last_mut().expect("some bytes") ^= 1;
    fs::write(&path, &stored).expect("a damaged texture");

    assert_eq!(
        library
            .texture_since(&NAME, Since::Level(1))
            .expect("what is not damaged"),
        since(&texture, 1)
    );
    assert!(matches!(
        library.texture_since(&NAME, Since::Level(0)),
        Err(Error::Damaged { .. })
    ));
}

#[test]
fn a_texture_damaged_anywhere_or_cut_short_is_refused_whole() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let path = library.path_of_texture(&NAME);

    write_stored(&path, Kind::Texture, &[], &in_one_piece(&texture())).expect("a texture");
    library.texture(&NAME).expect("a texture");

    let stored = fs::read(&path).expect("the bytes of it");
    let what_vouches = VERSION_AT + 4 + 8..COOKED_AS_AT + 4;

    for at in (0..stored.len()).filter(|at| !what_vouches.contains(at)) {
        let mut damaged = stored.clone();

        damaged[at] ^= 0x10;
        fs::write(&path, &damaged).expect("a damaged texture");

        assert!(library.texture(&NAME).is_err(), "byte {at}");
    }

    for length in (0..stored.len()).step_by(7) {
        fs::write(&path, &stored[..length]).expect("a texture cut short");

        assert!(library.texture(&NAME).is_err(), "{length} bytes");
    }
}

#[test]
fn levels_are_asked_for_by_their_number_or_by_their_sides_and_never_past_the_coarsest() {
    let levels = Coding::most_levels(1024, 256);

    for (since, wanted) in [
        (Since::Level(0), 0),
        (Since::Level(3), 3),
        (Since::Level(90), levels - 1),
        (Since::SidesOf(256), 2),
        (Since::SidesOf(300), 2),
        (Since::SidesOf(4096), 0),
        (Since::SidesOf(0), levels - 1),
    ] {
        assert_eq!(since.level_of((1024, 256), levels), wanted, "{since:?}");
    }

    assert_eq!(Since::SidesOf(256).level_of((4096, 4096), 1), 0);
}
