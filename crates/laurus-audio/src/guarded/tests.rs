use std::io::{Cursor, Read};

use super::{Guarded, setup::is_sound};
use crate::{Clip, Error};

const VORBIS: &[u8] = include_bytes!("../../../../scenes/sounds/tap.ogg");

#[derive(Default)]
struct Written(Vec<bool>);

struct Book {
    dimensions: u32,
    entries: u32,
    is_used: bool,
    values: Option<usize>,
}

const A_BOOK: Book = Book {
    dimensions: 1,
    entries: 2,
    is_used: true,
    values: None,
};

impl Written {
    fn with(mut self, value: u32, count: u32) -> Self {
        self.0.extend((0..count).map(|bit| value >> bit & 1 == 1));
        self
    }

    fn with_nothing_in(mut self, count: usize) -> Self {
        self.0.resize(self.0.len() + count, false);
        self
    }

    fn with_book(self, book: &Book) -> Self {
        let mut written = self
            .with(0x56_43_42, 24)
            .with(book.dimensions, 16)
            .with(book.entries, 24)
            .with(0, 1)
            .with(1, 1);

        for _ in 0..book.entries {
            written = if book.is_used {
                written.with(1, 1).with(0, 5)
            } else {
                written.with(0, 1)
            };
        }

        match book.values {
            Some(values) => written
                .with(1, 4)
                .with_nothing_in(64)
                .with(15, 4)
                .with_nothing_in(1 + 16 * values),
            None => written.with(0, 4),
        }
    }

    fn begun_with(book: &Book) -> Self {
        Self::default()
            .with(0, 8)
            .with_book(book)
            .with(0, 6)
            .with(0, 16)
            .with(0, 6)
    }

    fn with_a_floor_of_points(self, points: [u32; 2]) -> Self {
        self.with(1, 16)
            .with(1, 5)
            .with(0, 4)
            .with(1, 3)
            .with(0, 2)
            .with(0, 8)
            .with(0, 2)
            .with(7, 4)
            .with(points[0], 7)
            .with(points[1], 7)
    }

    fn with_a_floor_of_coefficients(self, books: u32) -> Self {
        self.with(0, 16)
            .with(8, 8)
            .with(48_000, 16)
            .with(256, 16)
            .with(6, 6)
            .with(100, 8)
            .with(books - 1, 4)
            .with_nothing_in(books as usize * 8)
    }

    fn bytes(&self) -> Vec<u8> {
        self.0
            .chunks(8)
            .map(|bits| {
                bits.iter()
                    .enumerate()
                    .fold(0, |byte, (at, bit)| byte | u8::from(*bit) << at)
            })
            .collect()
    }
}

fn setup_of(book: &Book) -> Vec<u8> {
    Written::begun_with(book)
        .with_a_floor_of_points([3, 60])
        .bytes()
}

fn read_through(bytes: &[u8]) -> crate::Result<Vec<u8>> {
    let mut guarded = Guarded::around(Box::new(Cursor::new(bytes.to_vec())))?;
    let mut read = Vec::new();

    guarded.read_to_end(&mut read).expect("bytes in memory");
    Ok(read)
}

fn where_it_sets_itself_up(bytes: &[u8]) -> usize {
    bytes
        .windows(7)
        .position(|at| at == b"\x05vorbis")
        .expect("a setup")
}

#[test]
fn a_book_the_decoder_could_not_look_into_is_refused() {
    let lattice = |dimensions, entries, values| Book {
        dimensions,
        entries,
        values: Some(values),
        ..A_BOOK
    };

    assert!(is_sound(&setup_of(&A_BOOK)));
    assert!(is_sound(&setup_of(&lattice(1, 8, 8))));
    assert!(is_sound(&setup_of(&lattice(3, 8, 2))));

    assert!(!is_sound(&setup_of(&lattice(0, 8, 0))));
    assert!(!is_sound(&setup_of(&Book {
        entries: 0,
        ..A_BOOK
    })));
    assert!(!is_sound(&setup_of(&Book {
        is_used: false,
        ..A_BOOK
    })));
}

#[test]
fn a_floor_with_two_points_in_one_place_is_refused() {
    let floor = |points| {
        is_sound(
            &Written::begun_with(&A_BOOK)
                .with_a_floor_of_points(points)
                .bytes(),
        )
    };

    assert!(floor([3, 60]));
    assert!(!floor([0, 60]));
    assert!(!floor([3, 0]));
}

#[test]
fn a_floor_that_could_name_a_book_past_its_list_is_refused() {
    let floor = |books| {
        is_sound(
            &Written::begun_with(&A_BOOK)
                .with_a_floor_of_coefficients(books)
                .bytes(),
        )
    };

    assert!(floor(1));
    assert!(floor(15));
    assert!(!floor(16));
}

#[test]
fn a_setup_that_breaks_off_is_refused() {
    let setup = setup_of(&A_BOOK);

    assert!((0..setup.len()).all(|kept| !is_sound(&setup[..kept])));
}

#[test]
fn a_sound_file_is_read_through_the_guard_as_it_is() {
    assert_eq!(read_through(VORBIS).unwrap(), VORBIS);
    assert_eq!(read_through(b"no Ogg file").unwrap(), b"no Ogg file");
}

#[test]
fn a_sound_ends_where_another_begins_that_nobody_looked_at() {
    let twice = [VORBIS, VORBIS].concat();

    let once = Clip::read(VORBIS.to_vec(), Some("ogg")).unwrap();
    let heard = Clip::read(twice.clone(), Some("ogg")).unwrap();

    assert_eq!(read_through(&twice).unwrap(), VORBIS);
    assert_eq!(heard.frames(), once.frames());
}

#[test]
fn a_sound_whose_setup_is_damaged_is_refused() {
    let mut damaged = VORBIS.to_vec();
    let at = where_it_sets_itself_up(VORBIS);

    damaged[at + 8] ^= 1;

    let refused = Clip::read(damaged, Some("ogg")).err().unwrap();

    assert!(matches!(refused, Error::DamagedHeaders));
}
