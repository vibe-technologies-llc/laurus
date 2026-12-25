mod places;

use std::{
    io, mem,
    ops::RangeInclusive,
    path::{self, Path, PathBuf},
    time::{Duration, SystemTime},
};

use glam::{DVec3, Vec3};
use laurus_asset::{files, write_whole};
use laurus_runtime::settings;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::{
    dock::workspaces::Workspace,
    error::{Error, Result},
    handles::{DEGREES_OFFERED, METRES_OFFERED, SCALES_OFFERED, Steps},
    layout::{
        leave_to_build_what_is_built_with, part_the_scripts_from_the_view,
        puts_the_clips_beside_the_motion, puts_the_mind_beside_the_motion,
    },
    scripts::marks::{LONGEST_KEPT, MOST_KEPT, Mark},
    views::{Facing, MOST_VIEWS},
};

const KIND: &str = "editor";
const FILE: &str = "editor.toml";
const OPENED: &str = "opened";
const PANES: &str = "panes";
const WORKSPACES: &str = "workspaces";
const WORKSPACE: &str = "workspace";
const STOOD: &str = "stood";
const SCENE: &str = "scene";
const AT: &str = "at";
const TOWARD: &str = "toward";
const PATH: &str = "path";
const VIEWS: &str = "views";
const VIEW: &str = "view";
const FROM: &str = "from";
const HIGH: &str = "high";
const MARKS: &str = "marks";
const LINE: &str = "line";
const EFFECTS_OVER_THE_CANVAS: &str = "effects_play_over_the_canvas";
const TURNS_TO_SURFACES: &str = "turn_to_what_it_lies_on";
const ONLY_IF: &str = "only_if";
const SNAPS: &str = "snaps";
const SNAPS_METRES: &str = "metres";
const SNAPS_DEGREES: &str = "degrees";
const SNAPS_SCALE: &str = "scale";
const HIGH_SHOWN: RangeInclusive<f64> = 0.01..=1e6;
const MOST_STOOD: usize = 64;
const PLACES: &str = "places";
const MODS: &str = "mods";
const GAME: &str = "game";
const MOST_MODS: usize = 64;
const MOST_OPENED: usize = 12;
const LENGTH_OF_A_UNIT_WITHIN: f32 = 1e-6;

const STEPS: &[Step] = &[
    opened_as_tables,
    scripts_beside_the_view,
    panes_of_the_workspace_that_builds,
    a_mind_beside_the_motion,
    clips_beside_the_motion,
    places_of_the_eye,
];

pub use places::{OfAScene, PLACE_KEYS, Standpoint, Vantage};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eyed {
    pub view: usize,
    pub at: DVec3,
    pub toward: Vec3,
    pub from: Facing,
    pub high: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub scene: PathBuf,
    pub at: DVec3,
    pub toward: Vec3,
    pub views: Vec<Eyed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub path: PathBuf,
    pub at: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OverAGame {
    folder: PathBuf,
    game: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arranged {
    pub workspaces: Table,
    pub now: Option<String>,
    pub views: Table,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    kept_at: Option<PathBuf>,
    opened: Vec<Visit>,
    stood: Vec<Stood>,
    places: Vec<OfAScene>,
    arranged: Option<Arranged>,
    marks: Vec<(PathBuf, Mark)>,
    mods: Vec<OverAGame>,
    pub effects_play_over_the_canvas: bool,
    pub turns_to_surfaces: bool,
    pub steps: Steps,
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

fn panes_of_the_workspace_that_builds(mut table: Table) -> Table {
    if let Some(mut panes) = table.remove(PANES) {
        leave_to_build_what_is_built_with(&mut panes);
        table.insert(
            WORKSPACES.to_owned(),
            Value::Table(Table::from_iter([(
                Workspace::Build.word().to_owned(),
                panes,
            )])),
        );
    }

    table
}

const fn places_of_the_eye(table: Table) -> Table {
    table
}

fn a_mind_beside_the_motion(table: Table) -> Table {
    with_the_panes_that_animate(table, puts_the_mind_beside_the_motion)
}

fn clips_beside_the_motion(table: Table) -> Table {
    with_the_panes_that_animate(table, puts_the_clips_beside_the_motion)
}

fn with_the_panes_that_animate(mut table: Table, with: impl FnOnce(&mut Value)) -> Table {
    if let Some(animate) = table
        .get_mut(WORKSPACES)
        .and_then(|workspaces| workspaces.get_mut(Workspace::Animate.word()))
    {
        with(animate);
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

impl OverAGame {
    fn read(written: &Value) -> Option<Self> {
        let path_at = |key: &str| {
            let path = PathBuf::from(written.get(key)?.as_str()?);

            path.is_absolute().then_some(path)
        };

        Some(Self {
            folder: path_at(PATH)?,
            game: path_at(GAME)?,
        })
    }

    fn written(&self) -> Option<Value> {
        let path_of = |path: &Path| Some(Value::String(path.to_str()?.to_owned()));

        Some(Value::Table(Table::from_iter([
            (PATH.to_owned(), path_of(&self.folder)?),
            (GAME.to_owned(), path_of(&self.game)?),
        ])))
    }
}

fn toward_in(written: &Value) -> Option<Vec3> {
    let toward = three(written.get(TOWARD)?)?.as_vec3();
    let is_a_unit = (toward.length() - 1.0).abs() <= LENGTH_OF_A_UNIT_WITHIN;

    if is_a_unit {
        Some(toward)
    } else {
        toward.try_normalize()
    }
}

fn of_three(three: DVec3) -> Value {
    Value::Array(three.to_array().map(Value::Float).to_vec())
}

impl Eyed {
    fn read(written: &Value) -> Option<Self> {
        let view = usize::try_from(written.get(VIEW)?.as_integer()?).ok()?;

        Some(Self {
            view: Some(view).filter(|view| *view < MOST_VIEWS)?,
            at: three(written.get(AT)?)?,
            toward: toward_in(written)?,
            from: written
                .get(FROM)
                .and_then(Value::as_str)
                .and_then(Facing::named)
                .unwrap_or_default(),
            high: written
                .get(HIGH)
                .and_then(Value::as_float)
                .filter(|high| HIGH_SHOWN.contains(high))
                .map(|high| high as f32),
        })
    }

    fn written(&self) -> Value {
        let mut table = Table::from_iter([
            (VIEW.to_owned(), Value::Integer(self.view as i64)),
            (AT.to_owned(), of_three(self.at)),
            (TOWARD.to_owned(), of_three(self.toward.as_dvec3())),
        ]);

        if self.from != Facing::Freely {
            table.insert(FROM.to_owned(), Value::String(self.from.word().to_owned()));
        }

        if let Some(high) = self.high {
            table.insert(HIGH.to_owned(), Value::Float(high.into()));
        }

        Value::Table(table)
    }
}

impl Stood {
    fn read(written: &Value) -> Option<Self> {
        let path = PathBuf::from(written.get(SCENE)?.as_str()?);
        let views = written
            .get(VIEWS)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Eyed::read)
            .take(MOST_VIEWS)
            .collect();

        Some(Self {
            scene: Some(path).filter(|path| path.is_absolute())?,
            at: three(written.get(AT)?)?,
            toward: toward_in(written)?,
            views,
        })
    }

    fn written(&self) -> Option<Value> {
        let mut table = Table::from_iter([
            (
                SCENE.to_owned(),
                Value::String(self.scene.to_str()?.to_owned()),
            ),
            (AT.to_owned(), of_three(self.at)),
            (TOWARD.to_owned(), of_three(self.toward.as_dvec3())),
        ]);

        if !self.views.is_empty() {
            table.insert(
                VIEWS.to_owned(),
                Value::Array(self.views.iter().map(Eyed::written).collect()),
            );
        }

        Some(Value::Table(table))
    }
}

fn offered<T: Copy + PartialEq>(
    written: Option<&Value>,
    offered: &[T],
    usual: T,
    of: fn(T) -> f64,
) -> T {
    let said = written.and_then(Value::as_float);

    offered
        .iter()
        .copied()
        .find(|one| said == Some(of(*one)))
        .unwrap_or(usual)
}

fn steps_in(written: &Value) -> Steps {
    let usual = Steps::default();

    Steps {
        metres: offered(
            written.get(SNAPS_METRES),
            &METRES_OFFERED,
            usual.metres,
            |one| one,
        ),
        degrees: offered(
            written.get(SNAPS_DEGREES),
            &DEGREES_OFFERED,
            usual.degrees,
            f64::from,
        ),
        scale: offered(
            written.get(SNAPS_SCALE),
            &SCALES_OFFERED,
            usual.scale,
            |one| f64::from((one * 100.0).round()) / 100.0,
        ),
    }
}

fn steps_written(steps: Steps) -> Value {
    let scale = f64::from((steps.scale * 100.0).round()) / 100.0;

    Value::Table(Table::from_iter([
        (SNAPS_METRES.to_owned(), Value::Float(steps.metres)),
        (SNAPS_DEGREES.to_owned(), Value::Float(steps.degrees.into())),
        (SNAPS_SCALE.to_owned(), Value::Float(scale)),
    ]))
}

fn mark_in(written: &Value) -> Option<(PathBuf, Mark)> {
    let path = PathBuf::from(written.get(PATH)?.as_str()?);
    let line = usize::try_from(written.get(LINE)?.as_integer()?).ok()?;
    let only_if = written
        .get(ONLY_IF)
        .and_then(Value::as_str)
        .filter(|only_if| only_if.len() <= LONGEST_KEPT);

    Some((
        Some(path).filter(|path| path.is_absolute())?,
        Mark::at(Some(line).filter(|line| *line > 0)?).asked(only_if),
    ))
}

fn mark_written((path, mark): &(PathBuf, Mark)) -> Option<Value> {
    let mut table = Table::from_iter([
        (PATH.to_owned(), Value::String(path.to_str()?.to_owned())),
        (
            LINE.to_owned(),
            Value::Integer(i64::try_from(mark.line).ok()?),
        ),
    ]);

    if let Some(only_if) = mark.only_if() {
        table.insert(ONLY_IF.to_owned(), Value::String(only_if.to_owned()));
    }

    Some(Value::Table(table))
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

        let places = places::read_all(table.remove(PLACES));

        let marks = table
            .remove(MARKS)
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(mark_in)
            .take(MOST_KEPT)
            .collect();

        let mods = table
            .remove(MODS)
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(OverAGame::read)
            .take(MOST_MODS)
            .collect();

        let workspaces = table
            .remove(WORKSPACES)
            .and_then(|workspaces| match workspaces {
                Value::Table(workspaces) => Some(workspaces),
                _ => None,
            });
        let now = table
            .remove(WORKSPACE)
            .and_then(|now| now.as_str().map(str::to_owned));
        let views = table
            .remove(VIEWS)
            .and_then(|views| match views {
                Value::Table(views) => Some(views),
                _ => None,
            })
            .unwrap_or_default();

        let effects_play_over_the_canvas = table
            .remove(EFFECTS_OVER_THE_CANVAS)
            .and_then(|over| over.as_bool())
            .unwrap_or_default();

        let turns_to_surfaces = table
            .remove(TURNS_TO_SURFACES)
            .and_then(|turns| turns.as_bool())
            .unwrap_or_default();

        let steps = table
            .remove(SNAPS)
            .map_or_else(Steps::default, |written| steps_in(&written));

        let arranged = workspaces.map(|workspaces| Arranged {
            workspaces,
            now,
            views,
        });

        Ok(Self {
            kept_at: Some(path.to_owned()),
            opened,
            stood,
            places,
            arranged,
            marks,
            mods,
            effects_play_over_the_canvas,
            turns_to_surfaces,
            steps,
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

        if !self.places.is_empty() {
            table.insert(
                PLACES.to_owned(),
                Value::Array(self.places.iter().filter_map(OfAScene::written).collect()),
            );
        }

        if !self.marks.is_empty() {
            table.insert(
                MARKS.to_owned(),
                Value::Array(self.marks.iter().filter_map(mark_written).collect()),
            );
        }

        if !self.mods.is_empty() {
            table.insert(
                MODS.to_owned(),
                Value::Array(self.mods.iter().filter_map(OverAGame::written).collect()),
            );
        }

        if self.effects_play_over_the_canvas {
            table.insert(EFFECTS_OVER_THE_CANVAS.to_owned(), Value::Boolean(true));
        }

        if self.turns_to_surfaces {
            table.insert(TURNS_TO_SURFACES.to_owned(), Value::Boolean(true));
        }

        if self.steps != Steps::default() {
            table.insert(SNAPS.to_owned(), steps_written(self.steps));
        }

        if let Some(Arranged {
            workspaces,
            now,
            views,
        }) = &self.arranged
        {
            if !views.is_empty() {
                table.insert(VIEWS.to_owned(), Value::Table(views.clone()));
            }

            if let Some(now) = now {
                table.insert(WORKSPACE.to_owned(), Value::String(now.clone()));
            }

            table.insert(WORKSPACES.to_owned(), Value::Table(workspaces.clone()));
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

    pub fn is_over_a_game(&mut self, folder: &Path, game: &Path) {
        let (Ok(folder), Ok(game)) = (path::absolute(folder), path::absolute(game)) else {
            return;
        };

        self.mods.retain(|before| before.folder != folder);
        self.mods.insert(0, OverAGame { folder, game });
        self.mods.truncate(MOST_MODS);
    }

    pub fn game_of(&self, folder: &Path) -> Option<&Path> {
        let folder = path::absolute(folder).ok()?;

        self.mods
            .iter()
            .find(|over| over.folder == folder)
            .map(|over| over.game.as_path())
    }

    pub fn stands(&mut self, scene: &Path, (at, toward): (DVec3, Vec3), views: Vec<Eyed>) {
        let Ok(scene) = path::absolute(scene) else {
            return;
        };

        self.stood.retain(|stood| stood.scene != scene);
        self.stood.insert(
            0,
            Stood {
                scene,
                at,
                toward,
                views,
            },
        );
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
            .find(|scene| scene.starts_with(&folder) && files::is_file(scene))
    }

    pub const fn arranged(&self) -> Option<&Arranged> {
        self.arranged.as_ref()
    }

    pub fn is_arranged(&mut self, workspaces: Table, now: Workspace, views: Table) {
        self.arranged = Some(Arranged {
            workspaces,
            views,
            now: Some(now.word().to_owned()),
        });
    }

    pub fn is_marked(&mut self, mut marks: Vec<(PathBuf, Mark)>) {
        marks.truncate(MOST_KEPT);
        self.marks = marks;
    }

    pub fn marks(&self) -> &[(PathBuf, Mark)] {
        &self.marks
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

    use super::{Eyed, FILE, MOST_OPENED, Memory, Visit};
    use crate::{
        dock::{
            Pane,
            workspaces::{Docks, Workspace},
        },
        error::Error,
        handles::Steps,
        views::{Facing, Split},
    };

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

    const WITH_EVERY_PANE_IN_ONE_ARRANGEMENT: &str = "laurus = \"editor\"
version = 3
opened = []
stood = []

[panes]
shares = [0.5, 2.0, 0.5]

[[panes.across]]
front = 1
tabs = [\"profiler\", \"parts\", \"motion\"]

[[panes.across]]
shares = [1.5, 0.25, 0.5]

[[panes.across.down]]
shares = [1.25, 0.75]

[[panes.across.down.across]]
front = 0
tabs = [\"view\"]

[[panes.across.down.across]]
front = 0
tabs = [\"scripts\"]

[[panes.across.down]]
front = 0
tabs = [\"timeline\"]

[[panes.across.down]]
front = 6
tabs = [\"files\", \"git\", \"costs\", \"graph\", \"packs\", \"free\", \"messages\"]

[[panes.across]]
front = 0
tabs = [\"entities\"]
";

    const ARRANGED_TO_ANIMATE_BEFORE_THERE_WERE_MINDS: &str = "laurus = \"editor\"
version = 4
opened = []
stood = []
workspace = \"animate\"

[workspaces.build]
down = [{ across = [{ tabs = [\"view\"], front = 0 }, { tabs = [\"scripts\"], front = 0 }], shares = [1.0, 1.0] }, { tabs = [\"files\"], front = 0 }]
shares = [1.0, 1.0]

[workspaces.animate]
down = [{ across = [{ tabs = [\"view\"], front = 0 }, { tabs = [\"scripts\"], front = 0 }], shares = [1.0, 1.0] }, { tabs = [\"motion\", \"files\"], front = 1 }]
shares = [1.5, 0.5]
";

    const ARRANGED_TO_ANIMATE_BEFORE_CLIPS_WERE_MADE: &str = "laurus = \"editor\"
version = 5
opened = []
stood = []
workspace = \"animate\"

[workspaces.animate]
down = [{ tabs = [\"view\"], front = 0 }, { tabs = [\"mind\", \"timeline\", \"files\"], front = 2 }]
shares = [1.5, 0.5]
";

    fn read_twice(named: &str, stored: &str) -> [Docks; 2] {
        let settings = env::temp_dir().join(format!("laurus-editor-{named}-{}", process::id()));

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(settings.join(FILE), stored).expect("a file");

        let older = Memory::within(&settings).expect("a memory");

        older.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        [&older, &again].map(|memory| {
            let arranged = memory.arranged().expect("an arrangement");

            Docks::read(Some(&arranged.workspaces), arranged.now.as_deref())
        })
    }

    #[test]
    fn an_arrangement_kept_with_the_scripts_among_the_tabs_of_the_view_opens_with_them_beside_it() {
        let [first, second] = read_twice("beside", WITH_THE_SCRIPTS_AMONG_THE_TABS_OF_THE_VIEW)
            .map(|docks| docks.kept(Workspace::Build).expect("the arrangement"));
        let middle = &first["across"][1];

        assert_eq!(first, second);
        assert_eq!(first["across"][0]["tabs"][0].as_str(), Some("entities"));
        assert_eq!(first["across"][2]["front"].as_integer(), Some(0));
        assert_eq!(middle["shares"][0].as_float(), Some(1.5));
        assert_eq!(
            middle["down"][1]["tabs"].to_string(),
            "[\"files\", \"git\", \"messages\", \"packs\", \"free\"]"
        );
        assert_eq!(middle["down"][1]["front"].as_integer(), Some(2));
        assert_eq!(
            middle["down"][0]["across"].to_string().replace('\n', ""),
            "[{ front = 0, tabs = [\"view\"] }, { front = 0, tabs = [\"scripts\"] }]"
        );
    }

    #[test]
    fn an_arrangement_of_every_pane_is_what_one_builds_in_less_what_another_workspace_holds() {
        let [first, second] = read_twice("one", WITH_EVERY_PANE_IN_ONE_ARRANGEMENT);
        let build = first.kept(Workspace::Build).expect("the arrangement");
        let middle = &build["across"][1];

        assert_eq!(first.written(), second.written());
        assert_eq!(first.now(), Workspace::Build);
        assert_eq!(first.written().len(), 1);
        assert_eq!(build["shares"][1].as_float(), Some(2.0));
        assert_eq!(build["across"][0]["tabs"].to_string(), "[\"parts\"]");
        assert_eq!(build["across"][0]["front"].as_integer(), Some(0));
        assert_eq!(build["across"][2]["tabs"].to_string(), "[\"entities\"]");
        assert_eq!(middle["shares"].to_string(), "[1.5, 0.5]");
        assert_eq!(middle["down"][0]["shares"].to_string(), "[1.25, 0.75]");
        assert_eq!(
            middle["down"][1]["tabs"].to_string(),
            "[\"files\", \"git\", \"packs\", \"free\", \"messages\"]"
        );
        assert_eq!(middle["down"][1]["front"].as_integer(), Some(4));

        for pane in [Pane::View, Pane::Scripts, Pane::Files, Pane::Parts] {
            assert!(first.has(pane));
        }
    }

    #[test]
    fn where_the_game_of_a_mod_is_is_remembered_for_each_mod() {
        let settings = env::temp_dir().join(format!("laurus-editor-mods-{}", process::id()));
        let mut memory = Memory::within(&settings).expect("nothing yet");

        memory.is_over_a_game(Path::new("/made/camp"), Path::new("/games/walk"));
        memory.is_over_a_game(Path::new("/made/snow"), Path::new("/games/walk"));
        memory.is_over_a_game(Path::new("/made/camp"), Path::new("/games/moved"));
        memory.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        for (made, game) in [
            ("/made/camp", Some("/games/moved")),
            ("/made/snow", Some("/games/walk")),
            ("/made/none", None),
        ] {
            assert_eq!(again.game_of(Path::new(made)), game.map(Path::new));
        }
    }

    #[test]
    fn the_snap_steps_are_remembered_and_what_is_none_of_those_offered_is_the_usual_one() {
        let settings = env::temp_dir().join(format!("laurus-editor-snaps-{}", process::id()));
        let mut memory = Memory::within(&settings).expect("nothing yet");

        memory.steps = Steps {
            metres: 0.05,
            degrees: 90.0,
            scale: 0.25,
        };
        memory.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        assert_eq!(again.steps, memory.steps);

        fs::write(
            settings.join(FILE),
            "laurus = \"editor\"\nversion = 1\n[snaps]\nmetres = 0.3\ndegrees = \"15\"\nscale = nan\n",
        )
        .expect("a file");

        let nonsense = Memory::within(&settings).expect("a memory");

        fs::write(
            settings.join(FILE),
            "laurus = \"editor\"\nversion = 1\nsnaps = 4\n",
        )
        .expect("a file");

        let no_table = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        assert_eq!(nonsense.steps, Steps::default());
        assert_eq!(no_table.steps, Steps::default());
    }

    #[test]
    fn the_workspace_one_was_in_is_the_one_opened_in() {
        let settings = env::temp_dir().join(format!("laurus-editor-turned-{}", process::id()));
        let mut memory = Memory::within(&settings).expect("nothing yet");
        let mut docks = Docks::default();

        docks.turns_to(Workspace::Measure);
        docks.dock(egui::vec2(1280.0, 720.0));
        memory.is_arranged(docks.written(), docks.now(), docks.views_written());
        memory.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");
        let arranged = again.arranged().expect("an arrangement");
        let opened = Docks::read(Some(&arranged.workspaces), arranged.now.as_deref());

        fs::remove_dir_all(&settings).ok();

        assert_eq!(opened.now(), Workspace::Measure);
        assert_eq!(opened.written(), docks.written());
    }

    #[test]
    fn an_arrangement_to_animate_in_kept_before_there_were_minds_has_their_pane_beside_the_motion()
    {
        let [first, second] = read_twice("minded", ARRANGED_TO_ANIMATE_BEFORE_THERE_WERE_MINDS);
        let animate = first.kept(Workspace::Animate).expect("the arrangement");
        let build = first.kept(Workspace::Build).expect("the arrangement");

        assert_eq!(first.written(), second.written());
        assert_eq!(first.now(), Workspace::Animate);
        assert_eq!(
            animate["down"][1]["tabs"].to_string(),
            "[\"motion\", \"files\", \"mind\", \"clips\"]"
        );
        assert_eq!(animate["down"][1]["front"].as_integer(), Some(1));
        assert!(!build.to_string().contains("mind"));
        assert!(!build.to_string().contains("clips"));
    }

    #[test]
    fn an_arrangement_kept_before_clips_were_made_has_their_pane_last_beside_the_timeline() {
        let [first, second] = read_twice("clipped", ARRANGED_TO_ANIMATE_BEFORE_CLIPS_WERE_MADE);
        let animate = first.kept(Workspace::Animate).expect("the arrangement");

        assert_eq!(first.written(), second.written());
        assert_eq!(
            animate["down"][1]["tabs"].to_string(),
            "[\"mind\", \"timeline\", \"files\", \"clips\"]"
        );
        assert_eq!(animate["down"][1]["front"].as_integer(), Some(2));
    }

    #[test]
    fn an_effect_seen_in_place_of_its_canvas_is_so_again_and_a_memory_that_never_said_so_has_both()
    {
        let settings =
            env::temp_dir().join(format!("laurus-editor-effect-larger-{}", process::id()));

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(settings.join(FILE), OPENED_BEFORE_IT_SAID_WHEN).expect("a file");

        let mut older = Memory::within(&settings).expect("a memory");

        assert!(!older.effects_play_over_the_canvas);

        older.effects_play_over_the_canvas = true;
        older.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        assert!(again.effects_play_over_the_canvas);
        assert_eq!(again.opened(), older.opened());
    }

    #[test]
    fn that_things_are_turned_to_what_they_lie_on_is_kept_and_is_off_where_never_said() {
        let settings = env::temp_dir().join(format!("laurus-editor-turned-to-{}", process::id()));

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(settings.join(FILE), OPENED_BEFORE_IT_SAID_WHEN).expect("a file");

        let mut older = Memory::within(&settings).expect("a memory");

        assert!(!older.turns_to_surfaces);

        older.turns_to_surfaces = true;
        older.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");

        fs::remove_dir_all(&settings).ok();

        assert!(again.turns_to_surfaces);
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
    fn a_scene_kept_before_there_were_views_stands_as_it_did_and_views_are_kept_beside_it() {
        let settings = env::temp_dir().join(format!("laurus-editor-views-{}", process::id()));

        fs::create_dir_all(&settings).expect("a folder");
        fs::write(settings.join(FILE), TOWARD_NOT_OF_A_LENGTH_OF_ONE).expect("a file");

        let mut memory = Memory::within(&settings).expect("a memory");

        let before = memory.stood_in(Path::new("/")).expect("a scene").clone();
        let mut docks = Docks::default();
        let eyed = |view, from, high| Eyed {
            view,
            at: before.at,
            toward: before.toward,
            from,
            high,
        };
        let views = vec![
            eyed(0, Facing::Freely, None),
            eyed(3, Facing::FromAbove, Some(12.5)),
        ];

        assert!(before.views.is_empty());
        assert!(memory.arranged().is_none());

        docks.views().split = Split::Four;
        docks.views().worked_in = 3;
        memory.stands(Path::new("/"), (before.at, before.toward), views.clone());
        memory.is_arranged(docks.written(), docks.now(), docks.views_written());
        memory.keep().expect("written");

        let again = Memory::within(&settings).expect("a memory");
        let arranged = again.arranged().expect("an arrangement");
        let mut opened = Docks::read(Some(&arranged.workspaces), arranged.now.as_deref())
            .with_the_views(&arranged.views);
        let stood = again.stood_in(Path::new("/")).expect("a scene");

        fs::remove_dir_all(&settings).ok();

        assert_eq!((stood.at, stood.toward), (before.at, before.toward));
        assert_eq!(stood.views, views);
        assert_eq!(opened.views(), docks.views());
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
            written.starts_with("laurus = \"editor\"\nversion = 7\n"),
            "{written}"
        );
        assert_eq!(again.opened(), older.opened());
        assert_eq!(again.opened().len(), 2);
    }
}
