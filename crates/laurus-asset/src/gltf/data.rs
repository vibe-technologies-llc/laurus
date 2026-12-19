use std::{io::Read, path::Path};

use crate::{
    error::{Error, Part, Result, Unsupported},
    files,
    folder::Folder,
    gltf::document::{Accessor, Document},
    stored::read_whole,
};

const STARTS_A_CONTAINER: &[u8] = b"glTF";
const CONTAINER_VERSION: u32 = 2;
const BYTES_BEFORE_THE_CHUNKS: usize = 12;
const BYTES_BEFORE_THE_JSON: usize = 20;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BINARY_CHUNK: u32 = 0x004E_4942;
const MOST_BYTES: u64 = 4 << 30;

const BYTE: u32 = 5120;
const UNSIGNED_BYTE: u32 = 5121;
const SHORT: u32 = 5122;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;
const FLOAT: u32 = 5126;

pub struct Source {
    pub json: Vec<u8>,
    pub inside: Option<Vec<u8>>,
}

pub struct Data<'a> {
    pub document: &'a Document,
    pub buffers: Vec<Vec<u8>>,
}

struct Span<'a> {
    bytes: &'a [u8],
    stride: usize,
    count: usize,
    components: usize,
    accessor: &'a Accessor,
}

impl Source {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = read_whole(path, MOST_BYTES)?;

        if !bytes.starts_with(STARTS_A_CONTAINER) {
            return Ok(Self {
                json: bytes,
                inside: None,
            });
        }

        let mut json = None;
        let mut inside = None;
        let mut left = bytes
            .get(BYTES_BEFORE_THE_CHUNKS..)
            .ok_or(Error::NotAContainer)?;

        if bytes[4..8] != CONTAINER_VERSION.to_le_bytes() {
            return Err(Error::NotAContainer);
        }

        while let Some((length, rest)) = left.split_first_chunk::<4>() {
            let (kind, rest) = rest.split_first_chunk::<4>().ok_or(Error::NotAContainer)?;
            let (chunk, rest) = rest
                .split_at_checked(u32::from_le_bytes(*length) as usize)
                .ok_or(Error::NotAContainer)?;

            match u32::from_le_bytes(*kind) {
                JSON_CHUNK if json.is_none() => json = Some(chunk.to_vec()),
                BINARY_CHUNK if inside.is_none() => inside = Some(chunk.to_vec()),
                _ => {}
            }

            left = rest;
        }

        Ok(Self {
            json: json.ok_or(Error::NotAContainer)?,
            inside,
        })
    }
}

pub fn json_of(path: &Path) -> Result<Vec<u8>> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };

    let mut file = files::opened(path).map_err(reading)?;
    let mut opens = Vec::with_capacity(BYTES_BEFORE_THE_JSON);

    Read::by_ref(&mut file)
        .take(BYTES_BEFORE_THE_JSON as u64)
        .read_to_end(&mut opens)
        .map_err(reading)?;

    if !opens.starts_with(STARTS_A_CONTAINER) {
        return read_whole(path, MOST_BYTES);
    }

    let (_, about) = opens
        .split_first_chunk::<BYTES_BEFORE_THE_CHUNKS>()
        .ok_or(Error::NotAContainer)?;
    let ([length, kind], []) = about.as_chunks::<4>() else {
        return Err(Error::NotAContainer);
    };

    if u32::from_le_bytes(*kind) != JSON_CHUNK {
        return Err(Error::NotAContainer);
    }

    let mut json = Vec::new();

    file.take(u64::from(u32::from_le_bytes(*length)))
        .read_to_end(&mut json)
        .map_err(reading)?;

    Ok(json)
}

const fn components_of(shape: &str) -> Option<usize> {
    match shape.as_bytes() {
        b"SCALAR" => Some(1),
        b"VEC2" => Some(2),
        b"VEC3" => Some(3),
        b"VEC4" => Some(4),
        b"MAT4" => Some(16),
        _ => None,
    }
}

const fn bytes_of(component_type: u32) -> Option<usize> {
    match component_type {
        BYTE | UNSIGNED_BYTE => Some(1),
        SHORT | UNSIGNED_SHORT => Some(2),
        UNSIGNED_INT | FLOAT => Some(4),
        _ => None,
    }
}

fn component(kind: u32, normalized: bool, bytes: &[u8]) -> f32 {
    let (value, most) = match (kind, bytes) {
        (BYTE, [a, ..]) => (f32::from(*a as i8), 127.0),
        (UNSIGNED_BYTE, [a, ..]) => (f32::from(*a), 255.0),
        (SHORT, [a, b, ..]) => (f32::from(i16::from_le_bytes([*a, *b])), 32767.0),
        (UNSIGNED_SHORT, [a, b, ..]) => (f32::from(u16::from_le_bytes([*a, *b])), 65535.0),

        (UNSIGNED_INT, [a, b, c, d, ..]) => {
            (u32::from_le_bytes([*a, *b, *c, *d]) as f32, u32::MAX as f32)
        }

        (_, [a, b, c, d, ..]) => return f32::from_le_bytes([*a, *b, *c, *d]),
        _ => return 0.0,
    };

    if normalized {
        (value / most).max(-1.0)
    } else {
        value
    }
}

impl<'a> Data<'a> {
    pub fn fetched(
        document: &'a Document,
        folder: &Folder,
        mut inside: Option<Vec<u8>>,
    ) -> Result<Self> {
        let buffers = document
            .buffers
            .iter()
            .enumerate()
            .map(|(index, buffer)| match &buffer.uri {
                Some(link) => folder.fetched(link),

                None => inside.take().ok_or(Error::Missing {
                    part: Part::Buffer,
                    index,
                }),
            })
            .collect::<Result<_>>()?;

        Ok(Self { document, buffers })
    }

    pub fn view(&self, index: usize) -> Result<(&[u8], Option<usize>)> {
        let view = self
            .document
            .buffer_views
            .get(index)
            .ok_or(Error::Missing {
                part: Part::BufferView,
                index,
            })?;
        let buffer = self.buffers.get(view.buffer).ok_or(Error::Missing {
            part: Part::Buffer,
            index: view.buffer,
        })?;

        buffer
            .get(view.byte_offset..)
            .and_then(|rest| rest.get(..view.byte_length))
            .map(|bytes| (bytes, view.byte_stride))
            .ok_or(Error::PastTheEnd {
                part: Part::BufferView,
                index,
            })
    }

    fn span(&self, index: usize) -> Result<Span<'_>> {
        let accessor = self.document.accessors.get(index).ok_or(Error::Missing {
            part: Part::Accessor,
            index,
        })?;
        let past_the_end = || Error::PastTheEnd {
            part: Part::Accessor,
            index,
        };

        if accessor.sparse.is_some() {
            return Err(Error::Unsupported(Unsupported::SparseAccessors));
        }

        let width = bytes_of(accessor.component_type).ok_or(Error::Unsupported(
            Unsupported::ComponentType(accessor.component_type),
        ))?;
        let components = components_of(&accessor.shape).ok_or_else(past_the_end)?;
        let (bytes, stride) = match accessor.buffer_view {
            Some(view) => self.view(view)?,
            None => return Err(past_the_end()),
        };
        let bytes = bytes.get(accessor.byte_offset..).ok_or_else(past_the_end)?;

        let tight = width * components;
        let stride = stride.unwrap_or(tight);

        let wanted = match accessor.count.checked_sub(1) {
            Some(before) => before
                .checked_mul(stride)
                .and_then(|before| before.checked_add(tight))
                .ok_or_else(past_the_end)?,
            None => 0,
        };

        if stride < tight || wanted > bytes.len() {
            return Err(past_the_end());
        }

        Ok(Span {
            bytes,
            stride,
            count: accessor.count,
            components,
            accessor,
        })
    }

    pub fn floats<const N: usize>(&self, index: usize) -> Result<Vec<[f32; N]>> {
        let span = self.span(index)?;
        let kind = span.accessor.component_type;
        let width = bytes_of(kind).unwrap_or(1);

        if span.components < N {
            return Err(Error::PastTheEnd {
                part: Part::Accessor,
                index,
            });
        }

        Ok((0..span.count)
            .map(|at| {
                let bytes = &span.bytes[at * span.stride..];

                std::array::from_fn(|part| {
                    component(kind, span.accessor.normalized, &bytes[part * width..])
                })
            })
            .collect())
    }

    pub fn finite_floats<const N: usize>(&self, index: usize) -> Result<Vec<[f32; N]>> {
        let floats = self.floats(index)?;

        if floats.iter().flatten().all(|part| part.is_finite()) {
            Ok(floats)
        } else {
            Err(Error::NotFinite {
                part: Part::Accessor,
                index,
            })
        }
    }

    pub fn indices(&self, index: usize) -> Result<Vec<u32>> {
        let span = self.span(index)?;
        let kind = span.accessor.component_type;

        (0..span.count)
            .map(|at| match (kind, &span.bytes[at * span.stride..]) {
                (UNSIGNED_BYTE, [a, ..]) => Ok(u32::from(*a)),
                (UNSIGNED_SHORT, [a, b, ..]) => Ok(u32::from(u16::from_le_bytes([*a, *b]))),
                (UNSIGNED_INT, [a, b, c, d, ..]) => Ok(u32::from_le_bytes([*a, *b, *c, *d])),
                _ => Err(Error::Unsupported(Unsupported::ComponentType(kind))),
            })
            .collect()
    }
}
