mod setup;

use std::{
    io::{self, BufReader, Read, Seek, SeekFrom},
    ops::Range,
};

use symphonia::core::io::MediaSource;

use crate::error::{Error, Result};

const STARTS_A_PAGE: &[u8] = b"OggS\0";
const BYTES_OF_A_HEADER: usize = 27;
const KIND_AT: usize = 5;
const SERIAL_AT: usize = 14;
const LACES_AT: usize = 26;
const CONTINUES: u8 = 1;
const BEGINS_A_STREAM: u8 = 2;
const A_FULL_LACE: usize = 255;

const NAMES_ITSELF: &[u8] = b"\x01vorbis";
const SETS_ITSELF_UP: &[u8] = b"\x05vorbis";
const MOST_BYTES_OF_A_SETUP: usize = 1 << 20;
const BYTES_A_MARK_SPANS: usize = 7;

pub struct Guarded {
    source: Box<dyn MediaSource>,
    looked_at: Vec<u64>,
    at: u64,
    ends: Option<u64>,
    before: Vec<u8>,
}

struct Page {
    kind: u8,
    serial: u32,
    laces: Vec<u8>,
    body: Vec<u8>,
}

#[derive(Default)]
struct Stream {
    serial: u32,
    packet: Vec<u8>,
    is_set_up: bool,
}

impl Guarded {
    pub fn around(mut source: Box<dyn MediaSource>) -> Result<Self> {
        let opening = |source| Error::Opening { source };

        source.rewind().map_err(opening)?;

        let looked_at = marks_of_the_headers(&mut BufReader::new(&mut source))?;

        source.rewind().map_err(opening)?;

        Ok(Self {
            source,
            looked_at,
            at: 0,
            ends: None,
            before: Vec::new(),
        })
    }

    fn looks_through(&mut self, read: &[u8]) {
        let begins = self.at - self.before.len() as u64;
        let seen = [&self.before[..], read].concat();

        let found = (0..seen.len())
            .filter(|at| is_a_mark(&seen[*at..]))
            .map(|at| begins + at as u64)
            .find(|at| !self.looked_at.contains(at));

        if let Some(found) = found {
            self.ends = Some(self.ends.map_or(found, |ends| ends.min(found)));
        }

        self.before = seen[seen.len().saturating_sub(BYTES_A_MARK_SPANS - 1)..].to_vec();
    }
}

fn is_a_mark(bytes: &[u8]) -> bool {
    bytes.starts_with(SETS_ITSELF_UP)
        || bytes.starts_with(STARTS_A_PAGE)
            && bytes
                .get(KIND_AT)
                .is_some_and(|kind| kind & BEGINS_A_STREAM != 0)
}

impl Read for Guarded {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.ends.is_some_and(|ends| self.at >= ends) {
            return Ok(0);
        }

        let count = self.source.read(into)?;

        self.looks_through(&into[..count]);

        let left = self
            .ends
            .map_or(u64::MAX, |ends| ends.saturating_sub(self.at));
        let count = count.min(usize::try_from(left).unwrap_or(usize::MAX));

        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for Guarded {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.at = self.source.seek(to)?;
        self.before.clear();
        Ok(self.at)
    }
}

impl MediaSource for Guarded {
    fn is_seekable(&self) -> bool {
        self.source.is_seekable()
    }

    fn byte_len(&self) -> Option<u64> {
        self.source.byte_len()
    }
}

impl Page {
    fn read(from: &mut impl Read) -> io::Result<Option<Self>> {
        let mut header = [0; BYTES_OF_A_HEADER];

        from.read_exact(&mut header)?;

        if !header.starts_with(STARTS_A_PAGE) {
            return Ok(None);
        }

        let mut laces = vec![0; header[LACES_AT].into()];

        from.read_exact(&mut laces)?;

        let mut body = vec![0; laces.iter().map(|lace| usize::from(*lace)).sum()];

        from.read_exact(&mut body)?;

        let [a, b, c, d, ..] = header[SERIAL_AT..] else {
            return Ok(None);
        };

        Ok(Some(Self {
            kind: header[KIND_AT],
            serial: u32::from_le_bytes([a, b, c, d]),
            laces,
            body,
        }))
    }

    fn is_the_first_of_a_stream(&self) -> bool {
        self.kind & BEGINS_A_STREAM != 0
    }

    fn pieces(&self) -> impl Iterator<Item = (&[u8], bool)> {
        let mut begins = 0;

        self.laces
            .chunk_by(|lace, _| usize::from(*lace) == A_FULL_LACE)
            .map(move |laces| {
                let length: usize = laces.iter().map(|lace| usize::from(*lace)).sum();
                let within: Range<usize> = begins..begins + length;
                let is_whole = laces.last().is_some_and(|last| *last < u8::MAX);

                begins = within.end;
                (&self.body[within], is_whole)
            })
    }
}

impl Stream {
    fn takes(&mut self, page: &Page, mut at: u64, looked_at: &mut Vec<u64>) -> Result<()> {
        if (page.kind & CONTINUES != 0) == self.packet.is_empty() {
            return Err(Error::DamagedHeaders);
        }

        for (piece, is_whole) in page.pieces() {
            self.packet.extend_from_slice(piece);

            if piece.starts_with(SETS_ITSELF_UP) {
                looked_at.push(at);
            }

            at += piece.len() as u64;

            if self.packet.len() > MOST_BYTES_OF_A_SETUP {
                if self.packet.starts_with(SETS_ITSELF_UP) {
                    return Err(Error::DamagedHeaders);
                }

                self.packet.truncate(BYTES_A_MARK_SPANS);
            }

            if is_whole {
                if let Some(setup) = self.packet.strip_prefix(SETS_ITSELF_UP) {
                    if !setup::is_sound(setup) {
                        return Err(Error::DamagedHeaders);
                    }

                    self.is_set_up = true;
                }

                self.packet.clear();
            }
        }

        Ok(())
    }
}

fn marks_of_the_headers(source: &mut impl Read) -> Result<Vec<u64>> {
    let mut streams: Vec<Stream> = Vec::new();
    let mut looked_at = Vec::new();
    let mut at = 0;

    loop {
        let page = match Page::read(source) {
            Ok(Some(page)) => page,
            Ok(None) | Err(_) if at == 0 => return Ok(looked_at),
            Ok(None) | Err(_) => return Err(Error::DamagedHeaders),
        };

        let body_at = at + (BYTES_OF_A_HEADER + page.laces.len()) as u64;

        if page.is_the_first_of_a_stream() {
            looked_at.push(at);

            if page.body.starts_with(NAMES_ITSELF) {
                streams.push(Stream {
                    serial: page.serial,
                    ..Stream::default()
                });
            }
        } else if let Some(stream) = streams
            .iter_mut()
            .find(|stream| stream.serial == page.serial)
        {
            stream.takes(&page, body_at, &mut looked_at)?;
        }

        at = body_at + page.body.len() as u64;

        if !page.is_the_first_of_a_stream() && streams.iter().all(|stream| stream.is_set_up) {
            return Ok(looked_at);
        }
    }
}

#[cfg(test)]
mod tests;
