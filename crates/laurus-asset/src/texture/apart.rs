use std::io::{self, Read};

use laurus_color::ColoursIn;
use laurus_core::Coding;

use super::{Texture, coding_of, tag_of};
use crate::{
    cells::Laid,
    error::{Error, Result},
    packed::{Reader, Writer},
    panorama::whole_sky,
    picture::sound,
    stored::Kind,
};

const BYTES_OF_A_DIGEST: usize = 32;
const BYTES_BEFORE_THE_DIGESTS: usize = 1 + 1 + 4 + 4 + 4;
const BYTES_OF_HOW_ITS_CELLS_ARE_LAID: usize = 5 * 2 * 4;
const BYTES_THAT_SAY_HOW: usize = 4;
const IS_IN_CELLS: u8 = 1;
const COLOURS_ARE_SAID_FROM_BIT: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    Level(u32),
    SidesOf(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levels {
    pub coding: Coding,
    pub width: u32,
    pub height: u32,
    pub left_out: u32,
    pub held: Vec<Vec<u8>>,
    pub laid: Option<Laid>,
    pub colours: ColoursIn,
}

#[derive(Debug)]
pub enum Unread {
    Reading(io::Error),
    Unreadable,
}

struct Index {
    coding: Coding,
    width: u32,
    height: u32,
    laid: Option<Laid>,
    colours: ColoursIn,
    digests: Vec<[u8; BYTES_OF_A_DIGEST]>,
}

impl From<io::Error> for Unread {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            Self::Unreadable
        } else {
            Self::Reading(error)
        }
    }
}

impl From<Error> for Unread {
    fn from(_: Error) -> Self {
        Self::Unreadable
    }
}

const fn flags_of(is_in_cells: bool, colours: ColoursIn) -> u8 {
    let colours = match colours {
        ColoursIn::Bt709 => 0,
        ColoursIn::DisplayP3 => 1,
        ColoursIn::Working => 2,
    };

    let in_cells = if is_in_cells { IS_IN_CELLS } else { 0 };

    in_cells | (colours << COLOURS_ARE_SAID_FROM_BIT)
}

const fn said_by(flags: u8) -> Option<(bool, ColoursIn)> {
    let colours = match flags >> COLOURS_ARE_SAID_FROM_BIT {
        0 => ColoursIn::Bt709,
        1 => ColoursIn::DisplayP3,
        2 => ColoursIn::Working,
        _ => return None,
    };

    Some((flags & IS_IN_CELLS != 0, colours))
}

impl Since {
    pub fn level_of(self, (width, height): (u32, u32), levels: u32) -> u32 {
        let wanted = match self {
            Self::Level(level) => level,

            Self::SidesOf(across) => (0..levels)
                .find(|level| {
                    let (width, height) = Coding::level_of(width, height, *level);

                    width.max(height) <= across
                })
                .unwrap_or(levels),
        };

        wanted.min(levels.saturating_sub(1))
    }
}

impl Texture {
    #[must_use]
    pub fn since(mut self, since: Since) -> Levels {
        let left_out = since.level_of((self.width, self.height), self.levels.len() as u32);

        Levels {
            coding: self.coding,
            width: self.width,
            height: self.height,
            left_out,
            held: self.levels.split_off(left_out as usize),
            laid: self.laid,
            colours: self.colours,
        }
    }
}

impl From<Levels> for Texture {
    fn from(of: Levels) -> Self {
        let (width, height) = Coding::level_of(of.width, of.height, of.left_out);

        Self {
            coding: of.coding,
            width,
            height,
            levels: of.held,
            laid: of.laid,
            colours: of.colours,
        }
    }
}

impl Index {
    fn of(texture: &Texture) -> Self {
        Self {
            coding: texture.coding,
            width: texture.width,
            height: texture.height,
            laid: texture.laid,
            colours: texture.colours,
            digests: texture
                .levels
                .iter()
                .map(|level| *blake3::hash(level).as_bytes())
                .collect(),
        }
    }

    fn written(&self) -> Vec<u8> {
        let mut writer = Writer::default();

        writer.byte(tag_of(self.coding));
        writer.byte(flags_of(self.laid.is_some(), self.colours));
        writer.number(self.width);
        writer.number(self.height);
        writer.each(&self.digests, |writer, digest| writer.fixed(digest));

        if let Some(laid) = &self.laid {
            laid.pack(&mut writer);
        }

        let mut written = writer.done();

        let digest = blake3::hash(&written);

        written.extend_from_slice(digest.as_bytes());
        written
    }

    fn read(from: &mut (impl Read + ?Sized)) -> std::result::Result<Self, Unread> {
        let mut written = vec![0; BYTES_BEFORE_THE_DIGESTS];

        from.read_exact(&mut written)?;

        let mut reader = Reader::new(Kind::Texture, &written);

        let coding = coding_of(reader.byte()?).ok_or(Unread::Unreadable)?;
        let (is_in_cells, colours) = said_by(reader.byte()?).ok_or(Unread::Unreadable)?;
        let (width, height) = (reader.number()?, reader.number()?);
        let count = reader.number()?;

        if matches!(coding, Coding::LightBlocks | Coding::SharedExponent) {
            whole_sky(width, height)?;
        } else {
            sound(width, height)?;
        }

        if count == 0 || count > Coding::most_levels(width, height) {
            return Err(Unread::Unreadable);
        }

        let mut digest = [0; BYTES_OF_A_DIGEST];

        let mut digests = vec![digest; count as usize];
        let mut in_cells = vec![
            0;
            if is_in_cells {
                BYTES_OF_HOW_ITS_CELLS_ARE_LAID
            } else {
                0
            }
        ];

        from.read_exact(digests.as_flattened_mut())?;
        from.read_exact(&mut in_cells)?;
        from.read_exact(&mut digest)?;
        written.extend_from_slice(digests.as_flattened());
        written.extend_from_slice(&in_cells);

        if blake3::hash(&written) != digest {
            return Err(Unread::Unreadable);
        }

        let laid = is_in_cells
            .then(|| Laid::unpack(&mut Reader::new(Kind::Texture, &in_cells), [width, height]))
            .transpose()?;

        Ok(Self {
            coding,
            width,
            height,
            laid,
            colours,
            digests,
        })
    }

    const fn bytes(&self) -> u64 {
        let in_cells = if self.laid.is_some() {
            BYTES_OF_HOW_ITS_CELLS_ARE_LAID
        } else {
            0
        };

        (BYTES_BEFORE_THE_DIGESTS + in_cells + (self.digests.len() + 1) * BYTES_OF_A_DIGEST) as u64
    }

    const fn levels(&self) -> u32 {
        self.digests.len() as u32
    }

    fn bytes_of(&self, level: u32) -> u64 {
        let (width, height) = Coding::level_of(self.width, self.height, level);

        self.coding.bytes_of(width, height)
    }

    fn bytes_of_it_all(&self) -> u64 {
        self.bytes()
            + (0..self.levels())
                .map(|level| self.bytes_of(level))
                .sum::<u64>()
    }
}

pub fn packed_after(mut before: Vec<u8>, texture: &Texture) -> Vec<u8> {
    let index = Index::of(texture).written();
    let levels = texture.levels.iter().rev();

    before.reserve_exact(index.len() + levels.clone().map(Vec::len).sum::<usize>());
    before.extend_from_slice(&index);

    for level in levels {
        before.extend_from_slice(level);
    }

    before
}

pub fn packed(texture: &Texture) -> Vec<u8> {
    packed_after(Vec::new(), texture)
}

pub fn read(
    from: &mut (impl Read + ?Sized),
    bytes: u64,
    since: Since,
) -> std::result::Result<Levels, Unread> {
    let index = Index::read(from)?;

    if index.bytes_of_it_all() != bytes {
        return Err(Unread::Unreadable);
    }

    let left_out = since.level_of((index.width, index.height), index.levels());
    let mut held = Vec::with_capacity(index.digests.len() - left_out as usize);

    for level in (left_out..index.levels()).rev() {
        let mut texels = vec![0; index.bytes_of(level) as usize];

        from.read_exact(&mut texels)?;

        if blake3::hash(&texels) != index.digests[level as usize] {
            return Err(Unread::Unreadable);
        }

        held.push(texels);
    }

    held.reverse();

    Ok(Levels {
        coding: index.coding,
        width: index.width,
        height: index.height,
        left_out,
        held,
        laid: index.laid,
        colours: index.colours,
    })
}

fn unpacked_in_one_piece(bytes: &[u8]) -> Result<Texture> {
    let mut reader = Reader::new(Kind::Texture, bytes);

    let coding = coding_of(reader.byte()?).ok_or_else(|| reader.unreadable())?;
    let (width, height) = (reader.number()?, reader.number()?);
    let levels = reader.each(|reader| reader.bytes().map(<[u8]>::to_vec))?;

    sound(width, height)?;

    let laid = if reader.is_at_its_end() {
        None
    } else {
        Some(Laid::unpack(&mut reader, [width, height])?)
    };

    reader.end()?;

    let is_whole = !levels.is_empty()
        && levels.len() <= Coding::most_levels(width, height) as usize
        && (0..).zip(&levels).all(|(level, bytes)| {
            let (width, height) = Coding::level_of(width, height, level);

            coding.bytes_of(width, height) == bytes.len() as u64
        });

    if !is_whole {
        return Err(reader.unreadable());
    }

    Ok(Texture {
        coding,
        width,
        height,
        levels,
        laid,
        colours: ColoursIn::Bt709,
    })
}

pub fn with_levels_read_apart(bytes: Vec<u8>) -> Result<Vec<u8>> {
    let (said, in_one_piece) =
        bytes
            .split_at_checked(BYTES_THAT_SAY_HOW)
            .ok_or(Error::Unreadable {
                kind: Kind::Texture,
            })?;

    Ok([said, &packed(&unpacked_in_one_piece(in_one_piece)?)].concat())
}

#[cfg(test)]
pub mod tests {
    use laurus_color::ColoursIn;
    use laurus_core::Coding;

    use super::{BYTES_BEFORE_THE_DIGESTS, BYTES_OF_A_DIGEST, IS_IN_CELLS, Index, coding_of};
    use crate::{cells::Laid, packed::Writer, texture::Texture};

    fn number(bytes: &[u8], at: usize) -> Option<u32> {
        bytes
            .get(at..at + 4)
            .and_then(|number| number.try_into().ok())
            .map(u32::from_le_bytes)
    }

    fn index_said_by(bytes: &[u8]) -> Option<Index> {
        let coding = coding_of(*bytes.first()?)?;
        let [width, height, count] = [2, 6, 10].map(|at| number(bytes, at));

        let (width, height, count) = (width?, height?, count?);
        let laid = Laid {
            source: [0; 2],
            cell: [0; 2],
            pitch: [0; 2],
            offset: [0; 2],
            count: [0; 2],
        };

        (count <= Coding::most_levels(width, height)).then(|| Index {
            coding,
            width,
            height,
            laid: (bytes[1] & IS_IN_CELLS != 0).then_some(laid),
            colours: ColoursIn::Bt709,
            digests: vec![[0; BYTES_OF_A_DIGEST]; count as usize],
        })
    }

    pub fn with_right_digests(bytes: &[u8]) -> Vec<u8> {
        let mut whole = bytes.to_vec();

        let Some(index) = index_said_by(bytes) else {
            return whole;
        };

        let mut at = index.bytes() as usize;

        for level in (0..index.levels()).rev() {
            let end = at.saturating_add(index.bytes_of(level) as usize);
            let digest_at = BYTES_BEFORE_THE_DIGESTS + level as usize * BYTES_OF_A_DIGEST;

            let Some(texels) = bytes.get(at..end) else {
                break;
            };

            whole[digest_at..digest_at + BYTES_OF_A_DIGEST]
                .copy_from_slice(blake3::hash(texels).as_bytes());
            at = end;
        }

        let sealed = index.bytes() as usize - BYTES_OF_A_DIGEST;

        if let Some((before, after)) = whole.split_at_mut_checked(sealed)
            && let Some(digest) = after.first_chunk_mut::<BYTES_OF_A_DIGEST>()
        {
            *digest = *blake3::hash(before).as_bytes();
        }

        whole
    }

    pub fn in_one_piece(texture: &Texture) -> Vec<u8> {
        let mut writer = Writer::default();

        writer.byte(super::tag_of(texture.coding));
        writer.number(texture.width);
        writer.number(texture.height);
        writer.each(&texture.levels, |writer, level| writer.bytes(level));

        if let Some(laid) = &texture.laid {
            laid.pack(&mut writer);
        }

        writer.done()
    }
}
