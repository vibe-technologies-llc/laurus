use super::{Chunk, Entry, INDEX_AT_THE_END_SINCE, STEPS, index_of};
use crate::{
    error::Result,
    packed::{Reader, Writer},
    stored::{BYTES_OF_A_HEADER, Kind, header_of},
};

const VERSION_AT: usize = 12;
const LENGTH_AT: usize = 16;

pub fn with_right_digests(bytes: &[u8]) -> Vec<u8> {
    let number = |at: usize| {
        bytes
            .get(at..)
            .and_then(|rest| rest.first_chunk::<4>())
            .map(|four| u32::from_le_bytes(*four))
    };
    let (Some(version), Some(length)) = (number(VERSION_AT), number(LENGTH_AT)) else {
        return bytes.to_vec();
    };
    let Some((_, rest)) = bytes.split_at_checked(BYTES_OF_A_HEADER) else {
        return bytes.to_vec();
    };

    let length = (length as usize).min(rest.len());

    if version < INDEX_AT_THE_END_SINCE {
        let (index, files) = rest.split_at(length);

        let index = match listed_in(index, false) {
            Ok(listed) if version > 1 => {
                summed_index_of(&with_digests_one_after_another(listed, files))
            }

            _ => index.to_vec(),
        };

        return [&sealed(version, &index)[..], &index, files].concat();
    }

    let (files, index) = rest.split_at(rest.len() - length);

    let index = match listed_in(index, true) {
        Ok(listed) => index_of(&with_digests_at_their_places(listed, files)),
        Err(_) => index.to_vec(),
    };

    [&sealed(version, &index)[..], files, &index].concat()
}

fn sealed(version: u32, index: &[u8]) -> Vec<u8> {
    let mut header = header_of(Kind::Pack, STEPS, index);

    header[VERSION_AT..LENGTH_AT].copy_from_slice(&version.to_le_bytes());

    header
}

fn listed_in(index: &[u8], with_places: bool) -> Result<Vec<(&str, Entry)>> {
    let mut reader = Reader::new(Kind::Pack, index);

    reader.each(|reader| {
        let name = str::from_utf8(reader.bytes()?).map_err(|_| reader.unreadable())?;
        let bytes = reader.long()?;

        let chunks = reader.each(|reader| {
            let begins = if with_places {
                reader
                    .long()?
                    .checked_add(BYTES_OF_A_HEADER as u64)
                    .ok_or_else(|| reader.unreadable())?
            } else {
                0
            };

            Ok(Chunk {
                begins,
                stored: reader.number()?,
                digest: reader.array()?,
            })
        })?;

        Ok((name, Entry { bytes, chunks }))
    })
}

fn summed_index_of(entries: &[(&str, Entry)]) -> Vec<u8> {
    let mut index = Writer::default();

    index.each(entries, |index, (name, entry)| {
        index.bytes(name.as_bytes());
        index.long(entry.bytes);
        index.each(&entry.chunks, |index, chunk| {
            index.number(chunk.stored);
            index.fixed(&chunk.digest);
        });
    });

    index.done()
}

fn with_digests_one_after_another<'a>(
    mut listed: Vec<(&'a str, Entry)>,
    mut files: &[u8],
) -> Vec<(&'a str, Entry)> {
    for chunk in listed.iter_mut().flat_map(|(_, entry)| &mut entry.chunks) {
        let (stored, rest) = files.split_at((chunk.stored as usize).min(files.len()));

        chunk.digest = *blake3::hash(stored).as_bytes();
        files = rest;
    }

    listed
}

fn with_digests_at_their_places<'a>(
    mut listed: Vec<(&'a str, Entry)>,
    files: &[u8],
) -> Vec<(&'a str, Entry)> {
    for chunk in listed.iter_mut().flat_map(|(_, entry)| &mut entry.chunks) {
        let begins = usize::try_from(chunk.begins - BYTES_OF_A_HEADER as u64).unwrap_or(usize::MAX);
        let stored = files.get(begins..).map_or(&[][..], |from| {
            &from[..(chunk.stored as usize).min(from.len())]
        });

        chunk.digest = *blake3::hash(stored).as_bytes();
    }

    listed
}
