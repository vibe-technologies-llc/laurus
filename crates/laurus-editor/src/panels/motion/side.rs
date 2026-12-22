use egui::{DragValue, Id as Salt, RichText, Ui};
use laurus_runtime::{ACROSS, ALONG, FLAG, Given, NUMBER, Repertoire, State, Way};
use laurus_scene::Id;

use super::{Motion, is_a_trigger};
use crate::{
    bench::Bench,
    glyph::Icon,
    graphing::{
        DELETES_A_WAY, Opened, REMOVES_A_SAMPLE, begins_with, changes_a_sample, changes_a_state,
        changes_a_way, deletes, deletes_a_state, renames_a_state, sets_a_condition,
        weighs_otherwise,
    },
    look,
    moving::{CLIP, GAIT, STATE},
    panels::canvas::side::{
        aside, choose, condition_row, fires, name_row, row, scrolled, slid_or_typed, title, titled,
        told,
    },
};

const PLAYS: &str = "plays";

pub fn show(ui: &mut Ui, motion: &mut Motion, bench: &mut Bench, model: &Id) {
    scrolled(ui, "motion beside", |ui, wide| {
        chosen(ui, motion, bench, wide);
        look::rule(ui);
        values(ui, motion, bench, model, wide);
    });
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
            choose(ui, "sample clip", &mut changed.clip, &clips, "")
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

    aside(ui, said);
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

    let named = name_row(
        ui,
        Salt::unique("state name").with(id),
        wide,
        &state.name,
        |typed| chart.may_name(id, typed).err().map(|why| why.to_string()),
    );

    let mut plays: Vec<&str> = bench.moves.names(STATE, PLAYS);
    let graphs = chart.graphs();
    let spaces = chart.spaces();
    let repertoires = chart.repertoires();

    plays.extend(graphs.iter().filter(|graph| **graph != state.of));
    plays.extend(spaces.iter());
    plays.extend(repertoires.iter());

    let mut changed = state.clone();

    row(ui, "Plays", wide, |ui| {
        choose(ui, "state plays", &mut changed.plays, &plays, "")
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
        told(ui, label, wide, said);
    }

    let given = condition_row(ui, Salt::unique("condition").with(id), wide, &way.when);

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
        aside(ui, "No values yet");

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
                            if fires(ui, name) {
                                given.push((name.to_owned(), Given::Fired));
                            }

                            if held != 0.0 {
                                ui.label(RichText::new("set").color(look::SUCCESS));
                            }
                        }

                        _ => {
                            let mut number = held;

                            if slid_or_typed(ui, name, &mut number, motion.reach_of(name)) {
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
