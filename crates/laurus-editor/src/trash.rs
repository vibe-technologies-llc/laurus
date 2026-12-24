use std::{
    ffi::{OsStr, OsString},
    fmt::Write as _,
    fs::{self, DirBuilder, File},
    io::{self, Write as _},
    os::unix::{
        ffi::OsStrExt as _,
        fs::{DirBuilderExt as _, MetadataExt as _},
    },
    path::{Path, PathBuf},
};

use jiff::ZonedDateTime;
use rustix::process::getuid;

use crate::error::{Error, Result};

const TRASH: &str = "Trash";
const HOLDS: &str = "files";
const TELLS: &str = "info";
const TOLD_IN: &str = ".trashinfo";
const FOR_THIS_PERSON_ALONE: u32 = 0o700;
const MOST_TURNS: u32 = 10_000;
const AS_THE_DESKTOP_DATES_IT: &str = "%Y-%m-%dT%H:%M:%S";

#[derive(Clone, Debug)]
pub struct Trash {
    home: PathBuf,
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

fn put_into(bin: &Path, said: &str, path: &Path) -> io::Result<()> {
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
    let text = format!(
        "[Trash Info]\nPath={said}\nDeletionDate={}\n",
        ZonedDateTime::now().strftime(AS_THE_DESKTOP_DATES_IT)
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
            .and_then(|()| fs::rename(path, &into));

        if moved.is_err() {
            fs::remove_file(&told).ok();
        }

        return moved;
    }

    Err(io::ErrorKind::AlreadyExists.into())
}

impl Trash {
    pub fn beside(data: &Path) -> Self {
        Self {
            home: data.with_file_name(TRASH),
        }
    }

    fn of_its_volume(path: &Path) -> io::Result<()> {
        let top = volume_of(path)?;
        let bin = top.join(format!(".{TRASH}-{}", getuid().as_raw()));
        let within = path.strip_prefix(&top).unwrap_or(path);

        put_into(&bin, &percent_encoded(within), path)
    }

    pub fn takes(&self, path: &Path) -> Result<()> {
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
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::{Path, PathBuf},
        process,
    };

    use super::{Trash, percent_encoded, put_into, volume_of};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(named: &str) -> Self {
            let folder = env::temp_dir().join(format!("laurus-trash-{named}-{}", process::id()));

            fs::create_dir_all(folder.join("project")).expect("a folder");
            Self(folder)
        }

        fn write(&self, file: &str, text: &str) -> PathBuf {
            let path = self.0.join("project").join(file);

            fs::write(&path, text).expect("a file");
            path
        }

        fn reads(&self, file: &str) -> String {
            fs::read_to_string(self.0.join(file)).unwrap_or_else(|_| panic!("{file}"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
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
    fn the_top_of_a_volume_is_where_it_is_mounted() {
        assert_eq!(
            volume_of(Path::new("/proc/self/status")).expect("a volume"),
            Path::new("/proc")
        );
    }
}
