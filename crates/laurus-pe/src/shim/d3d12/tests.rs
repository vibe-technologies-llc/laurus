use super::{
    Counted, DESERIALIZER, Range, Read, Unread, create_root_signature_deserializer, description,
    release, root_signature_of,
};

const HEADER_WORDS: usize = 6;
const SAMPLER: [u32; 13] = [21, 3, 3, 3, 0, 16, 4, 2, 0, 0, 0, 0, 1];

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn contained(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let header = 32 + chunks.len() * 4;
    let mut offsets = Vec::new();
    let mut body = Vec::new();

    for (tag, data) in chunks {
        offsets.push((header + body.len()) as u32);
        body.extend_from_slice(*tag);
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
    }

    let mut bytes = b"DXBC".to_vec();

    bytes.extend_from_slice(&[0; 16]);
    bytes.extend_from_slice(&words(&[
        1,
        (header + body.len()) as u32,
        chunks.len() as u32,
    ]));
    bytes.extend_from_slice(&words(&offsets));
    bytes.extend_from_slice(&body);

    bytes
}

fn signature(version: u32, flags: u32) -> Vec<u8> {
    let newer = version > 1;
    let range_words = if newer { 6 } else { 5 };
    let parameters_at = HEADER_WORDS * 4;
    let payloads_at = parameters_at + 3 * 12;
    let table_at = payloads_at;
    let ranges_at = table_at + 8;

    let constants_at = ranges_at + 2 * range_words * 4;
    let descriptor_at = constants_at + 12;
    let samplers_at = descriptor_at + 12;

    let range = |kind, count, register, offset| {
        if newer {
            vec![kind, count, register, 0, 0, offset]
        } else {
            vec![kind, count, register, 0, offset]
        }
    };
    let sampler: Vec<u32> = if version == 3 {
        SAMPLER.into_iter().chain([0]).collect()
    } else {
        SAMPLER.to_vec()
    };

    let mut all = vec![
        version,
        3,
        parameters_at as u32,
        1,
        samplers_at as u32,
        flags,
    ];

    all.extend([0, 0, table_at as u32]);
    all.extend([1, 5, constants_at as u32]);
    all.extend([2, 0, descriptor_at as u32]);
    all.extend([2, ranges_at as u32]);
    all.extend(range(0, 4, 0, 0));
    all.extend(range(1, 2, 0, 4));
    all.extend([7, 0, 12]);
    all.extend([3, 1, 0]);
    all.extend(sampler);

    words(&all)
}

fn expected_ranges() -> Vec<Range> {
    vec![
        Range {
            kind: 0,
            count: 4,
            first_register: 0,
            space: 0,
            offset: 0,
        },
        Range {
            kind: 1,
            count: 2,
            first_register: 0,
            space: 0,
            offset: 4,
        },
    ]
}

#[test]
fn a_root_signature_of_each_version_is_read_whole() {
    for version in 1..=3 {
        let bytes = contained(&[(b"SFI0", vec![0; 8]), (b"RTS0", signature(version, 0x10))]);

        let read = root_signature_of(&bytes).expect("a signature");

        assert_eq!(
            read.parameters,
            [
                (Read::Table(expected_ranges()), 0),
                (
                    Read::Constants {
                        register: 7,
                        space: 0,
                        count: 12
                    },
                    5
                ),
                (
                    Read::Descriptor {
                        kind: 2,
                        register: 3,
                        space: 1
                    },
                    0
                ),
            ],
            "version {version}"
        );
        assert_eq!(read.samplers, [SAMPLER]);
        assert_eq!(read.flags, 0x10);
    }
}

#[test]
fn a_broken_root_signature_is_told_by_what_broke_it() {
    let whole = signature(2, 0);
    let with = |at: usize, word: u32| {
        let mut changed = whole.clone();

        changed[at * 4..at * 4 + 4].copy_from_slice(&word.to_le_bytes());

        contained(&[(b"RTS0", changed)])
    };
    let mut cut = contained(&[(b"RTS0", whole.clone())]);

    cut.truncate(cut.len() - 8);

    assert_eq!(root_signature_of(b"DXBD"), Err(Unread::NotAContainer));
    assert_eq!(
        root_signature_of(&contained(&[(b"SFI0", vec![0; 4])])),
        Err(Unread::NoRootSignature)
    );
    assert!(matches!(
        root_signature_of(&cut),
        Err(Unread::PastTheEnd { .. })
    ));
    assert_eq!(
        root_signature_of(&with(0, 9)),
        Err(Unread::UnknownVersion(9))
    );
    assert_eq!(
        root_signature_of(&with(1, 65)),
        Err(Unread::TooMany {
            what: Counted::Parameters,
            count: 65
        })
    );
    assert_eq!(
        root_signature_of(&with(3, 2033)),
        Err(Unread::TooMany {
            what: Counted::Samplers,
            count: 2033
        })
    );
    assert_eq!(
        root_signature_of(&with(HEADER_WORDS, 6)),
        Err(Unread::UnknownParameter(6))
    );
    assert_eq!(
        root_signature_of(&with(HEADER_WORDS + 9, 257)),
        Err(Unread::TooMany {
            what: Counted::Ranges,
            count: 257
        })
    );
}

#[test]
fn a_container_that_claims_more_chunks_than_are_kept_is_refused() {
    let mut bytes = contained(&[(b"RTS0", signature(2, 0))]);

    bytes[28..32].copy_from_slice(&65_u32.to_le_bytes());

    assert_eq!(
        root_signature_of(&bytes),
        Err(Unread::TooMany {
            what: Counted::Chunks,
            count: 65
        })
    );
}

#[test]
fn the_deserializer_hands_back_the_signature_as_d3d12_lays_it_out() {
    let bytes = contained(&[(b"RTS0", signature(2, 0x10))]);
    let wanted = DESERIALIZER;
    let mut made = 0;

    let answer = unsafe {
        create_root_signature_deserializer(
            bytes.as_ptr(),
            bytes.len(),
            &raw const wanted,
            &raw mut made,
        )
    };

    assert_eq!(answer, 0);
    assert_ne!(made, 0);

    let laid_out = unsafe { &*description(made as *mut _) };
    let first = unsafe { &*laid_out.parameters };
    let ranges = unsafe { std::slice::from_raw_parts(first.payload.table.ranges, 2) };
    let sampler = unsafe { &*laid_out.samplers };

    assert_eq!(laid_out.parameter_count, 3);
    assert_eq!(laid_out.sampler_count, 1);
    assert_eq!(laid_out.flags, 0x10);
    assert_eq!(unsafe { first.payload.table.count }, 2);
    assert_eq!(ranges, expected_ranges());
    assert_eq!(*sampler, SAMPLER);
    assert_eq!(unsafe { release(made as *mut _) }, 0);
}
