use std::{
    ffi::{OsStr, OsString},
    fmt::Write as _,
    fs::{self, DirBuilder, File},
    io::{self, Read as _, Write as _},
    os::unix::{
        ffi::OsStrExt as _,
        fs::{DirBuilderExt as _, MetadataExt as _},
    },
    path::{Path, PathBuf},
};

use jiff::ZonedDateTime;
use rustix::{
    fs::{CWD, RenameFlags, renameat_with},
    io::Errno,
    process::getuid,
};
use tracing::warn;

use crate::error::{Error, Result};

const TRASH: &str = "Trash";
const HOLDS: &str = "files";
const TELLS: &str = "info";
const TOLD_IN: &str = ".trashinfo";
const FOR_THIS_PERSON_ALONE: u32 = 0o700;
const MOST_TURNS: u32 = 10_000;
const MOMENT: &str = "X-Laurus-Moment";
const AS_THE_DESKTOP_DATES_IT: &str = "%Y-%m-%dT%H:%M:%S";

#[derive(Clone, Debug)]
pub struct Trash {
    home: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thrown {
    origin: PathBuf,
    held: PathBuf,
    told: PathBuf,
    said: String,
    identity: [u64; 2],
}

fn percent_encoded(path: &Path) -> String {
    let mut text = String::new();

    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            text.push(byte.into());
        } else {
            write!(text, "%{byte:02X}").ok();
        }
    }

    text
}

fn volume_of(path: &Path) -> io::Result<PathBuf> {
    let folder = path.parent().unwrap_or(path);
    let device = fs::symlink_metadata(path)?.dev();

    let top = folder
        .ancestors()
        .take_while(|above| fs::metadata(above).is_ok_and(|about| about.dev() == device))
        .last();

    Ok(top.unwrap_or(folder).to_owned())
}

fn turned(name: &OsStr, turn: u32) -> OsString {
    let mut turned = name.to_owned();

    if turn > 1 {
        turned.push(format!(".{turn}"));
    }

    turned
}

fn told_beside(name: &OsStr) -> OsString {
    let mut told = name.to_owned();

    told.push(TOLD_IN);
    told
}

fn identity_of(path: &Path) -> io::Result<[u64; 2]> {
    let about = fs::symlink_metadata(path)?;

    Ok([about.dev(), about.ino()])
}

fn renamed_over_nothing(from: &Path, to: &Path) -> io::Result<()> {
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
            renamed_once_seen_to_be_free(from, to)
        }

        renamed => renamed.map_err(Into::into),
    }
}

fn renamed_once_seen_to_be_free(from: &Path, to: &Path) -> io::Result<()> {
    match fs::symlink_metadata(to) {
        Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::rename(from, to),
        Err(error) => Err(error),
    }
}

impl Thrown {
    pub fn origin(&self) -> &Path {
        &self.origin
    }

    fn is_still_in_the_trash(&self) -> bool {
        identity_of(&self.held).is_ok_and(|identity| identity == self.identity)
            && holds_only(&self.told, self.said.as_bytes()).unwrap_or(false)
    }
}

fn holds_only(path: &Path, expected: &[u8]) -> io::Result<bool> {
    let one_past_the_end = expected.len() as u64 + 1;
    let mut held = Vec::new();

    File::open(path)?
        .take(one_past_the_end)
        .read_to_end(&mut held)?;

    Ok(held == expected)
}

fn put_into(bin: &Path, said: &str, path: &Path) -> io::Result<Thrown> {
    let [holds, tells] = [HOLDS, TELLS].map(|within| bin.join(within));

    for folder in [&holds, &tells] {
        DirBuilder::new()
            .recursive(true)
            .mode(FOR_THIS_PERSON_ALONE)
            .create(folder)?;
    }

    if !fs::symlink_metadata(bin)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }

    let name = path.file_name().ok_or(io::ErrorKind::InvalidFilename)?;
    let now = ZonedDateTime::now();
    let text = format!(
        "[Trash Info]\nPath={said}\nDeletionDate={}\n{MOMENT}={}\n",
        now.strftime(AS_THE_DESKTOP_DATES_IT),
        now.timestamp().as_nanosecond()
    );

    for turn in 1..=MOST_TURNS {
        let name = turned(name, turn);
        let into = holds.join(&name);
        let told = tells.join(told_beside(&name));

        let mut file = match File::create_new(&told) {
            Err(taken) if taken.kind() == io::ErrorKind::AlreadyExists => continue,
            file => file?,
        };

        if fs::symlink_metadata(&into).is_ok() {
            fs::remove_file(&told)?;

            continue;
        }

        let moved = file
            .write_all(text.as_bytes())
            .and_then(|()| identity_of(path))
            .and_then(|identity| fs::rename(path, &into).map(|()| identity));

        return match moved {
            Ok(identity) => Ok(Thrown {
                origin: path.to_owned(),
                held: into,
                told,
                said: text,
                identity,
            }),

            Err(error) => {
                fs::remove_file(&told).ok();

                Err(error)
            }
        };
    }

    Err(io::ErrorKind::AlreadyExists.into())
}

impl Trash {
    pub fn beside(data: &Path) -> Self {
        Self {
            home: data.with_file_name(TRASH),
        }
    }

    fn of_its_volume(path: &Path) -> io::Result<Thrown> {
        let top = volume_of(path)?;
        let bin = top.join(format!(".{TRASH}-{}", getuid().as_raw()));
        let within = path.strip_prefix(&top).unwrap_or(path);

        put_into(&bin, &percent_encoded(within), path)
    }

    pub fn takes(&self, path: &Path) -> Result<Thrown> {
        let taken = match put_into(&self.home, &percent_encoded(path), path) {
            Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                Self::of_its_volume(path)
            }

            taken => taken,
        };

        taken.map_err(|source| Error::Trashing {
            path: path.to_owned(),
            source,
        })
    }

    pub fn gives_back(thrown: &Thrown) -> Result<()> {
        let path = || thrown.origin.clone();
        let refused = |source| Error::GivingBack {
            path: path(),
            source,
        };

        if !thrown.is_still_in_the_trash() {
            return Err(Error::NoLongerInTheTrash { path: path() });
        }

        if let Some(folder) = thrown.origin.parent() {
            fs::create_dir_all(folder).map_err(refused)?;
        }

        renamed_over_nothing(&thrown.held, &thrown.origin).map_err(|source| {
            if source.kind() == io::ErrorKind::AlreadyExists {
                Error::SomethingStands { path: path() }
            } else {
                refused(source)
            }
        })?;

        if let Err(error) = fs::remove_file(&thrown.told) {
            warn!(
                "{} stayed behind in the trash: {error}",
                thrown.told.display()
            );
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    use laurus_fuzz::Scratch as FuzzScratch;

    use super::{
        Thrown, Trash, percent_encoded, put_into, renamed_once_seen_to_be_free, volume_of,
    };
    use crate::error::Error;

    struct Scratch(PathBuf, FuzzScratch);

    impl Scratch {
        fn new(named: &str) -> Self {
            let scratch = FuzzScratch::named(&format!("laurus-trash-{named}"));
            let folder = scratch.folder().to_path_buf();

            fs::create_dir_all(scratch.path("project")).expect("a folder");
            Self(folder, scratch)
        }

        fn write(&self, file: &str, text: &str) -> PathBuf {
            let path = self.1.path("project").join(file);

            fs::write(&path, text).expect("a file");
            path
        }

        fn reads(&self, file: &str) -> String {
            fs::read_to_string(self.1.path(file)).unwrap_or_else(|_| panic!("{file}"))
        }
    }

    #[test]
    fn what_is_thrown_away_stands_in_the_trash_with_where_it_was_and_when() {
        let scratch = Scratch::new("whole");
        let trash = Trash::beside(&scratch.0.join("laurus"));

        let path = scratch.write("a chair, żółty.glb", "a chair");

        trash.takes(&path).expect("room in the trash");

        let told = scratch.reads("Trash/info/a chair, żółty.glb.trashinfo");
        let lines: Vec<&str> = told.lines().collect();
        let date = lines[2].strip_prefix("DeletionDate=").expect("a date");

        assert!(!path.exists());
        assert_eq!(scratch.reads("Trash/files/a chair, żółty.glb"), "a chair");
        assert_eq!(lines[0], "[Trash Info]");
        assert_eq!(lines[1], format!("Path={}", percent_encoded(&path)));
        assert!(lines[1].ends_with("/a%20chair%2C%20%C5%BC%C3%B3%C5%82ty.glb"));
        assert_eq!(date.len(), "2026-01-02T03:04:05".len());
    }

    #[test]
    fn two_files_of_one_name_and_a_folder_all_stand_in_the_trash() {
        let scratch = Scratch::new("turns");
        let trash = Trash::beside(&scratch.0.join("laurus"));

        for text in ["first", "second"] {
            trash
                .takes(&scratch.write("hum.ogg", text))
                .expect("room in the trash");
        }

        scratch.write("kept.txt", "beside");
        trash
            .takes(&scratch.0.join("project"))
            .expect("room in the trash");

        assert_eq!(scratch.reads("Trash/files/hum.ogg"), "first");
        assert_eq!(scratch.reads("Trash/files/hum.ogg.2"), "second");
        assert!(
            scratch
                .reads("Trash/info/hum.ogg.2.trashinfo")
                .contains("/project/hum.ogg\n")
        );
        assert_eq!(scratch.reads("Trash/files/project/kept.txt"), "beside");
    }

    #[test]
    fn what_cannot_be_moved_stays_where_it_is_and_the_trash_tells_nothing_of_it() {
        let scratch = Scratch::new("stays");

        let gone = scratch.0.join("project/gone.glb");
        let refused = put_into(&scratch.0.join("Trash"), "gone.glb", &gone);
        let told = fs::read_dir(scratch.0.join("Trash/info")).expect("a folder");

        assert!(refused.is_err());
        assert_eq!(told.count(), 0);
    }

    #[test]
    fn what_is_given_back_from_any_bin_leaves_nothing_of_it_there() {
        let scratch = Scratch::new("given-back");
        let path = scratch.write("hum.ogg", "a hum");

        let thrown = put_into(&scratch.0.join(".Trash-7"), "project/hum.ogg", &path)
            .expect("room in the bin");

        Trash::gives_back(&thrown).expect("it is still there");

        assert_eq!(scratch.reads("project/hum.ogg"), "a hum");
        assert!(!scratch.0.join(".Trash-7/files/hum.ogg").exists());
        assert!(!scratch.0.join(".Trash-7/info/hum.ogg.trashinfo").exists());
    }

    #[test]
    fn another_thing_under_the_same_name_in_the_trash_is_not_taken_for_what_was_thrown() {
        let scratch = Scratch::new("another");
        let trash = Trash::beside(&scratch.0.join("laurus"));

        let thrown = trash
            .takes(&scratch.write("hum.ogg", "mine"))
            .expect("room in the trash");

        fs::remove_dir_all(scratch.0.join("Trash")).expect("an emptied trash");

        let theirs = trash
            .takes(&scratch.write("hum.ogg", "theirs"))
            .expect("room in the trash");
        let of_a_reused_inode = Thrown {
            identity: theirs.identity,
            ..thrown.clone()
        };

        for gone in [&thrown, &of_a_reused_inode] {
            assert!(matches!(
                Trash::gives_back(gone),
                Err(Error::NoLongerInTheTrash { .. })
            ));
        }

        assert_eq!(scratch.reads("Trash/files/hum.ogg"), "theirs");
    }

    #[test]
    fn where_a_rename_cannot_refuse_to_replace_it_is_looked_first() {
        let scratch = Scratch::new("looked");
        let from = scratch.write("from", "from");
        let to = scratch.write("to", "to");

        assert!(renamed_once_seen_to_be_free(&from, &to).is_err());
        assert_eq!(scratch.reads("project/to"), "to");

        renamed_once_seen_to_be_free(&from, &scratch.0.join("project/free")).expect("room");

        assert_eq!(scratch.reads("project/free"), "from");
    }

    #[test]
    fn the_top_of_a_volume_is_where_it_is_mounted() {
        assert_eq!(
            volume_of(Path::new("/proc/self/status")).expect("a volume"),
            Path::new("/proc")
        );
    }
}
