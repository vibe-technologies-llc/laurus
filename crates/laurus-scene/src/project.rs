use std::{
    ops::RangeInclusive,
    path::{Component, Path},
};

use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    header::{headed, undated},
    value::Step,
};

const KIND: &str = "project";
const NAME: &str = "name";
const OPENS: &str = "opens";
const ICON: &str = "icon";
const WAITING: &str = "waiting";
const FLIGHT: &str = "flight";
const FRAMES_A_SECOND: &str = "frames_a_second";
const BINDINGS: &str = "bindings";
const WINDOW: &str = "window";
const SIZE: &str = "size";
const FILLS_THE_SCREEN: &str = "fills_the_screen";

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub name: String,
    pub opens: Option<String>,
    pub icon: Option<String>,
    pub waiting: Option<String>,
    pub flight: bool,
    pub frames_a_second: Option<f32>,
    pub window: Windowed,
    pub bindings: Table,
    besides: Table,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Windowed {
    pub size: Option<[u32; 2]>,
    pub fills_the_screen: bool,
    besides: Table,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: String::new(),
            opens: None,
            icon: None,
            waiting: None,
            flight: true,
            frames_a_second: None,
            window: Windowed::default(),
            bindings: Table::new(),
            besides: Table::new(),
        }
    }
}

fn said<T>(
    table: &mut Table,
    key: &'static str,
    understood: impl FnOnce(Value) -> Option<T>,
) -> Result<Option<T>> {
    table
        .remove(key)
        .map(|said| understood(said).ok_or(Error::SaysWrong { kind: KIND, key }))
        .transpose()
}

fn text(said: Value) -> Option<String> {
    match said {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn table(said: Value) -> Option<Table> {
    match said {
        Value::Table(table) => Some(table),
        _ => None,
    }
}

fn file_within(says: &mut Table, key: &'static str) -> Result<Option<String>> {
    let file = said(says, key, text)?;

    if let Some(path) = &file {
        let stays = Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));

        if !stays {
            return Err(Error::LeadsOut { path: path.clone() });
        }
    }

    Ok(file)
}

pub fn frames_a_second(said: &Value) -> Option<f32> {
    let frames = said
        .as_float()
        .or_else(|| said.as_integer().map(|whole| whole as f64))?;

    Some(frames as f32).filter(|frames| Project::FRAMES_A_SECOND.contains(frames))
}

fn sides(said: &Value) -> Option<[u32; 2]> {
    let sides: Vec<u32> = said
        .as_array()?
        .iter()
        .map(|side| {
            u32::try_from(side.as_integer()?)
                .ok()
                .filter(|side| Windowed::SIDES.contains(side))
        })
        .collect::<Option<_>>()?;

    sides.try_into().ok()
}

impl Windowed {
    pub const SIDES: RangeInclusive<u32> = 64..=16_384;

    fn read(mut table: Table) -> Result<Self> {
        Ok(Self {
            size: said(&mut table, SIZE, |said| sides(&said))?,
            fills_the_screen: said(&mut table, FILLS_THE_SCREEN, |said| said.as_bool())?
                .unwrap_or_default(),
            besides: table,
        })
    }

    fn written(&self) -> Table {
        let mut table = self.besides.clone();

        if let Some(size) = self.size {
            table.insert(
                SIZE.to_owned(),
                Value::Array(size.map(|side| i64::from(side).into()).to_vec()),
            );
        }

        if self.fills_the_screen {
            table.insert(FILLS_THE_SCREEN.to_owned(), true.into());
        }

        table
    }
}

impl Project {
    pub const FRAMES_A_SECOND: RangeInclusive<f32> = 10.0..=1000.0;

    pub fn named(name: &str, opens: &str) -> Self {
        Self {
            name: name.to_owned(),
            opens: Some(opens.to_owned()),
            ..Self::default()
        }
    }

    pub fn read(written: &str) -> Result<Self> {
        let mut says = undated(written, KIND, STEPS)?;

        let opens = file_within(&mut says, OPENS)?;
        let icon = file_within(&mut says, ICON)?;
        let waiting = file_within(&mut says, WAITING)?;
        let window = said(&mut says, WINDOW, table)?.unwrap_or_default();

        Ok(Self {
            name: said(&mut says, NAME, text)?.unwrap_or_default(),
            opens,
            icon,
            waiting,
            flight: said(&mut says, FLIGHT, |said| said.as_bool())?.unwrap_or(true),
            frames_a_second: said(&mut says, FRAMES_A_SECOND, |said| frames_a_second(&said))?,
            window: Windowed::read(window)?,
            bindings: said(&mut says, BINDINGS, table)?.unwrap_or_default(),
            besides: says,
        })
    }

    pub fn written(&self) -> String {
        let tables = [
            (WINDOW, self.window.written()),
            (BINDINGS, self.bindings.clone()),
        ];
        let mut says = Table::from_iter([(NAME.to_owned(), Value::String(self.name.clone()))]);

        for (key, file) in [
            (OPENS, &self.opens),
            (ICON, &self.icon),
            (WAITING, &self.waiting),
        ] {
            if let Some(file) = file {
                says.insert(key.to_owned(), Value::String(file.clone()));
            }
        }

        if !self.flight {
            says.insert(FLIGHT.to_owned(), false.into());
        }

        if let Some(frames) = self.frames_a_second {
            says.insert(FRAMES_A_SECOND.to_owned(), f64::from(frames).into());
        }

        for (key, table) in tables {
            if !table.is_empty() {
                says.insert(key.to_owned(), Value::Table(table));
            }
        }

        says.extend(self.besides.clone());

        format!("{}\n{says}", headed(KIND, STEPS))
    }
}

#[cfg(test)]
mod tests {
    use super::Project;
    use crate::error::Error;

    #[test]
    fn a_project_is_read_as_it_was_written_with_what_is_not_known_of_it() {
        let text = "laurus = \"project\"\nversion = 1\n\nname = \"Night \\\"walk\\\"\"\nopens = \"scenes/start.toml\"\n\n[made]\nby = \"hand\"\n";

        let project = Project::read(text).expect("a project");

        assert_eq!(project.name, "Night \"walk\"");
        assert_eq!(project.opens.as_deref(), Some("scenes/start.toml"));
        assert_eq!(project.waiting, None);
        assert_eq!(
            Project::read(&project.written()).expect("a project"),
            project
        );
        assert!(project.written().contains("by = \"hand\""));
    }

    #[test]
    fn a_project_says_how_its_game_is_shown_and_played() {
        let text = r#"laurus = "project"
version = 1

name = "Walk"
icon = "pictures/walk.png"
waiting = "panels/waiting.toml"
flight = false
frames_a_second = 120

[window]
size = [1600, 900]
fills_the_screen = true
corner = "left"

[bindings.on-foot]
leap = ["KeyJ"]
"#;

        let project = Project::read(text).expect("a project");
        let plain = Project::named("Walk", "start.toml");

        assert!(!project.flight && project.window.fills_the_screen);
        assert_eq!(project.icon.as_deref(), Some("pictures/walk.png"));
        assert_eq!(project.waiting.as_deref(), Some("panels/waiting.toml"));
        assert_eq!(project.frames_a_second, Some(120.0));
        assert_eq!(project.window.size, Some([1600, 900]));
        assert!(project.bindings.contains_key("on-foot"));
        assert!(project.written().contains("corner = \"left\""));
        assert_eq!(
            Project::read(&project.written()).expect("a project"),
            project
        );
        assert_eq!(
            plain.written(),
            "laurus = \"project\"\nversion = 1\n\nname = \"Walk\"\nopens = \"start.toml\"\n"
        );
    }

    #[test]
    fn what_is_no_project_or_leads_out_of_its_folder_is_refused() {
        let read =
            |text: &str| Project::read(&format!("laurus = \"project\"\nversion = 1\n{text}"));

        assert!(matches!(
            Project::read("laurus = \"scene\"\nversion = 1"),
            Err(Error::NotOfItsKind { kind: "project" })
        ));

        for (wrong, of) in [
            ("name = 4", "name"),
            ("icon = [\"walk.png\"]", "icon"),
            ("waiting = 3", "waiting"),
            ("flight = 0", "flight"),
            ("frames_a_second = 0", "frames_a_second"),
            ("frames_a_second = nan", "frames_a_second"),
            ("window = 3", "window"),
            ("window.size = [1280]", "size"),
            ("window.size = [1280, 0]", "size"),
            ("bindings = []", "bindings"),
        ] {
            assert!(
                matches!(read(wrong), Err(Error::SaysWrong { key, .. }) if key == of),
                "{wrong}"
            );
        }

        for (key, file) in [
            ("opens", "../other.toml"),
            ("opens", "/etc/scene.toml"),
            ("icon", "../other.png"),
            ("icon", "/etc/icon.png"),
            ("waiting", "../waiting.toml"),
            ("waiting", "/etc/waiting.toml"),
        ] {
            assert!(matches!(
                read(&format!("{key} = \"{file}\"")),
                Err(Error::LeadsOut { path }) if path == file
            ));
        }
    }
}
