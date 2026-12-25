use std::{
    collections::BTreeSet,
    path::{self, Path, PathBuf},
};

use glam::{DVec3, Vec3};
use toml::{Table, Value};

use super::{HIGH_SHOWN, Memory, of_three, three, toward_in};
use crate::views::Facing;

const SCENE: &str = "scene";
const KEPT: &str = "kept";
const NAME: &str = "name";
const KEY: &str = "key";
const AT: &str = "at";
const TOWARD: &str = "toward";
const FROM: &str = "from";
const HIGH: &str = "high";
const METRES: &str = "metres";
const METRES_TO_THE_MIDDLE: std::ops::RangeInclusive<f64> = 1e-3..=1e9;
const METRES_WHERE_UNSAID: f32 = 10.0;

pub const MOST_PLACES: usize = 32;
pub const MOST_SCENES_WITH_PLACES: usize = 48;
pub const LONGEST_A_PLACE_NAME: usize = 64;
pub const PLACE_KEYS: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standpoint {
    pub at: DVec3,
    pub toward: Vec3,
    pub from: Facing,
    pub high: Option<f32>,
    pub metres: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vantage {
    pub name: String,
    pub key: Option<u8>,
    pub stands: Standpoint,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfAScene {
    pub scene: PathBuf,
    pub vantages: Vec<Vantage>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unkept {
    #[error("A scene keeps at most {most} places of the eye")]
    TooMany { most: usize },
    #[error("A place is named by 1 to {longest} letters, on one line")]
    Unnamed { longest: usize },
    #[error("A place is already called {name}")]
    Taken { name: String },
    #[error("No place is called {name}")]
    Gone { name: String },
    #[error("The scene's path cannot be written down, so no place is kept for it")]
    OfNoPath,
}

fn fit_name(name: &str) -> Result<&str, Unkept> {
    let name = name.trim();
    let is_fit = !name.is_empty()
        && name.chars().count() <= LONGEST_A_PLACE_NAME
        && !name.chars().any(char::is_control);

    is_fit.then_some(name).ok_or(Unkept::Unnamed {
        longest: LONGEST_A_PLACE_NAME,
    })
}

fn whole_path(scene: &Path) -> Result<PathBuf, Unkept> {
    path::absolute(scene)
        .ok()
        .filter(|scene| scene.to_str().is_some())
        .ok_or(Unkept::OfNoPath)
}

impl Vantage {
    fn read(written: &Value) -> Option<Self> {
        let name = fit_name(written.get(NAME)?.as_str()?).ok()?;
        let key = written
            .get(KEY)
            .and_then(Value::as_integer)
            .and_then(|key| u8::try_from(key).ok())
            .filter(|key| (1..=PLACE_KEYS).contains(key));

        Some(Self {
            name: name.to_owned(),
            key,
            stands: Standpoint {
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
                metres: written
                    .get(METRES)
                    .and_then(Value::as_float)
                    .filter(|metres| METRES_TO_THE_MIDDLE.contains(metres))
                    .map_or(METRES_WHERE_UNSAID, |metres| metres as f32),
            },
        })
    }

    fn written(&self) -> Value {
        let stands = self.stands;
        let mut table = Table::from_iter([
            (NAME.to_owned(), Value::String(self.name.clone())),
            (AT.to_owned(), of_three(stands.at)),
            (TOWARD.to_owned(), of_three(stands.toward.as_dvec3())),
            (METRES.to_owned(), Value::Float(stands.metres.into())),
        ]);

        if let Some(key) = self.key {
            table.insert(KEY.to_owned(), Value::Integer(key.into()));
        }

        if stands.from != Facing::Freely {
            table.insert(
                FROM.to_owned(),
                Value::String(stands.from.word().to_owned()),
            );
        }

        if let Some(high) = stands.high {
            table.insert(HIGH.to_owned(), Value::Float(high.into()));
        }

        Value::Table(table)
    }
}

impl OfAScene {
    fn read(written: &Value) -> Option<Self> {
        let scene = PathBuf::from(written.get(SCENE)?.as_str()?);
        let mut names = BTreeSet::new();
        let mut keys = BTreeSet::new();

        let vantages: Vec<Vantage> = written
            .get(KEPT)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Vantage::read)
            .filter(|vantage| names.insert(vantage.name.clone()))
            .take(MOST_PLACES)
            .map(|mut vantage| {
                vantage.key = vantage.key.filter(|key| keys.insert(*key));
                vantage
            })
            .collect();

        (scene.is_absolute() && !vantages.is_empty()).then_some(Self { scene, vantages })
    }

    pub(super) fn written(&self) -> Option<Value> {
        Some(Value::Table(Table::from_iter([
            (
                SCENE.to_owned(),
                Value::String(self.scene.to_str()?.to_owned()),
            ),
            (
                KEPT.to_owned(),
                Value::Array(self.vantages.iter().map(Vantage::written).collect()),
            ),
        ])))
    }
}

pub(super) fn read_all(written: Option<Value>) -> Vec<OfAScene> {
    let mut scenes = BTreeSet::new();

    written
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(OfAScene::read)
        .filter(|of| scenes.insert(of.scene.clone()))
        .take(MOST_SCENES_WITH_PLACES)
        .collect()
}

impl Memory {
    pub fn vantages(&self, scene: &Path) -> &[Vantage] {
        path::absolute(scene)
            .ok()
            .and_then(|scene| self.places.iter().find(|of| of.scene == scene))
            .map_or(&[], |of| &of.vantages)
    }

    fn vantages_to_change(&mut self, scene: &Path) -> Result<&mut Vec<Vantage>, Unkept> {
        let scene = whole_path(scene)?;

        let of = match self.places.iter().position(|of| of.scene == scene) {
            Some(at) => self.places.remove(at),
            None => OfAScene {
                scene,
                vantages: Vec::new(),
            },
        };

        self.places.insert(0, of);
        self.places.truncate(MOST_SCENES_WITH_PLACES);

        Ok(&mut self.places[0].vantages)
    }

    fn drops_scenes_of_no_place(&mut self) {
        self.places.retain(|of| !of.vantages.is_empty());
    }

    pub fn keeps_a_place(
        &mut self,
        scene: &Path,
        name: &str,
        stands: Standpoint,
    ) -> Result<(), Unkept> {
        let name = fit_name(name)?;
        let held = self.vantages(scene);

        if held.len() >= MOST_PLACES && held.iter().all(|vantage| vantage.name != name) {
            return Err(Unkept::TooMany { most: MOST_PLACES });
        }

        let vantages = self.vantages_to_change(scene)?;

        match vantages.iter_mut().find(|vantage| vantage.name == name) {
            Some(vantage) => vantage.stands = stands,

            None => {
                let key = (1..=PLACE_KEYS)
                    .find(|key| vantages.iter().all(|vantage| vantage.key != Some(*key)));

                vantages.push(Vantage {
                    name: name.to_owned(),
                    key,
                    stands,
                });
            }
        }

        Ok(())
    }

    pub fn keeps_under(
        &mut self,
        scene: &Path,
        key: u8,
        stands: Standpoint,
    ) -> Result<String, Unkept> {
        let held = self.vantages(scene);

        if held.len() >= MOST_PLACES && held.iter().all(|vantage| vantage.key != Some(key)) {
            return Err(Unkept::TooMany { most: MOST_PLACES });
        }

        let vantages = self.vantages_to_change(scene)?;

        if let Some(vantage) = vantages.iter_mut().find(|vantage| vantage.key == Some(key)) {
            vantage.stands = stands;

            return Ok(vantage.name.clone());
        }

        let mut number = u32::from(key);
        let mut name = format!("Place {number}");

        while vantages.iter().any(|vantage| vantage.name == name) {
            number += 1;
            name = format!("Place {number}");
        }

        vantages.push(Vantage {
            name: name.clone(),
            key: Some(key),
            stands,
        });

        Ok(name)
    }

    pub fn renames_a_place(&mut self, scene: &Path, name: &str, anew: &str) -> Result<(), Unkept> {
        let anew = fit_name(anew)?;
        let held = self.vantages(scene);

        if anew != name && held.iter().any(|vantage| vantage.name == anew) {
            return Err(Unkept::Taken {
                name: anew.to_owned(),
            });
        }

        let gone = || Unkept::Gone {
            name: name.to_owned(),
        };

        if held.iter().all(|vantage| vantage.name != name) {
            return Err(gone());
        }

        self.vantages_to_change(scene)?
            .iter_mut()
            .find(|vantage| vantage.name == name)
            .ok_or_else(gone)
            .map(|vantage| anew.clone_into(&mut vantage.name))
    }

    pub fn removes_a_place(&mut self, scene: &Path, name: &str) {
        let Ok(scene) = whole_path(scene) else {
            return;
        };

        if let Some(of) = self.places.iter_mut().find(|of| of.scene == scene) {
            of.vantages.retain(|vantage| vantage.name != name);
        }

        self.drops_scenes_of_no_place();
    }
}

#[cfg(test)]
mod tests;
