mod aside;
mod branches;
mod changes;
mod committing;
mod diffs;
mod history;
mod large;
mod locks;
mod mending;
mod merging;
mod racy;
mod remotes;
mod served;
mod sweeping;
mod thrown;
mod web;

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{self, Command},
    sync::atomic::{AtomicUsize, Ordering},
};

use laurus_git::{Change, Kind, Repository};

pub const AUTHOR: &str = "Ada Lovelace";
pub const EMAIL: &str = "ada@example.org";
pub const ASKS_NO_HELPER_OF_THE_PERSON: &str = "[credential]\n\thelper =\n";
pub const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
place.at = [0.0, 1.0, 0.0]
lamp.lumens = 500.0
";

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn made() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);

        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "git-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

pub fn appended(path: &Path, text: &str) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .expect("a file to add to");

    file.write_all(text.as_bytes()).expect("written");
}

pub fn written(folder: &Path, file: &str, text: &str) {
    let path = folder.join(file);

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(path, text).expect("a file");
}

pub fn weighty(folder: &Path, file: &str, bytes: &[u8]) {
    let path = folder.join(file);

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(path, bytes).expect("a file");
}

pub fn read(folder: &Path, file: &str) -> String {
    fs::read_to_string(folder.join(file)).expect("a file")
}

pub fn git_is_installed() -> bool {
    Command::new("git")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

pub fn git(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");

    assert!(
        output.status.success(),
        "{arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout).expect("text")
}

pub fn made_in(folder: &Path) -> Repository {
    fs::create_dir_all(folder).expect("a folder");
    Repository::made(folder).expect("a repository");
    appended(
        &folder.join(".git/config"),
        &format!("[user]\n\tname = {AUTHOR}\n\temail = {EMAIL}\n{ASKS_NO_HELPER_OF_THE_PERSON}"),
    );

    opened(folder)
}

pub fn opened(folder: &Path) -> Repository {
    Repository::open(folder)
        .expect("a repository")
        .expect("one is there")
}

pub fn committed(repository: &Repository, files: &[&str], message: &str) {
    let files: Vec<String> = files.iter().map(|file| (*file).to_owned()).collect();

    repository.commit_files(&files, message).expect("a commit");
}

pub fn change(file: &str, kind: Kind) -> Change {
    Change {
        file: file.to_owned(),
        kind,
    }
}
