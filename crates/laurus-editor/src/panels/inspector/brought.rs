use std::path::Path;

use egui::{RichText, ScrollArea, Ui};
use laurus_asset::{
    FEWEST_CLIPS_A_SECOND, FURTHEST_TURN, Field, LARGEST_SCALE, LONGEST_LOOP, LOUDEST_SILENCE,
    MOST_ACROSS, MOST_CLIPS_A_SECOND, MOST_LEFT_OUT, Pattern, QUIETEST_SILENCE, SHORTEST_LOOP,
    SMALLEST_SCALE, Tailored,
};
use laurus_scene::{Kind, Value};

use super::{
    AXES, headline_in,
    material::name_of,
    noded::{NODE, Row},
    picker, three, within,
};
use crate::{
    bench::{Ask, Bench},
    glyph::Icon,
    look,
    panels::canvas::side::row,
    tailoring::AsItStands,
};

pub const TITLE: &str = "As it is brought in";
pub const CLOSES_IT: &str = "Close what is asked of the file";
pub const FINDS_IT: &str = "Show the file among the files";
const WHAT_IT_IS: &str = "Asked of the file as the game takes it in, and done once the scene is saved. The file itself is never changed. What is set here is written into brought.toml beside it; rules for many files at once are written there by hand.";
const NOTHING_ASKS: &str = "nothing asks for it";
const HERE: &str = "asked here";
const USUAL_SILENCE: f64 = -60.0;
const USUAL_LOOP: f64 = 0.5;
const USUAL_ACROSS: u32 = 2048;
const USUAL_SCALE: f64 = 1.0;
const USUAL_CLIPS_A_SECOND: u32 = 30;
const LABEL_SHARE: f32 = 0.42;
const WIDEST_LABEL: f32 = 150.0;

pub const fn said_of(field: Field) -> &'static str {
    match field {
        Field::Mono => "Made mono",
        Field::SilenceUnder => "Quiet cut under",
        Field::LoopsOver => "Loops over",
        Field::MostAcross => "Largest side",
        Field::TurnsGreen => "Green turned over",
        Field::AsNumbers => "Read as numbers",
        Field::Packs => "Packed in blocks",
        Field::Scale => "Scale",
        Field::Turned => "Turned",
        Field::LeavesOut => "Leaves out",
        Field::ClipsASecond => "Clips a second",
    }
}

const fn hint_of(field: Field) -> &'static str {
    match field {
        Field::Mono => "One channel, the mean of all: what is heard from a place needs no more",
        Field::SilenceUnder => "What is quieter than this before and after the sound is cut",

        Field::LoopsOver => {
            "The end fades into the beginning over this long, so it goes round with no seam"
        }

        Field::MostAcross => "The finest levels are left out until its longer side is no more",

        Field::TurnsGreen => {
            "Flips the green of a normal map for ones written green-down; read as anything else it does nothing"
        }

        Field::AsNumbers => {
            "Reads a colour picture as plain numbers with no curve or primaries, or off to read numbers as colour; never touches normals, roughness or occlusion"
        }

        Field::Packs => "Turn off to keep texels as they are instead of packing them into blocks",
        Field::Scale => "How many times as large the whole model is made",

        Field::Turned => {
            "How far the model is turned about its origin, in degrees, about X, Y and Z"
        }

        Field::LeavesOut => {
            "Nodes whose name matches are left out with all beneath them; joints of a staying skin keep their bone"
        }

        Field::ClipsASecond => {
            "Clips are read at no more than this many moments a second, thinning closer keys"
        }
    }
}

pub fn asks_here(field: Field) -> String {
    format!("{} is asked here", said_of(field))
}

const fn kind_of(field: Field) -> Kind {
    match field {
        Field::Mono | Field::TurnsGreen | Field::AsNumbers | Field::Packs => Kind::Flag,
        Field::SilenceUnder => Kind::number(QUIETEST_SILENCE, LOUDEST_SILENCE, "dB"),
        Field::LoopsOver => Kind::number(SHORTEST_LOOP, LONGEST_LOOP, "s"),
        Field::MostAcross => Kind::number(1.0, MOST_ACROSS as f64, "texels"),
        Field::Scale => Kind::number(SMALLEST_SCALE, LARGEST_SCALE, "×"),
        Field::Turned => Kind::Turn,
        Field::LeavesOut => Kind::Names,
        Field::ClipsASecond => Kind::number(
            FEWEST_CLIPS_A_SECOND as f64,
            MOST_CLIPS_A_SECOND as f64,
            "/s",
        ),
    }
}

fn value_of(says: &Tailored, field: Field) -> Option<Value> {
    match field {
        Field::Mono => says.mono.map(Value::Flag),
        Field::SilenceUnder => says.silence_under.map(Value::Number),
        Field::LoopsOver => says.loops_over.map(Value::Number),
        Field::MostAcross => says.most_across.map(|across| Value::Number(across.into())),
        Field::TurnsGreen => says.turns_green.map(Value::Flag),
        Field::AsNumbers => says.as_numbers.map(Value::Flag),
        Field::Packs => says.packs.map(Value::Flag),
        Field::Scale => says.scale.map(Value::Number),
        Field::Turned => says.turned.map(Value::Three),
        Field::LeavesOut => says
            .leaves_out
            .as_ref()
            .map(|names| Value::Texts(names.iter().map(|name| name.as_str().to_owned()).collect())),
        Field::ClipsASecond => says.clips_a_second.map(|rate| Value::Number(rate.into())),
    }
}

fn with(says: Tailored, field: Field, value: Option<&Value>) -> Tailored {
    let number = value.and_then(|value| match value {
        Value::Number(number) => Some(*number),
        _ => None,
    });
    let flag = value.map(|value| *value == Value::Flag(true));

    match field {
        Field::Mono => Tailored { mono: flag, ..says },

        Field::SilenceUnder => Tailored {
            silence_under: number.map(|under| under.clamp(QUIETEST_SILENCE, LOUDEST_SILENCE)),
            ..says
        },

        Field::LoopsOver => Tailored {
            loops_over: number.map(|over| over.clamp(SHORTEST_LOOP, LONGEST_LOOP)),
            ..says
        },

        Field::MostAcross => Tailored {
            most_across: number.map(|most| (most.round() as u32).clamp(1, MOST_ACROSS)),
            ..says
        },

        Field::TurnsGreen => Tailored {
            turns_green: flag,
            ..says
        },

        Field::AsNumbers => Tailored {
            as_numbers: flag,
            ..says
        },

        Field::Packs => Tailored {
            packs: flag,
            ..says
        },

        Field::Scale => Tailored {
            scale: number.map(|scale| scale.clamp(SMALLEST_SCALE, LARGEST_SCALE)),
            ..says
        },

        Field::Turned => Tailored {
            turned: match value {
                Some(Value::Three(three)) => {
                    Some(three.map(|part| part.clamp(-FURTHEST_TURN, FURTHEST_TURN)))
                }

                _ => None,
            },
            ..says
        },

        Field::LeavesOut => Tailored {
            leaves_out: match value {
                Some(Value::Texts(names)) => Some(
                    names
                        .iter()
                        .filter_map(|name| Pattern::read(name).ok())
                        .take(MOST_LEFT_OUT)
                        .collect(),
                ),
                _ => None,
            },
            ..says
        },

        Field::ClipsASecond => Tailored {
            clips_a_second: number.map(|rate| {
                (rate.round() as u32).clamp(FEWEST_CLIPS_A_SECOND, MOST_CLIPS_A_SECOND)
            }),
            ..says
        },
    }
}

fn begins_as(field: Field) -> Value {
    match field {
        Field::Mono | Field::TurnsGreen | Field::AsNumbers => Value::Flag(true),
        Field::Packs => Value::Flag(false),
        Field::SilenceUnder => Value::Number(USUAL_SILENCE),
        Field::LoopsOver => Value::Number(USUAL_LOOP),
        Field::MostAcross => Value::Number(USUAL_ACROSS.into()),
        Field::Scale => Value::Number(USUAL_SCALE),
        Field::Turned => Value::Three([0.0; 3]),
        Field::LeavesOut => Value::Texts(Vec::new()),
        Field::ClipsASecond => Value::Number(USUAL_CLIPS_A_SECOND.into()),
    }
}

fn told(value: &Value, field: Field) -> String {
    match (value, kind_of(field)) {
        (Value::Flag(is_on), _) => if *is_on { "yes" } else { "no" }.to_owned(),
        (Value::Number(number), Kind::Number { unit, .. }) => format!("{number} {unit}"),
        (Value::Three([x, y, z]), _) => format!("{x}°, {y}°, {z}°"),
        (Value::Texts(names), _) if names.is_empty() => "nothing".to_owned(),
        (Value::Texts(names), _) => names.join(", "),
        _ => String::new(),
    }
}

pub fn told_of(stands: &AsItStands, field: Field, project: Option<&Path>) -> String {
    let Some(by) = stands.who_says(field) else {
        return NOTHING_ASKS.to_owned();
    };
    let value = value_of(&by.says, field).map_or_else(String::new, |value| told(&value, field));
    let file = project
        .and_then(|project| by.file.strip_prefix(project).ok())
        .unwrap_or(&by.file);

    format!("{value}, by {}", file.display())
}

fn heading(ui: &mut Ui, file: &str) -> [bool; 2] {
    let row = ui.available_rect_before_wrap();
    let row = row.with_max_y(row.top() + look::SECTION);
    let buttons = row.with_min_x(row.right() - 2.0 * look::CONTROL - look::TIGHT);

    headline_in(
        ui,
        ui.available_width() - buttons.width() - look::SMALL,
        Icon::Adjust,
        TITLE,
    );

    let pressed = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(buttons)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = look::TIGHT;

                [(Icon::Folder, FINDS_IT), (Icon::Remove, CLOSES_IT)].map(|(icon, said)| {
                    look::icon_button(ui, icon, said)
                        .on_hover_text(said)
                        .clicked()
                })
            },
        )
        .inner;

    ui.add(egui::Label::new(RichText::new(file).small().color(look::QUIET)).truncate())
        .on_hover_text(name_of(file));

    pressed
}

fn one(
    ui: &mut Ui,
    bench: &Bench,
    (stands, field): (&AsItStands, Field),
    may_be_set: bool,
) -> Option<(Tailored, bool)> {
    let wide = (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL);
    let here = value_of(&stands.of_the_file, field);
    let mut asks = None;

    if may_be_set {
        row(ui, said_of(field), wide, |ui| {
            let mut is_asked = here.is_some();

            let is_turned = look::switch(ui, &mut is_asked, &asks_here(field))
                .on_hover_text(hint_of(field))
                .changed();

            if is_turned {
                let begins = stands
                    .who_says(field)
                    .and_then(|by| value_of(&by.says, field))
                    .unwrap_or_else(|| begins_as(field));
                let value = is_asked.then_some(begins);

                asks = Some((
                    with(stands.of_the_file.clone(), field, value.as_ref()),
                    false,
                ));
            }
        });

        let shown = Row {
            part: NODE,
            name: field.key(),
            said: said_of(field),
            kind: kind_of(field),
            usual: None,
            is_whole: matches!(field, Field::MostAcross | Field::ClipsASecond),
        };

        if let Some(here) = &here {
            let changed = row(ui, HERE, wide, |ui| match (field, here) {
                (Field::Turned, Value::Three(held)) => three(
                    ui,
                    *held,
                    [-FURTHEST_TURN, FURTHEST_TURN],
                    (said_of(field), AXES),
                )
                .map(Value::Three),

                _ => shown.show(ui, here, bench),
            });

            if let Some(value) = changed {
                asks = Some((with(stands.of_the_file.clone(), field, Some(&value)), true));
            }
        }
    }

    let project = bench
        .project
        .as_ref()
        .map(|project| project.folder.as_path());
    let said = told_of(stands, field, project);
    let said = if may_be_set {
        said
    } else {
        format!("{}: {said}", said_of(field))
    };

    ui.label(RichText::new(said).small().color(look::QUIET));

    asks
}

pub fn show(ui: &mut Ui, bench: &mut Bench) {
    let Some((stands, asked)) = bench.what_is_asked().zip(bench.asked.as_ref()) else {
        return;
    };
    let (file, why_not) = (asked.file.clone(), asked.why_not);
    let fields = Field::ALL
        .into_iter()
        .filter(|field| field.suits(Path::new(&file)));
    let mut pressed = [false; 2];
    let mut asks = None;

    ui.spacing_mut().scroll.floating_allocated_width = 0.0;

    ScrollArea::vertical()
        .id_salt("as it is brought in")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            within(ui, look::GAP, |ui| {
                pressed = heading(ui, &file);

                let said = why_not.map_or(WHAT_IT_IS, |why_not| why_not.said());

                ui.label(RichText::new(said).small().color(look::QUIET));
            });

            within(ui, look::PAD, |ui| {
                for field in fields {
                    let asked = ui
                        .push_id(field.key(), |ui| {
                            one(ui, bench, (&stands, field), why_not.is_none())
                        })
                        .inner;

                    asks = asked.or(asks.take());
                    ui.add_space(look::SMALL);
                }
            });
        });

    let hand = bench.hand();

    if let Some((says, by_hand)) = asks {
        bench.asks_of_the_file(says, by_hand.then_some(hand));
    }

    if picker::is_given_up(ui.ctx())
        && let Some(document) = &mut bench.document
    {
        document.takes_back(hand);
    }

    match pressed {
        [true, _] => bench.asks.push(Ask::Reveal(file)),
        [_, true] => bench.closes_what_is_asked(),
        _ => {}
    }
}
