use bevy_ecs::component::Component;
use glam::{DQuat, DVec3};
use laurus_physics::Laid;
use toml::{Table, Value};

const MOST_LIMBS: usize = 256;
const NUMBERS_OF_A_LIMB: usize = 13;
const LONGEST_STILL: f64 = 1e6;

const LIMBS: &str = "limbs";
const STILL_FOR: &str = "still_for";

const FARTHEST: f64 = 1e9;
const FASTEST: f64 = 1e5;
const LEAST_OF_A_TURN: f64 = 0.5;
const MOST_OF_A_TURN: f64 = 2.0;
const A_TURN_KEPT_AS_IT_WAS_WITHIN: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Lain {
    pub limbs: Vec<Laid>,
    pub still_for: f32,
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(number) => Some(*number),
        Value::Integer(number) => Some(*number as f64),
        _ => None,
    }
    .filter(|number| number.is_finite())
}

fn within(numbers: &[f64], most: f64) -> Option<DVec3> {
    let three = DVec3::from_slice(numbers);

    (three.abs().max_element() <= most).then_some(three)
}

fn limb(value: &Value) -> Option<Laid> {
    let said = value.as_array()?;

    if said.len() != NUMBERS_OF_A_LIMB {
        return None;
    }

    let numbers: Vec<f64> = said.iter().map(number).collect::<Option<_>>()?;
    let turned = DQuat::from_slice(&numbers[3..7]);
    let length = turned.length();

    if !(LEAST_OF_A_TURN..=MOST_OF_A_TURN).contains(&length) {
        return None;
    }

    Some(Laid {
        at: within(&numbers[..3], FARTHEST)?,
        turned: if (length - 1.0).abs() > A_TURN_KEPT_AS_IT_WAS_WITHIN {
            turned / length
        } else {
            turned
        },
        velocity: within(&numbers[7..10], FASTEST)?,
        spin: within(&numbers[10..], FASTEST)?,
    })
}

impl Lain {
    pub fn read(value: &Value) -> Option<Self> {
        let (limbs, still_for) = match value {
            Value::Table(table) => (
                table.get(LIMBS)?.as_array()?,
                table.get(STILL_FOR).map_or(Some(0.0), number)?,
            ),
            _ => (value.as_array()?, 0.0),
        };

        if !(0.0..=LONGEST_STILL).contains(&still_for) {
            return None;
        }

        if limbs.is_empty() || limbs.len() > MOST_LIMBS {
            return None;
        }

        Some(Self {
            limbs: limbs.iter().map(limb).collect::<Option<_>>()?,
            still_for: still_for as f32,
        })
    }

    pub fn written(&self) -> Value {
        let limbs = Value::Array(
            self.limbs
                .iter()
                .map(|laid| {
                    let numbers = [
                        laid.at.to_array().as_slice(),
                        laid.turned.to_array().as_slice(),
                        laid.velocity.to_array().as_slice(),
                        laid.spin.to_array().as_slice(),
                    ]
                    .concat();

                    Value::Array(numbers.into_iter().map(Value::Float).collect())
                })
                .collect(),
        );

        Value::Table(Table::from_iter([
            (LIMBS.to_owned(), limbs),
            (
                STILL_FOR.to_owned(),
                Value::Float(f64::from(self.still_for)),
            ),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use glam::{DQuat, DVec3};
    use laurus_physics::Laid;
    use toml::{Table, Value};

    use super::Lain;

    fn read(text: &str) -> Option<Lain> {
        let table: Table = text.parse().expect("toml");

        Lain::read(table.get("limp").expect("limp"))
    }

    #[test]
    fn how_a_figure_lay_is_written_and_read_back_to_the_bit() {
        let lain = Lain {
            limbs: vec![
                Laid {
                    at: DVec3::new(1.5, 0.25, -1e4 / 3.0),
                    turned: DQuat::from_rotation_y(0.7) * DQuat::from_rotation_x(-1.1),
                    velocity: DVec3::new(0.1, -2.0, 1.0 / 3.0),
                    spin: DVec3::new(0.0, 4.0, -0.5),
                },
                Laid::still(DVec3::ZERO, DQuat::IDENTITY),
            ],
            still_for: 0.7,
        };

        let mut table = Table::new();

        table.insert("limp".to_owned(), lain.written());

        assert_eq!(read(&table.to_string()), Some(lain));
    }

    #[test]
    fn how_a_figure_lay_broken_is_not_read() {
        for broken in [
            "limp = []",
            "limp = [[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0]]",
            "limp = [[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]",
            "limp = [[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, nan]]",
            "limp = [[1e300, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]]",
            "limp = [[0, 0, 0, 0, 0, 0, 1, 1e9, 0, 0, 0, 0, 0]]",
            "limp = [[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, \"0\"]]",
            "limp = { at = [0, 0, 0] }",
            "limp = { limbs = [] }",
            "limp = { limbs = [[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]], still_for = -1.0 }",
            "limp = { limbs = [[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]], still_for = nan }",
            "limp = { limbs = [[0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]], still_for = \"long\" }",
        ] {
            assert_eq!(read(broken), None, "{broken}");
        }

        let turned = read("limp = [[0, 0, 0, 0, 0, 0, 1.5, 0, 0, 0, 0, 0, 0]]").expect("read");

        assert_eq!(turned.limbs[0].turned, DQuat::IDENTITY);
        assert_eq!(turned.still_for.to_bits(), 0.0_f32.to_bits());
        assert!(Lain::read(&Value::Array(vec![Value::Array(Vec::new()); 300])).is_none());
    }
}
