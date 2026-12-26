use std::cmp::Reverse;

use egui::{Rect, ScrollArea, Sense, Ui, vec2};
use laurus_scene::Id;
use laurus_script::{
    Hook, MOST_OPERATIONS, ScriptTally, is_near_budget, ran_out_of_budget, share_of_budget,
};

use super::milliseconds;
use crate::{aloud, glyph::Icon, look, profiling::Frame};

const WIDTH_OF_A_NUMBER: f32 = 64.0;
const WIDTH_OF_A_BUDGET: f32 = 88.0;
const PART_OF_A_NAME: f32 = 0.4;
const PART_OF_AN_ENTITY: f32 = 0.16;
const BUDGET_BESIDE_A_NAME: f32 = 460.0;
const ENTITY_BESIDE_A_NAME: f32 = 640.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    Hook {
        file: String,
        hook: Hook,
        worst_entity: Option<Id>,
    },
    Others {
        kinds: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptRow {
    pub kind: RowKind,
    pub calls: u32,
    pub nanoseconds: u64,
    pub longest_nanoseconds: u64,
    pub operations: Option<u64>,
    pub most_operations: Option<u64>,
}

impl ScriptRow {
    pub fn seconds(&self) -> f64 {
        self.nanoseconds as f64 * 1e-9
    }

    pub fn longest_seconds(&self) -> f64 {
        self.longest_nanoseconds as f64 * 1e-9
    }

    pub fn label(&self) -> String {
        let base = match &self.kind {
            RowKind::Hook { file, hook, .. } => format!("{file} {}", hook.name()),
            RowKind::Others { kinds } => format!("{kinds} others together"),
        };

        if self.calls > 1 {
            format!("{base} × {}", self.calls)
        } else {
            base
        }
    }

    pub fn budget_label(&self) -> Option<String> {
        let most = self.most_operations?;
        let percent = (share_of_budget(most) * 100.0).round() as u32;

        Some(if ran_out_of_budget(most) {
            format!("{percent}% over")
        } else if is_near_budget(most) {
            format!("{percent}% near")
        } else {
            format!("{percent}% budget")
        })
    }

    pub fn detail(&self, frame_seconds: f64) -> String {
        let operations = match (self.most_operations, self.operations) {
            (Some(most), Some(all)) => {
                let percent = (share_of_budget(most) * 100.0).round() as u32;
                let state = if ran_out_of_budget(most) {
                    ", ran out of budget"
                } else if is_near_budget(most) {
                    ", near budget"
                } else {
                    ""
                };

                format!(
                    "\n{most} of {MOST_OPERATIONS} operations ({percent}% of budget{state})\n{all} operations in all, longest call {}",
                    milliseconds(self.longest_seconds())
                )
            }

            _ => format!("\nlongest call {}", milliseconds(self.longest_seconds())),
        };
        let entity = match &self.kind {
            RowKind::Hook {
                worst_entity: Some(entity),
                ..
            } => format!("\nworst entity: {entity}"),
            _ => String::new(),
        };

        format!(
            "{}{operations}{entity}\n{:.1}% as long as the frame",
            self.label(),
            100.0 * self.seconds() / frame_seconds.max(f64::EPSILON)
        )
    }
}

pub fn rows_of(tally: &ScriptTally) -> Vec<ScriptRow> {
    let mut rows: Vec<ScriptRow> = tally
        .hooks
        .iter()
        .map(|entry| ScriptRow {
            kind: RowKind::Hook {
                file: entry.file.to_string(),
                hook: entry.hook,
                worst_entity: entry.worst_entity.clone(),
            },
            calls: entry.calls,
            nanoseconds: entry.nanoseconds,
            longest_nanoseconds: entry.longest_nanoseconds,
            operations: entry.operations,
            most_operations: entry.most_operations,
        })
        .collect();

    rows.sort_by(|one, other| {
        Reverse(one.nanoseconds)
            .cmp(&Reverse(other.nanoseconds))
            .then_with(|| one.label().cmp(&other.label()))
    });

    if let Some(others) = tally.others {
        rows.push(ScriptRow {
            kind: RowKind::Others {
                kinds: others.kinds,
            },
            calls: others.calls,
            nanoseconds: others.nanoseconds,
            longest_nanoseconds: others.longest_nanoseconds,
            operations: others.operations,
            most_operations: others.most_operations,
        });
    }

    rows
}

pub fn show(ui: &mut Ui, rows: &[ScriptRow], frame: &Frame) -> Option<(String, Hook)> {
    if rows.is_empty() {
        look::nothing(
            ui,
            Icon::Script,
            "No script ran in this frame",
            "Calls to script hooks are listed here when recorded",
        );
        return None;
    }

    let most = rows
        .iter()
        .map(ScriptRow::seconds)
        .fold(f64::EPSILON, f64::max);
    let mut opens = None;

    ScrollArea::vertical()
        .id_salt("scripts")
        .auto_shrink(false)
        .show_rows(ui, look::ROW, rows.len(), |ui, seen| {
            aloud::scrolls(ui, "Scripts of the frame");

            for one in &rows[seen] {
                if let Some(asked) = row(ui, one, most, frame.took.as_secs_f64()) {
                    opens = Some(asked);
                }
            }
        });

    opens
}

fn row(ui: &mut Ui, one: &ScriptRow, most: f64, frame: f64) -> Option<(String, Hook)> {
    let sense = match one.kind {
        RowKind::Hook { .. } => Sense::click(),
        RowKind::Others { .. } => Sense::hover(),
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), sense);
    let within = rect.shrink2(vec2(look::PAD, 0.0));
    let has_budget = within.width() >= BUDGET_BESIDE_A_NAME;
    let has_entity = within.width() >= ENTITY_BESIDE_A_NAME;

    let name = within.with_max_x(within.left() + (within.width() * PART_OF_A_NAME).round());
    let entity_rect = Rect::from_min_size(
        name.right_top() + vec2(look::GAP, 0.0),
        vec2(
            if has_entity {
                (within.width() * PART_OF_AN_ENTITY).round()
            } else {
                0.0
            },
            within.height(),
        ),
    );
    let number = within.with_min_x(within.right() - WIDTH_OF_A_NUMBER);
    let budget_rect = Rect::from_min_max(
        egui::pos2(
            if has_budget {
                number.left() - look::GAP - WIDTH_OF_A_BUDGET
            } else {
                number.left()
            },
            within.top(),
        ),
        egui::pos2(number.left() - look::GAP, within.bottom()),
    );

    let track = Rect::from_center_size(rect.center(), vec2(0.0, look::SMALL))
        .with_min_x(entity_rect.right() + if has_entity { look::GAP } else { 0.0 })
        .with_max_x(
            if has_budget {
                budget_rect.left()
            } else {
                number.left()
            } - look::GAP,
        );

    let is_others = matches!(one.kind, RowKind::Others { .. });
    let ran_out = one.most_operations.is_some_and(ran_out_of_budget);
    let is_near = one.most_operations.is_some_and(is_near_budget);

    let colour = if ran_out {
        look::WRONG
    } else if is_near {
        look::WARNING
    } else if is_others {
        look::DIM
    } else {
        look::TEXT
    };
    let seconds = one.seconds();
    let label = one.label();

    look::band(ui, &response, look::Marked::Not);
    look::name(ui, name, &label, colour);

    if has_entity
        && let RowKind::Hook {
            worst_entity: Some(entity),
            ..
        } = &one.kind
    {
        look::name(ui, entity_rect, entity.as_str(), look::DIM);
    }

    if !is_others {
        look::share(ui, track, (seconds / most) as f32);
    }

    if has_budget && let Some(budget) = one.budget_label() {
        let budget_colour = if ran_out || is_near {
            colour
        } else {
            look::DIM
        };

        look::figure(ui, budget_rect, &budget, budget_colour);
    }

    look::figure(ui, number, &milliseconds(seconds), colour);

    let told = one.detail(frame);

    aloud::line(ui, &response, &format!("{told}\n{}", milliseconds(seconds)));

    let clicked = response.clicked();

    response.on_hover_text(told);

    if clicked && let RowKind::Hook { file, hook, .. } = &one.kind {
        Some((file.clone(), *hook))
    } else {
        None
    }
}
