use crate::value::{Field, Kind};

const WIDEST_ANGLE: f64 = 720.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub field: &'static str,
    pub label: Option<&'static str>,
    pub usual: Option<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub title: &'static str,
    pub is_folded: bool,
    pub fields: &'static [Shown],
}

impl Shown {
    pub const fn plainly(field: &'static str) -> Self {
        Self {
            field,
            label: None,
            usual: None,
        }
    }

    pub fn range(&self, field: &Field) -> Option<[f64; 2]> {
        let Kind::Number { least, most, unit } = field.kind else {
            return None;
        };

        let is_a_share = unit.is_empty() && least == 0.0 && most == 1.0;
        let is_an_angle = unit == "°" && most - least <= WIDEST_ANGLE;

        self.usual
            .map(|[low, high]| [low.max(least), high.min(most)])
            .or_else(|| (is_a_share || is_an_angle).then_some([least, most]))
    }
}

#[cfg(test)]
mod tests {
    use super::Shown;
    use crate::{Kind, Part};

    crate::part! {
        "door" => Door says "Opens." {
            swings: f32 = 0.0, Kind::number(-90.0, 90.0, "°"), "How far it is open.";
            share: f32 = 0.0, Kind::number(0.0, 1.0, ""), "How much of the light comes through.";
            weight: f32 = 40.0, Kind::number(0.0, 1e6, "kg"), "How heavy it is.";
            lock: f32 = 1.0, Kind::number(0.0, 1e6, "N"), "What breaks it.";
            name: String = String::new(), Kind::Text, "What it says.";
        },
        shown: {
            "" [swings as "Open", weight in 0.0 .. 100.0]
            "Rest" folded [share, lock, name in 0.0 .. 1.0]
        }
    }

    #[test]
    fn a_part_says_in_which_groups_and_by_which_words_its_fields_are_shown() {
        let [first, rest] = Door::SHOWN else {
            panic!("two groups");
        };

        assert_eq!((first.title, first.is_folded), ("", false));
        assert_eq!((rest.title, rest.is_folded), ("Rest", true));
        assert_eq!(first.fields[0].label, Some("Open"));
        assert_eq!(
            first.fields[1],
            Shown {
                field: "weight",
                label: None,
                usual: Some([0.0, 100.0]),
            }
        );
        assert_eq!(rest.fields.len(), 3);
    }

    #[test]
    fn a_share_and_an_angle_are_drawn_out_over_their_range_and_the_rest_where_a_usual_one_is_said()
    {
        let of = |name: &str| {
            let field = Door::FIELDS.iter().find(|field| field.name == name);
            let shown = Door::SHOWN
                .iter()
                .flat_map(|group| group.fields)
                .find(|shown| shown.field == name);

            shown.expect("shown").range(field.expect("a field"))
        };

        assert_eq!(of("swings"), Some([-90.0, 90.0]));
        assert_eq!(of("share"), Some([0.0, 1.0]));
        assert_eq!(of("weight"), Some([0.0, 100.0]));
        assert_eq!(of("lock"), None);
        assert_eq!(of("name"), None);
    }
}
