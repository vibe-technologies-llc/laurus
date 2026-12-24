use bevy_ecs::component::Component;
use glam::{DVec3, Vec3};
use laurus_physics::{Hanging, MOST_CORNERS_OF_A_CLOTH};
use toml::{Table, Value};

const FROM: &str = "from";
const AT: &str = "at";
const SPEEDS: &str = "speeds";
const FARTHEST: f64 = 1e9;
const FARTHEST_FROM_THERE: f32 = 1e4;
const FASTEST: f32 = 1e3;

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Lies(pub Hanging);

pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(number) => Some(*number),
        Value::Integer(number) => Some(*number as f64),
        _ => None,
    }
    .filter(|number| number.is_finite())
}

fn as_short_as_it_can_be_said(part: f32) -> Value {
    Value::Float(part.to_string().parse().unwrap_or_default())
}

pub(crate) fn threes(value: &Value, most: f32) -> Option<Vec<Vec3>> {
    let (threes, []) = value.as_array()?.as_chunks::<3>() else {
        return None;
    };

    if threes.is_empty() || threes.len() > MOST_CORNERS_OF_A_CLOTH {
        return None;
    }

    threes
        .iter()
        .map(|[x, y, z]| {
            let three = Vec3::new(number(x)? as f32, number(y)? as f32, number(z)? as f32);

            (three.abs().max_element() <= most).then_some(three)
        })
        .collect()
}

pub(crate) fn written(threes: &[Vec3]) -> Value {
    Value::Array(
        threes
            .iter()
            .flat_map(|three| three.to_array())
            .map(as_short_as_it_can_be_said)
            .collect(),
    )
}

impl Lies {
    pub fn read(value: &Value) -> Option<Self> {
        let said = value.as_table()?;
        let [x, y, z] = said.get(FROM)?.as_array()?.as_slice() else {
            return None;
        };

        let from = DVec3::new(number(x)?, number(y)?, number(z)?);
        let at = threes(said.get(AT)?, FARTHEST_FROM_THERE)?;
        let speeds = threes(said.get(SPEEDS)?, FASTEST)?;

        let is_one = from.abs().max_element() <= FARTHEST && at.len() == speeds.len();

        is_one.then_some(Self(Hanging { from, at, speeds }))
    }

    pub fn written(&self) -> Value {
        let Self(Hanging { from, at, speeds }) = self;

        Value::Table(Table::from_iter([
            (
                FROM.to_owned(),
                Value::Array(from.to_array().map(Value::Float).to_vec()),
            ),
            (AT.to_owned(), written(at)),
            (SPEEDS.to_owned(), written(speeds)),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};
    use laurus_physics::Hanging;
    use toml::Table;

    use super::Lies;

    fn read(text: &str) -> Option<Lies> {
        let table: Table = text.parse().expect("toml");

        Lies::read(table.get("cloth").expect("cloth"))
    }

    #[test]
    fn how_a_cloth_hung_is_written_and_read_back_to_the_bit() {
        let lies = Lies(Hanging {
            from: DVec3::new(-3000.0, 2.0, 1e5),
            at: vec![Vec3::new(0.1, -1.0 / 3.0, 1e-7), Vec3::ZERO],
            speeds: vec![Vec3::new(2.5, 0.7, -1e-9), Vec3::NEG_Y],
        });
        let mut table = Table::new();

        table.insert("cloth".to_owned(), lies.written());

        assert_eq!(read(&table.to_string()), Some(lies));
    }

    #[test]
    fn how_a_cloth_hung_broken_is_not_read() {
        for broken in [
            "cloth = {}",
            "cloth = [0, 0, 0]",
            "cloth = { from = [0, 0, 0], at = [], speeds = [] }",
            "cloth = { from = [0, 0, 0], at = [0, 0], speeds = [0, 0] }",
            "cloth = { from = [0, 0, 0], at = [0, 0, 0], speeds = [0, 0, 0, 0, 0, 0] }",
            "cloth = { from = [0, 0, nan], at = [0, 0, 0], speeds = [0, 0, 0] }",
            "cloth = { from = [0, 0, 1e30], at = [0, 0, 0], speeds = [0, 0, 0] }",
            "cloth = { from = [0, 0, 0], at = [0, inf, 0], speeds = [0, 0, 0] }",
            "cloth = { from = [0, 0, 0], at = [0, 1e30, 0], speeds = [0, 0, 0] }",
            "cloth = { from = [0, 0, 0], at = [0, 0, 0], speeds = [0, 1e9, 0] }",
            "cloth = { from = [0, 0, 0], at = [0, 0, \"0\"], speeds = [0, 0, 0] }",
        ] {
            assert_eq!(read(broken), None, "{broken}");
        }
    }
}
