use std::{
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

static MADE: AtomicUsize = AtomicUsize::new(0);

pub struct Scratch(PathBuf);

fn made_empty(folder: &Path) {
    match fs::remove_dir_all(folder) {
        Err(refused) if refused.kind() != ErrorKind::NotFound => {
            panic!("what an earlier process of this id left stays: {refused}")
        }

        _ => fs::create_dir_all(folder).expect("a scratch folder"),
    }
}

impl Scratch {
    pub fn made() -> Self {
        Self::named("laurus-fuzz")
    }

    pub fn named(name: &str) -> Self {
        Self::under(&env::temp_dir(), name)
    }

    pub fn under(folder: &Path, name: &str) -> Self {
        let folder = folder.join(format!(
            "{name}-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        made_empty(&folder);
        Self(folder)
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path(name);

        fs::write(&path, bytes).expect("a scratch file");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Scratch, made_empty};

    #[test]
    fn a_scratch_folder_goes_with_what_was_written_in_it() {
        let scratch = Scratch::made();
        let file = scratch.write("a", b"bytes");

        assert!(file.is_file());
        assert_eq!(scratch.path("a"), file);

        drop(scratch);

        assert!(!file.exists());
    }

    #[test]
    fn a_scratch_folder_holds_nothing_an_earlier_process_of_the_same_id_left() {
        let scratch = Scratch::named("laurus-emptied");

        fs::create_dir_all(scratch.path("nested")).expect("a folder");
        scratch.write("nested/left", b"behind");
        made_empty(scratch.folder());

        assert_eq!(fs::read_dir(scratch.folder()).expect("a folder").count(), 0);
    }

    #[test]
    fn a_scratch_folder_made_under_a_root_lives_inside_it_and_carries_its_name() {
        let root = Scratch::named("laurus-root");
        let child = Scratch::under(root.folder(), "inner");

        assert_eq!(child.folder().parent(), Some(root.folder()));
        assert!(
            child
                .folder()
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("inner-"))
        );

        let path = child.folder().to_path_buf();

        drop(child);

        assert!(!path.exists());
    }

    #[test]
    #[should_panic(expected = "what an earlier process of this id left stays")]
    fn a_scratch_folder_that_cannot_be_emptied_panics() {
        let root = Scratch::named("laurus-blocked");
        let file = root.write("not-a-folder", b"held");

        made_empty(&file);
    }
}
