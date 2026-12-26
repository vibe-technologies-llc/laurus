use egui::{Color32, ComboBox, Label, RichText, ScrollArea, Sense, Ui, Vec2, vec2};
use laurus_script::{Kind, OwnTool};

use crate::{
    bench::{Ask, Bench},
    commands::NEW_TOOL,
    glyph::Icon,
    look,
    panels::inspector,
    testing::Spot,
    tooling::{CameOfIt, Went, of_what_is_amiss},
};

pub const RUNS: &str = "Run";
pub const PUTS_BACK: &str = "As at first";
pub const OPENS_ITS_SCRIPT: &str = "Open its script";
pub const CHOOSES_ONE: &str = "Tool";
pub const TAKES_NOTHING: &str = "It takes nothing";
pub const NOTHING_CHANGED: &str = "It ran and changed nothing";

fn opens(
    ui: &mut Ui,
    said: &str,
    spot: Option<&Spot>,
    (icon, tone): (Icon, Color32),
    asks: &mut Vec<Ask>,
) {
    let words = RichText::new(said).color(tone);

    let Some(Spot { path, line }) = spot else {
        ui.label(words);

        return;
    };

    let pressed = ui
        .add(egui::Button::new((icon.toned(tone), words)).wrap())
        .on_hover_text("Opens the script at this line");

    if pressed.clicked() {
        asks.push(Ask::GoToLine {
            path: path.clone(),
            line: *line,
        });
    }
}

fn warns_row(ui: &mut Ui, said: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(look::ICON, look::ICON), Sense::hover());

        Icon::Warning.paint(ui.painter(), rect.center(), look::WARNING);
        ui.add(Label::new(RichText::new(said).color(look::WARNING)).wrap());
    });
}

fn head(ui: &mut Ui, bench: &mut Bench, shown: Option<&OwnTool>) {
    look::head(ui, |ui| {
        if let Some(tool) = shown {
            let mut turns_to = None;

            ui.name_inputs(CHOOSES_ONE, |ui| {
                ComboBox::from_id_salt("tool")
                    .icon(look::chevron)
                    .truncate()
                    .selected_text(&tool.about.name)
                    .show_ui(ui, |ui| {
                        for other in bench.tooling.each() {
                            let name = &other.about.name;

                            if look::toggle(ui, *name == tool.about.name, name.as_str()).clicked() {
                                turns_to = Some(name.clone());
                            }
                        }
                    });
            });

            if let Some(name) = turns_to {
                bench.tooling.shows(&name);
            }

            if ui.button(OPENS_ITS_SCRIPT).clicked() {
                bench.asks.push(Ask::OpenScript(tool.file().to_owned()));
            }
        }

        NEW_TOOL.offered(ui, bench);
    });
    look::rule(ui);
}

fn how_many_are_chosen(bench: &Bench) -> String {
    match bench.chosen.len() {
        0 => "Nothing is selected".to_owned(),
        1 => "What is selected, 1 entity".to_owned(),
        many => format!("What is selected, {many} entities"),
    }
}

fn rows(ui: &mut Ui, bench: &mut Bench, tool: &OwnTool) {
    if !tool.about.asks_for_anything() {
        look::quiet(ui, TAKES_NOTHING);
    }

    let given = bench.tooling.given_to(tool);

    for row in &tool.about.takes {
        ui.push_id((&tool.about.name, &row.name), |ui| {
            if row.kind == Kind::Chosen {
                let chosen = how_many_are_chosen(bench);

                inspector::said_of_a_tool(ui, row, &chosen);
            } else if let Some(value) = given.get(&row.name)
                && let Some(anew) = inspector::row_of_a_tool(ui, row, value, bench)
                && row.is_fit(&anew)
            {
                bench.tooling.is_given(tool, &row.name, anew);
            }
        });
    }
}

fn came_of_it(ui: &mut Ui, bench: &mut Bench, tool: &OwnTool) {
    let Some(CameOfIt { went, warnings }) = bench.tooling.went(&tool.about.name).cloned() else {
        return;
    };

    match &went {
        Went::ChangedNothing => look::quiet(ui, NOTHING_CHANGED),

        Went::Changed { made } => {
            let made = match made {
                0 => String::new(),
                1 => ", 1 entity made".to_owned(),
                many => format!(", {many} entities made"),
            };

            look::quiet(ui, &format!("Done as one deed{made}"));
        }

        Went::Fell { said, spot } => opens(
            ui,
            said,
            spot.as_ref(),
            (Icon::Failure, look::WRONG),
            &mut bench.asks,
        ),
    }

    for warning in &warnings {
        warns_row(ui, warning);
    }
}

fn amiss(ui: &mut Ui, bench: &mut Bench) {
    let tools = bench.tooling.tools();

    for (at, found) in tools.all.iter().enumerate() {
        if let Some((said, spot)) = of_what_is_amiss(&tools, found) {
            ui.push_id(("amiss", at), |ui| {
                opens(
                    ui,
                    &said,
                    Some(&spot),
                    (Icon::Failure, look::WRONG),
                    &mut bench.asks,
                );
            });
        }
    }

    let remarks = bench.tooling.key_remarks().to_vec();

    for (at, remark) in remarks.iter().enumerate() {
        ui.push_id(("unkeyed", at), |ui| {
            opens(
                ui,
                &remark.said,
                Some(&remark.spot),
                (Icon::Warning, look::WARNING),
                &mut bench.asks,
            );
        });
    }
}

pub fn show(ui: &mut Ui, bench: &mut Bench) {
    if bench.project.is_none() || bench.document.is_none() {
        look::nothing(
            ui,
            Icon::Hammer,
            "No project is open",
            "Tools of one's own are scripts of a project",
        );

        return;
    }

    let tools = bench.tooling.tools();
    let shown = bench
        .tooling
        .shown()
        .map(|tool| tool.about.name.clone())
        .and_then(|name| tools.named(&name));

    head(ui, bench, shown);

    if tools.all.is_empty() {
        look::nothing(
            ui,
            Icon::Hammer,
            "No tools",
            "A tool is a script in the folder tools of the project",
        );

        return;
    }

    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        inspector::within(ui, look::GAP, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(look::SMALL);

            if let Some(tool) = shown {
                if !tool.about.says.is_empty() {
                    ui.label(egui::RichText::new(&tool.about.says).color(look::DIM));
                }

                rows(ui, bench, tool);
                ui.horizontal(|ui| {
                    if look::primary(ui, true, egui::Button::new(RUNS)).clicked() {
                        bench.runs_a_tool(&tool.about.name);
                    }

                    if tool.about.asks_for_anything() && ui.button(PUTS_BACK).clicked() {
                        bench.tooling.is_given_as_at_first(tool);
                    }
                });
                came_of_it(ui, bench, tool);
            }

            amiss(ui, bench);
        });
    });
}

#[cfg(test)]
mod tests;
