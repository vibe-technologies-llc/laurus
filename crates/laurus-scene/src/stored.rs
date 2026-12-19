use serde::Deserialize;
use toml::{Table, Value};

use crate::error::{Error, Result};

const KIND_KEY: &str = "laurus";
const KIND: &str = "scene";
const VERSION_KEY: &str = "version";
const FARTHEST: f64 = 1e7;
const MOST_STOPS: f32 = 64.0;
const MOST_LIGHT: f32 = 1e12;

type Step = fn(Table) -> Table;

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scene {
    pub sky: Sky,
    pub fog: Option<Fog>,
    pub models: Vec<Model>,
    pub lamps: Vec<Lamp>,
    pub views: Vec<View>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sky {
    pub sun_height: f32,
    pub sun_bearing: f32,
    pub sun_across: f32,
    pub lux: f32,
    pub kelvin: f32,
    pub haze: f32,
    pub ground: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fog {
    pub visibility: f32,
    #[serde(default = "almost_white")]
    pub colour: [f32; 3],
    #[serde(default = "as_droplets_do")]
    pub forward: f32,
    #[serde(default)]
    pub level: f64,
    #[serde(default = "a_few_storeys")]
    pub thins_over: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub file: String,
    #[serde(default)]
    pub at: [f64; 3],
    #[serde(default)]
    pub bearing: f32,
    #[serde(default = "once")]
    pub scale: f32,
    #[serde(default = "once")]
    pub nits: f32,
    #[serde(default = "once")]
    pub lamps: f32,
    pub kelvin: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub toward: [f32; 3],
    pub inner: f32,
    pub outer: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    pub at: [f64; 3],
    pub lumens: f32,
    #[serde(default = "warm")]
    pub kelvin: f32,
    #[serde(default = "small")]
    pub radius: f32,
    pub spot: Option<Spot>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub name: String,
    pub at: [f64; 3],
    pub toward: [f32; 3],
    #[serde(default = "upward")]
    pub up: [f32; 3],
    #[serde(default = "ordinary_field")]
    pub field: f32,
    pub stops: Option<f32>,
    #[serde(default)]
    pub brighter: f32,
    pub white: Option<f32>,
}

const fn once() -> f32 {
    1.0
}

const fn almost_white() -> [f32; 3] {
    [0.99; 3]
}

const fn as_droplets_do() -> f32 {
    0.7
}

const fn a_few_storeys() -> f32 {
    30.0
}

const fn warm() -> f32 {
    2700.0
}

const fn small() -> f32 {
    0.03
}

const fn upward() -> [f32; 3] {
    [0.0, 1.0, 0.0]
}

const fn ordinary_field() -> f32 {
    50.0
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            sun_height: 50.0,
            sun_bearing: 0.0,
            sun_across: 0.53,
            lux: 128_000.0,
            kelvin: 5772.0,
            haze: 1.0,
            ground: 0.3,
        }
    }
}

fn within(
    named: &'static str,
    number: &'static str,
    value: f64,
    least: f64,
    most: f64,
) -> Result<()> {
    if (least..=most).contains(&value) {
        Ok(())
    } else {
        Err(Error::OutOfRange { named, number })
    }
}

fn near(named: &'static str, at: [f64; 3]) -> Result<()> {
    at.into_iter()
        .try_for_each(|part| within(named, "place", part, -FARTHEST, FARTHEST))
}

fn aimed(named: &'static str, toward: [f32; 3]) -> Result<()> {
    let squared: f32 = toward.iter().map(|part| part * part).sum();

    within(named, "direction", f64::from(squared), 1e-12, 1e12)
}

impl Sky {
    fn checked(&self) -> Result<()> {
        let said =
            |number, value: f32, least, most| within("sky", number, f64::from(value), least, most);

        said("sun_height", self.sun_height, -90.0, 90.0)?;
        said("sun_bearing", self.sun_bearing, -360.0, 360.0)?;
        said("sun_across", self.sun_across, 0.0, 90.0)?;
        said("lux", self.lux, 0.0, f64::from(MOST_LIGHT))?;
        said("kelvin", self.kelvin, 1000.0, 40_000.0)?;
        said("haze", self.haze, 0.0, 100.0)?;
        said("ground", self.ground, 0.0, 1.0)
    }
}

impl Fog {
    fn checked(&self) -> Result<()> {
        let said =
            |number, value: f32, least, most| within("fog", number, f64::from(value), least, most);

        said("visibility", self.visibility, 0.1, 1e6)?;
        self.colour
            .into_iter()
            .try_for_each(|part| said("colour", part, 0.0, 1.0))?;
        said("forward", self.forward, -0.95, 0.95)?;
        said("thins_over", self.thins_over, 0.01, 1e6)?;

        within("fog", "level", self.level, -FARTHEST, FARTHEST)
    }
}

impl Model {
    fn checked(&self) -> Result<()> {
        let said = |number, value: f32, least, most| {
            within("models", number, f64::from(value), least, most)
        };

        near("models", self.at)?;
        said("bearing", self.bearing, -360.0, 360.0)?;
        said("scale", self.scale, 1e-6, 1e6)?;
        said("nits", self.nits, 0.0, f64::from(MOST_LIGHT))?;
        said("lamps", self.lamps, 0.0, f64::from(MOST_LIGHT))?;
        said("kelvin", self.kelvin.unwrap_or(5000.0), 1000.0, 40_000.0)
    }
}

impl Lamp {
    fn checked(&self) -> Result<()> {
        let said = |number, value: f32, least, most| {
            within("lamps", number, f64::from(value), least, most)
        };

        near("lamps", self.at)?;
        said("lumens", self.lumens, 0.0, f64::from(MOST_LIGHT))?;
        said("kelvin", self.kelvin, 1000.0, 40_000.0)?;
        said("radius", self.radius, 0.0, 1000.0)?;

        let Some(spot) = self.spot else {
            return Ok(());
        };

        aimed("lamps", spot.toward)?;
        said("outer", spot.outer, 0.0, 90.0)?;
        said("inner", spot.inner, 0.0, f64::from(spot.outer))
    }
}

impl View {
    fn checked(&self) -> Result<()> {
        let said = |number, value: f32, least, most| {
            within("views", number, f64::from(value), least, most)
        };

        near("views", self.at)?;
        aimed("views", self.toward)?;
        aimed("views", self.up)?;
        said("field", self.field, 1.0, 170.0)?;
        said(
            "stops",
            self.stops.unwrap_or(0.0),
            f64::from(-MOST_STOPS),
            f64::from(MOST_STOPS),
        )?;
        said("white", self.white.unwrap_or(5000.0), 1000.0, 40_000.0)?;
        said(
            "brighter",
            self.brighter,
            f64::from(-MOST_STOPS),
            f64::from(MOST_STOPS),
        )
    }
}

fn brought_up_to_date(mut table: Table, steps: &[Step]) -> Result<Table> {
    if table.remove(KIND_KEY).as_ref().and_then(Value::as_str) != Some(KIND) {
        return Err(Error::NotAScene);
    }

    let known = u32::try_from(steps.len())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    let held = table
        .remove(VERSION_KEY)
        .as_ref()
        .and_then(Value::as_integer)
        .and_then(|version| u32::try_from(version).ok())
        .filter(|version| *version > 0)
        .ok_or(Error::NotAScene)?;

    if held > known {
        return Err(Error::FromTheFuture { held, known });
    }

    Ok(steps
        .iter()
        .skip(held as usize - 1)
        .fold(table, |table, step| step(table)))
}

impl Scene {
    pub fn read(text: &str) -> Result<Self> {
        let table: Table = text.parse().map_err(|source| Error::NotText {
            source: Box::new(source),
        })?;

        let scene: Self = brought_up_to_date(table, STEPS)?
            .try_into()
            .map_err(|source| Error::Unreadable {
                source: Box::new(source),
            })?;

        scene.sky.checked()?;
        scene.fog.iter().try_for_each(Fog::checked)?;
        scene.models.iter().try_for_each(Model::checked)?;
        scene.lamps.iter().try_for_each(Lamp::checked)?;
        scene.views.iter().try_for_each(View::checked)?;

        Ok(scene)
    }
}

#[cfg(test)]
mod tests {
    use toml::Table;

    use super::{Fog, Scene, Step, brought_up_to_date};
    use crate::error::Error;

    const WHOLE: &str = r#"
        laurus = "scene"
        version = 1

        [sky]
        sun_height = 30
        lux = 100000

        [fog]
        visibility = 300
        thins_over = 20

        [[models]]
        file = "a/b.gltf"
        nits = 200

        [[lamps]]
        at = [1, 2, 3]
        lumens = 800
        spot = { toward = [0, -1, 0], inner = 10, outer = 30 }

        [[views]]
        name = "Front"
        at = [0, 1.7, 5]
        toward = [0, 0, -1]
        stops = 12
    "#;

    #[test]
    fn a_scene_is_read_and_what_it_leaves_out_is_filled_in() {
        let scene = Scene::read(WHOLE).expect("a scene");

        assert_eq!(scene.models[0].file, "a/b.gltf");
        assert_eq!(scene.models[0].scale.to_bits(), 1.0_f32.to_bits());
        assert_eq!(scene.lamps[0].kelvin.to_bits(), 2700.0_f32.to_bits());
        assert_eq!(scene.views[0].up, [0.0, 1.0, 0.0]);
        assert_eq!(scene.sky.ground.to_bits(), 0.3_f32.to_bits());
        assert_eq!(
            scene.fog,
            Some(Fog {
                visibility: 300.0,
                colour: [0.99; 3],
                forward: 0.7,
                level: 0.0,
                thins_over: 20.0,
            })
        );
    }

    #[test]
    fn what_is_wrong_with_a_scene_is_said() {
        let wrong = |from: &str, to: &str| {
            assert!(WHOLE.contains(from), "{from}");

            Scene::read(&WHOLE.replace(from, to)).err()
        };

        assert!(matches!(
            wrong("[sky]", "[sky"),
            Some(Error::NotText { .. })
        ));
        assert!(matches!(
            wrong("\"scene\"", "\"project\""),
            Some(Error::NotAScene)
        ));
        assert!(matches!(
            wrong("version = 1", "version = 0"),
            Some(Error::NotAScene)
        ));
        assert!(matches!(
            wrong("version = 1", "version = 2"),
            Some(Error::FromTheFuture { held: 2, known: 1 })
        ));
        assert!(matches!(
            wrong("lumens", "lumans"),
            Some(Error::Unreadable { .. })
        ));

        for (from, to) in [
            ("stops = 12", "stops = nan"),
            ("lux = 100000", "lux = -1"),
            ("at = [1, 2, 3]", "at = [inf, 2, 3]"),
            ("toward = [0, 0, -1]", "toward = [0, 0, 0]"),
            ("inner = 10", "inner = 40"),
            ("visibility = 300", "visibility = 0"),
            ("thins_over = 20", "forward = 1"),
        ] {
            assert!(
                matches!(wrong(from, to), Some(Error::OutOfRange { .. })),
                "{to}"
            );
        }
    }

    #[test]
    fn an_older_scene_goes_through_every_step_since() {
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

        let written = |version: u32| -> Table {
            format!("laurus = \"scene\"\nversion = {version}")
                .parse()
                .expect("a table")
        };

        let oldest = brought_up_to_date(written(1), STEPS).expect("a table");
        let middle = brought_up_to_date(written(2), STEPS).expect("a table");
        let newest = brought_up_to_date(written(3), STEPS).expect("a table");

        assert_eq!(oldest["second"].as_bool(), Some(true));
        assert_eq!(middle["second"].as_bool(), Some(false));
        assert!(newest.is_empty());
    }
}
