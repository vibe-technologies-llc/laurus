use std::{borrow::Cow, collections::BTreeMap, io::Read, path::Path};

use laurus_core::span;
use rayon::prelude::*;

use crate::{
    brought::drawn::Drawn,
    error::{Error, Part, Result, Unsupported},
    files,
    folder::{Folder, INLINE},
    gltf::{
        document::{Document, Sparse, Squeezing},
        folded::{Column, promised_by, unfolded},
        squeezed::Squeezed,
    },
    stored::read_whole,
    tailored::Tailored,
};

const STARTS_A_CONTAINER: &[u8] = b"glTF";
const CONTAINER_VERSION: u32 = 2;
const BYTES_BEFORE_THE_CHUNKS: usize = 12;
const BYTES_BEFORE_THE_JSON: usize = 20;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BINARY_CHUNK: u32 = 0x004E_4942;
const MOST_BYTES: u64 = 4 << 30;
pub const MOST_OUT_OF_A_BYTE: usize = 1024;

pub const BYTE: u32 = 5120;
pub const UNSIGNED_BYTE: u32 = 5121;
pub const SHORT: u32 = 5122;
pub const UNSIGNED_SHORT: u32 = 5123;
pub const UNSIGNED_INT: u32 = 5125;
pub const FLOAT: u32 = 5126;

const ALPHA: usize = 3;

pub struct Source {
    pub json: Vec<u8>,
    pub inside: Option<Vec<u8>>,
}

pub struct Data<'a> {
    pub document: &'a Document,
    pictures: Pictures<'a>,
    buffers: Vec<Vec<u8>>,
    unpacked: Vec<Option<Vec<u8>>>,
    columns: BTreeMap<usize, Column>,
    triangles: BTreeMap<usize, Vec<u32>>,
}

enum Pictures<'a> {
    LinkedFrom(&'a Folder),
    Told(&'a [Drawn]),
}

struct Span<'a> {
    bytes: Cow<'a, [u8]>,
    stride: usize,
    count: usize,
    components: usize,
    kind: u32,
    is_normalized: bool,
}

impl Source {
    pub fn read(path: &Path) -> Result<Self> {
        Self::of(read_whole(path, MOST_BYTES)?)
    }

    pub fn of(bytes: Vec<u8>) -> Result<Self> {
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

fn whole_number(kind: u32, bytes: &[u8]) -> Option<u32> {
    match (kind, bytes) {
        (UNSIGNED_BYTE, [a, ..]) => Some(u32::from(*a)),
        (UNSIGNED_SHORT, [a, b, ..]) => Some(u32::from(u16::from_le_bytes([*a, *b]))),
        (UNSIGNED_INT, [a, b, c, d, ..]) => Some(u32::from_le_bytes([*a, *b, *c, *d])),
        _ => None,
    }
}

impl<'a> Data<'a> {
    pub fn fetched(
        document: &'a Document,
        folder: &'a Folder,
        mut inside: Option<Vec<u8>>,
    ) -> Result<Self> {
        let only_stands_in = |index: usize| {
            document
                .buffer_views
                .iter()
                .any(|view| view.buffer == index && view.extensions.squeezing().is_some())
        };

        let buffers = document
            .buffers
            .iter()
            .enumerate()
            .map(|(index, buffer)| match &buffer.uri {
                _ if buffer.extensions.only_stands_in() => Ok(Vec::new()),
                Some(link) => folder.fetched(link),

                None => inside
                    .take()
                    .or_else(|| only_stands_in(index).then(Vec::new))
                    .ok_or(Error::Missing {
                        part: Part::Buffer,
                        index,
                    }),
            })
            .collect::<Result<_>>()?;

        let mut data = Self {
            document,
            pictures: Pictures::LinkedFrom(folder),
            buffers,
            unpacked: Vec::new(),
            columns: BTreeMap::new(),
            triangles: BTreeMap::new(),
        };

        data.squeezes_no_more_than_it_may()?;
        data.unpacked = document
            .buffer_views
            .par_iter()
            .enumerate()
            .map_init(
                || span("unsqueeze views"),
                |_, (index, view)| {
                    view.extensions
                        .squeezing()
                        .map(|squeezing| data.unsqueezed(index, view.byte_length, squeezing))
                        .transpose()
                },
            )
            .collect::<Result<_>>()?;

        data.unfold()?;

        Ok(data)
    }

    pub const fn told(
        document: &'a Document,
        columns: BTreeMap<usize, Column>,
        pictures: &'a [Drawn],
    ) -> Self {
        Self {
            document,
            pictures: Pictures::Told(pictures),
            buffers: Vec::new(),
            unpacked: Vec::new(),
            columns,
            triangles: BTreeMap::new(),
        }
    }

    fn most_out_of_it(&self) -> usize {
        let bytes_held: usize = self.buffers.iter().map(Vec::len).sum();

        bytes_held.saturating_mul(MOST_OUT_OF_A_BYTE)
    }

    fn squeezes_no_more_than_it_may(&self) -> Result<()> {
        let mut left = self.most_out_of_it();

        for (index, view) in self.document.buffer_views.iter().enumerate() {
            let Some(squeezing) = view.extensions.squeezing() else {
                continue;
            };

            left = squeezing
                .count
                .checked_mul(squeezing.byte_stride)
                .and_then(|bytes| left.checked_sub(bytes))
                .ok_or(Error::DamagedView { index })?;
        }

        Ok(())
    }

    fn unfold(&mut self) -> Result<()> {
        let all = promised_by(self.document, self.most_out_of_it())?
            .par_iter()
            .map_init(
                || span("unfold meshes"),
                |_, (view, promised)| {
                    let (bytes, _) = self.view(*view)?;

                    unfolded(*view, bytes, promised).map(|unfolded| (*view, unfolded))
                },
            )
            .collect::<Result<Vec<_>>>()?;

        for (view, unfolded) in all {
            self.triangles.insert(view, unfolded.triangles);
            self.columns.extend(unfolded.columns);
        }

        Ok(())
    }

    pub fn triangles_in(&self, view: usize) -> Result<Vec<u32>> {
        self.triangles
            .get(&view)
            .cloned()
            .ok_or(Error::DamagedView { index: view })
    }

    fn unsqueezed(&self, index: usize, wanted: usize, squeezing: &Squeezing) -> Result<Vec<u8>> {
        let bytes = self.within(
            index,
            squeezing.buffer,
            squeezing.byte_offset,
            squeezing.byte_length,
        )?;
        let squeezed = Squeezed {
            bytes,
            stride: squeezing.byte_stride,
            count: squeezing.count,
            mode: squeezing.mode,
            filter: squeezing.filter,
        };

        squeezed
            .unpacked()
            .filter(|unpacked| unpacked.len() == wanted)
            .ok_or(Error::DamagedView { index })
    }

    fn within(&self, view: usize, buffer: usize, from: usize, count: usize) -> Result<&[u8]> {
        self.buffers
            .get(buffer)
            .ok_or(Error::Missing {
                part: Part::Buffer,
                index: buffer,
            })?
            .get(from..)
            .and_then(|rest| rest.get(..count))
            .ok_or(Error::PastTheEnd {
                part: Part::BufferView,
                index: view,
            })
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

        if let (Some(squeezing), Some(Some(unpacked))) =
            (view.extensions.squeezing(), self.unpacked.get(index))
        {
            return Ok((unpacked, Some(squeezing.byte_stride)));
        }

        self.within(index, view.buffer, view.byte_offset, view.byte_length)
            .map(|bytes| (bytes, view.byte_stride))
    }

    pub fn picture(&self, index: usize) -> Result<Vec<u8>> {
        let missing = || Error::Missing {
            part: Part::Image,
            index,
        };
        let folder = match self.pictures {
            Pictures::Told(drawn) => return drawn.get(index).ok_or_else(missing)?.bytes(),
            Pictures::LinkedFrom(folder) => folder,
        };
        let image = self.document.images.get(index).ok_or_else(missing)?;

        match (&image.uri, image.buffer_view) {
            (Some(link), _) => folder.fetched(link),
            (None, Some(view)) => self.view(view).map(|(bytes, _)| bytes.to_vec()),
            (None, None) => Err(missing()),
        }
    }

    pub fn tailored(&self, index: usize) -> Tailored {
        match self.pictures {
            Pictures::Told(drawn) => drawn
                .get(index)
                .map_or_else(Tailored::default, Drawn::tailored),

            Pictures::LinkedFrom(folder) => self
                .document
                .images
                .get(index)
                .and_then(|image| image.uri.as_ref())
                .filter(|link| !link.starts_with(INLINE))
                .and_then(|link| folder.inside(link).ok())
                .map_or_else(Tailored::default, |path| Tailored::of(&path)),
        }
    }

    fn mended(
        &self,
        index: usize,
        base: Option<(&[u8], usize)>,
        (count, tight): (usize, usize),
        sparse: Option<&Sparse>,
    ) -> Result<Vec<u8>> {
        let past_the_end = || Error::PastTheEnd {
            part: Part::Accessor,
            index,
        };
        let bytes = count
            .checked_mul(tight)
            .filter(|bytes| base.is_some() || *bytes <= self.most_out_of_it())
            .ok_or_else(past_the_end)?;
        let mut whole = match base {
            None => vec![0; bytes],
            Some((held, stride)) => (0..count)
                .flat_map(|at| &held[at * stride..][..tight])
                .copied()
                .collect(),
        };
        let Some(sparse) = sparse else {
            return Ok(whole);
        };

        let at = &sparse.indices;
        let each = match at.component_type {
            kind @ (UNSIGNED_BYTE | UNSIGNED_SHORT | UNSIGNED_INT) => bytes_of(kind),
            _ => None,
        }
        .ok_or(Error::Unsupported(Unsupported::ComponentType(
            at.component_type,
        )))?;
        let tightly = |view: usize, from: usize, each: usize| {
            let (bytes, _) = self.view(view)?;

            sparse
                .count
                .checked_mul(each)
                .and_then(|wanted| bytes.get(from..)?.get(..wanted))
                .ok_or_else(past_the_end)
        };

        let places = tightly(at.buffer_view, at.byte_offset, each)?;
        let values = tightly(sparse.values.buffer_view, sparse.values.byte_offset, tight)?;

        for (place, value) in places.chunks_exact(each).zip(values.chunks_exact(tight)) {
            let element = whole_number(at.component_type, place).unwrap_or(u32::MAX);

            whole
                .chunks_exact_mut(tight)
                .nth(element as usize)
                .ok_or(Error::NoSuchElement {
                    accessor: index,
                    element,
                    count,
                })?
                .copy_from_slice(value);
        }

        Ok(whole)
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

        if let Some(column) = self.columns.get(&index) {
            let stride = bytes_of(column.kind).unwrap_or(1) * column.components.max(1);

            return Ok(Span {
                bytes: Cow::Borrowed(&column.bytes),
                stride,
                count: column.bytes.len() / stride,
                components: column.components,
                kind: column.kind,
                is_normalized: accessor.normalized,
            });
        }

        let width = bytes_of(accessor.component_type).ok_or(Error::Unsupported(
            Unsupported::ComponentType(accessor.component_type),
        ))?;
        let components = components_of(&accessor.shape).ok_or_else(past_the_end)?;

        let tight = width * components;
        let span = |bytes, stride| Span {
            bytes,
            stride,
            count: accessor.count,
            components,
            kind: accessor.component_type,
            is_normalized: accessor.normalized,
        };

        let mended = |base| {
            self.mended(
                index,
                base,
                (accessor.count, tight),
                accessor.sparse.as_ref(),
            )
            .map(|whole| span(Cow::Owned(whole), tight))
        };

        let Some(view) = accessor.buffer_view else {
            return mended(None);
        };
        let (bytes, stride) = self.view(view)?;
        let bytes = bytes.get(accessor.byte_offset..).ok_or_else(past_the_end)?;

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

        if accessor.sparse.is_some() {
            return mended(Some((bytes, stride)));
        }

        Ok(span(Cow::Borrowed(bytes), stride))
    }

    pub fn floats<const N: usize>(&self, index: usize) -> Result<Vec<[f32; N]>> {
        let span = self.span(index)?;
        let kind = span.kind;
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
                    component(kind, span.is_normalized, &bytes[part * width..])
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
        let kind = span.kind;

        (0..span.count)
            .map(|at| {
                whole_number(kind, &span.bytes[at * span.stride..])
                    .ok_or(Error::Unsupported(Unsupported::ComponentType(kind)))
            })
            .collect()
    }

    pub fn tints(&self, index: usize) -> Result<Vec<[f32; 4]>> {
        let span = self.span(index)?;
        let kind = span.kind;
        let width = bytes_of(kind).unwrap_or(1);
        let has_alpha = span.components > ALPHA;

        if span.components < ALPHA {
            return Err(Error::PastTheEnd {
                part: Part::Accessor,
                index,
            });
        }

        Ok((0..span.count)
            .map(|at| {
                let bytes = &span.bytes[at * span.stride..];

                std::array::from_fn(|part| {
                    let share = if part < ALPHA || has_alpha {
                        component(kind, true, &bytes[part * width..])
                    } else {
                        1.0
                    };

                    if share.is_nan() {
                        1.0
                    } else {
                        share.clamp(0.0, 1.0)
                    }
                })
            })
            .collect())
    }
}
