use std::collections::BTreeMap;

use egui::{Color32, DragValue, Id as Salt, Label, RichText, Ui};
use laurus_runtime::{By, Clause, Intent, Mind, Sense, Senses, Taken, Turn};
use laurus_scene::{Id, Kind};

use super::{Now, Thinking, seconds_said};
use crate::{
    bench::Bench,
    document::Document,
    glyph::Icon,
    graphing::deletes,
    look,
    minding::{
        CHANGES_A_STATE, DELETES_A_TURN, begins_with, changes_a_mind, changes_a_state,
        changes_a_turn, deletes_a_state, renames_a_state, sets_a_condition,
    },
    panels::canvas::side::{
        aside, choose, condition_row, fires, name_row, name_row_called, row, scrolled,
        slid_or_typed, title, titled, told,
    },
};

const INTENT: &str = "intent";
const DOES: &str = "does";
const GOES_ROUND: &str = "goes_round";
const ROUNDS: &str = "rounds";
pub const WATCHES_ALL: &str = "Watches all";
pub const ROUND_OF: &str = "Round of";
const SECONDS_AT_FIRST: f32 = 1.0;
const ROOM_FOR_A_SLIDER_BEYOND: f32 = 1.5;
pub const LASTS: &str = "Lasts a time";

enum Heeded {
    Told,
    Number([f32; 2]),
}

pub fn show(ui: &mut Ui, thinking: &mut Thinking, bench: &mut Bench) {
    scrolled(ui, "mind beside", |ui, wide| {
        chosen(ui, thinking, bench, wide);
        look::rule(ui);

        if thinking.plays {
            is_now(ui, thinking, wide);
        } else {
            is_tried(ui, thinking, wide);
        }
    });
}

fn words_of(document: &Document, field: &str) -> &'static [&'static str] {
    let fields = document
        .registry()
        .part(INTENT)
        .into_iter()
        .flat_map(|part| part.fields);

    fields
        .filter(|held| held.name == field)
        .find_map(|field| match field.kind {
            Kind::OneOf(words) => Some(words),
            _ => None,
        })
        .unwrap_or_default()
}

fn chosen(ui: &mut Ui, thinking: &Thinking, bench: &mut Bench, wide: f32) {
    let foremost = bench.foremost.clone();
    let of = foremost.as_ref();

    if let Some((id, intent)) = of.and_then(|id| Some((id, thinking.chart.intent(id)?))) {
        state_rows(ui, thinking, bench, (id, intent), wide);
    } else if let Some((id, turn)) = of.and_then(|id| Some((id, thinking.chart.turn(id)?))) {
        turn_rows(ui, bench, (id, turn), wide);
    } else {
        mind_rows(ui, bench, wide);
    }
}

fn mind_rows(ui: &mut Ui, bench: &mut Bench, wide: f32) {
    let hand = bench.hand();
    let chosen = bench.foremost.clone();

    let Some((document, id)) = bench.document.as_mut().zip(chosen) else {
        return;
    };

    let held = document
        .scene()
        .entities
        .get(&id)
        .and_then(|written| written.part::<Mind>());

    if let Some(mind) = held {
        let given = name_row_called(
            ui,
            (Salt::unique("mind watches all").with(&id), WATCHES_ALL),
            wide,
            &mind.watches_all,
            |_| None,
        );

        if let Some(watches_all) = given.filter(|given| *given != mind.watches_all) {
            changes_a_mind(document, &id, hand, |mind| mind.watches_all = watches_all);
        }
    }

    aside(ui, "Choose a state or a turn");
}

fn state_rows(
    ui: &mut Ui,
    thinking: &Thinking,
    bench: &mut Bench,
    (id, intent): (&Id, &Intent),
    wide: f32,
) {
    let delete = titled(ui, (Icon::States, "State"), "Delete state");

    let hand = bench.hand();
    let chart = &thinking.chart;

    let Some(document) = &mut bench.document else {
        return;
    };

    let named = name_row(
        ui,
        Salt::unique("mind state name").with(id),
        wide,
        &intent.name,
        |typed| chart.may_name(id, typed).err().map(|why| why.to_string()),
    );

    let mut changed = intent.clone();
    let others: Vec<&str> = [""]
        .into_iter()
        .chain(
            chart
                .intents
                .iter()
                .map(|(_, other)| other.name.as_str())
                .filter(|name| *name != intent.name),
        )
        .collect();

    row(ui, "Does", wide, |ui| {
        choose(
            ui,
            "state does",
            &mut changed.does,
            words_of(document, DOES),
            "",
        )
    });

    if changed.does == ROUNDS {
        rounds_rows(ui, document, (id, &mut changed), wide);
    }

    row(ui, "Lasts", wide, |ui| {
        let mut is_timed = changed.lasts.is_some();

        if look::switch(ui, &mut is_timed, LASTS).changed() {
            changed.lasts = is_timed.then_some(SECONDS_AT_FIRST);
        }

        if let Some(lasts) = &mut changed.lasts {
            look::number(
                ui,
                ui.available_width(),
                DragValue::new(lasts)
                    .speed(0.05)
                    .range(0.0..=1e6)
                    .max_decimals(2)
                    .suffix(" s"),
            );
        } else {
            aside(ui, "Until done");
        }
    });
    row(ui, "Then", wide, |ui| {
        choose(ui, "state then", &mut changed.then, &others, "Nothing")
    });

    let mut begins = chart.entry() == Some(id);

    let is_begun = row(ui, "Begins here", wide, |ui| {
        look::switch(ui, &mut begins, "Begins here").changed() && begins
    });

    if let Some(name) = named {
        renames_a_state(document, chart, id, &name, hand).ok();
    }

    if changed != *intent {
        changes_a_state(document, id, hand, CHANGES_A_STATE, |intent| {
            *intent = changed;
        });
    }

    if is_begun {
        begins_with(document, chart, id);
    }

    if delete {
        deletes_a_state(document, chart, id);
    }
}

fn rounds_rows(ui: &mut Ui, document: &Document, (id, changed): (&Id, &mut Intent), wide: f32) {
    let given = name_row_called(
        ui,
        (Salt::unique("mind rounds of").with(id), ROUND_OF),
        wide,
        &changed.at,
        |_| None,
    );

    if let Some(at) = given {
        changed.at = at;
    }

    row(ui, "Goes round", wide, |ui| {
        choose(
            ui,
            "state goes round",
            &mut changed.goes_round,
            words_of(document, GOES_ROUND),
            "",
        )
    });
    row(ui, "Waits", wide, |ui| {
        look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut changed.waits)
                .speed(0.05)
                .range(0.0..=1e6)
                .max_decimals(2)
                .suffix(" s"),
        )
    });
}

fn turn_rows(ui: &mut Ui, bench: &mut Bench, (id, turn): (&Id, &Turn), wide: f32) {
    let delete = titled(ui, (Icon::Hierarchy, "Turn"), "Delete turn");

    let hand = bench.hand();
    let from = if turn.from.is_empty() {
        "any state"
    } else {
        turn.from.as_str()
    };

    told(ui, "From", wide, from);
    told(ui, "To", wide, &turn.to);

    let given = condition_row(
        ui,
        Salt::unique("mind condition").with(id),
        wide,
        &turn.when,
    );
    let mut rank = turn.rank;

    row(ui, "Rank", wide, |ui| {
        look::number(
            ui,
            ui.available_width(),
            DragValue::new(&mut rank).speed(0.05),
        )
    })
    .on_hover_text("The turn of the lowest rank is asked first");

    let Some(document) = &mut bench.document else {
        return;
    };

    if let Some(given) = given {
        sets_a_condition(document, id, &given, hand).ok();
    }

    if rank != turn.rank {
        changes_a_turn(document, id, hand, |turn| turn.rank = rank);
    }

    if delete {
        deletes(document, DELETES_A_TURN, id);
    }
}

fn since(last: Option<[f64; 3]>, seconds: f64) -> String {
    if last.is_some() {
        format!("{} ago", seconds_said(seconds))
    } else {
        "never".to_owned()
    }
}

fn came_by(took: Option<&Taken>) -> String {
    let Some(took) = took else {
        return "beginning in it".to_owned();
    };

    match &took.by {
        By::ItsTurn(turn) if turn.when.is_empty() => format!("a turn from {}", took.from),
        By::ItsTurn(turn) => format!("{}, from {}", turn.when, took.from),
        By::BeingDone => format!("{} being done", took.from),
        By::AnotherHand => format!("another hand, from {}", took.from),
    }
}

fn lit(ui: &mut Ui, label: &str, wide: f32, (said, colour): (&str, Color32)) {
    row(ui, label, wide, |ui| {
        ui.add(Label::new(RichText::new(said).color(colour)).truncate());
    });
}

fn where_it_is(ui: &mut Ui, now: &Now<'_>, wide: f32) {
    let state = now.mind.state.as_str();

    lit(ui, "State", wide, (state, look::SUCCESS));
    told(ui, "For", wide, &seconds_said(now.mind.seconds));
    told(ui, "Came by", wide, &came_by(now.took));

    if !now.mind.point.is_empty() {
        told(ui, "At point", wide, &now.mind.point);
    }
}

fn is_now(ui: &mut Ui, thinking: &Thinking, wide: f32) {
    title(ui, "Now");

    let Some(now) = thinking.now() else {
        aside(ui, "It is not in the game that plays");

        return;
    };
    let (mind, senses) = (now.mind, now.senses);

    let senses_or_since = |is_sensed: bool, last, seconds| {
        if is_sensed {
            ("now".to_owned(), look::SUCCESS)
        } else {
            (since(last, seconds), look::TEXT)
        }
    };

    where_it_is(ui, &now, wide);

    for (label, (said, colour)) in [
        (
            "Saw",
            senses_or_since(senses.sees, mind.seen_at, mind.unseen),
        ),
        (
            "Heard",
            senses_or_since(senses.hears, mind.heard_at, mind.unheard),
        ),
    ] {
        lit(ui, label, wide, (&said, colour));
    }

    told(
        ui,
        "Distance",
        wide,
        &senses
            .distance
            .map_or_else(|| "of no one".to_owned(), |far| format!("{far:.1} m")),
    );
}

fn heeded(thinking: &Thinking) -> BTreeMap<String, Heeded> {
    let mut heeded = BTreeMap::new();

    for clause in thinking.chart.heeds() {
        match clause {
            Clause::Is { name, .. } => {
                heeded.entry(name).or_insert(Heeded::Told);
            }

            Clause::Compares { name, with, .. } => {
                let reached = with * ROOM_FOR_A_SLIDER_BEYOND;
                let [least, most] = match heeded.get(&name) {
                    Some(Heeded::Number(reach)) => *reach,
                    _ => [0.0, 1.0],
                };

                heeded.insert(
                    name,
                    Heeded::Number([least.min(reached), most.max(reached)]),
                );
            }
        }
    }

    heeded
}

fn is_tried(ui: &mut Ui, thinking: &mut Thinking, wide: f32) {
    title(ui, "Senses");

    if let Some(now) = thinking.now() {
        where_it_is(ui, &now, wide);
    }

    let mut senses = thinking
        .tried
        .as_ref()
        .map_or_else(Senses::default, |tried| Senses {
            done: false,
            reaches: false,
            ..tried.senses
        });

    let was = senses;

    for (label, is_sensed) in [("Sees", &mut senses.sees), ("Hears", &mut senses.hears)] {
        row(ui, label, wide, |ui| look::switch(ui, is_sensed, label));
    }

    let mut is_done = false;
    let mut told_word = None;
    let mut is_reached = false;
    let mut given = None;

    row(ui, "Is done", wide, |ui| is_done = fires(ui, "done"));

    for (name, heeds) in heeded(thinking) {
        let sense = Sense::named(&name);

        ui.push_id(&name, |ui| match (sense, heeds) {
            (Some(Sense::Distance), Heeded::Number(reach)) => {
                let mut far = senses.distance.unwrap_or_default() as f32;

                row(ui, "Distance", wide, |ui| {
                    if slid_or_typed(ui, "distance", &mut far, reach) {
                        senses.distance = Some(far.into());
                    }
                });
            }

            (Some(Sense::Arrived), _) => {
                row(ui, "Arrived", wide, |ui| {
                    look::switch(ui, &mut senses.arrived, "Arrived")
                });
            }

            (Some(Sense::FallsShort), _) => {
                row(ui, "Falls short", wide, |ui| {
                    look::switch(ui, &mut senses.falls_short, "Falls short")
                });
            }

            (Some(Sense::Reaches), _) => {
                row(ui, "Reaches a point", wide, |ui| {
                    is_reached = fires(ui, "reaches");
                });
            }

            (Some(_), _) => {}

            (None, Heeded::Told) => {
                row(ui, &name, wide, |ui| {
                    if fires(ui, &name) {
                        told_word = Some(name.clone());
                    }
                });
            }

            (None, Heeded::Number(reach)) => {
                let held = thinking
                    .tried
                    .as_ref()
                    .and_then(|tried| tried.given.get(&name));
                let mut number = held.copied().unwrap_or_default();

                row(ui, &name, wide, |ui| {
                    if slid_or_typed(ui, &name, &mut number, reach) {
                        given = Some((name.clone(), number));
                    }
                });
            }
        });
    }

    if senses == was && !is_done && !is_reached && told_word.is_none() && given.is_none() {
        return;
    }

    let tried = thinking.begins_to_try();

    tried.senses = senses;
    tried.senses.reaches = is_reached;
    tried.is_done = is_done;
    tried.given.extend(given);

    if let Some(word) = told_word {
        tried.mind.heard = word;
    }
}
