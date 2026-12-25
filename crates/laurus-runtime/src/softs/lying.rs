use glam::{DVec3, Quat, Vec3};
use laurus_physics::{Crumpled, LiesSoft, MOST_NODES_OF_A_SOFT_ONE};
use toml::{Table, Value};

use crate::cloths::{number, threes, written as as_threes};

const FROM: &str = "from";
const AT: &str = "at";
const SPEEDS: &str = "speeds";
const TURNED: &str = "turned";
const SCALE: &str = "scale";
const STILL_FOR: &str = "still_for";
const FARTHEST: f64 = 1e9;
const FARTHEST_FROM_THERE: f32 = 1e4;
const FASTEST: f32 = 1e3;
const LARGEST: f32 = 1e4;
const FARTHEST_FROM_A_TURN: f32 = 1e-3;

fn turn_in(value: &Value) -> Option<Quat> {
    let [x, y, z, w] = value.as_array()?.as_slice() else {
        return None;
    };

    let turned = Quat::from_xyzw(
        number(x)? as f32,
        number(y)? as f32,
        number(z)? as f32,
        number(w)? as f32,
    );

    ((turned.length() - 1.0).abs() < FARTHEST_FROM_A_TURN).then_some(turned)
}

fn as_it_lay(value: &Value) -> Option<Crumpled> {
    let said = value.as_table()?;
    let [x, y, z] = said.get(FROM)?.as_array()?.as_slice() else {
        return None;
    };

    let crumpled = Crumpled {
        from: DVec3::new(number(x)?, number(y)?, number(z)?),
        at: threes(said.get(AT)?, FARTHEST_FROM_THERE)?,
        speeds: match said.get(SPEEDS) {
            Some(speeds) => threes(speeds, FASTEST)?,
            None => Vec::new(),
        },
        turned: turn_in(said.get(TURNED)?)?,
        scale: number(said.get(SCALE)?)? as f32,
        still_for: u32::try_from(said.get(STILL_FOR)?.as_integer()?).ok()?,
    };
    let nodes = crumpled.at.len();

    let is_one = crumpled.from.abs().max_element() <= FARTHEST
        && nodes <= MOST_NODES_OF_A_SOFT_ONE
        && crumpled.scale > 0.0
        && crumpled.scale <= LARGEST
        && (crumpled.speeds.is_empty() || crumpled.speeds.len() == nodes);

    is_one.then(|| Crumpled {
        speeds: if crumpled.speeds.is_empty() {
            vec![Vec3::ZERO; nodes]
        } else {
            crumpled.speeds
        },
        ..crumpled
    })
}

pub(crate) fn lies_soft(value: &Value) -> Option<LiesSoft> {
    as_it_lay(value).map(LiesSoft)
}

pub(crate) fn written(LiesSoft(crumpled): &LiesSoft) -> Value {
    let Crumpled {
        from,
        at,
        speeds,
        turned,
        scale,
        still_for,
    } = crumpled;
    let is_still = speeds.iter().all(|speed| *speed == Vec3::ZERO);
    let turned = turned.to_array().map(|part| Value::Float(part.into()));

    let mut said = Table::from_iter([
        (
            FROM.to_owned(),
            Value::Array(from.to_array().map(Value::Float).to_vec()),
        ),
        (AT.to_owned(), as_threes(at)),
        (TURNED.to_owned(), Value::Array(turned.to_vec())),
        (SCALE.to_owned(), Value::Float((*scale).into())),
        (STILL_FOR.to_owned(), i64::from(*still_for).into()),
    ]);

    if !is_still {
        said.insert(SPEEDS.to_owned(), as_threes(speeds));
    }

    Value::Table(said)
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Quat, Vec3};
    use laurus_physics::{Crumpled, LiesSoft};
    use toml::Table;

    use super::{lies_soft, written};

    const WHOLE: &str = "at = [0, 0, 0], turned = [0, 0, 0, 1], scale = 1, still_for = 0";

    fn read(text: &str) -> Option<LiesSoft> {
        let table: Table = text.parse().expect("toml");

        lies_soft(table.get("soft").expect("soft"))
    }

    fn lies(speeds: Vec<Vec3>, still_for: u32) -> LiesSoft {
        LiesSoft(Crumpled {
            from: DVec3::new(-3000.0, 2.0, 1e5),
            at: vec![Vec3::new(0.1, -1.0 / 3.0, 1e-7), Vec3::ZERO],
            speeds,
            turned: Quat::from_rotation_y(0.3),
            scale: 0.8,
            still_for,
        })
    }

    #[test]
    fn how_something_soft_lay_is_written_and_read_back_to_the_bit() {
        for lay in [
            lies(vec![Vec3::new(2.5, 0.7, -1e-9), Vec3::NEG_Y], 3),
            lies(vec![Vec3::ZERO; 2], 60),
        ] {
            let mut table = Table::new();

            table.insert("soft".to_owned(), written(&lay));

            assert_eq!(read(&table.to_string()), Some(lay));
        }
    }

    #[test]
    fn how_something_soft_lay_broken_is_not_read() {
        assert!(read(&format!("soft = {{ from = [0, 0, 0], {WHOLE} }}")).is_some());

        let too_many = vec!["0, 0, 0"; 513].join(", ");

        for broken in [
            "soft = {}".to_owned(),
            "soft = [0, 0, 0]".to_owned(),
            format!("soft = {{ {WHOLE} }}"),
            format!("soft = {{ from = [0, 0, nan], {WHOLE} }}"),
            format!("soft = {{ from = [0, 0, 1e30], {WHOLE} }}"),
            format!("soft = {{ from = [0, 0, 0], speeds = [0, 0, 0, 0, 0, 0], {WHOLE} }}"),
            format!("soft = {{ from = [0, 0, 0], speeds = [0, 1e9, 0], {WHOLE} }}"),
            format!(
                "soft = {{ from = [0, 0, 0], at = [{too_many}], turned = [0, 0, 0, 1], scale = 1, still_for = 0 }}"
            ),
            "soft = { from = [0, 0, 0], at = [], turned = [0, 0, 0, 1], scale = 1, still_for = 0 }".to_owned(),
            "soft = { from = [0, 0, 0], at = [0, inf, 0], turned = [0, 0, 0, 1], scale = 1, still_for = 0 }"
                .to_owned(),
            "soft = { from = [0, 0, 0], at = [0, 0, 0], turned = [0, 0, 0, 0], scale = 1, still_for = 0 }"
                .to_owned(),
            "soft = { from = [0, 0, 0], at = [0, 0, 0], turned = [0, 0, 0, 1], scale = 0, still_for = 0 }"
                .to_owned(),
            "soft = { from = [0, 0, 0], at = [0, 0, 0], turned = [0, 0, 1], scale = 1, still_for = 0 }"
                .to_owned(),
            "soft = { from = [0, 0, 0], at = [0, 0, 0], turned = [0, 0, 0, 1], scale = 1, still_for = -1 }"
                .to_owned(),
        ] {
            assert_eq!(read(&broken), None, "{broken}");
        }
    }
}
