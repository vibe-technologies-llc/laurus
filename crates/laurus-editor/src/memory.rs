use std::{
    io,
    path::{self, Path, PathBuf},
};

use glam::{DVec3, Vec3};
use laurus_asset::write_whole;
use laurus_runtime::settings;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::error::{Error, Result};

const KIND: &str = "editor";
const FILE: &str = "editor.toml";
const OPENED: &str = "opened";
pub(crate) const PANES: &str = "panes";
const STOOD: &str = "stood";
const SCENE: &str = "scene";
const AT: &str = "at";
const TOWARD: &str = "toward";
const MOST_STOOD: usize = 64;
const MOST_OPENED: usize = 12;
const LENGTH_OF_A_UNIT_WITHIN: f32 = 1e-6;

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub scene: PathBuf,
    pub at: DVec3,
    pub toward: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    kept_at: Option<PathBuf>,
    opened: Vec<PathBuf>,
    stood: Vec<Stood>,
    panes: Option<Value>,
    pub(crate) besides: Table,
}

fn three(written: &Value) -> Option<DVec3> {
    let parts: Vec<f64> = written
        .as_array()?
        .iter()
        .filter_map(Value::as_float)
        .collect();

    <[f64; 3]>::try_from(parts)
        .ok()
        .map(DVec3::from)
        .filter(|three| three.is_finite())
}

impl Stood {
    fn read(written: &Value) -> Option<Self> {
        let path = PathBuf::from(written.get(SCENE)?.as_str()?);
        let toward = three(written.get(TOWARD)?)?.as_vec3();
        let is_a_unit = (toward.length() - 1.0).abs() <= LENGTH_OF_A_UNIT_WITHIN;

        let toward = if is_a_unit {
            toward
        } else {
            toward.try_normalize()?
        };

        Some(Self {
            scene: Some(path).filter(|path| path.is_absolute())?,
            at: three(written.get(AT)?)?,
            toward,
        })
    }

    fn written(&self) -> Option<Value> {
        let three = |three: DVec3| Value::Array(three.to_array().map(Value::Float).to_vec());

        Some(Value::Table(Table::from_iter([
            (
                SCENE.to_owned(),
                Value::String(self.scene.to_str()?.to_owned()),
            ),
            (AT.to_owned(), three(self.at)),
            (TOWARD.to_owned(), three(self.toward.as_dvec3())),
        ])))
    }
}

impl Memory {
    fn understood(text: &str, path: &Path) -> laurus_scene::Result<Self> {
        let mut table = undated(text, KIND, STEPS)?;

        settings::QUALITY.discard_invalid(&mut table);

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
        let stood = table
            .remove(STOOD)
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Stood::read)
            .take(MOST_STOOD)
            .collect();

        Ok(Self {
            kept_at: Some(path.to_owned()),
            opened,
            stood,
            panes: table.remove(PANES),
            besides: table,
        })
    }

    pub fn within(settings: &Path) -> Result<Self> {
        let path = settings.join(FILE);
        let remembering = |source| Error::Remembering {
            path: path.clone(),
            source,
        };

        let text = match settings::read(&path) {
            Ok(text) => text,

            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    kept_at: Some(path),
                    ..Self::default()
                });
            }

            Err(error) => return Err(remembering(error)),
        };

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
        table.insert(
            STOOD.to_owned(),
            Value::Array(self.stood.iter().filter_map(Stood::written).collect()),
        );

        if let Some(panes) = &self.panes {
            table.insert(PANES.to_owned(), panes.clone());
        }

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

    pub fn stands(&mut self, scene: &Path, at: DVec3, toward: Vec3) {
        let Ok(scene) = path::absolute(scene) else {
            return;
        };

        self.stood.retain(|stood| stood.scene != scene);
        self.stood.insert(0, Stood { scene, at, toward });
        self.stood.truncate(MOST_STOOD);
    }

    pub fn stood_in(&self, scene: &Path) -> Option<&Stood> {
        let scene = path::absolute(scene).ok()?;

        self.stood.iter().find(|stood| stood.scene == scene)
    }

    pub fn last_within(&self, folder: &Path) -> Option<&Path> {
        let folder = path::absolute(folder).ok()?;

        self.stood
            .iter()
            .map(|stood| stood.scene.as_path())
            .find(|scene| scene.starts_with(&folder) && scene.is_file())
    }

    pub const fn panes(&self) -> Option<&Value> {
        self.panes.as_ref()
    }

    pub fn panes_are(&mut self, panes: Value) {
        self.panes = Some(panes);
    }

    pub fn opened(&self) -> &[PathBuf] {
        &self.opened
    }
}

#[cfg(test)]
mod fuzzed;

#[cfg(test)]
mod tests {
    use std::{env, fs, path::Path, process};

    use laurus_runtime::settings::{INVERT, QUALITY, SPEED};

    use super::{FILE, MOST_OPENED, Memory};
    use crate::error::Error;

    const TOWARD_NOT_OF_A_LENGTH_OF_ONE: &str = "laurus = \"editor\"
version = 1

[[stood]]
scene = \"/\"
at = [1.5, 2.0, 3.0]
toward = [0.0, 0.5, 1.0]
";

    #[test]
    fn what_was_opened_is_remembered_the_latest_first() {
        let settings = env::temp_dir().join(format!("laurus-editor-memory-{}", process::id()));
        let mut memory = Memory::within(&settings).expect("nothing yet");

        for turn in 0..2 * MOST_OPENED {
            memory.opens(&Path::new("/somewhere").join(turn.to_string()));
        }

        QUALITY.store(&mut memory.besides, 2.0);
        SPEED.store(&mut memory.besides, 1.25);
        INVERT.store(&mut memory.besides, 1.0);
        memory.opens(Path::new("/somewhere/20"));
        memory.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        assert_eq!(again, memory);
        assert_eq!(again.preview().quality, 2.0);
        assert_eq!(again.preview().sensitivity, 1.25);
        assert!(again.preview().inverted);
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

    #[test]
    fn a_direction_that_was_made_a_unit_is_the_same_when_it_is_written_and_read_again() {
        let settings = env::temp_dir().join(format!("laurus-editor-toward-{}", process::id()));

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(settings.join(FILE), TOWARD_NOT_OF_A_LENGTH_OF_ONE).expect("a file");

        let first = Memory::within(&settings).expect("a memory");

        first.keep().expect("written");

        let second = Memory::within(&settings).expect("a memory");

        first.keep().expect("written");

        let third = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        assert_eq!(second.stood, first.stood);
        assert_eq!(third.stood, first.stood);
        assert_eq!(first.stood.len(), 1);
    }
}
