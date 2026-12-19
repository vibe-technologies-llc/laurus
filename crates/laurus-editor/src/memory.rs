use std::{
    fs, io,
    path::{self, Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::error::{Error, Result};

const KIND: &str = "editor";
const FILE: &str = "editor.toml";
const OPENED: &str = "opened";
const MOST_OPENED: usize = 12;
const MOST_BYTES: u64 = 1 << 20;

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    kept_at: Option<PathBuf>,
    opened: Vec<PathBuf>,
    besides: Table,
}

impl Memory {
    fn understood(text: &str, path: &Path) -> laurus_scene::Result<Self> {
        let mut table = undated(text, KIND, STEPS)?;

        let opened = table
            .remove(OPENED)
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(PathBuf::from))
            .filter(|path| path.is_absolute())
            .take(MOST_OPENED)
            .collect();

        Ok(Self {
            kept_at: Some(path.to_owned()),
            opened,
            besides: table,
        })
    }

    pub fn within(settings: &Path) -> Result<Self> {
        let path = settings.join(FILE);
        let remembering = |source| Error::Remembering {
            path: path.clone(),
            source,
        };

        match fs::metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    kept_at: Some(path),
                    ..Self::default()
                });
            }

            Err(error) => return Err(remembering(error)),

            Ok(found) if found.len() > MOST_BYTES => {
                return Err(remembering(io::ErrorKind::FileTooLarge.into()));
            }

            Ok(_) => {}
        }

        let text = fs::read_to_string(&path).map_err(remembering)?;

        Self::understood(&text, &path).map_err(|source| Error::Remembered { path, source })
    }

    fn written(&self) -> String {
        let opened = self
            .opened
            .iter()
            .filter_map(|path| path.to_str().map(|path| Value::String(path.to_owned())))
            .collect();

        let mut table = self.besides.clone();

        table.insert(OPENED.to_owned(), Value::Array(opened));

        format!("{}\n{table}", headed(KIND, STEPS))
    }

    pub fn keep(&self) -> Result<()> {
        let Some(path) = &self.kept_at else {
            return Ok(());
        };

        write_whole(path, &[self.written().as_bytes()]).map_err(|source| Error::Keeping {
            path: path.clone(),
            source,
        })
    }

    pub fn opens(&mut self, path: &Path) {
        let Ok(path) = path::absolute(path) else {
            return;
        };

        self.opened.retain(|before| *before != path);
        self.opened.insert(0, path);
        self.opened.truncate(MOST_OPENED);
    }

    pub fn opened(&self) -> &[PathBuf] {
        &self.opened
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::Path, process};

    use super::{FILE, MOST_OPENED, Memory};
    use crate::error::Error;

    #[test]
    fn what_was_opened_is_remembered_the_latest_first() {
        let settings = env::temp_dir().join(format!("laurus-editor-memory-{}", process::id()));
        let mut memory = Memory::within(&settings).expect("nothing yet");

        for turn in 0..2 * MOST_OPENED {
            memory.opens(&Path::new("/somewhere").join(turn.to_string()));
        }

        memory.opens(Path::new("/somewhere/20"));
        memory.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        assert_eq!(again, memory);
        assert_eq!(again.opened().len(), MOST_OPENED);
        assert_eq!(again.opened()[0], Path::new("/somewhere/20"));
        assert_eq!(again.opened()[1], Path::new("/somewhere/23"));

        fs::write(settings.join(FILE), "laurus = \"scene\"\nversion = 1").expect("a file");

        assert!(matches!(
            Memory::within(&settings),
            Err(Error::Remembered { .. })
        ));

        fs::remove_dir_all(&settings).ok();
    }
}
