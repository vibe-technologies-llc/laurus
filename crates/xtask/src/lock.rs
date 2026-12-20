use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use crate::{Error, Result};

const KNOWN_VERSIONS: [i64; 2] = [3, 4];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    Everything,
    Crates(BTreeSet<String>),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Package {
    name: String,
    version: String,
    source: Option<String>,
    checksum: Option<String>,
}

struct Wanted<'word> {
    name: &'word str,
    version: Option<&'word str>,
    source: Option<&'word str>,
}

type Reaching = BTreeMap<Package, BTreeSet<Package>>;

#[derive(Debug)]
pub struct Lock {
    packages: Vec<Package>,
    dependencies: Vec<BTreeSet<usize>>,
}

impl Wanted<'_> {
    fn of(word: &str) -> Wanted<'_> {
        let (name, rest) = match word.split_once(' ') {
            Some((name, rest)) => (name, Some(rest)),
            None => (word, None),
        };

        let (version, source) = match rest.map(|rest| rest.split_once(' ')) {
            None => (None, None),
            Some(None) => (rest, None),
            Some(Some((version, source))) => (
                Some(version),
                Some(source.trim_start_matches('(').trim_end_matches(')')),
            ),
        };

        Wanted {
            name,
            version,
            source,
        }
    }

    fn matches(&self, package: &Package) -> bool {
        package.name == self.name
            && self
                .version
                .is_none_or(|version| package.version == version)
            && self
                .source
                .is_none_or(|source| package.source.as_deref() == Some(source))
    }
}

impl Lock {
    pub fn parsed(text: &str) -> Result<Self> {
        let table: Table = text.parse().map_err(|source| Error::LockNotToml {
            source: Box::new(source),
        })?;

        let version = table.get("version").and_then(Value::as_integer);

        if !version.is_some_and(|version| KNOWN_VERSIONS.contains(&version)) {
            return Err(Error::LockVersion { version });
        }

        let entries = table
            .get("package")
            .and_then(Value::as_array)
            .ok_or(Error::LockShape { field: "package" })?;

        let packages = entries.iter().map(package_of).collect::<Result<Vec<_>>>()?;
        let dependencies = entries
            .iter()
            .map(|entry| dependencies_of(entry, &packages))
            .collect::<Result<Vec<_>>>()?;

        Ok(Self {
            packages,
            dependencies,
        })
    }

    fn reached_by(&self, member: &str) -> Option<Reaching> {
        let mut named = self
            .packages
            .iter()
            .enumerate()
            .filter(|(_, package)| package.source.is_none() && package.name == member)
            .map(|(index, _)| index);

        let start = match (named.next(), named.next()) {
            (Some(start), None) => start,
            _ => return None,
        };

        let mut seen = BTreeSet::new();
        let mut pending = vec![start];
        let mut reaching = Reaching::new();

        while let Some(index) = pending.pop() {
            if !seen.insert(index) {
                continue;
            }

            reaching.insert(
                self.packages[index].clone(),
                self.dependencies[index]
                    .iter()
                    .map(|dependency| self.packages[*dependency].clone())
                    .collect(),
            );
            pending.extend(self.dependencies[index].iter().copied());
        }

        Some(reaching)
    }
}

pub fn difference(before: Option<&str>, now: &str, members: &BTreeSet<String>) -> Difference {
    let Some(before) = before else {
        return Difference::Everything;
    };

    let (Ok(before), Ok(now)) = (Lock::parsed(before), Lock::parsed(now)) else {
        return Difference::Everything;
    };

    Difference::Crates(
        members
            .iter()
            .filter(|member| {
                let reached_before = before.reached_by(member);

                reached_before.is_none() || reached_before != now.reached_by(member)
            })
            .cloned()
            .collect(),
    )
}

fn package_of(entry: &Value) -> Result<Package> {
    let text = |field: &'static str| entry.get(field).and_then(Value::as_str).map(str::to_owned);

    Ok(Package {
        name: text("name").ok_or(Error::LockShape { field: "name" })?,
        version: text("version").ok_or(Error::LockShape { field: "version" })?,
        source: text("source"),
        checksum: text("checksum"),
    })
}

fn dependencies_of(entry: &Value, packages: &[Package]) -> Result<BTreeSet<usize>> {
    let Some(words) = entry.get("dependencies") else {
        return Ok(BTreeSet::new());
    };

    words
        .as_array()
        .ok_or(Error::LockShape {
            field: "dependencies",
        })?
        .iter()
        .map(|word| {
            word.as_str()
                .ok_or(Error::LockShape {
                    field: "dependencies",
                })
                .and_then(|word| resolved(word, packages))
        })
        .collect()
}

fn resolved(word: &str, packages: &[Package]) -> Result<usize> {
    let wanted = Wanted::of(word);

    let mut found = packages
        .iter()
        .enumerate()
        .filter(|(_, package)| wanted.matches(package))
        .map(|(index, _)| index);

    match (found.next(), found.next()) {
        (Some(index), None) => Ok(index),
        (None, _) => Err(Error::LockDependencyUnresolved {
            word: word.to_owned(),
        }),
        (Some(_), Some(_)) => Err(Error::LockDependencyAmbiguous {
            word: word.to_owned(),
        }),
    }
}
