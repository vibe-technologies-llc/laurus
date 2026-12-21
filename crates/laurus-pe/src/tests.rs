use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    thread,
};

use super::*;

static SCRATCH: AtomicU32 = AtomicU32::new(0);

fn scratch() -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "laurus-pe-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&folder).expect("a fresh folder");

    folder
}

fn mapped(path: &Path) -> bool {
    let path = fs::canonicalize(path).expect("the image is there");

    module::loaded().iter().any(|module| module.path == path)
}

const CRAFTED_BASE: u64 = 0x7_4000_0000;
const CRAFTED_NAME: &str = "crafted.dll";
const SECTION_READ_EXECUTE: u32 = 0x6000_0020;

fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

fn crafted_bytes(dll_main_answers: u32) -> Vec<u8> {
    let mut file = vec![0u8; 0x400];

    put(&mut file, 0, b"MZ");
    put(&mut file, 0x3c, &0x40u32.to_le_bytes());
    put(&mut file, 0x40, b"PE\0\0");

    let coff = 0x44;

    put(&mut file, coff, &0x8664u16.to_le_bytes());
    put(&mut file, coff + 2, &1u16.to_le_bytes());
    put(&mut file, coff + 16, &240u16.to_le_bytes());
    put(&mut file, coff + 18, &0x2022u16.to_le_bytes());

    let optional = coff + 20;

    put(&mut file, optional, &0x020bu16.to_le_bytes());
    put(&mut file, optional + 16, &0x1000u32.to_le_bytes());
    put(&mut file, optional + 24, &CRAFTED_BASE.to_le_bytes());
    put(&mut file, optional + 32, &0x1000u32.to_le_bytes());
    put(&mut file, optional + 36, &0x200u32.to_le_bytes());
    put(&mut file, optional + 56, &0x2000u32.to_le_bytes());
    put(&mut file, optional + 60, &0x200u32.to_le_bytes());
    put(&mut file, optional + 108, &16u32.to_le_bytes());

    let directory = |index: usize| optional + 112 + index * 8;

    put(&mut file, directory(5), &0x1180u32.to_le_bytes());
    put(&mut file, directory(5) + 4, &20u32.to_le_bytes());
    put(&mut file, directory(9), &0x1040u32.to_le_bytes());
    put(&mut file, directory(9) + 4, &40u32.to_le_bytes());

    let table = optional + 240;

    put(&mut file, table, b".text\0\0\0");
    put(&mut file, table + 8, &0x200u32.to_le_bytes());
    put(&mut file, table + 12, &0x1000u32.to_le_bytes());
    put(&mut file, table + 16, &0x200u32.to_le_bytes());
    put(&mut file, table + 20, &0x200u32.to_le_bytes());
    put(&mut file, table + 36, &SECTION_READ_EXECUTE.to_le_bytes());

    let section = 0x200;
    let at = |rva: u64| (CRAFTED_BASE + rva).to_le_bytes();

    put(&mut file, section, &[0xb8]);
    put(&mut file, section + 1, &dll_main_answers.to_le_bytes());
    put(&mut file, section + 5, &[0xc3]);
    put(&mut file, section + 0x10, &[0xc3]);

    put(&mut file, section + 0x40, &at(0x1080));
    put(&mut file, section + 0x48, &at(0x1080));
    put(&mut file, section + 0x50, &at(0x1100));
    put(&mut file, section + 0x58, &at(0x1110));

    put(&mut file, section + 0x110, &at(0x1010));

    put(&mut file, section + 0x180, &0x1000u32.to_le_bytes());
    put(&mut file, section + 0x184, &20u32.to_le_bytes());

    for (slot, offset) in [0x040u16, 0x048, 0x050, 0x058, 0x110]
        .into_iter()
        .enumerate()
    {
        put(
            &mut file,
            section + 0x188 + slot * 2,
            &((10u16 << 12) | offset).to_le_bytes(),
        );
    }

    file
}

struct Crafted {
    path: PathBuf,
    pin: Pin,
}

impl Crafted {
    fn answering(dll_main_answers: u32) -> Self {
        let bytes = crafted_bytes(dll_main_answers);
        let path = scratch().join(CRAFTED_NAME);

        fs::write(&path, &bytes).expect("the crafted image is written");

        Self {
            path,
            pin: Pin {
                name: CRAFTED_NAME,
                digest: Digest::of(&bytes),
            },
        }
    }

    fn altered(self) -> Self {
        let mut bytes = fs::read(&self.path).expect("the crafted image");

        bytes.push(0);

        fs::write(&self.path, bytes).expect("the altered image is written");

        self
    }

    fn loaded(&self) -> Result<Library> {
        Library::pinned(&self.path, &[self.pin])
    }
}

impl Drop for Crafted {
    fn drop(&mut self) {
        let folder = self.path.parent().expect("a folder of its own");

        let _ = fs::remove_dir_all(folder);
    }
}

#[test]
fn error_stays_small_enough_for_result_large_err() {
    assert!(size_of::<Error>() <= 128);
}

#[test]
fn a_digest_reads_back_as_it_is_written() {
    let digest = Digest::of(b"laurus");

    assert_eq!(Digest::written(&digest.to_string()), digest);
    assert_ne!(Digest::of(b"hans"), digest);
}

#[test]
fn a_thread_index_in_a_read_only_section_is_written_before_the_section_is_protected() {
    let crafted = Crafted::answering(1);

    let library = crafted
        .loaded()
        .expect("the image is mapped, protected and started");

    assert!(mapped(library.path()));
}

#[test]
fn an_image_that_refuses_to_start_leaves_nothing_for_a_later_thread_to_run() {
    let crafted = Crafted::answering(0);

    let refused = crafted.loaded();

    assert!(
        matches!(&refused, Err(Error::Refused { .. })),
        "{refused:?}"
    );
    assert!(!mapped(&crafted.path));

    thread::spawn(|| enter().expect("a fresh thread enters"))
        .join()
        .expect("nothing is run where the image was");
}

#[test]
fn an_altered_image_is_refused_before_it_is_mapped() {
    let crafted = Crafted::answering(1).altered();

    let refused = crafted.loaded();

    assert!(
        matches!(&refused, Err(Error::Altered { expected, .. }) if *expected == crafted.pin.digest),
        "{refused:?}"
    );
    assert!(!mapped(&crafted.path));
}

#[test]
fn an_image_no_pin_names_is_refused_before_it_is_mapped() {
    let crafted = Crafted::answering(1);
    let planted = crafted.path.with_file_name("planted.dll");

    fs::copy(&crafted.path, &planted).expect("a copy under another name");

    let refused = Library::pinned(&planted, &[crafted.pin]);

    assert!(
        matches!(&refused, Err(Error::Unpinned { .. })),
        "{refused:?}"
    );
    assert!(!mapped(&planted));
}

#[test]
fn an_image_asked_for_by_another_is_held_to_the_pins_of_what_is_loaded() {
    let crafted = Crafted::answering(1);

    let refused = module::load_requested(&crafted.path).err();

    assert!(
        matches!(refused, Some(Error::Unpinned { .. })),
        "{refused:?}"
    );

    let _library = crafted.loaded().expect("the image is pinned");

    let altered = Crafted::answering(1).altered();
    let refused = module::load_requested(&altered.path).err();

    assert!(
        matches!(refused, Some(Error::Altered { .. })),
        "{refused:?}"
    );
    assert!(!mapped(&altered.path));
}

#[test]
fn a_library_of_this_system_is_vouched_for_by_its_digest_and_by_nothing_less() {
    let crafted = Crafted::answering(1);
    let missing = crafted.path.with_file_name("missing.so");

    let known = vouched(&crafted.path, &[crafted.pin]);
    let unknown = vouched(&missing, &[crafted.pin]);

    assert_eq!(
        known.expect("the file is pinned"),
        fs::canonicalize(&crafted.path).expect("a path")
    );
    assert!(matches!(unknown, Err(Error::Read { .. })), "{unknown:?}");

    let altered = crafted.altered();
    let refused = vouched(&altered.path, &[altered.pin]);

    assert!(matches!(refused, Err(Error::Altered { .. })), "{refused:?}");
    assert!(!mapped(&altered.path));
}
