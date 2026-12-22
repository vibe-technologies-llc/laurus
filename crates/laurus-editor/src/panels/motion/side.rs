use egui::{
    ComboBox, DragValue, FontId, Frame, Id as Salt, Margin, Response, RichText, ScrollArea, Sense,
    Slider, SliderClamping, Stroke, TextBuffer, TextFormat, Ui, text::LayoutJob, vec2,
};
use laurus_runtime::{ACROSS, ALONG, FLAG, Given, NUMBER, Repertoire, State, Way};
use laurus_scene::Id;

use super::{CONDITION, Motion, is_a_trigger};
use crate::{
    bench::Bench,
    glyph::Icon,
    graphing::{
        DELETES_A_WAY, Opened, REMOVES_A_SAMPLE, begins_with, changes_a_sample, changes_a_state,
        changes_a_way, deletes, deletes_a_state, fault_in, renames_a_state, sets_a_condition,
        weighs_otherwise,
    },
    look,
    moving::{CLIP, GAIT, STATE},
};

const LABEL_SHARE: f32 = 0.4;
const WIDEST_LABEL: f32 = 112.0;
const NUMBER_WIDE: f32 = 52.0;
const PLAYS: &str = "plays";
pub const FIRES: &str = "Fire";

pub fn show(ui: &mut Ui, motion: &mut Motion, bench: &mut Bench, model: &Id) {
    ScrollArea::vertical()
        .id_salt("motion beside")
        .auto_shrink(false)
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(look::PAD as i8, look::SMALL as i8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = look::SMALL;

                    let wide = (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL);

                    chosen(ui, motion, bench, wide);
                    look::rule(ui);
                    values(ui, motion, bench, model, wide);
                });
        });
}

fn title(ui: &mut Ui, said: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(look::title(said)).truncate());
    });
}

fn titled(ui: &mut Ui, (icon, said): (Icon, &str), deletes: &str) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::GAP;
        ui.add(
            egui::Button::new(icon.toned(look::QUIET))
                .frame(false)
                .sense(Sense::hover()),
        );
        ui.add(egui::Label::new(look::title(said)).truncate());

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            look::icon_button(ui, Icon::Delete, deletes)
                .on_hover_text(deletes)
                .clicked()
        })
        .inner
    })
    .inner
}

pub fn row<Shown>(
    ui: &mut Ui,
    label: &str,
    wide: f32,
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> Shown {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::GAP;

        let (rect, response) = ui.allocate_exact_size(vec2(wide, look::CONTROL), Sense::hover());

        if look::name(ui, rect, label, look::QUIET) {
            response.on_hover_text(label);
        }

        shows(ui)
    })
    .inner
}

fn fault(ui: &mut Ui, said: &str) {
    ui.label(RichText::new(said).small().color(look::WRONG));
}

fn typed_in(
    ui: &mut Ui,
    salt: Salt,
    held: &str,
    is_wrong: impl Fn(&str) -> bool,
    edit: impl FnOnce(&mut Ui, &mut String) -> Response,
) -> (String, Option<String>) {
    let mut typed = ui
        .data(|data| data.get_temp::<String>(salt))
        .unwrap_or_else(|| held.to_owned());

    let response = edit(ui, &mut typed);
    let (is_given_up, is_given) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Escape),
            input.key_pressed(egui::Key::Enter),
        )
    });

    if response.lost_focus() && is_given && is_wrong(&typed) {
        response.request_focus();
        ui.data_mut(|data| data.insert_temp(salt, typed.clone()));

        return (typed, None);
    }

    if !response.has_focus() {
        ui.data_mut(|data| data.remove_temp::<String>(salt));

        let given = (response.lost_focus() && !is_given_up && typed != held && !is_wrong(&typed))
            .then(|| typed.clone());

        return (typed, given);
    }

    ui.data_mut(|data| data.insert_temp(salt, typed.clone()));

    (typed, None)
}

fn chosen(ui: &mut Ui, motion: &mut Motion, bench: &mut Bench, wide: f32) {
    let Some(id) = bench.foremost.clone() else {
        return nothing_chosen(ui, motion);
    };

    if let Some(state) = motion.chart.state(&id).cloned() {
        state_rows(ui, motion, bench, &id, &state, wide);
    } else if let Some(way) = motion.chart.way(&id).cloned() {
        way_rows(ui, motion, bench, &id, &way, wide);
    } else if let Some(gait) = motion.chart.gait(&id).cloned() {
        let removes = titled(ui, (Icon::Motion, "Sample"), "Remove sample");

        let clips = bench.moves.names(GAIT, CLIP);
        let hand = bench.hand();
        let mut changed = gait.clone();

        row(ui, "Clip", wide, |ui| {
            choose(ui, "sample clip", &mut changed.clip, &clips)
        });

        for (axis, figure) in [("X", &mut changed.x), ("Y", &mut changed.y)] {
            row(ui, axis, wide, |ui| {
                look::number(
                    ui,
                    ui.available_width(),
                    DragValue::new(figure).speed(0.01).max_decimals(3),
                )
            });
        }

        if let Some(document) = &mut bench.document {
            if changed != gait {
                changes_a_sample(document, &motion.chart, &id, hand, |gait| *gait = changed);
            }

            if removes {
                deletes(document, REMOVES_A_SAMPLE, &id);
            }
        }
    } else if let Some(repertoire) = motion.chart.repertoire(&id).cloned() {
        weights(ui, bench, &id, &repertoire, wide);
    } else {
        nothing_chosen(ui, motion);
    }
}

fn weights(ui: &mut Ui, bench: &mut Bench, id: &Id, repertoire: &Repertoire, wide: f32) {
    title(ui, "Counts");

    let hand = bench.hand();
    let mut weighed = repertoire.clone();

    for (label, weight) in [
        ("Way ahead", &mut weighed.way),
        ("Facing", &mut weighed.faces),
        ("Hips", &mut weighed.hips),
        ("Stance", &mut weighed.stance),
        ("Steps", &mut weighed.steps),
    ] {
        row(ui, label, wide, |ui| {
            let given = look::number(
                ui,
                ui.available_width(),
                DragValue::new(weight)
                    .speed(0.01)
                    .range(0.0..=100.0)
                    .max_decimals(2)
                    .suffix("×"),
            );

            look::named_as(ui, &given, egui::Role::SpinButton, label);
        });
    }

    if weighed != *repertoire
        && let Some(document) = &mut bench.document
    {
        weighs_otherwise(document, id, hand, &weighed);
    }
}

fn nothing_chosen(ui: &mut Ui, motion: &Motion) {
    let said = match motion.opened.last() {
        Some(Opened::Space(_)) => "Choose a sample",
        Some(Opened::Repertoire(_)) => "Choose the repertoire",
        _ => "Choose a state or a way",
    };

    ui.add(egui::Label::new(RichText::new(said).color(look::DIM)).truncate());
}

fn state_rows(
    ui: &mut Ui,
    motion: &mut Motion,
    bench: &mut Bench,
    id: &Id,
    state: &State,
    wide: f32,
) {
    let delete = titled(ui, (Icon::States, "State"), "Delete state");

    let hand = bench.hand();
    let chart = &motion.chart;

    let (typed, named) = typed_in(
        ui,
        Salt::unique("state name").with(id),
        &state.name,
        |typed| chart.may_name(id, typed).is_err(),
        |ui, typed| {
            let colour = chart.may_name(id, typed).is_err().then_some(look::WRONG);

            row(ui, "Name", wide, |ui| {
                ui.add(
                    look::field(typed)
                        .text_color_opt(colour)
                        .desired_width(f32::INFINITY),
                )
            })
        },
    );

    if let Err(misnamed) = chart.may_name(id, &typed) {
        fault(ui, &misnamed.to_string());
    }

    let mut plays: Vec<&str> = bench.moves.names(STATE, PLAYS);
    let graphs = chart.graphs();
    let spaces = chart.spaces();
    let repertoires = chart.repertoires();

    plays.extend(graphs.iter().filter(|graph| **graph != state.of));
    plays.extend(spaces.iter());
    plays.extend(repertoires.iter());

    let mut changed = state.clone();

    row(ui, "Plays", wide, |ui| {
        choose(ui, "state plays", &mut changed.plays, &plays)
    });
    row(ui, "Pace", wide, |ui| {
        look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut changed.pace)
                .speed(0.01)
                .range(-100.0..=100.0)
                .suffix("×"),
        )
    });
    row(ui, "Loops", wide, |ui| {
        look::switch(ui, &mut changed.loops, "Loops")
    });

    let mut begins = chart.entry(&state.of) == Some(id);

    let is_begun = row(ui, "Begins here", wide, |ui| {
        look::switch(ui, &mut begins, "Begins here").changed() && begins
    });

    let opens = chart.opens(&state.plays);
    let open = opens.is_some()
        && ui
            .button("Open")
            .on_hover_text("Go into what this state plays")
            .clicked();

    let Some(document) = &mut bench.document else {
        return;
    };

    if let Some(name) = named {
        renames_a_state(document, chart, id, &name, hand).ok();
    }

    if changed != *state {
        changes_a_state(document, chart, id, hand, |state| *state = changed);
    }

    if is_begun {
        begins_with(document, chart, id);
    }

    if delete {
        deletes_a_state(document, chart, id);
    }

    if open && let Some(opens) = opens {
        motion.opened.push(opens);
    }
}

fn condition_laid_out(ui: &Ui, text: &dyn TextBuffer, wrap: f32) -> std::sync::Arc<egui::Galley> {
    let text = text.as_str();
    let font = FontId::proportional(look::BODY);
    let plain = TextFormat::simple(font.clone(), look::TEXT);
    let wrong = TextFormat {
        color: look::WRONG,
        underline: Stroke::new(1.0, look::WRONG),
        ..TextFormat::simple(font, look::WRONG)
    };
    let mut job = LayoutJob::default();

    match fault_in(text).map(|fault| fault.at) {
        Some(at) if text.is_char_boundary(at.start) && text.is_char_boundary(at.end) => {
            job.append(&text[..at.start], 0.0, plain.clone());
            job.append(&text[at.clone()], 0.0, wrong);
            job.append(&text[at.end..], 0.0, plain);
        }

        _ => job.append(text, 0.0, plain),
    }

    job.wrap.max_width = wrap;
    ui.painter().layout_job(job)
}

fn way_rows(ui: &mut Ui, motion: &mut Motion, bench: &mut Bench, id: &Id, way: &Way, wide: f32) {
    let delete = titled(ui, (Icon::Hierarchy, "Way"), "Delete way");

    let hand = bench.hand();
    let chart = &motion.chart;
    let from = if way.from.is_empty() {
        "any state"
    } else {
        way.from.as_str()
    };

    for (label, said) in [("From", from), ("To", way.to.as_str())] {
        row(ui, label, wide, |ui| {
            ui.add(egui::Label::new(RichText::new(said).color(look::TEXT)).truncate());
        });
    }

    let (typed, given) = typed_in(
        ui,
        Salt::unique("condition").with(id),
        &way.when,
        |typed| fault_in(typed).is_some(),
        |ui, typed| {
            row(ui, CONDITION, wide, |ui| {
                let response = ui.add(
                    look::field(typed)
                        .hint_text("Always")
                        .layouter(&mut condition_laid_out)
                        .desired_width(f32::INFINITY),
                );

                look::named_as(ui, &response, egui::Role::TextInput, CONDITION);
                response
            })
        },
    );

    if let Some(found) = fault_in(&typed) {
        fault(ui, &found.why.to_string());
    }

    let mut changed = way.clone();

    row(ui, "Rank", wide, |ui| {
        look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut changed.rank).speed(0.05),
        )
    });
    row(ui, "Eases over", wide, |ui| {
        look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut changed.over)
                .speed(0.01)
                .range(0.0..=60.0)
                .max_decimals(3)
                .suffix(" s"),
        )
    });
    row(ui, "Fades", wide, |ui| {
        look::switch(ui, &mut changed.fades, "Fades")
    });
    row(ui, "In step", wide, |ui| {
        look::switch(ui, &mut changed.in_step, "In step")
    });
    row(ui, "At its end", wide, |ui| {
        look::switch(ui, &mut changed.ended, "At its end")
    });

    let Some(document) = &mut bench.document else {
        return;
    };

    if let Some(given) = given {
        sets_a_condition(document, chart, id, &given, hand).ok();
    }

    if changed != *way {
        changes_a_way(document, chart, id, hand, |way| *way = changed);
    }

    if delete {
        deletes(document, DELETES_A_WAY, id);
    }
}

fn choose(ui: &mut Ui, salt: &str, held: &mut String, choices: &[&str]) -> Response {
    ui.spacing_mut().button_padding.x = look::SMALL;

    let mut response = ComboBox::from_id_salt(salt)
        .icon(look::chevron)
        .width(ui.available_width())
        .truncate()
        .selected_text(held.as_str())
        .show_ui(ui, |ui| {
            look::long_menu(ui, |ui| {
                let mut picked = None;

                for choice in choices {
                    if ui.selectable_label(held == choice, *choice).clicked() {
                        picked = Some((*choice).to_owned());
                    }
                }

                picked
            })
        });

    if let Some(Some(picked)) = response.inner.take() {
        *held = picked;
        response.response.mark_changed();
    }

    response.response
}

fn values(ui: &mut Ui, motion: &mut Motion, bench: &mut Bench, model: &Id, wide: f32) {
    title(ui, "Values");

    let values: Vec<(String, String)> = motion
        .chart
        .values
        .iter()
        .map(|(_, value)| (value.name.clone(), value.is.clone()))
        .collect();
    let axes: Vec<String> = [ALONG, ACROSS]
        .into_iter()
        .filter(|axis| {
            !motion.chart.repertoires.is_empty()
                || motion.chart.spaces().iter().any(|space| {
                    motion
                        .axes_of(space)
                        .iter()
                        .flatten()
                        .any(|name| name == axis)
                })
        })
        .filter(|axis| values.iter().all(|(name, _)| name != axis))
        .map(str::to_owned)
        .collect();

    if values.is_empty() && axes.is_empty() {
        ui.add(egui::Label::new(RichText::new("No values yet").color(look::DIM)).truncate());

        return;
    }

    let plays = motion.plays;
    let mut given = Vec::new();

    ui.add_enabled_ui(!plays, |ui| {
        for (name, is) in values
            .iter()
            .map(|(name, is)| (name.as_str(), is.as_str()))
            .chain(axes.iter().map(|axis| (axis.as_str(), NUMBER)))
        {
            ui.push_id(name, |ui| {
                row(ui, name, wide, |ui| {
                    let held = motion.number_of(name).unwrap_or_default();

                    match is {
                        FLAG => {
                            let mut set = held != 0.0;

                            if look::switch(ui, &mut set, name).changed() {
                                given.push((name.to_owned(), Given::Flag(set)));
                            }
                        }

                        is if is_a_trigger(is) => {
                            let fired = ui.button(FIRES);

                            look::named(ui, &fired, &format!("{FIRES} {name}"));

                            if fired.clicked() {
                                given.push((name.to_owned(), Given::Fired));
                            }

                            if held != 0.0 {
                                ui.label(RichText::new("set").color(look::SUCCESS));
                            }
                        }

                        _ => {
                            let [least, most] = motion.reach_of(name);
                            let mut number = held;

                            ui.spacing_mut().slider_width =
                                (ui.available_width() - NUMBER_WIDE - look::GAP).max(look::CONTROL);

                            let slid = look::slider(
                                ui,
                                Slider::new(&mut number, least..=most)
                                    .show_value(false)
                                    .clamping(SliderClamping::Never),
                            );

                            look::named_as(ui, &slid, egui::Role::Slider, name);

                            let typed = look::number(
                                ui,
                                NUMBER_WIDE,
                                DragValue::new(&mut number).speed(0.01).max_decimals(2),
                            );

                            if slid.changed() || typed.changed() {
                                given.push((name.to_owned(), Given::Number(number)));
                            }
                        }
                    }
                });
            });
        }
    });

    for (name, given) in given {
        motion.gives(bench, &name, given);
    }

    if bench.moves.whose() != Some(model) {
        motion.tried = None;
    }
}
