use std::{
    fs, io,
    path::{self, Path, PathBuf},
    thread::{Builder, JoinHandle},
    time::{Duration, SystemTime},
};

use laurus_asset::write_whole;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::{
    document::Document,
    error::{Error, Result},
};

const KIND: &str = "unsaved";
const SCENE: &str = "scene";
const TEXT: &str = "text";
const FOLDER: &str = "unsaved";
const MOST_BYTES: u64 = 64 << 20;
const LONGEST_NAME: usize = 200;
const WRITTEN_EVERY: Duration = Duration::from_secs(10);
const WRITER: &str = "laurus-unsaved";

const STEPS: &[Step] = &[];

#[derive(Debug, Default)]
pub struct Unsaved {
    folder: Option<PathBuf>,
    written_at: Option<PathBuf>,
    writes: Option<JoinHandle<Result<()>>>,
    revision: u64,
    waited: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub text: String,
    pub ago: Duration,
}

fn named_after(scene: &Path) -> String {
    let word: String = scene
        .to_string_lossy()
        .chars()
        .map(|letter| if letter == '/' { '%' } else { letter })
        .collect();
    let from = word
        .char_indices()
        .map(|(at, _)| at)
        .find(|at| word.len() - at <= LONGEST_NAME)
        .unwrap_or_default();

    format!("{}.{KIND}", &word[from..])
}

fn written(scene: &Path, text: String) -> String {
    let table = Table::from_iter([
        (
            SCENE.to_owned(),
            Value::String(scene.to_string_lossy().into_owned()),
        ),
        (TEXT.to_owned(), Value::String(text)),
    ]);

    format!("{}\n{table}", headed(KIND, STEPS))
}

impl Unsaved {
    pub fn within(settings: &Path) -> Self {
        let mut unsaved = Self::default();

        unsaved.folder = Some(settings.join(FOLDER));
        unsaved
    }

    fn place_of(&self, scene: &Path) -> Option<(PathBuf, PathBuf)> {
        let scene = path::absolute(scene).ok()?;
        let place = self.folder.as_ref()?.join(named_after(&scene));

        Some((scene, place))
    }

    pub fn left_of(&self, scene: &Path) -> Result<Option<Left>> {
        let Some((scene, place)) = self.place_of(scene) else {
            return Ok(None);
        };
        let remembering = |source| Error::Remembering {
            path: place.clone(),
            source,
        };

        let about = match fs::metadata(&place) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            about => about.map_err(remembering)?,
        };

        if about.len() > MOST_BYTES {
            return Err(remembering(io::ErrorKind::FileTooLarge.into()));
        }

        let text = fs::read_to_string(&place).map_err(remembering)?;
        let mut table = undated(&text, KIND, STEPS).map_err(|source| Error::Remembered {
            path: place.clone(),
            source,
        })?;

        let is_of_this_scene = table.get(SCENE).and_then(Value::as_str) == scene.to_str();
        let ago = about
            .modified()
            .ok()
            .and_then(|written| SystemTime::now().duration_since(written).ok())
            .unwrap_or_default();

        Ok(match table.remove(TEXT) {
            Some(Value::String(text)) if is_of_this_scene => Some(Left { text, ago }),
            _ => None,
        })
    }

    pub fn is_of(&mut self, scene: &Path) {
        self.written_at = self.place_of(scene).map(|(_, place)| place);
    }

    pub fn follows(&mut self, document: &Document, passed: Duration) -> Result<()> {
        if self.folder.is_none() {
            return Ok(());
        }

        if !document.is_unsaved() {
            return self.forgets();
        }

        self.waited += passed;

        if self.waited < WRITTEN_EVERY || self.revision == document.revision() {
            return Ok(());
        }

        self.ends_writing()?;

        let Some((scene, place)) = self.place_of(document.path()) else {
            return Ok(());
        };

        if self
            .written_at
            .as_ref()
            .is_some_and(|before| *before != place)
        {
            self.forgets()?;
        }

        self.waited = Duration::ZERO;
        self.revision = document.revision();
        self.written_at = Some(place.clone());

        let text = document.put_into_text();
        let writes = move || {
            let text = written(&scene, text()?);

            write_whole(&place, &[text.as_bytes()]).map_err(|source| Error::Keeping {
                path: place,
                source,
            })
        };

        self.writes = Builder::new().name(WRITER.to_owned()).spawn(writes).ok();

        Ok(())
    }

    fn ends_writing(&mut self) -> Result<()> {
        self.writes
            .take()
            .and_then(|writes| writes.join().ok())
            .unwrap_or(Ok(()))
    }

    pub fn forgets(&mut self) -> Result<()> {
        let Some(place) = self.written_at.take() else {
            return Ok(());
        };
        let written = self.ends_writing();

        self.waited = Duration::ZERO;
        self.revision = 0;

        match fs::remove_file(&place) {
            Err(source) if source.kind() != io::ErrorKind::NotFound => Err(Error::Remembering {
                path: place,
                source,
            }),
            _ => written,
        }
    }
}

impl Drop for Unsaved {
    fn drop(&mut self) {
        self.ends_writing().ok();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{LONGEST_NAME, named_after};

    #[test]
    fn a_name_is_one_file_however_deep_or_long_the_path_is() {
        let long = format!("/somewhere/{}/scene.toml", "ü".repeat(300));

        let named = named_after(Path::new(&long));

        assert_eq!(
            named_after(Path::new("/a/b.toml")),
            "%a%b.toml.unsaved".to_owned()
        );
        assert!(named.len() <= LONGEST_NAME + ".unsaved".len());
        assert!(named.ends_with("%scene.toml.unsaved"));
    }
}
