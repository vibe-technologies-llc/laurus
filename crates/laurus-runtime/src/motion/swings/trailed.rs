use bevy_ecs::component::Component;
use glam::{DVec3, Vec3};
use laurus_physics::Trailed;
use toml::{Table, Value};

use crate::cloths::{number, threes, written};

const FROM: &str = "from";
const WENT: &str = "went";
const AT: &str = "at";
const SPEEDS: &str = "speeds";
const FARTHEST: f64 = 1e9;
const FARTHEST_FROM_THERE: f32 = 1e4;
const FASTEST: f32 = 1e4;
const MOST_THAT_SWING: usize = 1024;

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Hung(pub Vec<Option<Trailed>>);

fn read_one(value: &Value) -> Option<Trailed> {
    let said = value.as_table()?;
    let [x, y, z] = said.get(FROM)?.as_array()?.as_slice() else {
        return None;
    };

    let at = DVec3::new(number(x)?, number(y)?, number(z)?);
    let went = threes(said.get(WENT)?, FARTHEST_FROM_THERE)?;
    let ends = threes(said.get(AT)?, FARTHEST_FROM_THERE)?;
    let speeds = threes(said.get(SPEEDS)?, FASTEST)?;

    let is_one =
        at.abs().max_element() <= FARTHEST && ends.len() == speeds.len() && went.len() == 1;

    is_one.then(|| Trailed {
        at,
        went: went[0],
        ends,
        speeds,
    })
}

fn written_one(trailed: &Trailed) -> Value {
    let went: [Vec3; 1] = [trailed.went];

    Value::Table(Table::from_iter([
        (
            FROM.to_owned(),
            Value::Array(trailed.at.to_array().map(Value::Float).to_vec()),
        ),
        (WENT.to_owned(), written(&went)),
        (AT.to_owned(), written(&trailed.ends)),
        (SPEEDS.to_owned(), written(&trailed.speeds)),
    ]))
}

impl Hung {
    pub fn read(value: &Value) -> Option<Self> {
        let all = value.as_array()?;

        (all.len() <= MOST_THAT_SWING).then(|| Self(all.iter().map(read_one).collect()))
    }

    pub fn written(&self) -> Value {
        Value::Array(
            self.0
                .iter()
                .map(|trailed| {
                    trailed
                        .as_ref()
                        .map_or_else(|| Value::Table(Table::new()), written_one)
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec3};
    use laurus_physics::Trailed;
    use toml::Table;

    use super::Hung;

    fn read(text: &str) -> Option<Hung> {
        let table: Table = text.parse().expect("toml");

        Hung::read(table.get("hung").expect("hung"))
    }

    #[test]
    fn how_a_chain_swung_is_written_and_read_back_to_the_bit() {
        let hung = Hung(vec![
            Some(Trailed {
                at: DVec3::new(-3000.0, 2.0, 1e5),
                went: Vec3::new(0.1, 0.0, -1.0 / 3.0),
                ends: vec![Vec3::new(0.1, -1.0 / 3.0, 1e-7), Vec3::ZERO],
                speeds: vec![Vec3::new(2.5, 0.7, -1e-9), Vec3::NEG_Y],
            }),
            None,
        ]);
        let mut table = Table::new();

        table.insert("hung".to_owned(), hung.written());

        assert_eq!(read(&table.to_string()), Some(hung));
    }

    #[test]
    fn a_chain_broken_in_a_save_is_left_out_and_the_others_are_read() {
        let whole = "{ from = [0, 0, 0], went = [0, 0, 0], at = [0, 1, 0], speeds = [0, 0, 0] }";

        for broken in [
            "7",
            "{}",
            "{ from = [0, 0], went = [0, 0, 0], at = [0, 1, 0], speeds = [0, 0, 0] }",
            "{ from = [0, 0, nan], went = [0, 0, 0], at = [0, 1, 0], speeds = [0, 0, 0] }",
            "{ from = [0, 0, 1e30], went = [0, 0, 0], at = [0, 1, 0], speeds = [0, 0, 0] }",
            "{ from = [0, 0, 0], went = [], at = [0, 1, 0], speeds = [0, 0, 0] }",
            "{ from = [0, 0, 0], went = [0, 0, 0, 0, 0, 0], at = [0, 1, 0], speeds = [0, 0, 0] }",
            "{ from = [0, 0, 0], went = [0, 0, 0], at = [0, inf, 0], speeds = [0, 0, 0] }",
            "{ from = [0, 0, 0], went = [0, 0, 0], at = [0, 1, 0], speeds = [] }",
        ] {
            let read = read(&format!("hung = [{broken}, {whole}]")).expect("a list");

            assert!(read.0[0].is_none(), "{broken}");
            assert!(read.0[1].is_some(), "{broken}");
        }

        assert_eq!(read("hung = {}"), None);
    }
}
