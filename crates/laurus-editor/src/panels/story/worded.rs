use egui::{Align, Id as Salt, Label, Layout, RichText, Ui};
use laurus_runtime::{
    Language,
    settings::{languages, name_of_a_language},
};
use laurus_scene::{Kind, Value};

use crate::{
    bench::Bench,
    glyph::Icon,
    look,
    panels::{
        canvas::side::{choose_among, row_called, words_called},
        inspector::noded::{KEY, OF_A_STORY, Row},
        spoken::what_egui_cannot_write,
    },
    storying::InATable,
};

pub const KEEPS_ITS_WORDS: &str = "Keep its words in a table";
const GIVES_THEM_A_KEY: &str =
    "Keep its words in a table: they are given a key, and can be said in other languages";
const ANOTHER_LANGUAGE: &str = "Say it in another language";
const WRITTEN_AT_ONCE: &str =
    "The table is written as soon as Enter is pressed, as other parts of the project may read it";

pub struct Worded<'a> {
    pub key: &'a mut String,
    pub says: &'a mut String,
}

pub struct Asks<'a> {
    pub salt: Salt,
    pub what: &'a str,
    pub words: &'a str,
    pub of_nothing: &'a str,
    pub file: &'a str,
    pub within: &'a str,
    pub wide: f32,
}

pub fn text(
    ui: &mut Ui,
    bench: &Bench,
    (name, wide): (&str, f32),
    (label, said): (&str, &str),
    held: &str,
) -> Option<String> {
    row_called(ui, (label, said), wide, |ui| {
        shown_as_text(ui, bench, (name, said), held)
    })
}

fn shown_as_text(
    ui: &mut Ui,
    bench: &Bench,
    (name, said): (&str, &str),
    held: &str,
) -> Option<String> {
    let row = Row {
        part: OF_A_STORY,
        name,
        said,
        kind: Kind::Text,
        usual: None,
        is_whole: false,
    };

    match row.show(ui, &Value::Text(held.to_owned()), bench) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    }
}

fn told(ui: &mut Ui, said: &str, colour: egui::Color32) {
    ui.add(Label::new(RichText::new(said).small().color(colour)).wrap());
}

pub fn show(ui: &mut Ui, bench: &mut Bench, asks: &Asks<'_>, worded: Worded<'_>) {
    let Worded { key, says } = worded;
    let Asks { what, words, .. } = asks;

    if key.is_empty() || !says.is_empty() {
        let named = format!("{words} of {what}");

        if let Some(typed) = words_called(ui, (asks.salt, &named), says, asks.of_nothing) {
            *says = typed;
        }
    }

    if !key.is_empty() {
        in_every_language(ui, bench, asks, key);
    }

    let can_be_kept = key.is_empty() && !says.is_empty();
    let (typed, is_asked) = ui
        .push_id((asks.salt, "key"), |ui| {
            key_row(ui, bench, asks, key, can_be_kept)
        })
        .inner;

    if let Some(typed) = typed {
        typed.trim().clone_into(key);
    }

    if is_asked {
        let free = bench.a_free_key(asks.file, asks.within);
        let made_in = bench.speaking.speech.made_in();

        if bench.has_a_key_say((made_in, &free), says) {
            *key = free;
            says.clear();
        }
    }
}

fn key_row(
    ui: &mut Ui,
    bench: &Bench,
    asks: &Asks<'_>,
    held: &str,
    can_be_kept: bool,
) -> (Option<String>, bool) {
    let said = format!("Key of {}", asks.what);
    let keeps = format!("{KEEPS_ITS_WORDS}, for {}", asks.what);

    row_called(ui, ("Key", &said), asks.wide, |ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_asked = can_be_kept
                && look::icon_button(ui, Icon::Key, &keeps)
                    .on_hover_text(GIVES_THEM_A_KEY)
                    .clicked();

            let typed = ui
                .with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.name_inputs(&said, |ui| shown_as_text(ui, bench, (KEY, &said), held))
                })
                .inner;

            (typed, is_asked)
        })
        .inner
    })
}

fn in_every_language(ui: &mut Ui, bench: &mut Bench, asks: &Asks<'_>, key: &str) {
    let there = bench.languages_of_words();

    for language in &there {
        in_a_language(ui, bench, asks, (language, key));
    }

    let more: Vec<[&str; 2]> = languages()
        .iter()
        .filter(|language| !there.contains(language))
        .map(|language| [*language, name_of_a_language(language)])
        .collect();
    let mut chosen = String::new();
    let said = format!("Say {} in another language", asks.what);

    ui.push_id((asks.salt, "another"), |ui| {
        ui.name_inputs(&said, |ui| {
            choose_among(ui, "language", &mut chosen, &more, ANOTHER_LANGUAGE);
        });
    });

    if let Some(language) = languages().iter().find(|language| **language == chosen) {
        bench.storying.languages.insert(language);
    }
}

fn in_a_language(
    ui: &mut Ui,
    bench: &mut Bench,
    asks: &Asks<'_>,
    (language, key): (Language, &str),
) {
    let name = name_of_a_language(language);

    ui.label(RichText::new(name).small().color(look::QUIET))
        .on_hover_text(WRITTEN_AT_ONCE);

    let held = match bench.is_said_in(language, key) {
        InATable::Counted(says) => {
            told(ui, &says, look::DIM);
            told(
                ui,
                "It counts something, and its forms are kept in the table alone",
                look::DIM,
            );

            return;
        }

        InATable::Plain(says) => says,
        InATable::Nothing => String::new(),
    };
    let named = format!("{} of {} in {name}", asks.words, asks.what);
    let of_nothing = format!("Not said in {name}");
    let salt = asks.salt.with((key, language));

    if let Some(typed) = words_called(ui, (salt, &named), &held, &of_nothing)
        && !typed.trim().is_empty()
    {
        bench.has_a_key_say((language, key), &typed);
    }

    what_egui_cannot_write(ui, &mut bench.speaking, &held);
}
