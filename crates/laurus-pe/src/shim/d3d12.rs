use std::sync::atomic::{AtomicU32, Ordering};

const S_OK: i32 = 0;
const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;
const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;

const CONTAINER: &[u8; 4] = b"DXBC";
const ROOT_SIGNATURE: &[u8; 4] = b"RTS0";
const CONTAINER_HEADER: usize = 32;
const CHUNK_HEADER: usize = 8;

const MOST_CHUNKS: u32 = 64;
const MOST_PARAMETERS: u32 = 64;
const MOST_RANGES: u32 = 256;
const MOST_SAMPLERS: u32 = 2032;

const TABLE: u32 = 0;
const CONSTANTS: u32 = 1;
const LAST_DESCRIPTOR: u32 = 4;

const VERSION_1_0: u32 = 1;
const VERSION_1_1: u32 = 2;
const VERSION_1_2: u32 = 3;

const SAMPLER_WORDS: usize = 13;

type Guid = [u8; 16];

const UNKNOWN: Guid = [0, 0, 0, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];
const DESERIALIZER: Guid = [
    0x7b, 0x64, 0xab, 0x34, 0xc8, 0x3c, 0xac, 0x46, 0x84, 0x1b, 0xc0, 0x96, 0x56, 0x45, 0xc0, 0x46,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    NotAContainer,
    NoRootSignature,
    UnknownVersion(u32),
    TooMany { what: Counted, count: u32 },
    UnknownParameter(u32),
    PastTheEnd { at: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counted {
    Chunks,
    Parameters,
    Ranges,
    Samplers,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Range {
    pub kind: u32,
    pub count: u32,
    pub first_register: u32,
    pub space: u32,
    pub offset: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Table {
    count: u32,
    ranges: *const Range,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Words {
    first: u32,
    second: u32,
    third: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
union Payload {
    table: Table,
    words: Words,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Parameter {
    kind: u32,
    payload: Payload,
    visibility: u32,
}

#[repr(C)]
struct Description {
    parameter_count: u32,
    parameters: *const Parameter,
    sampler_count: u32,
    samplers: *const [u32; SAMPLER_WORDS],
    flags: u32,
}

const _: () = {
    assert!(size_of::<Range>() == 20);
    assert!(size_of::<Parameter>() == 32);
    assert!(size_of::<Description>() == 40);
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    Table(Vec<Range>),
    Constants {
        register: u32,
        space: u32,
        count: u32,
    },
    Descriptor {
        kind: u32,
        register: u32,
        space: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootSignature {
    pub parameters: Vec<(Read, u32)>,
    pub samplers: Vec<[u32; SAMPLER_WORDS]>,
    pub flags: u32,
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn word(&self, at: usize) -> Result<u32, Unread> {
        at.checked_add(4)
            .and_then(|end| self.bytes.get(at..end))
            .map(|word| u32::from_le_bytes(word.try_into().unwrap_or_default()))
            .ok_or(Unread::PastTheEnd { at })
    }

    fn words<const N: usize>(&self, at: usize) -> Result<[u32; N], Unread> {
        let mut words = [0; N];

        for (index, word) in words.iter_mut().enumerate() {
            *word = self.word(at + index * 4)?;
        }

        Ok(words)
    }
}

fn capped(what: Counted, count: u32, most: u32) -> Result<u32, Unread> {
    match count <= most {
        true => Ok(count),
        false => Err(Unread::TooMany { what, count }),
    }
}

fn root_signature_chunk(bytes: &[u8]) -> Result<&[u8], Unread> {
    if bytes.get(..4) != Some(CONTAINER) {
        return Err(Unread::NotAContainer);
    }

    let container = Reader { bytes };
    let chunks = capped(Counted::Chunks, container.word(28)?, MOST_CHUNKS)?;

    for index in 0..chunks as usize {
        let at = container.word(CONTAINER_HEADER + index * 4)? as usize;
        let size = container.word(at + 4)? as usize;
        let start = at + CHUNK_HEADER;

        if bytes.get(at..at + 4) == Some(ROOT_SIGNATURE) {
            return bytes
                .get(start..start.saturating_add(size))
                .ok_or(Unread::PastTheEnd { at: start });
        }
    }

    Err(Unread::NoRootSignature)
}

pub fn root_signature_of(bytes: &[u8]) -> Result<RootSignature, Unread> {
    let chunk = Reader {
        bytes: root_signature_chunk(bytes)?,
    };

    let [
        version,
        parameter_count,
        parameters_at,
        sampler_count,
        samplers_at,
        flags,
    ] = chunk.words(0)?;

    let newer = match version {
        VERSION_1_0 => false,
        VERSION_1_1 | VERSION_1_2 => true,
        other => return Err(Unread::UnknownVersion(other)),
    };

    let parameter_count = capped(Counted::Parameters, parameter_count, MOST_PARAMETERS)?;
    let sampler_count = capped(Counted::Samplers, sampler_count, MOST_SAMPLERS)?;

    let parameters = (0..parameter_count as usize)
        .map(|index| {
            let [kind, visibility, payload] = chunk.words(parameters_at as usize + index * 12)?;
            let payload = payload as usize;

            let read = match kind {
                TABLE => {
                    let [count, ranges_at] = chunk.words(payload)?;
                    let count = capped(Counted::Ranges, count, MOST_RANGES)?;
                    let stride = if newer { 24 } else { 20 };

                    let ranges = (0..count as usize)
                        .map(|index| {
                            let at = ranges_at as usize + index * stride;
                            let [kind, count, first_register, space] = chunk.words(at)?;
                            let offset = chunk.word(at + stride - 4)?;

                            Ok(Range {
                                kind,
                                count,
                                first_register,
                                space,
                                offset,
                            })
                        })
                        .collect::<Result<_, _>>()?;

                    Read::Table(ranges)
                }

                CONSTANTS => {
                    let [register, space, count] = chunk.words(payload)?;

                    Read::Constants {
                        register,
                        space,
                        count,
                    }
                }

                kind if kind <= LAST_DESCRIPTOR => {
                    let [register, space] = chunk.words(payload)?;

                    Read::Descriptor {
                        kind,
                        register,
                        space,
                    }
                }

                other => return Err(Unread::UnknownParameter(other)),
            };

            Ok((read, visibility))
        })
        .collect::<Result<_, _>>()?;

    let sampler_stride = match version {
        VERSION_1_2 => (SAMPLER_WORDS + 1) * 4,
        _ => SAMPLER_WORDS * 4,
    };

    let samplers = (0..sampler_count as usize)
        .map(|index| chunk.words(samplers_at as usize + index * sampler_stride))
        .collect::<Result<_, _>>()?;

    Ok(RootSignature {
        parameters,
        samplers,
        flags,
    })
}

#[repr(C)]
struct Deserializer {
    table: *const Interface,
    references: AtomicU32,
    description: Description,
    parameters: Vec<Parameter>,
    ranges: Vec<Vec<Range>>,
    samplers: Vec<[u32; SAMPLER_WORDS]>,
}

#[repr(C)]
struct Interface {
    query: unsafe extern "win64" fn(*mut Deserializer, *const Guid, *mut usize) -> i32,
    add_reference: unsafe extern "win64" fn(*mut Deserializer) -> u32,
    release: unsafe extern "win64" fn(*mut Deserializer) -> u32,
    description: unsafe extern "win64" fn(*mut Deserializer) -> *const Description,
}

static INTERFACE: Interface = Interface {
    query,
    add_reference,
    release,
    description,
};

fn deserializer(signature: RootSignature) -> Box<Deserializer> {
    let ranges: Vec<Vec<Range>> = signature
        .parameters
        .iter()
        .map(|(read, _)| match read {
            Read::Table(ranges) => ranges.clone(),
            _ => Vec::new(),
        })
        .collect();

    let parameters: Vec<Parameter> = signature
        .parameters
        .iter()
        .zip(&ranges)
        .map(|((read, visibility), ranges)| {
            let (kind, payload) = match *read {
                Read::Table(_) => (
                    TABLE,
                    Payload {
                        table: Table {
                            count: ranges.len() as u32,
                            ranges: ranges.as_ptr(),
                        },
                    },
                ),

                Read::Constants {
                    register,
                    space,
                    count,
                } => (
                    CONSTANTS,
                    Payload {
                        words: Words {
                            first: register,
                            second: space,
                            third: count,
                        },
                    },
                ),

                Read::Descriptor {
                    kind,
                    register,
                    space,
                } => (
                    kind,
                    Payload {
                        words: Words {
                            first: register,
                            second: space,
                            third: 0,
                        },
                    },
                ),
            };

            Parameter {
                kind,
                payload,
                visibility: *visibility,
            }
        })
        .collect();

    let mut made = Box::new(Deserializer {
        table: &raw const INTERFACE,
        references: AtomicU32::new(1),
        description: Description {
            parameter_count: parameters.len() as u32,
            parameters: parameters.as_ptr(),
            sampler_count: signature.samplers.len() as u32,
            samplers: std::ptr::null(),
            flags: signature.flags,
        },
        parameters,
        ranges,
        samplers: signature.samplers,
    });

    made.description.samplers = made.samplers.as_ptr();

    made
}

fn is_offered(wanted: &Guid) -> bool {
    *wanted == UNKNOWN || *wanted == DESERIALIZER
}

unsafe extern "win64" fn query(
    this: *mut Deserializer,
    wanted: *const Guid,
    out: *mut usize,
) -> i32 {
    match is_offered(unsafe { &*wanted }) {
        true => {
            unsafe {
                add_reference(this);
                *out = this as usize;
            }

            S_OK
        }

        false => {
            unsafe { *out = 0 };

            E_NOINTERFACE
        }
    }
}

unsafe extern "win64" fn add_reference(this: *mut Deserializer) -> u32 {
    unsafe { &*this }.references.fetch_add(1, Ordering::AcqRel) + 1
}

unsafe extern "win64" fn release(this: *mut Deserializer) -> u32 {
    let left = unsafe { &*this }.references.fetch_sub(1, Ordering::AcqRel) - 1;

    if left == 0 {
        drop(unsafe { Box::from_raw(this) });
    }

    left
}

unsafe extern "win64" fn description(this: *mut Deserializer) -> *const Description {
    &raw const unsafe { &*this }.description
}

unsafe extern "win64" fn create_root_signature_deserializer(
    bytes: *const u8,
    length: usize,
    wanted: *const Guid,
    out: *mut usize,
) -> i32 {
    if bytes.is_null() || out.is_null() || wanted.is_null() {
        return E_INVALIDARG;
    }

    unsafe { *out = 0 };

    if !is_offered(unsafe { &*wanted }) {
        return E_NOINTERFACE;
    }

    let bytes = unsafe { std::slice::from_raw_parts(bytes, length) };

    match root_signature_of(bytes) {
        Ok(signature) => {
            unsafe { *out = Box::into_raw(deserializer(signature)) as usize };

            S_OK
        }

        Err(unread) => {
            tracing::warn!(?unread, "a root signature could not be read");

            E_INVALIDARG
        }
    }
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![(
        "D3D12CreateRootSignatureDeserializer",
        create_root_signature_deserializer as *const () as usize,
    )]
}

#[cfg(test)]
mod tests;
