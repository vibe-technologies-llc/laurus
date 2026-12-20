use super::{Chunk, Entry, STEPS, index_of};
use crate::{
    error::Result,
    packed::Reader,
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

    let (index, files) = rest.split_at((length as usize).min(rest.len()));

    let index = match listed_in(index) {
        Ok(listed) if version > 1 => index_of(&with_digests_of(listed, files)),
        _ => index.to_vec(),
    };
    let mut header = header_of(Kind::Pack, STEPS, &index);

    header[VERSION_AT..LENGTH_AT].copy_from_slice(&version.to_le_bytes());

    [&header, &index, files].concat()
}

fn listed_in(index: &[u8]) -> Result<Vec<(&str, Entry)>> {
    let mut reader = Reader::new(Kind::Pack, index);

    reader.each(|reader| {
        let name = str::from_utf8(reader.bytes()?).map_err(|_| reader.unreadable())?;
        let bytes = reader.long()?;

        let chunks = reader.each(|reader| {
            Ok(Chunk {
                begins: 0,
                stored: reader.number()?,
                digest: reader.array()?,
            })
        })?;

        Ok((name, Entry { bytes, chunks }))
    })
}

fn with_digests_of<'a>(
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
