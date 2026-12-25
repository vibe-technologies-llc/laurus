use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::Path,
    time::Duration,
};

use laurus_scene::{Id, Known, headed};
use laurus_script::Said;
use toml::{Table, Value};

use super::{
    DEEPEST_SAID, KIND, LONGEST_PLAYED, MODS, SAYS, SCENE, STEPS, TIME_PLAYED, said_in,
    taking::table_of,
};
use crate::mods::Named;

const HEAD_BYTES: &str = "head_bytes";
const MOST_BYTES_OF_A_HEAD: usize = 32 << 10;
const MOST_BYTES_BEFORE_A_HEAD: usize = 128;
const MOST_BYTES_READ: usize = MOST_BYTES_BEFORE_A_HEAD + MOST_BYTES_OF_A_HEAD;
const LINES_BEFORE_A_HEAD: usize = 3;
const MOST_TRIES_AT_AN_OLD_SCENE: usize = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Head {
    pub scene: Option<String>,
    pub played: Option<Duration>,
    pub says: Option<BTreeMap<String, Said>>,
    pub mods: Option<Vec<Named>>,
}

pub fn headed_save(table: &mut Table) -> String {
    let head: String = [SCENE, TIME_PLAYED, SAYS, MODS]
        .into_iter()
        .filter_map(|key| Some(format!("{key} = {}\n", table.remove(key)?)))
        .collect();

    format!(
        "{}{HEAD_BYTES} = {}\n{head}{table}",
        headed(KIND, STEPS),
        head.len()
    )
}

pub fn says_written(says: &BTreeMap<String, Said>) -> Value {
    Value::Table(table_of(says, &|_| None::<Id>))
}

impl Head {
    pub fn read(path: &Path) -> Self {
        Self::beginning(path)
            .map(|beginning| Self::understood(&beginning))
            .unwrap_or_default()
    }

    fn beginning(path: &Path) -> io::Result<Vec<u8>> {
        let mut beginning = Vec::new();

        File::open(path)?
            .take(MOST_BYTES_READ as u64)
            .read_to_end(&mut beginning)?;

        Ok(beginning)
    }

    pub(crate) fn understood(beginning: &[u8]) -> Self {
        let read = &beginning[..beginning.len().min(MOST_BYTES_READ)];

        match declared(read) {
            Some((bytes, at)) => bytes
                .filter(|bytes| *bytes <= MOST_BYTES_OF_A_HEAD)
                .and_then(|bytes| read.get(at..)?.get(..bytes))
                .and_then(table_in)
                .map_or_else(Self::default, |table| Self::of(&table)),

            None => Self::of_an_old_save(read),
        }
    }

    fn of(table: &Table) -> Self {
        let scene = table.get(SCENE).and_then(Value::as_str).map(str::to_owned);
        let played = table.get(TIME_PLAYED).and_then(time_in);
        let says = table
            .get(SAYS)
            .and_then(Value::as_table)
            .map(|says| said_in(says, &Known::default(), DEEPEST_SAID));

        let mods = table
            .get(MODS)
            .and_then(Value::as_array)
            .map(|mods| mods.iter().filter_map(Named::read).collect());

        Self {
            scene,
            played,
            says,
            mods,
        }
    }

    fn of_an_old_save(read: &[u8]) -> Self {
        let line_of_the_scene = format!("\n{SCENE} = ");
        let found = read
            .windows(line_of_the_scene.len())
            .enumerate()
            .filter(|(_, window)| *window == line_of_the_scene.as_bytes())
            .take(MOST_TRIES_AT_AN_OLD_SCENE);

        let scene = found
            .filter_map(|(at, _)| {
                let after = at + 1;
                let ends = read[after..].iter().position(|byte| *byte == b'\n')?;

                table_in(&read[..after + ends])
            })
            .find_map(|table| table.get(SCENE)?.as_str().map(str::to_owned));

        Self {
            scene,
            ..Self::default()
        }
    }
}

pub fn time_in(value: &Value) -> Option<Duration> {
    value
        .as_float()
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .filter(|played| *played <= LONGEST_PLAYED)
}

fn table_in(bytes: &[u8]) -> Option<Table> {
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

fn declared(read: &[u8]) -> Option<(Option<usize>, usize)> {
    let mut lines = read.split_inclusive(|byte| *byte == b'\n');

    let before: Vec<&[u8]> = lines.by_ref().take(LINES_BEFORE_A_HEAD).collect();
    let at = before.iter().map(|line| line.len()).sum();

    let last = std::str::from_utf8(before.get(LINES_BEFORE_A_HEAD - 1)?).ok()?;
    let bytes = last
        .strip_prefix(HEAD_BYTES)?
        .trim_start()
        .strip_prefix('=')?
        .trim()
        .parse()
        .ok();

    Some((bytes, at))
}
