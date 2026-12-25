use bevy_ecs::component::Component;
use glam::DVec3;
use laurus_scene::Place;
use toml::{Table, Value};

use crate::saves::{is_three, three};

const LONGEST_NAME: usize = 1024;
const FARTHEST: f64 = 1e9;
const LONGEST_CLIP: f64 = 1e6;

const CLIP: &str = "clip";
const SECONDS: &str = "seconds";
const FROM: &str = "from";
const AT: &str = "at";
const TURNED: &str = "turned";
const GOES: &str = "goes";
const OFF_ITS_WAY: &str = "off_its_way";
const STOOD_FREE: &str = "stood_free";

const BENDS: &str = "bends";
const PLAINLY: &str = "plainly";
const NO_MORE: &str = "no-more";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    Bends,
    Plainly,
    NoMore,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Under {
    pub clip: String,
    pub seconds: f32,
    pub from: f32,
    pub base: Place,
    pub goes: Goes,
    pub is_off_its_way: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct LandsAgain {
    pub under: Option<Under>,
    pub stood_free: Option<DVec3>,
}

fn is_near(three: &DVec3) -> bool {
    three.is_finite() && three.abs().max_element() <= FARTHEST
}

fn seconds_in(table: &Table, key: &str) -> Option<f32> {
    table
        .get(key)?
        .as_float()
        .filter(|seconds| (0.0..=LONGEST_CLIP).contains(seconds))
        .map(|seconds| seconds as f32)
}

impl Goes {
    const fn word(self) -> &'static str {
        match self {
            Self::Bends => BENDS,
            Self::Plainly => PLAINLY,
            Self::NoMore => NO_MORE,
        }
    }

    fn read(word: &str) -> Option<Self> {
        [Self::Bends, Self::Plainly, Self::NoMore]
            .into_iter()
            .find(|goes| goes.word() == word)
    }
}

impl Under {
    fn read(table: &Table) -> Option<Self> {
        let clip = table
            .get(CLIP)?
            .as_str()
            .filter(|clip| clip.len() <= LONGEST_NAME)?;
        let at = table.get(AT).and_then(is_three).filter(is_near)?;
        let turned = table.get(TURNED).and_then(is_three).filter(is_near)?;

        let [bearing, pitch, roll] = turned.as_vec3().to_array();

        Some(Self {
            clip: clip.to_owned(),
            seconds: seconds_in(table, SECONDS)?,
            from: seconds_in(table, FROM)?,
            base: Place {
                at: at.to_array(),
                bearing,
                pitch,
                roll,
                ..Place::default()
            },
            goes: Goes::read(table.get(GOES)?.as_str()?)?,
            is_off_its_way: table
                .get(OFF_ITS_WAY)
                .and_then(Value::as_bool)
                .unwrap_or_default(),
        })
    }

    fn written(&self) -> Table {
        let turned = [self.base.bearing, self.base.pitch, self.base.roll].map(f64::from);

        Table::from_iter([
            (CLIP.to_owned(), self.clip.as_str().into()),
            (SECONDS.to_owned(), f64::from(self.seconds).into()),
            (FROM.to_owned(), f64::from(self.from).into()),
            (AT.to_owned(), three(DVec3::from(self.base.at))),
            (TURNED.to_owned(), three(DVec3::from(turned))),
            (GOES.to_owned(), self.goes.word().into()),
            (OFF_ITS_WAY.to_owned(), self.is_off_its_way.into()),
        ])
    }
}

impl LandsAgain {
    pub fn read(value: &Value) -> Option<Self> {
        let table = value.as_table()?;

        Some(Self {
            under: Under::read(table),
            stood_free: table.get(STOOD_FREE).and_then(is_three).filter(is_near),
        })
    }

    pub fn written(&self) -> Value {
        let mut table = self.under.as_ref().map(Under::written).unwrap_or_default();

        if let Some(stood_free) = self.stood_free {
            table.insert(STOOD_FREE.to_owned(), three(stood_free));
        }

        Value::Table(table)
    }
}
