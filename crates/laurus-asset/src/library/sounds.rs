use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write as _},
    path::{Path, PathBuf},
    result::Result as StdResult,
};

use crate::{
    error::{Error, Result},
    files::{self, Opened},
    library::{
        Library,
        shelf::{SOUNDS, SOUNDS_COOKED_AS, marked_as_used},
    },
    model::BYTES_OF_A_NAME,
    stored::{BYTES_OF_A_HEADER, Header, Kind, version_after, write_stored_later, write_through},
    tailored::Tailored,
};

const BYTES_READ_AT_ONCE: usize = 128 << 10;
const BYTES_OF_HOW: usize = 4;
const BYTES_OF_A_CUT: usize = 24;
const IS_ALL_QUIET: u32 = 1;
const BEFORE_THE_SOUND: usize = BYTES_OF_A_HEADER + BYTES_OF_HOW + BYTES_OF_A_CUT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundCut {
    pub rate: u32,
    pub frames: u64,
    pub cut_before: u64,
    pub is_all_quiet: bool,
}

pub struct SoundKept {
    pub file: Opened,
    pub begins_at: u64,
    pub cut: Option<SoundCut>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SoundOnItsShelf {
    pub path: PathBuf,
    pub made: super::Made,
}

#[derive(Debug, thiserror::Error)]
pub enum Uncooked<E> {
    #[error(transparent)]
    Library(#[from] Error),
    #[error(transparent)]
    Sound(E),
}

impl SoundCut {
    pub fn begins_after(&self) -> f64 {
        if self.rate == 0 {
            return 0.0;
        }

        self.cut_before as f64 / f64::from(self.rate)
    }

    fn packed(&self) -> [u8; BYTES_OF_A_CUT] {
        let mut bytes = [0; BYTES_OF_A_CUT];
        let flags = if self.is_all_quiet { IS_ALL_QUIET } else { 0 };

        bytes[..4].copy_from_slice(&self.rate.to_le_bytes());
        bytes[4..8].copy_from_slice(&flags.to_le_bytes());
        bytes[8..16].copy_from_slice(&self.frames.to_le_bytes());
        bytes[16..].copy_from_slice(&self.cut_before.to_le_bytes());

        bytes
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        let (rate, rest) = bytes.split_first_chunk::<4>()?;
        let (flags, rest) = rest.split_first_chunk::<4>()?;
        let (frames, rest) = rest.split_first_chunk::<8>()?;
        let cut_before = rest.first_chunk::<8>()?;

        Some(Self {
            rate: u32::from_le_bytes(*rate),
            frames: u64::from_le_bytes(*frames),
            cut_before: u64::from_le_bytes(*cut_before),
            is_all_quiet: u32::from_le_bytes(*flags) & IS_ALL_QUIET != 0,
        })
    }
}

impl SoundKept {
    pub fn at(path: &Path) -> io::Result<Self> {
        let mut file = files::opened(path)?;

        let length = file.length()?;
        let mut beginning = Vec::with_capacity(BEFORE_THE_SOUND);

        file.by_ref()
            .take(BEFORE_THE_SOUND as u64)
            .read_to_end(&mut beginning)?;

        let is_ours = Header::read(&beginning).is_some_and(|header| {
            header.kind == Kind::Sound
                && header.version == version_after(SOUNDS.steps)
                && header.bytes.checked_add(BYTES_OF_A_HEADER as u64) == Some(length)
        });
        let cut = beginning
            .get(BYTES_OF_A_HEADER + BYTES_OF_HOW..)
            .filter(|_| is_ours)
            .and_then(SoundCut::read);
        let begins_at = if cut.is_some() {
            BEFORE_THE_SOUND as u64
        } else {
            0
        };

        file.seek(SeekFrom::Start(begins_at))?;

        Ok(Self {
            file,
            begins_at,
            cut,
        })
    }
}

fn digest_of(path: &Path) -> io::Result<[u8; 32]> {
    let mut file = files::opened(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut read = vec![0; BYTES_READ_AT_ONCE];

    loop {
        match file.read(&mut read)? {
            0 => return Ok(*hasher.finalize().as_bytes()),
            bytes => hasher.update(&read[..bytes]),
        };
    }
}

fn name_of_a_sound(source: &[u8; 32], says: Tailored) -> [u8; BYTES_OF_A_NAME] {
    let mono = [u8::from(says.mono == Some(true))];
    let silence = says
        .silence_under
        .map(|under| under.to_bits().to_le_bytes());
    let loops = says.loops_over.map(|over| over.to_bits().to_le_bytes());

    let said = |number: &Option<[u8; 8]>| number.map_or_else(Vec::new, |bits| bits.to_vec());

    super::named(
        b"sound",
        SOUNDS_COOKED_AS,
        &[&mono, &said(&silence), &said(&loops), source],
    )
}

impl Library {
    pub fn path_of_a_sound(&self, path: &Path, says: Tailored) -> Result<PathBuf> {
        let source = digest_of(path).map_err(|source| Error::Reading {
            path: path.to_owned(),
            source,
        })?;

        Ok(self.path_on(&SOUNDS, &name_of_a_sound(&source, says)))
    }

    pub fn sound<E>(
        &self,
        path: &Path,
        says: Tailored,
        cook: impl FnOnce(&mut File) -> StdResult<SoundCut, E>,
    ) -> StdResult<SoundOnItsShelf, Uncooked<E>> {
        self.wanted.still()?;

        let on_its_shelf = self.path_of_a_sound(path, says)?;

        if SoundKept::at(&on_its_shelf).is_ok_and(|kept| kept.cut.is_some()) {
            marked_as_used(&on_its_shelf);

            return Ok(SoundOnItsShelf {
                path: on_its_shelf,
                made: super::Made::Before,
            });
        }

        let mut failed = None;

        let written = write_through(&on_its_shelf, |file| {
            write_stored_later(file, Kind::Sound, SOUNDS.steps, |file| {
                let begins_at = file.stream_position()?;

                file.write_all(&[0; BYTES_OF_HOW + BYTES_OF_A_CUT])?;

                let cut = cook(file).map_err(|error| {
                    failed = Some(error);

                    io::Error::from(io::ErrorKind::InvalidData)
                })?;

                file.seek(SeekFrom::Start(begins_at))?;
                file.write_all(&SOUNDS_COOKED_AS.to_le_bytes())?;
                file.write_all(&cut.packed())
            })
        });

        match (failed, written) {
            (Some(error), _) => Err(Uncooked::Sound(error)),
            (None, Err(error)) => Err(error.into()),

            (None, Ok(())) => Ok(SoundOnItsShelf {
                path: on_its_shelf,
                made: super::Made::JustNow,
            }),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::{
        convert::Infallible,
        env, fs,
        io::{Read as _, Write as _},
        path::PathBuf,
        process,
    };

    use super::{SoundCut, SoundKept, name_of_a_sound};
    use crate::{
        library::{
            Library, Made,
            shelf::{Cook, Looks, SOUNDS},
        },
        stored::{Kind, read_stored},
        tailored::Tailored,
    };

    pub const A_CUT: SoundCut = SoundCut {
        rate: 48_000,
        frames: 96_000,
        cut_before: 24_000,
        is_all_quiet: false,
    };

    const MONO: Tailored = Tailored {
        mono: Some(true),
        silence_under: None,
        loops_over: None,
        most_across: None,
        turns_green: None,
        as_numbers: None,
        packs: None,
    };

    pub fn kept_in(folder: &std::path::Path) -> PathBuf {
        let source = folder.join("wind.wav");

        fs::create_dir_all(folder).expect("a folder");
        fs::write(&source, "a sound").expect("a file");

        Library::in_folder(folder.join("library"))
            .sound(&source, MONO, |file| {
                file.write_all(b"RIFF and so on").expect("written");

                Ok::<_, Infallible>(A_CUT)
            })
            .expect("a sound")
            .path
    }

    #[test]
    fn a_sound_is_named_by_what_is_done_to_it() {
        let name = |says| name_of_a_sound(&[7; 32], says);
        let quieter = Tailored {
            silence_under: Some(-60.0),
            ..Tailored::default()
        };
        let looped = Tailored {
            loops_over: Some(-60.0),
            ..Tailored::default()
        };

        let names = [
            name(MONO),
            name(quieter),
            name(looped),
            name(MONO.or(quieter)),
        ];

        for (at, one) in names.iter().enumerate() {
            assert!(!names[at + 1..].contains(one), "{at}");
        }

        assert_ne!(name(MONO), name_of_a_sound(&[8; 32], MONO));
    }

    #[test]
    fn a_sound_is_cooked_once_and_read_from_after_what_was_cut_of_it() {
        let folder = env::temp_dir().join(format!("laurus-sounds-{}", process::id()));
        let path = kept_in(&folder);
        let mut kept = SoundKept::at(&path).expect("a sound");
        let mut sound = String::new();

        kept.file.read_to_string(&mut sound).expect("read");

        assert_eq!(sound, "RIFF and so on");
        assert_eq!(kept.cut, Some(A_CUT));
        assert!((A_CUT.begins_after() - 0.5).abs() < 1e-12);

        let again = Library::in_folder(folder.join("library"))
            .sound(&folder.join("wind.wav"), MONO, |_| Err("cooked twice"))
            .expect("a sound");

        assert_eq!((again.path, again.made), (path.clone(), Made::Before));
        assert!(read_stored(&path, Kind::Sound, SOUNDS.steps).is_ok());
        assert_eq!(
            SOUNDS.looks(&path).expect("a file"),
            Looks::Cooked(Cook::Today)
        );

        let source = SoundKept::at(&folder.join("wind.wav")).expect("a file");

        assert_eq!((source.begins_at, source.cut), (0, None));

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn what_could_not_be_cooked_leaves_nothing_behind() {
        let folder = env::temp_dir().join(format!("laurus-no-sound-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("wind.wav"), "a sound").expect("a file");

        let refused = Library::in_folder(folder.join("library")).sound(
            &folder.join("wind.wav"),
            MONO,
            |_| Err("no sound"),
        );
        let left = fs::read_dir(folder.join("library/sounds")).expect("a shelf");

        assert!(matches!(refused, Err(super::Uncooked::Sound("no sound"))));
        assert_eq!(left.count(), 0);

        fs::remove_dir_all(&folder).ok();
    }
}
