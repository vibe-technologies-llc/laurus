use super::*;

pub const IMAGE_BASE: u64 = 0x1_8000_0000;
const SECTION_RVA: u32 = 0x1000;
const SECTION_OFFSET: usize = 0x200;
const SECTION_SIZE: usize = 0x400;

const EXPORTS: usize = 0x000;
const RELOCATIONS: usize = 0x100;
const IMPORTS: usize = 0x200;
const POINTER: usize = 0x300;

fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

fn rva(offset: usize) -> u32 {
    SECTION_RVA + offset as u32
}

pub fn fixture() -> Vec<u8> {
    let mut file = vec![0u8; SECTION_OFFSET + SECTION_SIZE];

    put(&mut file, 0, &DOS_MAGIC.to_le_bytes());
    put(&mut file, 0x3c, &0x40u32.to_le_bytes());
    put(&mut file, 0x40, &PE_SIGNATURE.to_le_bytes());

    let coff = 0x44;

    put(&mut file, coff, &MACHINE_AMD64.to_le_bytes());
    put(&mut file, coff + 2, &1u16.to_le_bytes());
    put(&mut file, coff + 16, &240u16.to_le_bytes());

    let optional = coff + 20;

    put(&mut file, optional, &PE32_PLUS.to_le_bytes());
    put(&mut file, optional + 16, &0x1010u32.to_le_bytes());
    put(&mut file, optional + 24, &IMAGE_BASE.to_le_bytes());
    put(&mut file, optional + 32, &0x1000u32.to_le_bytes());
    put(&mut file, optional + 56, &0x2000u32.to_le_bytes());
    put(
        &mut file,
        optional + 60,
        &(SECTION_OFFSET as u32).to_le_bytes(),
    );
    put(&mut file, optional + 108, &16u32.to_le_bytes());

    let directory = |index: usize| optional + 112 + index * 8;

    put(&mut file, directory(0), &rva(EXPORTS).to_le_bytes());
    put(&mut file, directory(0) + 4, &0x80u32.to_le_bytes());
    put(&mut file, directory(1), &rva(IMPORTS).to_le_bytes());
    put(&mut file, directory(1) + 4, &40u32.to_le_bytes());
    put(&mut file, directory(5), &rva(RELOCATIONS).to_le_bytes());
    put(&mut file, directory(5) + 4, &12u32.to_le_bytes());

    let table = optional + 240;

    put(&mut file, table, b".data\0\0\0");
    put(&mut file, table + 8, &(SECTION_SIZE as u32).to_le_bytes());
    put(&mut file, table + 12, &SECTION_RVA.to_le_bytes());
    put(&mut file, table + 16, &(SECTION_SIZE as u32).to_le_bytes());
    put(
        &mut file,
        table + 20,
        &(SECTION_OFFSET as u32).to_le_bytes(),
    );
    put(
        &mut file,
        table + 36,
        &(SECTION_READ | SECTION_WRITE).to_le_bytes(),
    );

    let section = SECTION_OFFSET;

    put(&mut file, section + EXPORTS + 24, &1u32.to_le_bytes());
    put(
        &mut file,
        section + EXPORTS + 28,
        &rva(EXPORTS + 0x40).to_le_bytes(),
    );
    put(
        &mut file,
        section + EXPORTS + 32,
        &rva(EXPORTS + 0x48).to_le_bytes(),
    );
    put(
        &mut file,
        section + EXPORTS + 36,
        &rva(EXPORTS + 0x50).to_le_bytes(),
    );
    put(
        &mut file,
        section + EXPORTS + 0x40,
        &rva(POINTER).to_le_bytes(),
    );
    put(
        &mut file,
        section + EXPORTS + 0x48,
        &rva(EXPORTS + 0x60).to_le_bytes(),
    );
    put(&mut file, section + EXPORTS + 0x60, b"ffxQuery\0");

    put(&mut file, section + RELOCATIONS, &rva(0).to_le_bytes());
    put(&mut file, section + RELOCATIONS + 4, &12u32.to_le_bytes());
    put(
        &mut file,
        section + RELOCATIONS + 8,
        &((RELOCATION_DIR64 << 12) | POINTER as u16).to_le_bytes(),
    );

    put(
        &mut file,
        section + IMPORTS,
        &rva(IMPORTS + 0x40).to_le_bytes(),
    );
    put(
        &mut file,
        section + IMPORTS + 12,
        &rva(IMPORTS + 0x80).to_le_bytes(),
    );
    put(
        &mut file,
        section + IMPORTS + 16,
        &rva(IMPORTS + 0x60).to_le_bytes(),
    );
    put(
        &mut file,
        section + IMPORTS + 0x40,
        &(rva(IMPORTS + 0x90) as u64).to_le_bytes(),
    );
    put(
        &mut file,
        section + IMPORTS + 0x48,
        &(ORDINAL_FLAG | 7).to_le_bytes(),
    );
    put(&mut file, section + IMPORTS + 0x80, b"KERNEL32.dll\0");
    put(&mut file, section + IMPORTS + 0x92, b"GetLastError\0");

    put(
        &mut file,
        section + POINTER,
        &(IMAGE_BASE + 0x1234).to_le_bytes(),
    );

    file
}

#[test]
fn the_headers_name_the_section_and_directories_the_fixture_declares() {
    let headers = headers(&fixture()).expect("the fixture parses");

    assert_eq!(headers.image_base, IMAGE_BASE);
    assert_eq!(headers.entry, 0x1010);
    assert_eq!(headers.size_of_image, 0x2000);
    assert_eq!(headers.sections.len(), 1);
    assert_eq!(headers.sections[0].virtual_address, SECTION_RVA);

    assert_eq!(
        headers.directory(DirectoryKind::Relocation),
        Some(Directory {
            rva: rva(RELOCATIONS),
            size: 12,
        })
    );
    assert_eq!(headers.directory(DirectoryKind::Tls), None);
}

#[test]
fn a_section_lands_at_its_virtual_address_rather_than_its_file_offset() {
    let (_, image) = flatten(&fixture()).expect("the fixture lays out");

    let pointer = u64_at(&image, SECTION_RVA as usize + POINTER).expect("in bounds");

    assert_eq!(pointer, IMAGE_BASE + 0x1234);
}

#[test]
fn a_dir64_relocation_moves_the_pointer_by_the_load_delta_and_nothing_else() {
    let (headers, mut image) = flatten(&fixture()).expect("the fixture lays out");
    let directory = headers
        .directory(DirectoryKind::Relocation)
        .expect("declared");

    let applied = relocate(&mut image, directory, 0x10_0000).expect("relocates");

    assert_eq!(applied, 1);
    assert_eq!(
        u64_at(&image, SECTION_RVA as usize + POINTER).expect("in bounds"),
        IMAGE_BASE + 0x1234 + 0x10_0000
    );
}

#[test]
fn an_export_resolves_to_the_rva_its_ordinal_names() {
    let (headers, image) = flatten(&fixture()).expect("the fixture lays out");
    let directory = headers.directory(DirectoryKind::Export).expect("declared");

    assert_eq!(
        exports(&image, directory).expect("exports parse"),
        [Export {
            name: "ffxQuery".to_owned(),
            rva: rva(POINTER),
        }]
    );
}

#[test]
fn an_import_table_names_each_symbol_and_the_slot_its_address_goes_into() {
    let (headers, image) = flatten(&fixture()).expect("the fixture lays out");
    let directory = headers.directory(DirectoryKind::Import).expect("declared");

    let libraries = imports(&image, directory).expect("imports parse");

    assert_eq!(libraries.len(), 1);
    assert_eq!(libraries[0].name, "KERNEL32.dll");
    assert_eq!(
        libraries[0].imports,
        [
            Import {
                slot: rva(IMPORTS + 0x60),
                symbol: Symbol::Name("GetLastError".to_owned()),
            },
            Import {
                slot: rva(IMPORTS + 0x68),
                symbol: Symbol::Ordinal(7),
            },
        ]
    );
}

#[test]
fn a_file_without_an_mz_header_is_refused_rather_than_parsed() {
    let mut file = fixture();

    file[0] = b'Z';

    assert!(matches!(headers(&file), Err(ImageError::NotMz)));
}

#[test]
fn an_image_for_another_machine_is_refused_by_its_machine_number() {
    let mut file = fixture();

    put(&mut file, 0x44, &0x014cu16.to_le_bytes());

    assert!(matches!(headers(&file), Err(ImageError::Machine(0x014c))));
}

#[test]
fn a_relocation_kind_no_x86_64_image_carries_is_refused() {
    let (headers, mut image) = flatten(&fixture()).expect("the fixture lays out");
    let directory = headers
        .directory(DirectoryKind::Relocation)
        .expect("declared");

    put(
        &mut image,
        directory.rva as usize + 8,
        &((3u16 << 12) | POINTER as u16).to_le_bytes(),
    );

    assert!(matches!(
        relocate(&mut image, directory, 1),
        Err(ImageError::RelocationType(3))
    ));
}

#[test]
fn a_truncated_read_names_the_offset_it_wanted() {
    assert!(matches!(
        u32_at(&[0, 1], 0),
        Err(ImageError::TooShort {
            offset: 0,
            needed: 4,
            len: 2,
        })
    ));
}

const MAPPED_AT: u64 = 0x7f00_0000_0000;

fn tls_at(callbacks: u64, index: u64) -> Tls {
    Tls {
        start: 0,
        end: 0,
        index,
        callbacks,
        zero_fill: 0,
    }
}

#[test]
fn an_import_slot_table_running_past_a_32_bit_address_is_refused_rather_than_wrapped() {
    let mut file = fixture();

    put(
        &mut file,
        SECTION_OFFSET + IMPORTS + 16,
        &0xffff_fffcu32.to_le_bytes(),
    );

    let (headers, image) = flatten(&file).expect("the fixture lays out");
    let directory = headers.directory(DirectoryKind::Import).expect("declared");

    assert!(matches!(
        imports(&image, directory),
        Err(ImageError::RvaOverflow {
            base: 0xffff_fffc,
            offset: 8,
        })
    ));
}

#[test]
fn a_hint_name_past_a_32_bit_address_is_refused_rather_than_wrapped() {
    let mut file = fixture();

    put(
        &mut file,
        SECTION_OFFSET + IMPORTS + 0x40,
        &0xffff_ffffu64.to_le_bytes(),
    );

    let (headers, image) = flatten(&file).expect("the fixture lays out");
    let directory = headers.directory(DirectoryKind::Import).expect("declared");

    assert!(matches!(
        imports(&image, directory),
        Err(ImageError::RvaOverflow {
            base: 0xffff_ffff,
            offset: 2,
        })
    ));
}

#[test]
fn an_export_directory_whose_size_wraps_is_refused_rather_than_read() {
    let mut file = fixture();

    put(&mut file, 0x44 + 20 + 112 + 4, &u32::MAX.to_le_bytes());

    let (headers, image) = flatten(&file).expect("the fixture lays out");
    let directory = headers.directory(DirectoryKind::Export).expect("declared");

    assert!(matches!(
        exports(&image, directory),
        Err(ImageError::RvaOverflow { .. })
    ));
}

#[test]
fn a_slot_past_the_end_of_the_image_is_refused_rather_than_written() {
    let mut image = vec![0u8; 0x100];

    assert!(matches!(
        write(&mut image, 0xfc, u64::MAX.to_le_bytes()),
        Err(ImageError::TooShort {
            offset: 0xfc,
            needed: 8,
            len: 0x100,
        })
    ));
    assert!(image.iter().all(|&byte| byte == 0));
}

#[test]
fn a_tls_callback_table_below_the_image_base_is_refused_rather_than_underflowing() {
    let image = vec![0u8; 0x100];

    assert!(matches!(
        tls_callbacks(&image, &tls_at(MAPPED_AT - 8, 0), MAPPED_AT),
        Err(ImageError::OutsideImage {
            address,
            base: MAPPED_AT,
            size: 0x100,
        }) if address == MAPPED_AT - 8
    ));
}

#[test]
fn a_tls_callback_table_past_the_image_is_refused() {
    let image = vec![0u8; 0x100];

    assert!(matches!(
        tls_callbacks(&image, &tls_at(MAPPED_AT + 0x100, 0), MAPPED_AT),
        Err(ImageError::OutsideImage { .. })
    ));
}

#[test]
fn a_tls_callback_pointing_outside_the_image_is_refused_rather_than_run() {
    let mut image = vec![0u8; 0x100];

    put(&mut image, 0x40, &(MAPPED_AT + 0x80).to_le_bytes());
    put(&mut image, 0x48, &0x4141_4141u64.to_le_bytes());

    assert!(matches!(
        tls_callbacks(&image, &tls_at(MAPPED_AT + 0x40, 0), MAPPED_AT),
        Err(ImageError::OutsideImage {
            address: 0x4141_4141,
            ..
        })
    ));
}

#[test]
fn a_tls_callback_table_inside_the_image_reads_up_to_its_terminator() {
    let mut image = vec![0u8; 0x100];

    put(&mut image, 0x40, &(MAPPED_AT + 0x80).to_le_bytes());
    put(&mut image, 0x48, &(MAPPED_AT + 0x90).to_le_bytes());

    assert_eq!(
        tls_callbacks(&image, &tls_at(MAPPED_AT + 0x40, 0), MAPPED_AT).expect("in bounds"),
        [MAPPED_AT + 0x80, MAPPED_AT + 0x90]
    );
}

#[test]
fn a_tls_index_below_the_image_base_is_refused_rather_than_underflowing() {
    let image = vec![0u8; 0x100];

    assert!(matches!(
        tls_index_slot(&image, &tls_at(0, 4), MAPPED_AT),
        Err(ImageError::OutsideImage { address: 4, .. })
    ));
}

#[test]
fn a_tls_index_straddling_the_end_of_the_image_is_refused_rather_than_written() {
    let image = vec![0u8; 0x100];

    assert!(matches!(
        tls_index_slot(&image, &tls_at(0, MAPPED_AT + 0xfe), MAPPED_AT),
        Err(ImageError::TooShort {
            offset: 0xfe,
            needed: 4,
            ..
        })
    ));
}

#[test]
fn a_tls_index_inside_the_image_names_its_offset() {
    let image = vec![0u8; 0x100];

    assert_eq!(
        tls_index_slot(&image, &tls_at(0, MAPPED_AT + 0x20), MAPPED_AT).expect("in bounds"),
        Some(0x20)
    );
    assert_eq!(
        tls_index_slot(&image, &tls_at(0, 0), MAPPED_AT).expect("no index"),
        None
    );
}

#[test]
fn an_entry_point_past_the_image_is_outside_it() {
    assert!(offset_of(MAPPED_AT + 0xff, MAPPED_AT, 0x100).is_ok());
    assert!(matches!(
        offset_of(MAPPED_AT + 0x100, MAPPED_AT, 0x100),
        Err(ImageError::OutsideImage { .. })
    ));
}

#[test]
fn an_export_table_claiming_every_name_a_u32_holds_is_refused_rather_than_allocated() {
    let mut file = fixture();

    put(
        &mut file,
        SECTION_OFFSET + EXPORTS + 24,
        &u32::MAX.to_le_bytes(),
    );

    let (headers, image) = flatten(&file).expect("the fixture lays out");
    let directory = headers.directory(DirectoryKind::Export).expect("declared");

    assert!(matches!(
        exports(&image, directory),
        Err(ImageError::TooManyExports(names)) if names == u32::MAX as usize
    ));
}

#[test]
fn an_export_naming_an_address_past_the_image_is_refused_rather_than_called() {
    let mut file = fixture();

    put(
        &mut file,
        SECTION_OFFSET + EXPORTS + 0x40,
        &0x10_0000u32.to_le_bytes(),
    );

    let (headers, image) = flatten(&file).expect("the fixture lays out");
    let directory = headers.directory(DirectoryKind::Export).expect("declared");

    assert!(matches!(
        exports(&image, directory),
        Err(ImageError::ExportPastImage { rva: 0x10_0000, .. })
    ));
}

#[test]
fn an_image_asking_for_more_than_a_loaded_image_may_take_is_refused_before_it_is_sized() {
    let mut file = fixture();

    put(
        &mut file,
        0x44 + 20 + 56,
        &(MAX_IMAGE_BYTES + 1).to_le_bytes(),
    );

    assert!(matches!(
        headers(&file),
        Err(ImageError::ImageTooLarge(size)) if size == MAX_IMAGE_BYTES + 1
    ));
    assert!(matches!(flatten(&file), Err(ImageError::ImageTooLarge(_))));
}

#[test]
fn a_tls_template_asking_for_more_zeroed_bytes_than_allowed_is_refused() {
    let mut image = vec![0u8; 0x100];
    let directory = Directory { rva: 0, size: 40 };

    put(&mut image, 32, &(MAX_TLS_ZERO_FILL + 1).to_le_bytes());

    assert!(matches!(
        tls(&image, directory),
        Err(ImageError::TlsTooLarge(_))
    ));

    put(&mut image, 32, &MAX_TLS_ZERO_FILL.to_le_bytes());

    assert_eq!(
        tls(&image, directory).expect("at the cap").zero_fill,
        MAX_TLS_ZERO_FILL
    );
}

#[test]
fn many_libraries_sharing_one_table_of_imports_are_refused_before_they_fill_memory() {
    const NAMES: usize = 0x8000;
    const TABLE: usize = 0x4000;
    const SHARED_BY: usize = 400;
    const IN_THE_TABLE: usize = 400;

    let mut image = vec![0u8; 0x1_0000];
    let directory = Directory { rva: 0, size: 0 };

    put(&mut image, NAMES, b"a.dll\0");

    for library in 0..SHARED_BY {
        put(&mut image, library * 20 + 12, &(NAMES as u32).to_le_bytes());
        put(&mut image, library * 20 + 16, &(TABLE as u32).to_le_bytes());
    }

    for thunk in 0..IN_THE_TABLE {
        put(
            &mut image,
            TABLE + thunk * 8,
            &(ORDINAL_FLAG | 1).to_le_bytes(),
        );
    }

    assert!(matches!(
        imports(&image, directory),
        Err(ImageError::TooManyImports)
    ));
}

#[test]
fn a_name_that_never_seems_to_end_is_refused() {
    let mut image = vec![b'a'; LONGEST_NAME + 2];

    image[LONGEST_NAME] = 0;

    let shorter = c_string_at(&image, 1).expect("a name as long as one may be");

    assert_eq!(shorter.len(), LONGEST_NAME - 1);
    assert!(matches!(
        c_string_at(&image, 0),
        Err(ImageError::NameTooLong(0))
    ));
}
