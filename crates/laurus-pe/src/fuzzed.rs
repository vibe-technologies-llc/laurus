use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    image::{
        self, DirectoryKind, Headers, ImageError,
        tests::{IMAGE_BASE, fixture},
    },
    map::Mapping,
    shim::version::{ROOM_FOR_EACH_BYTE, narrowed, query},
};

const MEMORY: u64 = image::MAX_IMAGE_BYTES as u64 + (256 << 20);
const DIRECTORIES: usize = 0x44 + 20 + 112;
const SECTION: usize = DIRECTORIES + 16 * 8;
const PUT_AT: usize = 0x600;
const MAPPED_FROM: usize = 0x1000 - 0x200;
const ASKED: [&str; 4] = [
    "\\",
    "\\StringFileInfo\\040904b0\\FileVersion",
    "\\StringFileInfo",
    "\\VarFileInfo\\Translation",
];

fn rva(at: usize) -> u32 {
    (at + MAPPED_FROM) as u32
}

fn address(at: usize) -> u64 {
    IMAGE_BASE + u64::from(rva(at))
}

fn put(file: &mut [u8], at: usize, value: &[u8]) {
    file[at..at + value.len()].copy_from_slice(value);
}

fn numbers<const N: usize>(numbers: [u32; N]) -> Vec<u8> {
    numbers.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn addresses<const N: usize>(addresses: [u64; N]) -> Vec<u8> {
    addresses.into_iter().flat_map(u64::to_le_bytes).collect()
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn padded(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes
}

fn told(key: &str, is_text: bool, value: &[u8], below: &[Vec<u8>]) -> Vec<u8> {
    let units = value.len() / if is_text { 2 } else { 1 };

    let mut node = [0, units as u16, u16::from(is_text)]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<u8>>();

    node.extend(wide(key));
    node = padded(node);
    node.extend(value);

    for child in below {
        node = padded(node);
        node.extend(child);
    }

    let length = node.len() as u16;

    put(&mut node, 0, &length.to_le_bytes());
    node
}

fn version() -> Vec<u8> {
    let strings = told(
        "040904b0",
        true,
        &[],
        &[
            told("CompanyName", true, &wide("Ünïcode 株式会社"), &[]),
            told("FileVersion", true, &wide("4.0.3.604"), &[]),
        ],
    );
    let languages = told("Translation", false, &[9, 4, 0xb0, 4], &[]);

    told(
        "VS_VERSION_INFO",
        false,
        &[0x5a; 52],
        &[
            told("StringFileInfo", true, &[], &[strings]),
            told("VarFileInfo", true, &[], &[languages]),
        ],
    )
}

fn library() -> Vec<u8> {
    const THREADS: usize = PUT_AT;
    const CALLBACKS: usize = THREADS + 0x40;
    const DELAYED: usize = THREADS + 0x60;
    const TABLE: usize = THREADS + 0xa0;
    const NAMES: usize = THREADS + 0xc0;
    const RESOURCES: usize = THREADS + 0x100;
    const VERSION: usize = THREADS + 0x180;

    let version = version();
    let mut file = fixture();
    let end = (VERSION + version.len()).next_multiple_of(0x200);

    file.resize(end, 0);

    let mut directory = |kind: DirectoryKind, at: usize, size: u32| {
        put(
            &mut file,
            DIRECTORIES + kind as usize * 8,
            &numbers([rva(at), size]),
        );
    };

    directory(DirectoryKind::Resource, RESOURCES, 0x80);
    directory(DirectoryKind::Tls, THREADS, 40);
    directory(DirectoryKind::DelayImport, DELAYED, 64);

    let section_size = (end - 0x200) as u32;

    put(&mut file, SECTION + 8, &section_size.to_le_bytes());
    put(&mut file, SECTION + 16, &section_size.to_le_bytes());

    put(
        &mut file,
        THREADS,
        &addresses([
            address(NAMES),
            address(NAMES + 8),
            address(CALLBACKS + 24),
            address(CALLBACKS),
            64,
        ]),
    );
    put(
        &mut file,
        CALLBACKS,
        &addresses([address(0x200), address(0x210)]),
    );
    put(
        &mut file,
        DELAYED,
        &numbers([1, rva(NAMES), 0, rva(TABLE), rva(TABLE), 0, 0, 0]),
    );
    put(
        &mut file,
        TABLE,
        &addresses([u64::from(rva(NAMES + 0x10)), (1 << 63) | 3]),
    );
    put(&mut file, NAMES, b"version.dll\0");
    put(&mut file, NAMES + 0x12, b"VerQueryValueA\0");

    let folder = |id: u32, below: u32| numbers([0, 0, 0, 1 << 16, id, below]);

    put(&mut file, RESOURCES, &folder(16, (1 << 31) | 0x18));
    put(&mut file, RESOURCES + 0x18, &folder(1, (1 << 31) | 0x30));
    put(&mut file, RESOURCES + 0x30, &folder(0x409, 0x48));
    put(
        &mut file,
        RESOURCES + 0x48,
        &numbers([rva(VERSION), version.len() as u32, 0, 0]),
    );
    put(&mut file, VERSION, &version);

    file
}

fn read_whole(image: &mut [u8], headers: &Headers, base: u64) -> Result<(), ImageError> {
    let size = image.len();

    if let Some(directory) = headers.directory(DirectoryKind::Relocation) {
        image::relocate(image, directory, base.wrapping_sub(headers.image_base))?;
    }

    if let Some(directory) = headers.directory(DirectoryKind::Export) {
        let exports = image::exports(image, directory)?;

        assert!(exports.iter().all(|export| (export.rva as usize) < size));
    }

    if let Some(directory) = headers.directory(DirectoryKind::Resource)
        && let Some(block) = image::version_resource(image, directory)
    {
        assert!(block.len() <= size);
    }

    for (kind, imports) in [
        (
            DirectoryKind::Import,
            image::imports as fn(&[u8], _) -> Result<_, _>,
        ),
        (DirectoryKind::DelayImport, image::delay_imports),
    ] {
        let Some(directory) = headers.directory(kind) else {
            continue;
        };

        for import in imports(image, directory)?
            .iter()
            .flat_map(|library| &library.imports)
        {
            image::write(image, import.slot as usize, [0x5a; 8])?;
        }
    }

    if let Some(directory) = headers.directory(DirectoryKind::Tls) {
        let tls = image::tls(image, directory)?;

        for callback in image::tls_callbacks(image, &tls, base)? {
            assert!((base..base + size as u64).contains(&callback));
        }

        if let Some(at) = image::tls_index_slot(image, &tls, base)? {
            image::write(image, at, [0; 4])?;
        }
    }

    Ok(())
}

#[test]
fn a_library_of_any_bytes_is_mapped_and_read_within_itself_or_refused() {
    Fuzzer::of_bytes([fixture(), library()])
        .within(MEMORY)
        .each(|bytes| {
            let headers = match image::headers(bytes) {
                Ok(headers) => headers,
                Err(refused) => return Verdict::refused_for(&refused),
            };

            let Ok(mut mapping) =
                Mapping::reserve(headers.image_base, headers.size_of_image as usize)
            else {
                return Verdict::REFUSED;
            };
            let base = mapping.base() as u64;

            let read = image::lay_out(bytes, &headers, mapping.bytes())
                .and_then(|()| read_whole(mapping.bytes(), &headers, base));

            if read.is_ok() {
                mapping
                    .protect(&headers)
                    .expect("what is mapped is protected");
            }

            Verdict::of(&read)
        });
}

#[test]
fn the_version_a_library_of_any_bytes_tells_is_found_within_it_and_narrowed_into_its_room() {
    Fuzzer::of_bytes([version()]).each(|bytes| {
        let mut told = 0;

        for path in ASKED {
            let Some((value, is_text)) = query(bytes, path) else {
                continue;
            };

            told += 1;

            assert!(value.start <= value.end && value.end <= bytes.len());

            if is_text && let Some(narrowed) = narrowed(bytes, value) {
                let end = narrowed.at + narrowed.text.len() + 1;

                assert!(narrowed.at >= bytes.len());
                assert!(end <= bytes.len() * ROOM_FOR_EACH_BYTE);
            }
        }

        match told {
            0 => Verdict::REFUSED,
            told if told == ASKED.len() => Verdict::Taken,
            told => Verdict::Refused(told as u64),
        }
    });
}

#[test]
fn the_library_broken_input_begins_from_tells_its_version_and_imports_late() {
    let (headers, image) = image::flatten(&library()).expect("a library");
    let directory = |kind| headers.directory(kind).expect("declared");

    let block = image::version_resource(&image, directory(DirectoryKind::Resource));
    let late = image::delay_imports(&image, directory(DirectoryKind::DelayImport));

    assert_eq!(block, Some(&*version()));
    assert_eq!(late.expect("imports")[0].imports.len(), 2);
}
