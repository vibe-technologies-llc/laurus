use std::{
    fs::{self, File},
    io::{self, BufReader, Read},
    iter,
    path::Path,
    result::Result as StdResult,
    time::{Duration, SystemTime},
};

use crate::{
    error::{Error, Result},
    files,
    model::{self, Model, pages::Paged},
    panorama::{
        SkyLevels,
        kept::{self, with_what_is_seen_from_afar_apart},
    },
    pressed::pressed_not_at_all,
    stored::{
        BYTES_OF_A_HEADER, Header, Kind, Step, read_stored, read_stored_bytes, stored_parts,
        version_after, write_stored, write_stored_parts,
    },
    texture::{self, Levels, Since, Unread},
    worked,
};

pub const TEXTURES_COOKED_AS: u32 = 5;
pub const MODELS_COOKED_AS: u32 = 23;
pub const CUT_AS: u32 = 1;
pub const PANORAMAS_COOKED_AS: u32 = 2;
pub const PORTRAITS_DRAWN_AS: u32 = 1;
pub const SURFACES_WORKED_AS: u32 = 1;
pub const SOUNDS_COOKED_AS: u32 = 1;

const NOT_SAID: u32 = 0;
const BYTES_OF_A_NUMBER: usize = 4;
const READ_AT_A_TIME: usize = 128 << 10;
const MARKED_AGAIN_AFTER: Duration = Duration::from_secs(60 * 60);

pub const MODELS: Shelf = Shelf {
    folder: "models",
    kind: Kind::Model,
    steps: &[
        model::with_every_mesh_in_one_clump,
        without_saying_how_it_was_cooked::<2>,
        model::with_nothing_beside_its_corners,
        model::with_no_hierarchy,
        model::with_textures_that_repeat,
        model::with_no_morphs,
        model::with_no_chips,
        model::with_no_variants,
        model::with_no_dials,
        without_being_pressed,
        with_no_pages,
        with_nothing_said_of_their_stuff,
        with_no_slot_named,
        with_no_piece_that_breaks_further,
        with_no_sheen,
        with_nothing_that_seeps,
        with_nothing_polished,
        with_no_head_measured,
        with_no_piece_that_is_cut_out,
    ],
    says_how_since: 3,
    today: &[MODELS_COOKED_AS, TEXTURES_COOKED_AS],
};

pub const TEXTURES: Shelf = Shelf {
    folder: "textures",
    kind: Kind::Texture,
    steps: &[
        without_saying_how_it_was_cooked::<1>,
        texture::with_levels_read_apart,
    ],
    says_how_since: 2,
    today: &[TEXTURES_COOKED_AS],
};

pub const PICTURES: Shelf = Shelf {
    folder: "pictures",
    ..TEXTURES
};

pub const PANORAMAS: Shelf = Shelf {
    folder: "panoramas",
    kind: Kind::Panorama,
    steps: &[with_what_is_seen_from_afar_apart],
    says_how_since: 1,
    today: &[PANORAMAS_COOKED_AS],
};

pub const PORTRAITS: Shelf = Shelf {
    folder: "portraits",
    kind: Kind::Portrait,
    steps: &[],
    says_how_since: 1,
    today: &[PORTRAITS_DRAWN_AS],
};

pub const SURFACES: Shelf = Shelf {
    folder: "surfaces",
    kind: Kind::Worked,
    steps: &[worked::with_nothing_shared],
    says_how_since: 1,
    today: &[SURFACES_WORKED_AS],
};

pub const SOUNDS: Shelf = Shelf {
    folder: "sounds",
    kind: Kind::Sound,
    steps: &[],
    says_how_since: 1,
    today: &[SOUNDS_COOKED_AS],
};

pub const NOTES: Shelf = Shelf {
    folder: "notes",
    kind: Kind::Note,
    steps: &[],
    says_how_since: 1,
    today: &[PANORAMAS_COOKED_AS],
};

pub struct Shelf {
    pub folder: &'static str,
    kind: Kind,
    pub steps: &'static [Step],
    says_how_since: u32,
    today: &'static [u32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cook {
    Before,
    Today,
    Later,
    NotSaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looks {
    Strange,
    Broken,
    Cooked(Cook),
}

fn without_saying_how_it_was_cooked<const NUMBERS: usize>(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    let not_said = iter::repeat_n(NOT_SAID.to_le_bytes(), NUMBERS).flatten();

    bytes.splice(0..0, not_said.collect::<Vec<u8>>());

    Ok(bytes)
}

fn without_being_pressed(bytes: Vec<u8>) -> Result<Vec<u8>> {
    let (says_how, packed) = bytes
        .split_at_checked(MODELS.bytes_that_say_how())
        .ok_or(Error::Unreadable { kind: Kind::Model })?;

    Ok([says_how, &pressed_not_at_all(packed)].concat())
}

fn with_no_pages(bytes: Vec<u8>) -> Result<Vec<u8>> {
    let (says_how, pressed) = bytes
        .split_at_checked(MODELS.bytes_that_say_how())
        .ok_or(Error::Unreadable { kind: Kind::Model })?;

    Ok([says_how, &model::pages::with_no_pages(pressed)?].concat())
}

fn stepped_up_in_pages(
    bytes: &[u8],
    step: impl FnOnce(&[u8]) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let (says_how, paged) = bytes
        .split_at_checked(MODELS.bytes_that_say_how())
        .ok_or(Error::Unreadable { kind: Kind::Model })?;

    Ok([says_how, &step(paged)?].concat())
}

fn with_nothing_said_of_their_stuff(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_nothing_said_of_their_stuff)
}

fn with_no_slot_named(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_no_slot_named)
}

fn with_no_piece_that_breaks_further(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_no_piece_that_breaks_further)
}

fn with_no_sheen(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_no_sheen)
}

fn with_nothing_that_seeps(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_nothing_that_seeps)
}

fn with_nothing_polished(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_nothing_polished)
}

fn with_no_head_measured(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_no_head_measured)
}

fn with_no_piece_that_is_cut_out(bytes: Vec<u8>) -> Result<Vec<u8>> {
    stepped_up_in_pages(&bytes, model::pages::with_no_piece_that_is_cut_out)
}

fn cook_of(said: &[u8], today: &[u32]) -> Cook {
    let (numbers, _) = said.as_chunks::<BYTES_OF_A_NUMBER>();
    let beside_today = || {
        numbers
            .iter()
            .map(|number| u32::from_le_bytes(*number))
            .zip(today)
    };

    if beside_today().any(|(said, _)| said == NOT_SAID) {
        Cook::NotSaid
    } else if beside_today().any(|(said, today)| said < *today) {
        Cook::Before
    } else if beside_today().any(|(said, today)| said > *today) {
        Cook::Later
    } else {
        Cook::Today
    }
}

pub fn marked_as_used(path: &Path) {
    if files::pack_around(path).is_some() {
        return;
    }

    let now = SystemTime::now();
    let is_due = fs::metadata(path)
        .and_then(|held| held.modified())
        .is_ok_and(|used| {
            now.duration_since(used)
                .is_ok_and(|since| since >= MARKED_AGAIN_AFTER)
        });

    if !is_due {
        return;
    }

    let marked = File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(now));

    if let Err(error) = marked {
        tracing::debug!(
            error = &error as &dyn std::error::Error,
            path = %path.display(),
            "what is used of the library could not be marked so"
        );
    }
}

impl Shelf {
    const fn bytes_that_say_how(&self) -> usize {
        self.today.len() * BYTES_OF_A_NUMBER
    }

    pub fn keeps(&self, path: &Path, packed: &[u8]) -> Result<()> {
        let says_how: Vec<u8> = self
            .today
            .iter()
            .flat_map(|number| number.to_le_bytes())
            .collect();

        write_stored_parts(path, self.kind, self.steps, &[&says_how, packed])
    }

    pub fn packed_bytes(&self, packed: &[u8]) -> Vec<u8> {
        let says_how: Vec<u8> = self
            .today
            .iter()
            .flat_map(|number| number.to_le_bytes())
            .collect();

        stored_parts(self.kind, self.steps, &[&says_how, packed])
    }

    pub fn looked_into_bytes<T>(
        &self,
        path: &Path,
        bytes: Vec<u8>,
        unpacked: impl FnOnce(&[u8]) -> Result<T>,
    ) -> Result<T> {
        let payload = read_stored_bytes(path, bytes, self.kind, self.steps)?;
        let packed = payload
            .get(self.bytes_that_say_how()..)
            .ok_or(Error::Unreadable { kind: self.kind })?;

        unpacked(packed)
    }

    pub fn looked_into<T>(
        &self,
        path: &Path,
        unpacked: impl FnOnce(&[u8]) -> Result<T>,
    ) -> Result<T> {
        let payload = read_stored(path, self.kind, self.steps)?;
        let packed = payload
            .get(self.bytes_that_say_how()..)
            .ok_or(Error::Unreadable { kind: self.kind })?;

        unpacked(packed)
    }

    pub fn used<T>(&self, path: &Path, unpacked: impl FnOnce(&[u8]) -> Result<T>) -> Result<T> {
        marked_as_used(path);

        self.looked_into(path, unpacked)
    }

    fn brought_up<T>(
        &self,
        path: &Path,
        read: impl FnOnce(&mut dyn Read, u64) -> StdResult<T, Unread>,
    ) -> Result<T> {
        let unreadable = || Error::Unreadable { kind: self.kind };

        let payload = read_stored(path, self.kind, self.steps)?;
        let mut packed = payload
            .get(self.bytes_that_say_how()..)
            .ok_or_else(unreadable)?;

        let bytes = packed.len() as u64;
        let it = read(&mut packed, bytes).map_err(|_| unreadable())?;

        if files::pack_around(path).is_none()
            && let Err(error) = write_stored(path, self.kind, self.steps, &payload)
        {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                path = %path.display(),
                "what is kept in the library in levels could not be kept as it is today"
            );
        }

        Ok(it)
    }

    pub fn texture_since(&self, path: &Path, since: Since) -> Result<Levels> {
        self.read_apart(path, |from, bytes| texture::read(from, bytes, since))
    }

    pub fn sky_since(&self, path: &Path, since: Since) -> Result<SkyLevels> {
        self.read_apart(path, |from, bytes| kept::read(from, bytes, since))
    }

    fn read_apart<T>(
        &self,
        path: &Path,
        read: impl FnOnce(&mut dyn Read, u64) -> StdResult<T, Unread>,
    ) -> Result<T> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };
        let damaged = || Error::Damaged {
            path: path.to_owned(),
        };

        marked_as_used(path);

        let file = files::opened(path).map_err(reading)?;
        let length = file.length().map_err(reading)?;
        let mut file = BufReader::with_capacity(READ_AT_A_TIME, file);
        let mut beginning = Vec::with_capacity(BYTES_OF_A_HEADER + self.bytes_that_say_how());

        file.by_ref()
            .take(beginning.capacity() as u64)
            .read_to_end(&mut beginning)
            .map_err(reading)?;

        let Some(of_today) = Header::read(&beginning).filter(|header| {
            header.kind == self.kind && header.version == version_after(self.steps)
        }) else {
            return self.brought_up(path, read);
        };

        if of_today.bytes.checked_add(BYTES_OF_A_HEADER as u64) != Some(length) {
            return Err(damaged());
        }

        let bytes = of_today
            .bytes
            .saturating_sub(self.bytes_that_say_how() as u64);

        read(&mut file, bytes).map_err(|unread| match unread {
            Unread::Reading(source) => reading(source),
            Unread::Unreadable => damaged(),
        })
    }

    fn of_today(&self, path: &Path) -> Result<Option<Header>> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };
        let file = files::opened(path).map_err(reading)?;

        let length = file.length().map_err(reading)?;
        let mut beginning = Vec::with_capacity(BYTES_OF_A_HEADER);

        file.take(BYTES_OF_A_HEADER as u64)
            .read_to_end(&mut beginning)
            .map_err(reading)?;

        let Some(header) = Header::read(&beginning).filter(|header| {
            header.kind == self.kind && header.version == version_after(self.steps)
        }) else {
            return Ok(None);
        };

        if header.bytes.checked_add(BYTES_OF_A_HEADER as u64) != Some(length) {
            return Err(Error::Damaged {
                path: path.to_owned(),
            });
        }

        Ok(Some(header))
    }

    pub fn in_pages(&self, path: &Path) -> Result<Paged> {
        let Some(header) = self.of_today(path)? else {
            return self.used(path, Model::unpressed).map(Paged::of_a_whole);
        };

        marked_as_used(path);

        let says_how = self.bytes_that_say_how() as u64;
        let bytes = header.bytes.saturating_sub(says_how);

        Paged::read(path, BYTES_OF_A_HEADER as u64 + says_how, bytes).map_err(|source| {
            Error::Reading {
                path: path.to_owned(),
                source,
            }
        })?
    }

    pub fn looks(&self, path: &Path) -> io::Result<Looks> {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        let before_what_it_is = BYTES_OF_A_HEADER + self.bytes_that_say_how();

        let mut beginning = Vec::with_capacity(before_what_it_is);

        file.take(before_what_it_is as u64)
            .read_to_end(&mut beginning)?;

        let Some(header) = Header::read(&beginning).filter(|header| header.kind == self.kind)
        else {
            return Ok(Looks::Strange);
        };

        let is_whole = header.version > 0
            && header.bytes.checked_add(BYTES_OF_A_HEADER as u64) == Some(length)
            && beginning.len() == before_what_it_is;

        Ok(if !is_whole {
            Looks::Broken
        } else if header.version > version_after(self.steps) {
            Looks::Cooked(Cook::Later)
        } else if header.version < self.says_how_since {
            Looks::Cooked(Cook::NotSaid)
        } else {
            Looks::Cooked(cook_of(&beginning[BYTES_OF_A_HEADER..], self.today))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Cook, cook_of};

    #[test]
    fn what_was_cooked_is_told_by_what_it_says_of_how() {
        let said = |numbers: [u32; 2]| {
            let bytes: Vec<u8> = numbers.into_iter().flat_map(u32::to_le_bytes).collect();

            cook_of(&bytes, &[5, 7])
        };

        assert_eq!(said([5, 7]), Cook::Today);
        assert_eq!(said([4, 7]), Cook::Before);
        assert_eq!(said([5, 6]), Cook::Before);
        assert_eq!(said([6, 6]), Cook::Before);
        assert_eq!(said([5, 8]), Cook::Later);
        assert_eq!(said([0, 0]), Cook::NotSaid);
    }
}
