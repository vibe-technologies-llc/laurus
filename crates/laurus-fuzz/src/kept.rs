use std::{
    env,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process,
};

use crate::dice::told_apart;

const TRYING: &str = "trying";
const BROKEN: &str = "broken";
const FAILURE: &str = "failure";
const SAID: &str = "said";
const TOLD: &str = "told";
const PLAYED: &str = "played";
const CRATE: &str = "CARGO_PKG_NAME";
const MARK_OF_A_BUILD: &str = "CACHEDIR.TAG";
const HEAD: usize = 16;

pub struct Kept {
    folder: PathBuf,
}

impl Kept {
    pub fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn fresh(target: &str) -> Self {
        let folder = folder_of(target).join(process::id().to_string());

        fs::create_dir_all(&folder).expect("a folder for the run");
        Self { folder }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn trying(&self) -> Trying {
        Trying {
            file: File::create(self.folder.join(TRYING)).expect("a file for what is tried"),
            count: 0,
        }
    }

    pub fn forgets_what_was_tried(&self) {
        fs::remove_file(self.folder.join(TRYING)).ok();
    }

    pub fn tried(&self) -> Option<Tried> {
        let mut file = File::open(self.folder.join(TRYING)).ok()?;
        let mut head = [0; HEAD];

        file.read_exact(&mut head).ok()?;

        let (count, length) = head.split_at(HEAD / 2);
        let count = u64::from_le_bytes(count.try_into().ok()?);
        let length = u64::from_le_bytes(length.try_into().ok()?);
        let mut input = Vec::new();

        file.take(length).read_to_end(&mut input).ok()?;

        Some(Tried { count, input })
    }

    pub fn keep_broken(&self, input: &[u8]) {
        fs::write(self.folder.join(BROKEN), input).expect("the input is kept");
    }

    pub fn broken(&self) -> Option<Vec<u8>> {
        fs::read(self.folder.join(BROKEN)).ok()
    }

    pub fn keep_failure(&self, words: &str) {
        fs::write(self.folder.join(FAILURE), words).expect("the failure is kept");
    }

    pub fn failure(&self) -> Option<String> {
        fs::read_to_string(self.folder.join(FAILURE)).ok()
    }

    pub fn tell(&self, words: &str) {
        fs::write(self.folder.join(TOLD), words).expect("the count is kept");
    }

    pub fn told(&self) -> Option<String> {
        fs::read_to_string(self.folder.join(TOLD)).ok()
    }

    pub fn for_what_is_said(&self) -> File {
        File::create(self.folder.join(SAID)).expect("a file for what is said")
    }

    pub fn said(&self) -> String {
        fs::read(self.folder.join(SAID)).map_or_else(
            |_| String::new(),
            |bytes| String::from_utf8_lossy(&bytes).into_owned(),
        )
    }

    pub fn to_play(&self, input: &[u8]) -> PathBuf {
        let path = self.folder.join(PLAYED);

        fs::write(&path, input).expect("the input is written to be played");
        path
    }

    pub fn left_behind(self, input: &[u8]) -> PathBuf {
        let name = format!("{:016x}", told_apart(input));
        let path = self
            .folder
            .parent()
            .map_or_else(|| PathBuf::from(&name), |folder| folder.join(&name));

        fs::write(&path, input).expect("the input is left behind");
        self.let_go();
        path
    }

    pub fn let_go(self) {
        fs::remove_dir_all(&self.folder).ok();

        for parent in self.folder.ancestors().skip(1).take(2) {
            fs::remove_dir(parent).ok();
        }
    }
}

pub struct Tried {
    pub count: u64,
    pub input: Vec<u8>,
}

pub struct Trying {
    file: File,
    count: u64,
}

impl Trying {
    pub fn now(&mut self, input: &[u8]) {
        let mut head = [0; HEAD];

        self.count += 1;
        head[..HEAD / 2].copy_from_slice(&self.count.to_le_bytes());
        head[HEAD / 2..].copy_from_slice(&(input.len() as u64).to_le_bytes());

        let written = self
            .file
            .seek(SeekFrom::Start(0))
            .and_then(|_| self.file.write_all(&head))
            .and_then(|()| self.file.write_all(input));

        written.expect("what is tried is written down");
    }
}

fn folder_of(target: &str) -> PathBuf {
    let of_the_crate = env::var(CRATE).unwrap_or_else(|_| "unnamed".to_owned());

    folder_of_the_build()
        .join("tmp")
        .join("fuzz")
        .join(format!("{of_the_crate}.{}", target.replace("::", ".")))
}

fn folder_of_the_build() -> PathBuf {
    let binary = env::current_exe().expect("the test's own binary");

    binary
        .ancestors()
        .find(|folder| folder.join(MARK_OF_A_BUILD).is_file())
        .map_or_else(env::temp_dir, Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::Kept;

    #[test]
    fn what_is_being_tried_can_be_read_by_another() {
        let kept = Kept::fresh("kept::tried");
        let mut trying = kept.trying();

        trying.now(b"a long input");
        trying.now(b"short");

        let tried = kept.tried().expect("what was tried last");

        assert_eq!(tried.count, 2);
        assert_eq!(tried.input, b"short");

        let path = kept.left_behind(b"short");

        assert_eq!(std::fs::read(&path).expect("what was left"), b"short");

        std::fs::remove_file(path).expect("the file");
    }
}
