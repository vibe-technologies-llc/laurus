use std::{
    collections::BTreeMap,
    fs,
    io::Read as _,
    path::{Path, PathBuf},
};

use laurus_asset::{Earlier, Error, Kind, Layout, Pack, Packing, Written, files, write_stored};

use crate::Scratch;

fn noise(seed: u32, bytes: usize) -> Vec<u8> {
    let mut noise = vec![0; bytes];

    blake3::Hasher::new()
        .update(&seed.to_le_bytes())
        .finalize_xof()
        .fill(&mut noise);

    noise
}

struct Game {
    scratch: Scratch,
    files: BTreeMap<String, PathBuf>,
}

impl Game {
    fn of(many: u32) -> Self {
        let mut game = Self {
            scratch: Scratch::made(),
            files: BTreeMap::new(),
        };

        for number in 0..many {
            game.holds(
                &format!("{number:03}.bin"),
                &noise(number, 3_000 + (number as usize * 911) % 9_000),
            );
        }

        game
    }

    fn holds(&mut self, name: &str, bytes: &[u8]) {
        let path = self.scratch.write(name, bytes);

        self.files.insert(name.to_owned(), path);
    }

    fn packing(&self) -> Vec<Packing> {
        self.files
            .iter()
            .map(|(name, from)| Packing {
                name: name.clone(),
                from: from.clone(),
            })
            .collect()
    }

    fn exported(&self, into: &Path, layout: Layout) -> Written {
        Pack::written_after(into, &self.packing(), layout).expect("a pack")
    }

    fn is_read_whole_from(&self, path: &Path) -> Pack {
        let pack = Pack::opened(path).expect("a pack");

        assert_eq!(pack.names().count(), self.files.len());

        for (name, from) in &self.files {
            let mut bytes = Vec::new();

            pack.file(name)
                .and_then(|mut file| file.read_to_end(&mut bytes))
                .expect("a file of the pack");

            assert_eq!(bytes, fs::read(from).expect("a file"), "{name}");
        }

        pack
    }
}

fn new_bytes(written: &Written) -> u64 {
    match &written.earlier {
        Earlier::Compared(moved) => moved.bytes,
        other => panic!("{other:?}"),
    }
}

#[test]
fn ten_updates_in_a_row_are_each_whole_with_few_holes() {
    let mut game = Game::of(200);

    let path = game.scratch.path("game.laurus");

    game.exported(&path, Layout::Kept);

    for update in 0..10 {
        for number in 0..6 {
            let at = (update * 31 + number * 17) % 200;

            game.holds(
                &format!("{at:03}.bin"),
                &noise(
                    1_000 * update + number,
                    2_000 + (at as usize * 577) % 11_000,
                ),
            );
        }

        game.holds(&format!("new-{update}.bin"), &noise(5_000 + update, 4_000));
        game.files.remove(&format!("{:03}.bin", 190 - update));

        let written = game.exported(&path, Layout::Kept);
        let pack = game.is_read_whole_from(&path);

        assert!(pack.bytes_in_holes() * 8 <= written.bytes, "{update}");
        assert!(new_bytes(&written) < written.bytes / 4, "{update}");
    }
}

#[test]
fn what_is_kept_is_found_again_under_another_name_and_not_sent_twice() {
    let mut game = Game::of(40);

    let path = game.scratch.path("game.laurus");

    game.exported(&path, Layout::Kept);

    let bytes = fs::read(&game.files["007.bin"]).expect("a file");

    game.files.remove("007.bin");
    game.holds("renamed.bin", &bytes);

    let written = game.exported(&path, Layout::Kept);

    assert!(new_bytes(&written) < 4_000);

    game.is_read_whole_from(&path);
}

#[test]
fn a_file_of_several_chunks_that_grew_keeps_those_that_did_not_change() {
    let mut game = Game::of(10);

    let path = game.scratch.path("game.laurus");
    let mut long = noise(1, (4 << 20) + 100);

    game.holds("long.bin", &long);
    game.holds("zz.bin", &noise(2, 30_000));
    game.exported(&path, Layout::Kept);

    long.extend_from_slice(&noise(3, 500));
    game.holds("long.bin", &long);

    let written = game.exported(&path, Layout::Kept);

    assert!(new_bytes(&written) < 10_000);

    game.is_read_whole_from(&path);
}

#[test]
fn a_pack_of_the_same_files_is_the_same_bytes_wherever_and_whenever_it_is_written() {
    let game = Game::of(60);
    let one = game.scratch.path("one.laurus");
    let other = game.scratch.path("deeper/other.laurus");

    game.exported(&one, Layout::Kept);
    game.exported(&other, Layout::Anew);

    let bytes = fs::read(&one).expect("a pack");

    assert_eq!(bytes, fs::read(&other).expect("a pack"));

    let written = game.exported(&one, Layout::Kept);

    assert_eq!(new_bytes(&written), 0);
    assert_eq!(bytes, fs::read(&one).expect("a pack"));
}

#[test]
fn an_earlier_pack_that_cannot_be_read_is_passed_over() {
    let game = Game::of(20);
    let path = game.scratch.path("game.laurus");
    let fresh = game.scratch.path("fresh.laurus");

    assert!(matches!(
        game.exported(&fresh, Layout::Kept).earlier,
        Earlier::Missing
    ));

    let whole = fs::read(&fresh).expect("a pack");
    let mut of_another_version = whole.clone();

    of_another_version[12..16].copy_from_slice(&90u32.to_le_bytes());

    let mut overlapping = vec![0; 4];

    overlapping.extend_from_slice(&whole);

    for (left, earlier) in [
        ("cut short", &whole[..whole.len() - 7]),
        ("junk", b"nothing of the sort, and long enough".as_slice()),
        ("empty", b"".as_slice()),
        ("of another version", &of_another_version),
        ("shifted", &overlapping),
    ] {
        fs::write(&path, earlier).expect("what was left");

        let written = game.exported(&path, Layout::Kept);

        assert!(
            matches!(written.earlier, Earlier::PassedOver(_)),
            "{left}: {:?}",
            written.earlier
        );
        assert_eq!(fs::read(&path).expect("a pack"), whole, "{left}");
    }
}

#[test]
fn a_hand_made_earlier_pack_with_a_vast_hole_is_closed_up() {
    let game = Game::of(20);
    let path = game.scratch.path("game.laurus");

    game.exported(&path, Layout::Kept);

    let whole = fs::read(&path).expect("a pack");
    let index_at =
        whole.len() - u64::from_le_bytes(whole[16..24].try_into().expect("eight")) as usize;

    let mut apart = whole[..index_at].to_vec();

    apart.resize(index_at + (1 << 20), 0);
    apart.extend_from_slice(&whole[index_at..]);

    fs::write(&path, apart).expect("a pack with a hole before its index");

    let written = game.exported(&path, Layout::Kept);

    assert!(matches!(
        written.earlier,
        Earlier::PassedOver(Error::Damaged { .. })
    ));
    assert_eq!(fs::read(&path).expect("a pack"), whole);
}

#[test]
fn a_pack_whose_index_lies_after_its_header_is_read_and_its_files_stay_where_they_lay() {
    let mut game = Game::of(0);

    let path = game.scratch.path("game.laurus");
    let bytes = noise(9, 50_000);
    let mut index = Vec::new();

    index.extend_from_slice(&1u32.to_le_bytes());
    index.extend_from_slice(&5u64.to_le_bytes());
    index.extend_from_slice(b"a.bin");
    index.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    index.extend_from_slice(&1u32.to_le_bytes());
    index.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    index.extend_from_slice(blake3::hash(&bytes).as_bytes());

    write_stored(&path, Kind::Pack, &[|index| Ok(index)], &index).expect("a second version");

    let mut earlier = fs::read(&path).expect("header and index");

    let lay_at = earlier.len();

    earlier.extend_from_slice(&bytes);
    fs::write(&path, earlier).expect("the earlier pack");

    game.holds("a.bin", &bytes);

    assert_eq!(files::read(&path.join("a.bin")).ok(), Some(bytes.clone()));

    game.exported(&path, Layout::Kept);

    let now = fs::read(&path).expect("a pack");

    assert_eq!(now[lay_at..lay_at + bytes.len()], bytes);

    game.is_read_whole_from(&path);
}
