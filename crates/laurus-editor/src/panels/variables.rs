use std::time::Duration;

use egui::{Label, RichText, Ui};
use laurus_runtime::Stage;
use laurus_scene::Id;
use laurus_script::Shown;

use crate::look;

pub const VARIABLES_OF_ITS_SCRIPT: &str = "Variables of its script";
const BETWEEN_LOOKS: Duration = Duration::from_millis(250);
const MOST_ROWS: usize = 200;
const INDENT: &str = "    ";

#[derive(Default)]
pub struct Variables {
    of: Option<Id>,
    rows: Vec<String>,
    since_the_last_look: Duration,
}

fn laid(shown: &Shown, deep: usize, rows: &mut Vec<String>) {
    for within in &shown.within {
        if rows.len() >= MOST_ROWS {
            return;
        }

        let indent = INDENT.repeat(deep);

        rows.push(format!("{indent}{}: {}", within.name, within.says));
        laid(within, deep + 1, rows);
    }

    if shown.left_out > 0 {
        let indent = INDENT.repeat(deep);

        rows.push(format!("{indent}… and {} more", shown.left_out));
    }
}

pub fn rows_of(shown: &Shown) -> Vec<String> {
    let mut rows = Vec::new();

    laid(shown, 0, &mut rows);
    rows
}

impl Variables {
    pub fn follows(&mut self, chosen: Option<&Id>, stage: Option<&Stage>, passed: Duration) {
        let (Some(chosen), Some(stage)) = (chosen, stage) else {
            *self = Self::default();

            return;
        };

        self.since_the_last_look += passed;

        if self.of.as_ref() == Some(chosen) && self.since_the_last_look < BETWEEN_LOOKS {
            return;
        }

        self.of = Some(chosen.clone());
        self.since_the_last_look = Duration::ZERO;
        self.rows = stage
            .kept_by_the_script_of(chosen)
            .map(|shown| rows_of(&shown))
            .unwrap_or_default();
    }

    #[cfg(test)]
    pub fn rows(&self) -> &[String] {
        &self.rows
    }

    pub fn show(&self, ui: &mut Ui) {
        if self.rows.is_empty() {
            return;
        }

        ui.add_space(look::SMALL);
        ui.label(
            RichText::new(VARIABLES_OF_ITS_SCRIPT)
                .size(look::SMALL_TYPE)
                .family(look::strong())
                .color(look::DIM),
        );

        for row in &self.rows {
            ui.add(Label::new(RichText::new(row).color(look::TEXT)).wrap());
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_script::Shown;

    use super::{MOST_ROWS, rows_of};

    fn named(name: &str, says: &str, within: Vec<Shown>, left_out: usize) -> Shown {
        Shown {
            takes: None,
            name: name.to_owned(),
            says: says.to_owned(),
            within,
            left_out,
        }
    }

    #[test]
    fn what_a_script_keeps_is_laid_in_rows_with_what_is_within_set_in() {
        let list = named("seen", "2 items", vec![named("0", "1.0", Vec::new(), 0)], 1);
        let kept = named("", "1 variable", vec![list], 0);

        assert_eq!(
            rows_of(&kept),
            ["seen: 2 items", "    0: 1.0", "    … and 1 more"]
        );
    }

    #[test]
    fn what_a_script_keeps_is_shown_in_a_bounded_number_of_rows() {
        let each = (0..MOST_ROWS * 2)
            .map(|at| named(&at.to_string(), "0", Vec::new(), 0))
            .collect();

        assert_eq!(rows_of(&named("", "", each, 0)).len(), MOST_ROWS);
    }
}
