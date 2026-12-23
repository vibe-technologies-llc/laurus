use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    value::Step,
};

const KIND_KEY: &str = "laurus";
const VERSION_KEY: &str = "version";

fn version_after(steps: &[Step]) -> u32 {
    u32::try_from(steps.len())
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

fn version_in(table: &mut Table) -> Option<u32> {
    table
        .remove(VERSION_KEY)
        .as_ref()
        .and_then(Value::as_integer)
        .and_then(|version| u32::try_from(version).ok())
        .filter(|version| *version > 0)
}

pub fn undated(text: &str, kind: &'static str, steps: &[Step]) -> Result<Table> {
    let mut table: Table = text.parse().map_err(|source| Error::NotText {
        source: Box::new(source),
    })?;

    if table.remove(KIND_KEY).as_ref().and_then(Value::as_str) != Some(kind) {
        return Err(Error::NotOfItsKind { kind });
    }

    let known = version_after(steps);
    let held = version_in(&mut table).ok_or(Error::NotOfItsKind { kind })?;

    if held > known {
        return Err(Error::FromTheFuture { kind, held, known });
    }

    Ok(steps
        .iter()
        .skip(held as usize - 1)
        .fold(table, |table, step| step(table)))
}

pub fn is_headed_as(beginning: &str, kind: &str) -> bool {
    beginning
        .lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == KIND_KEY)
        .and_then(|(_, said)| said.split(['"', '\'']).nth(1))
        == Some(kind)
}

pub fn headed(kind: &str, steps: &[Step]) -> String {
    format!(
        "{KIND_KEY} = \"{kind}\"\n{VERSION_KEY} = {}\n",
        version_after(steps)
    )
}

#[cfg(test)]
mod tests {
    use super::{headed, is_headed_as, undated};
    use crate::value::Step;

    #[test]
    fn a_file_is_told_by_its_first_lines_though_it_is_cut_short() {
        let whole = "\nlaurus = 'material'\nversion = 1\n[laurus]\ncut = \"sho";

        assert!(is_headed_as(whole, "material"));
        assert!(!is_headed_as(whole, "scene"));
        assert!(!is_headed_as(
            "[entities.laurus]\nlaurus = \"material\"",
            "material"
        ));
        assert!(!is_headed_as("name = \"laurus\"", "material"));
    }

    #[test]
    fn an_older_file_goes_through_every_step_since() {
        const STEPS: &[Step] = &[
            |mut table| {
                table.insert("first".to_owned(), true.into());
                table
            },
            |mut table| {
                let seen = table.contains_key("first");

                table.insert("second".to_owned(), seen.into());
                table
            },
        ];

        let written = |version: u32| format!("laurus = \"scene\"\nversion = {version}");

        let oldest = undated(&written(1), "scene", STEPS).expect("a table");
        let middle = undated(&written(2), "scene", STEPS).expect("a table");
        let newest = undated(&headed("scene", STEPS), "scene", STEPS).expect("a table");

        assert_eq!(oldest["second"].as_bool(), Some(true));
        assert_eq!(middle["second"].as_bool(), Some(false));
        assert!(newest.is_empty());
    }
}
