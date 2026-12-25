use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
};

use egui::{Align, Button, Label, Layout, RichText, Ui, vec2};
use laurus_runtime::{MadeInTheGame, Nameless, Stage};
use laurus_scene::{Id, Kind, Registered, Value, Written};

use crate::{
    bench::Bench,
    document::{Beside, Hung},
    look,
    moving::is_held_by_a_joint,
    panels::inspector::width_of_a_label,
};

const LOOKED_AT_IN_A_FRAME: usize = 1024;
const MOST_MADE_SHOWN: usize = 100;
const BETWEEN_NUMBERS: &str = "  ";

pub const TAKEN_AS_IT_RUNS_ON: &str = "What was changed goes into the game as it runs on.";

#[derive(Clone, Debug, PartialEq)]
pub enum Keeps {
    This(Written),
    Everything,
    Made(Id),
}

pub enum InTheGame {
    NoGame,
    Elsewhere,
    Gone,
    Several,
    Here(Box<Beside>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    looked_at: usize,
    coming: BTreeMap<Id, Option<Nameless>>,
    found: BTreeMap<Id, Option<Nameless>>,
    kept: BTreeMap<Id, BTreeSet<Id>>,
}

impl Made {
    pub fn looks_on(&mut self, bench: &Bench, stage: &Stage) {
        let Some(document) = &bench.document else {
            return;
        };
        let entities = &document.scene().entities;
        let coming = &mut self.coming;

        let next = stage.look_for_what_the_game_made(
            self.looked_at,
            LOOKED_AT_IN_A_FRAME,
            |MadeInTheGame { id, nameless }| {
                coming.insert(id, nameless);
            },
        );

        self.looked_at = next.unwrap_or_default();

        if next.is_none() {
            self.found = mem::take(&mut self.coming);
        }

        self.kept
            .retain(|_, called| called.iter().any(|id| entities.contains_key(id)));
        self.found
            .retain(|id, _| !entities.contains_key(id) && !self.kept.contains_key(id));
    }

    pub fn is_kept_as(&mut self, id: Id, called: BTreeSet<Id>) {
        self.kept.insert(id, called);
    }
}

impl InTheGame {
    pub fn of(bench: &Bench, stage: Option<&Stage>) -> Self {
        let (Some(document), Some(stage), true) = (&bench.document, stage, bench.plays) else {
            return Self::NoGame;
        };

        if !stage.plays_what_is_edited() {
            return Self::Elsewhere;
        }

        if bench.chosen.len() > 1 {
            return Self::Several;
        }

        let beside = match &bench.foremost {
            Some(id) => beside(bench, stage, id),

            None => stage
                .held_by_the_whole()
                .map(|held| document.beside_the_whole(held)),
        };

        beside.map_or(Self::Gone, |beside| Self::Here(Box::new(beside)))
    }

    pub fn here(&self) -> Option<&Beside> {
        match self {
            Self::Here(beside) => Some(beside),
            _ => None,
        }
    }
}

pub fn beside(bench: &Bench, stage: &Stage, id: &Id) -> Option<Beside> {
    let document = bench.document.as_ref()?;
    let written = document.scene().entities.get(id)?;

    document.beside(
        id,
        stage.held_in_the_game(id)?,
        is_held_by_a_joint(written, stage),
    )
}

fn keep(ui: &mut Ui, hint: &str) -> bool {
    ui.button("Keep").on_hover_text(hint).clicked()
}

fn row(ui: &mut Ui, said: &str, value: &str, hint: &str) -> bool {
    let goes_on_below = value.contains(BETWEEN_NUMBERS);

    ui.horizontal(|ui| {
        let said = RichText::new(said).color(look::SUCCESS);

        if value.is_empty() {
            ui.label(said);
        } else {
            ui.allocate_ui_with_layout(
                vec2(width_of_a_label(ui), look::CONTROL),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(Label::new(said).truncate());
                },
            );
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_kept = keep(ui, hint);

            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let value_shown = Label::new(RichText::new(value).color(look::TEXT));

                ui.add_space(look::SMALL);
                ui.add(match goes_on_below {
                    true => value_shown.wrap(),
                    false => value_shown.truncate(),
                })
                .on_hover_text(value);
            });

            is_kept
        })
        .inner
    })
    .inner
}

fn spelled(value: &Value, kind: Kind) -> String {
    let number = |number: f64| {
        let text = format!("{number:.3}");

        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };

    match (value, kind) {
        (Value::Nothing, _) => "Default".to_owned(),
        (Value::Flag(true), _) => "On".to_owned(),
        (Value::Flag(false), _) => "Off".to_owned(),

        (Value::Number(held), Kind::Number { unit, .. }) if !unit.is_empty() => {
            format!("{} {unit}", number(*held))
        }

        (Value::Number(held), _) => number(*held),
        (Value::Three(three), _) => three.map(number).join(BETWEEN_NUMBERS),
        (Value::Text(text), _) if text.is_empty() => "Nothing".to_owned(),
        (Value::Text(text), _) => text.clone(),
        (Value::Texts(texts), _) if texts.is_empty() => "Nothing".to_owned(),
        (Value::Texts(texts), _) => texts.join(", "),
    }
}

pub fn value_row(ui: &mut Ui, value: &Value, kind: Kind) -> bool {
    row(
        ui,
        "In the game",
        &spelled(value, kind),
        "Put this value into the scene",
    )
}

pub fn part_row(ui: &mut Ui, beside: &Beside, part: &Registered) -> Option<Keeps> {
    let is_gone = beside.is_gone(part.name);

    if !is_gone && beside.fields_that_differ(part) < 2 {
        return None;
    }

    let (said, hint) = if is_gone {
        (
            "The game took it away",
            "Take the part out of the scene as well",
        )
    } else {
        (
            "Changed in the game",
            "Put the whole part into the scene as the game has it",
        )
    };

    row(ui, said, "", hint).then(|| Keeps::This(beside.with_the_part(part.name)))
}

pub fn added_rows(ui: &mut Ui, beside: &Beside) -> Option<Keeps> {
    let mut kept = None;

    for part in beside.added() {
        let hint = "Put the part into the scene as the game has it";

        if row(ui, "Added by the game", &look::spoken(part), hint) {
            kept = Some(Keeps::This(beside.with_the_part(part)));
        }
    }

    kept
}

fn note(ui: &mut Ui, said: &str) {
    ui.add(Label::new(RichText::new(said).color(look::QUIET)).wrap());
}

pub fn heading(ui: &mut Ui, in_the_game: &InTheGame, stage: Option<&Stage>) -> Option<Keeps> {
    let waits = stage.is_some_and(Stage::owes_the_game_a_change);

    if waits && !matches!(in_the_game, InTheGame::NoGame | InTheGame::Elsewhere) {
        note(ui, TAKEN_AS_IT_RUNS_ON);
    }

    let beside = match in_the_game {
        InTheGame::NoGame => return None,

        InTheGame::Elsewhere => {
            note(ui, "The game has gone to another scene.");

            return None;
        }

        InTheGame::Gone => {
            note(ui, "Not in the game now.");

            return None;
        }

        InTheGame::Several => {
            return keep_all(ui, true).then_some(Keeps::Everything);
        }

        InTheGame::Here(beside) => beside,
    };

    if let Some(name) = beside.named() {
        note(
            ui,
            &format!("Called {} in the game", name.unwrap_or("nothing")),
        );
    }

    match &beside.hung {
        Hung::AsWritten => {}

        Hung::FromAnother(Some(parent)) => {
            note(ui, &format!("Hangs from {parent} in the game"));
        }

        Hung::FromAnother(None) => note(ui, "Hangs from nothing in the game"),

        Hung::FromWhatTheSceneLacks(parent) => note(
            ui,
            &format!(
                "Hangs from {} in the game, which the scene does not have: its place is not kept",
                parent.as_ref().map_or("something nameless", Id::as_str)
            ),
        ),
    }

    keep_all(ui, beside.differs()).then(|| Keeps::This(beside.with_everything()))
}

fn keep_all(ui: &mut Ui, differs: bool) -> bool {
    let said = if differs {
        RichText::new("Keep all as the game has it").color(look::SUCCESS)
    } else {
        RichText::new("As the game has it")
    };

    ui.add_enabled(
        differs,
        Button::new(said).min_size(vec2(ui.available_width(), look::CONTROL)),
    )
    .on_hover_text("Put everything of it that the game changed into the scene")
    .clicked()
}

fn said_of(nameless: &Nameless) -> String {
    let parts = || {
        let spoken: Vec<String> = nameless
            .parts
            .iter()
            .map(|part| look::spoken(part))
            .collect();

        spoken.join(", ")
    };

    nameless
        .name
        .clone()
        .or_else(|| Some(parts()).filter(|parts| !parts.is_empty()))
        .unwrap_or_else(|| "Without a name".to_owned())
}

pub fn made_by_the_game(ui: &mut Ui, made: &Made) -> Option<Keeps> {
    if made.found.is_empty() {
        return None;
    }

    let mut kept = None;

    ui.add_space(look::GAP);
    ui.label(look::title("Made by the game"));

    let (called, nameless): (Vec<_>, Vec<_>) = made
        .found
        .iter()
        .partition(|(_, nameless)| nameless.is_none());

    for (id, nameless) in called.into_iter().chain(nameless).take(MOST_MADE_SHOWN) {
        let hint = "Put it into the scene where it stands, with all that hangs from it";
        let (said, value) = nameless.as_ref().map_or_else(
            || (id.to_string(), String::new()),
            |nameless| {
                (
                    said_of(nameless),
                    spelled(&Value::Three(nameless.at), Kind::Place),
                )
            },
        );

        if row(ui, &said, &value, hint) {
            kept = Some(Keeps::Made(id.clone()));
        }
    }

    if let Some(more) = made.found.len().checked_sub(MOST_MADE_SHOWN)
        && more > 0
    {
        note(ui, &format!("and {more} more"));
    }

    kept
}
