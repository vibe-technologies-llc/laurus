use egui::{Button, Color32, Id as Salt, Label, RichText, Ui, UiBuilder};
use laurus_runtime::AsksOfAStory;
use laurus_scene::{
    Id, Value,
    story::{Answer, Does, Node},
};

use super::{said_of_a_line, said_of_a_value, worded, words_of};
use crate::{
    aloud,
    bench::{Ask, Bench},
    glyph::Icon,
    look,
    panels::{
        canvas::side::{aside, scrolled, title},
        inspector::material::name_of,
    },
    storying::{Happened, Told, Tried},
};

pub const TRIES: &str = "Try it by hand";
pub const TRIES_FROM_HERE: &str = "Try it from here";
pub const STOPS_TRYING: &str = "Stop trying it";
pub const TRIES_AGAIN: &str = "Begin again where it began";
pub const PLAYS_IT_FROM_HERE: &str = "Play it in the game from here";
pub const GOES_ON: &str = "Go on";
pub const SKIPS: &str = "Skip to what can be answered";
pub const IS_OVER: &str = "The cutscene is over";
const NOBODY_PLAYS_IT: &str = "Give an entity of the scene a story part that plays this file";
const MOST_SHOWN: usize = 24;

fn value_typed(typed: &str) -> Value {
    match typed.trim() {
        "true" => Value::Flag(true),
        "false" => Value::Flag(false),

        text => text
            .parse()
            .ok()
            .filter(|number: &f64| number.is_finite())
            .map_or_else(|| Value::Text(text.to_owned()), Value::Number),
    }
}

fn value_as_typed(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        other => said_of_a_value(other),
    }
}

pub fn said_of_what_happened(happened: &Happened) -> String {
    match happened {
        Happened::CameTo(node) => format!("came to {node}"),
        Happened::WentInto(file) => format!("went into {}", name_of(file)),
        Happened::Set { name, to } => format!("set {name} to {}", said_of_a_value(to)),
        Happened::Told(word) => format!("told {word} to the scripts"),
        Happened::Staged(cutscene) => format!("played {cutscene}"),
        Happened::Took(way) => format!("took {way} by chance"),
        Happened::WentRound => "goes round with nothing to wait for".to_owned(),
        Happened::Ended => "ended".to_owned(),
    }
}

fn wrapped(ui: &mut Ui, said: &str, colour: Color32) {
    ui.add(Label::new(RichText::new(said).color(colour)).wrap());
}

pub fn begins_from(ui: &mut Ui, bench: &mut Bench, node: &Id) {
    if bench.plays {
        return;
    }

    let is_there = bench.who_plays_it_in_the_scene().is_some();

    let in_the_game = ui
        .add_enabled_ui(is_there, |ui| {
            look::icon_button(ui, Icon::Scene, PLAYS_IT_FROM_HERE)
                .on_hover_text(PLAYS_IT_FROM_HERE)
                .on_disabled_hover_text(NOBODY_PLAYS_IT)
                .clicked()
        })
        .inner;

    if in_the_game {
        bench.asks.push(Ask::PlayTheStoryFrom(node.clone()));
    }

    if look::icon_button(ui, Icon::Play, TRIES_FROM_HERE)
        .on_hover_text(TRIES_FROM_HERE)
        .clicked()
    {
        bench.tries_the_story(Some(node));
    }
}

pub fn show(ui: &mut Ui, bench: &mut Bench, told: &Told, mut tried: Tried) -> Option<Tried> {
    let mut stops = false;
    let mut again = false;

    scrolled(ui, "trying a story", |ui, wide| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                stops = look::icon_button(ui, Icon::Close, STOPS_TRYING)
                    .on_hover_text(STOPS_TRYING)
                    .clicked();
                again = look::icon_button(ui, Icon::Refresh, TRIES_AGAIN)
                    .on_hover_text(TRIES_AGAIN)
                    .clicked();

                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(Label::new(look::title("Tried by hand")).truncate());
                });
            });
        });

        let node = tried
            .stand
            .node
            .as_ref()
            .filter(|_| !tried.has_ended && tried.stand.file == told.file)
            .and_then(|id| told.story.nodes.get(id));

        match node {
            Some(node) => where_it_stands(ui, bench, told, (node, &mut tried)),

            None if tried.has_ended => {
                let last = tried.went.back().map(said_of_what_happened);

                wrapped(
                    ui,
                    &format!("The story {}", last.unwrap_or_default()),
                    look::QUIET,
                );
            }

            None => {}
        }

        of_its_variables(ui, bench, told, (&mut tried, wide));
        what_happened(ui, &tried);
    });

    if again {
        bench.storying.tried = Some(tried);
        bench.tries_the_story_again();

        return bench.storying.tried.take();
    }

    (!stops).then_some(tried)
}

fn where_keys_stay<Asked>(ui: &mut Ui, shows: impl FnOnce(&mut Ui) -> Asked) -> Asked {
    ui.scope_builder(
        UiBuilder::new().scope_id(Salt::unique("what a story waits for")),
        shows,
    )
    .inner
}

fn offers(ui: &mut Ui, bench: &Bench, answers: &[Answer], tried: &Tried) -> Option<Id> {
    let open = &tried.stand.offers;
    let mut given = None;
    let (first, after): (Vec<&Answer>, Vec<&Answer>) =
        answers.iter().partition(|answer| open.contains(&answer.id));

    for answer in first.into_iter().chain(after) {
        let words = words_of(&bench.speaking, &answer.key, &answer.says);
        let words = if words.is_empty() {
            answer.id.to_string()
        } else {
            words
        };

        let is_open = open.contains(&answer.id);
        let is_spent = answer.once && tried.has_given(&answer.id);
        let why_not = if is_spent {
            "Given already".to_owned()
        } else {
            format!("Only if {}", answer.when)
        };

        let is_given = ui
            .scope(|ui| ui.add_enabled(is_open, Button::new(&words).wrap()))
            .inner
            .on_disabled_hover_text(why_not)
            .clicked();

        if is_given {
            given = Some(answer.id.clone());
        }

        if !is_open {
            aside(ui, &said_of_one_not_open(bench, answer));
        }
    }

    given
}

fn said_of_one_not_open(bench: &Bench, answer: &Answer) -> String {
    let Some(why) = &answer.locked else {
        return "Not offered".to_owned();
    };
    let why = words_of(&bench.speaking, &why.key, &why.says);

    if why.is_empty() {
        "Shown locked".to_owned()
    } else {
        format!("Shown locked: {why}")
    }
}

fn where_it_stands(ui: &mut Ui, bench: &Bench, told: &Told, (node, tried): (&Node, &mut Tried)) {
    match &node.does {
        Does::Talk { lines, .. } => {
            let Some(line) = lines.get(tried.stand.line) else {
                return;
            };
            let said = said_of_a_line(told, &bench.speaking, &line.spoken);

            aloud::says(ui, "what the story says", &said);
            wrapped(ui, &said, look::TEXT);
            aside(
                ui,
                &format!(
                    "Line {} of {}, {:.1} s",
                    tried.stand.line + 1,
                    lines.len(),
                    tried.stand.seconds
                ),
            );

            let goes_on = where_keys_stay(ui, |ui| {
                look::primary(ui, true, Button::new(GOES_ON)).clicked()
            });

            if goes_on {
                tried.asks(AsksOfAStory::ToGoOn);
            }
        }

        Does::Question { asks, answers, .. } => {
            let said = said_of_a_line(told, &bench.speaking, asks);

            aloud::says(ui, "what the story says", &said);
            wrapped(ui, &said, look::TEXT);

            let given = where_keys_stay(ui, |ui| offers(ui, bench, answers, tried));

            if let Some(given) = given {
                tried.asks(AsksOfAStory::Answers(given));
            }

            return;
        }

        Does::Staged { .. } => {
            let cutscene = tried.staged.as_ref().map_or("", Id::as_str);

            wrapped(ui, &format!("{cutscene} plays here"), look::TEXT);

            let is_over = where_keys_stay(ui, |ui| {
                look::primary(ui, true, Button::new(IS_OVER)).clicked()
            });

            if is_over {
                tried.staged = None;
            }
        }

        _ => return,
    }

    if ui.button(SKIPS).clicked() {
        tried.asks(AsksOfAStory::ToSkip);
    }
}

fn of_its_variables(ui: &mut Ui, bench: &Bench, told: &Told, (tried, wide): (&mut Tried, f32)) {
    let mut names: Vec<String> = told
        .variables
        .keys()
        .chain(tried.given.keys())
        .cloned()
        .collect();

    names.sort();
    names.dedup();

    if names.is_empty() {
        return;
    }

    ui.add_space(look::TIGHT);
    title(ui, "Variables");

    for name in names {
        let held = tried
            .given
            .get(&name)
            .map(value_as_typed)
            .unwrap_or_default();
        let said = format!("Value of {name}");

        let typed = ui
            .push_id(&name, |ui| {
                worded::text(ui, bench, ("value", wide), (&name, &said), &held)
            })
            .inner;

        if let Some(typed) = typed {
            tried.is_given(&name, value_typed(&typed));
        }
    }
}

fn what_happened(ui: &mut Ui, tried: &Tried) {
    if tried.went.is_empty() {
        return;
    }

    ui.add_space(look::TIGHT);
    title(ui, "What happened");

    for happened in tried.went.iter().rev().take(MOST_SHOWN) {
        wrapped(ui, &said_of_what_happened(happened), look::DIM);
    }
}
