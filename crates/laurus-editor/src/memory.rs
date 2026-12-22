use std::{
    io, mem,
    path::{self, Path, PathBuf},
    time::{Duration, SystemTime},
};

use glam::{DVec3, Vec3};
use laurus_asset::write_whole;
use laurus_runtime::settings;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    layout::part_the_scripts_from_the_view,
};

const KIND: &str = "editor";
const FILE: &str = "editor.toml";
const OPENED: &str = "opened";
pub(crate) const PANES: &str = "panes";
const STOOD: &str = "stood";
const SCENE: &str = "scene";
const AT: &str = "at";
const TOWARD: &str = "toward";
const PATH: &str = "path";
const MOST_STOOD: usize = 64;
const MOST_OPENED: usize = 12;
const LENGTH_OF_A_UNIT_WITHIN: f32 = 1e-6;

const STEPS: &[Step] = &[opened_as_tables, scripts_beside_the_view];

#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub scene: PathBuf,
    pub at: DVec3,
    pub toward: Vec3,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub path: PathBuf,
    pub at: Option<SystemTime>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    kept_at: Option<PathBuf>,
    opened: Vec<Visit>,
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

fn opened_as_tables(mut table: Table) -> Table {
    if let Some(Value::Array(opened)) = table.get_mut(OPENED) {
        for one in opened {
            if let Value::String(path) = one {
                *one = Value::Table(Table::from_iter([(
                    PATH.to_owned(),
                    Value::String(mem::take(path)),
                )]));
            }
        }
    }

    table
}

fn scripts_beside_the_view(mut table: Table) -> Table {
    if let Some(panes) = table.get_mut(PANES) {
        part_the_scripts_from_the_view(panes);
    }

    table
}

fn in_whole_seconds(at: SystemTime) -> Option<u64> {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .map(|since| since.as_secs())
}

impl Visit {
    fn read(written: &Value) -> Option<Self> {
        let path = PathBuf::from(written.get(PATH)?.as_str()?);
        let at = written
            .get(AT)
            .and_then(Value::as_integer)
            .and_then(|seconds| u64::try_from(seconds).ok())
            .and_then(|seconds| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds)));

        Some(Self {
            path: Some(path).filter(|path| path.is_absolute())?,
            at,
        })
    }

    fn written(&self) -> Option<Value> {
        let mut table = Table::from_iter([(
            PATH.to_owned(),
            Value::String(self.path.to_str()?.to_owned()),
        )]);

        if let Some(seconds) = self
            .at
            .and_then(in_whole_seconds)
            .and_then(|seconds| i64::try_from(seconds).ok())
        {
            table.insert(AT.to_owned(), Value::Integer(seconds));
        }

        Some(Value::Table(table))
    }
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
            .filter_map(Visit::read)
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
        let opened = self.opened.iter().filter_map(Visit::written).collect();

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

    #[must_use]
    pub fn kept_nowhere(mut self) -> Self {
        self.kept_at = None;

        self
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

    pub fn opens(&mut self, path: &Path, at: SystemTime) {
        let Ok(path) = path::absolute(path) else {
            return;
        };
        let at = in_whole_seconds(at)
            .and_then(|seconds| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds)));

        self.opened.retain(|before| before.path != path);
        self.opened.insert(0, Visit { path, at });
        self.opened.truncate(MOST_OPENED);
    }

    pub fn forgets(&mut self, path: &Path) {
        self.opened.retain(|before| before.path != path);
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

    pub fn opened(&self) -> &[Visit] {
        &self.opened
    }
}

#[cfg(test)]
mod fuzzed;

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::Path,
        process,
        time::{Duration, SystemTime},
    };

    use laurus_runtime::settings::{INVERT, QUALITY, SPEED};

    use super::{FILE, MOST_OPENED, Memory, Visit};
    use crate::{error::Error, layout};

    const OPENED_BEFORE_IT_SAID_WHEN: &str = "laurus = \"editor\"
version = 1
opened = [\"/somewhere/walk\", \"/somewhere/scenes/cellar.toml\", \"relative\", \"/somewhere/hills\"]
";

    const TOWARD_NOT_OF_A_LENGTH_OF_ONE: &str = "laurus = \"editor\"
version = 1

[[stood]]
scene = \"/\"
at = [1.5, 2.0, 3.0]
toward = [0.0, 0.5, 1.0]
";

    const WITH_THE_SCRIPTS_AMONG_THE_TABS_OF_THE_VIEW: &str = "laurus = \"editor\"
version = 2
opened = []
stood = []

[panes]
shares = [0.5, 2.0, 0.5]

[[panes.across]]
front = 0
tabs = [\"entities\"]

[[panes.across]]
shares = [1.5, 0.5]

[[panes.across.down]]
front = 1
tabs = [\"view\", \"scripts\"]

[[panes.across.down]]
front = 2
tabs = [\"files\", \"git\", \"messages\", \"costs\", \"graph\", \"profiler\", \"packs\", \"free\", \"timeline\"]

[[panes.across]]
front = 1
tabs = [\"parts\", \"motion\"]
";

    #[test]
    fn an_arrangement_kept_with_the_scripts_among_the_tabs_of_the_view_opens_with_them_beside_it() {
        let settings = env::temp_dir().join(format!("laurus-editor-beside-{}", process::id()));

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(
            settings.join(FILE),
            WITH_THE_SCRIPTS_AMONG_THE_TABS_OF_THE_VIEW,
        )
        .expect("a file");

        let older = Memory::within(&settings).expect("a memory");

        older.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        let [first, second] = [&older, &again].map(|memory| {
            let dock = memory
                .panes()
                .and_then(layout::read)
                .expect("the arrangement");

            layout::written(&dock).expect("a layout")
        });
        let middle = &first["across"][1];

        assert_eq!(first, second);
        assert_eq!(first["across"][0]["tabs"][0].as_str(), Some("entities"));
        assert_eq!(first["across"][2]["front"].as_integer(), Some(1));
        assert_eq!(middle["shares"][0].as_float(), Some(1.5));
        assert_eq!(middle["down"][1]["front"].as_integer(), Some(2));
        assert_eq!(
            middle["down"][0]["across"].to_string().replace('\n', ""),
            "[{ front = 0, tabs = [\"view\"] }, { front = 0, tabs = [\"scripts\"] }]"
        );
    }

    #[test]
    fn what_was_opened_is_remembered_the_latest_first() {
        let settings = env::temp_dir().join(format!("laurus-editor-memory-{}", process::id()));
        let mut memory = Memory::within(&settings).expect("nothing yet");

        let at = |seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);

        for turn in 0..2 * MOST_OPENED {
            memory.opens(
                &Path::new("/somewhere").join(turn.to_string()),
                at(turn as u64),
            );
        }

        QUALITY.store(&mut memory.besides, 2.0);
        SPEED.store(&mut memory.besides, 1.25);
        INVERT.store(&mut memory.besides, 1.0);
        memory.opens(
            Path::new("/somewhere/20"),
            at(100) + Duration::from_millis(600),
        );
        memory.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        assert_eq!(again, memory);
        assert_eq!(again.preview().quality, 2.0);
        assert_eq!(again.preview().sensitivity, 1.25);
        assert!(again.preview().inverted);
        assert_eq!(again.opened().len(), MOST_OPENED);
        assert_eq!(
            again.opened()[..2],
            [
                Visit {
                    path: Path::new("/somewhere/20").to_owned(),
                    at: Some(at(100)),
                },
                Visit {
                    path: Path::new("/somewhere/23").to_owned(),
                    at: Some(at(23)),
                },
            ]
        );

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

    #[test]
    fn what_was_opened_before_the_memory_said_when_is_kept_in_its_order() {
        let settings = env::temp_dir().join(format!("laurus-editor-older-{}", process::id()));

        let nothing_yet = Memory::within(&settings).expect("an empty memory");

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(settings.join(FILE), OPENED_BEFORE_IT_SAID_WHEN).expect("a file");

        let mut older = Memory::within(&settings).expect("a memory");

        let paths: Vec<&Path> = older
            .opened()
            .iter()
            .map(|visit| visit.path.as_path())
            .collect();

        assert!(nothing_yet.opened().is_empty());
        assert_eq!(
            paths,
            [
                Path::new("/somewhere/walk"),
                Path::new("/somewhere/scenes/cellar.toml"),
                Path::new("/somewhere/hills"),
            ]
        );
        assert!(older.opened().iter().all(|visit| visit.at.is_none()));

        older.forgets(Path::new("/somewhere/scenes/cellar.toml"));
        older.keep().expect("written");

        let written = fs::read_to_string(settings.join(FILE)).expect("a file");
        let again = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        assert!(
            written.starts_with("laurus = \"editor\"\nversion = 3\n"),
            "{written}"
        );
        assert_eq!(again.opened(), older.opened());
        assert_eq!(again.opened().len(), 2);
    }
}
