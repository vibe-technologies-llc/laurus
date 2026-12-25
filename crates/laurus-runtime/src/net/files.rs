use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

use bevy_ecs::resource::Resource;
use laurus_scene::{Packs, Unpacked, Unpacking};
use parking_lot::Mutex;

pub const MOST_FILES: usize = 4096;
const MOST_FILES_IN_A_MESSAGE: usize = 256;
const MOST_BYTES_OF_A_NAME: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holds {
    TheScene,
    APrefab,
    AScript,
    AStory,
    ACast,
    ATable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub holds: Holds,
    pub digest: Digest,
}

pub type Files = BTreeMap<String, Held>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Differs {
    AnotherScene { theirs: String, ours: String },
    Written { holds: Holds, file: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garbled {
    Unpacking(Unpacking),
    TooManyFiles(u32),
    NameTooLong { bytes: usize },
    HoldsNothingKnown(u8),
}

#[derive(Default)]
struct Ledger {
    files: Files,
    changes: u64,
}

#[derive(Clone, Default, Resource)]
pub struct FilesPlayed(Arc<Mutex<Ledger>>);

#[derive(Default)]
pub struct Compared {
    told: Files,
    theirs: Files,
    seen: u64,
    pub differs: BTreeSet<Differs>,
}

impl From<Unpacking> for Garbled {
    fn from(why: Unpacking) -> Self {
        Self::Unpacking(why)
    }
}

impl Digest {
    pub fn of(text: &str) -> Self {
        let mut hasher = blake3::Hasher::new();

        for line in text.lines() {
            hasher.update(line.as_bytes());
            hasher.update(b"\n");
        }

        let [one, two, three, four, five, six, seven, eight, ..] = *hasher.finalize().as_bytes();

        Self(u64::from_le_bytes([
            one, two, three, four, five, six, seven, eight,
        ]))
    }
}

impl Holds {
    const ALL: [Self; 6] = [
        Self::TheScene,
        Self::APrefab,
        Self::AScript,
        Self::AStory,
        Self::ACast,
        Self::ATable,
    ];

    fn numbered(number: u8) -> Result<Self, Garbled> {
        Self::ALL
            .get(usize::from(number))
            .copied()
            .ok_or(Garbled::HoldsNothingKnown(number))
    }
}

impl fmt::Display for Holds {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::TheScene => "scene",
            Self::APrefab => "prefab",
            Self::AScript => "script",
            Self::AStory => "story",
            Self::ACast => "cast",
            Self::ATable => "table",
        })
    }
}

impl fmt::Display for Differs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AnotherScene { theirs, ours } => write!(
                formatter,
                "they play the scene {theirs}, and {ours} is played here"
            ),

            Self::Written { holds, file } => {
                write!(
                    formatter,
                    "the {holds} {file} is not the same there as here"
                )
            }
        }
    }
}

impl FilesPlayed {
    pub fn scene(&self) -> Option<String> {
        the_scene_of(&self.0.lock().files).cloned()
    }

    pub fn holds(&self, file: &str, holds: Holds, text: &str) {
        let held = Held {
            holds,
            digest: Digest::of(text),
        };
        let mut ledger = self.0.lock();

        if holds == Holds::TheScene {
            ledger
                .files
                .retain(|name, held| name == file || held.holds != Holds::TheScene);
        }

        if ledger.files.insert(file.to_owned(), held) != Some(held) {
            ledger.changes += 1;
        }
    }
}

pub fn the_scene_of(files: &Files) -> Option<&String> {
    files
        .iter()
        .find(|(_, held)| held.holds == Holds::TheScene)
        .map(|(file, _)| file)
}

fn differing(ours: &Files, theirs: &Files) -> BTreeSet<Differs> {
    let another_scene = the_scene_of(ours)
        .zip(the_scene_of(theirs))
        .filter(|(ours, theirs)| ours != theirs)
        .map(|(ours, theirs)| Differs::AnotherScene {
            theirs: theirs.clone(),
            ours: ours.clone(),
        });

    ours.iter()
        .filter(|(file, held)| {
            theirs
                .get(*file)
                .is_some_and(|theirs| theirs.digest != held.digest)
        })
        .map(|(file, held)| Differs::Written {
            holds: held.holds,
            file: file.clone(),
        })
        .chain(another_scene)
        .collect()
}

impl Compared {
    pub fn tells(&mut self, played: &FilesPlayed) -> Vec<Vec<u8>> {
        let ledger = played.0.lock();

        if ledger.changes == self.seen {
            return Vec::new();
        }

        let anew: Files = ledger
            .files
            .iter()
            .filter(|(file, held)| {
                file.len() <= MOST_BYTES_OF_A_NAME && self.told.get(*file) != Some(*held)
            })
            .map(|(file, held)| (file.clone(), *held))
            .collect();

        self.seen = ledger.changes;
        self.told.clone_from(&ledger.files);
        self.compares();

        files_written(&anew)
    }

    pub fn hears(&mut self, files: Files) {
        if files.values().any(|held| held.holds == Holds::TheScene) {
            self.theirs.retain(|_, held| held.holds != Holds::TheScene);
        }

        for (file, held) in files {
            if self.theirs.len() < MOST_FILES || self.theirs.contains_key(&file) {
                self.theirs.insert(file, held);
            }
        }

        self.compares();
    }

    fn compares(&mut self) {
        let differs = differing(&self.told, &self.theirs);

        for differs in differs.difference(&self.differs) {
            tracing::warn!(
                %differs,
                "one may still join, and what the host holds is what is played"
            );
        }

        self.differs = differs;
    }
}

pub fn files_written(files: &Files) -> Vec<Vec<u8>> {
    let files: Vec<_> = files.iter().collect();

    files
        .chunks(MOST_FILES_IN_A_MESSAGE)
        .map(|files| {
            let mut bytes = Vec::new();

            bytes.pack_count(files.len() as u64);

            for (file, held) in files {
                bytes.push(held.holds as u8);
                bytes.pack_text(file);
                bytes.extend_from_slice(&held.digest.0.to_le_bytes());
            }

            bytes
        })
        .collect()
}

pub fn files_read(bytes: &[u8]) -> Result<Files, Garbled> {
    let mut bytes = Unpacked(bytes);

    let count = bytes.small_count()?;

    if count as usize > MOST_FILES_IN_A_MESSAGE {
        return Err(Garbled::TooManyFiles(count));
    }

    let mut files = Files::new();

    for _ in 0..count {
        let holds = Holds::numbered(bytes.byte()?)?;
        let file = bytes.text()?;

        if file.len() > MOST_BYTES_OF_A_NAME {
            return Err(Garbled::NameTooLong { bytes: file.len() });
        }

        files.insert(
            file.to_owned(),
            Held {
                holds,
                digest: Digest(bytes.long()?),
            },
        );
    }

    bytes.ended()?;

    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::{Compared, Differs, FilesPlayed, Holds, files_read};

    fn played(files: &[(&str, Holds, &str)]) -> FilesPlayed {
        let played = FilesPlayed::default();

        for (file, holds, text) in files {
            played.holds(file, *holds, text);
        }

        played
    }

    fn tells(one: &mut Compared, played: &FilesPlayed, other: &mut Compared) -> usize {
        let messages = one.tells(played);

        for message in &messages {
            other.hears(files_read(message).expect("read"));
        }

        messages.len()
    }

    #[test]
    fn a_file_that_holds_the_same_but_for_how_its_lines_end_does_not_differ_and_one_changed_is_named_until_it_is_the_same()
     {
        let host = played(&[
            (
                "town.toml",
                Holds::TheScene,
                "laurus = \"scene\"\nversion = 1\n",
            ),
            ("door.rhai", Holds::AScript, "fn begins() {}\n"),
            ("only-there.toml", Holds::APrefab, ""),
        ]);
        let guest = played(&[
            (
                "town.toml",
                Holds::TheScene,
                "laurus = \"scene\"\r\nversion = 1\r\n",
            ),
            ("door.rhai", Holds::AScript, "fn begins() { print(1); }\n"),
        ]);
        let (mut at_the_host, mut at_the_guest) = (Compared::default(), Compared::default());

        assert_eq!(tells(&mut at_the_host, &host, &mut at_the_guest), 1);
        assert_eq!(tells(&mut at_the_guest, &guest, &mut at_the_host), 1);

        let wanted = Differs::Written {
            holds: Holds::AScript,
            file: "door.rhai".to_owned(),
        };

        assert!(at_the_host.differs.iter().eq([&wanted]));
        assert!(at_the_guest.differs.iter().eq([&wanted]));
        assert_eq!(
            wanted.to_string(),
            "the script door.rhai is not the same there as here"
        );
        assert_eq!(tells(&mut at_the_host, &host, &mut at_the_guest), 0);

        host.holds("door.rhai", Holds::AScript, "fn begins() { print(1); }");

        assert_eq!(tells(&mut at_the_host, &host, &mut at_the_guest), 1);
        assert!(at_the_host.differs.is_empty() && at_the_guest.differs.is_empty());
    }

    #[test]
    fn another_scene_is_told_by_the_names_of_both() {
        let host = played(&[("town.toml", Holds::TheScene, "one")]);
        let guest = played(&[("market.toml", Holds::TheScene, "one")]);
        let (mut at_the_host, mut at_the_guest) = (Compared::default(), Compared::default());

        tells(&mut at_the_host, &host, &mut at_the_guest);
        tells(&mut at_the_guest, &guest, &mut at_the_host);

        let said: Vec<String> = at_the_guest
            .differs
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            said,
            ["they play the scene town.toml, and market.toml is played here"]
        );
        assert_eq!(at_the_host.differs.len(), 1);

        guest.holds("town.toml", Holds::TheScene, "one");
        tells(&mut at_the_guest, &guest, &mut at_the_host);

        assert!(at_the_host.differs.is_empty() && at_the_guest.differs.is_empty());
    }
}
