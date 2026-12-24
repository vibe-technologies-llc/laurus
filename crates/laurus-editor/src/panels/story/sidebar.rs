use std::collections::BTreeSet;

use egui::{
    Align, FontFamily, Frame, Label, Layout, Margin, Rect, ScrollArea, Sense, Ui, Vec2, WidgetText,
    vec2,
};
use laurus_scene::Id;

use super::{counted, portrait, words_of};
use crate::{
    bench::{Ask, Bench},
    glyph::Icon,
    look::{self, Marked},
    panels::inspector::material::name_of,
    pictured::Pictured,
    storying::{Told, Variable},
};

pub const MAKES_A_STORY: &str = "New story";
pub const ADDS_A_PERSON: &str = "New person";
const A_PICTURE: f32 = 18.0;
const ROOM_FOR_FIGURES: f32 = 72.0;

struct Row<'a> {
    icon: Option<Icon>,
    says: &'a str,
    aside: &'a str,
    aloud: &'a str,
    marked: Marked,
}

fn row(ui: &mut Ui, row: &Row<'_>, pictures: impl FnOnce(&mut Ui, Rect)) -> egui::Response {
    let size = vec2(ui.available_width(), look::ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    look::band(ui, &response, row.marked);
    look::named(ui, &response, row.aloud);

    let within = rect.shrink2(vec2(look::PAD, 0.0));
    let pictured = Rect::from_center_size(
        within.left_center() + vec2(A_PICTURE * 0.5, 0.0),
        Vec2::splat(A_PICTURE),
    );

    match row.icon {
        Some(icon) => icon.paint(ui.painter(), pictured.center(), look::QUIET),
        None => pictures(ui, pictured),
    }

    let words = within.with_min_x(pictured.max.x + look::GAP);
    let aside = WidgetText::from(egui::RichText::new(row.aside).small().color(look::DIM))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            ROOM_FOR_FIGURES,
            egui::TextStyle::Small,
        );

    let at = words.right_center() - vec2(aside.size().x, aside.size().y * 0.5);
    let room = words.with_max_x(at.x - look::GAP);

    look::named_in(
        ui,
        room,
        row.says,
        if row.marked == Marked::Not {
            look::TEXT
        } else {
            look::BRIGHT
        },
        FontFamily::Proportional,
    );
    ui.painter().galley(at, aside, look::DIM);

    response
}

fn headed(ui: &mut Ui, said: &str, adds: Option<(&str, bool)>) -> bool {
    ui.add_space(look::SMALL);
    ui.horizontal(|ui| {
        ui.add_space(look::PAD);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(look::SMALL);

            let asked = adds.is_some_and(|(adds, may)| {
                ui.add_enabled_ui(may, |ui| look::icon_button(ui, Icon::Add, adds))
                    .inner
                    .on_hover_text(adds)
                    .clicked()
            });

            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(look::title(said)).truncate());
            });

            asked
        })
        .inner
    })
    .inner
}

fn nothing(ui: &mut Ui, said: &str) {
    look::quiet(ui, said);
}

fn is_sought(sought: &str, among: &[&str]) -> bool {
    let sought = sought.trim().to_lowercase();

    sought.is_empty() || among.iter().any(|one| one.to_lowercase().contains(&sought))
}

pub fn show(ui: &mut Ui, bench: &mut Bench, pictured: &mut Pictured, told: Option<&Told>) {
    ui.spacing_mut().item_spacing.y = 0.0;

    Frame::new()
        .inner_margin(Margin::symmetric(look::PAD as i8, look::SMALL as i8))
        .show(ui, |ui| {
            let wide = ui.available_width();

            ui.name_inputs("Search the stories, the people and the variables", |ui| {
                look::search(ui, &mut bench.storying.seeks, wide);
            });
        });

    ScrollArea::vertical()
        .id_salt("stories, people and variables")
        .auto_shrink(false)
        .show(ui, |ui| {
            of_the_stories(ui, bench);
            of_the_people(ui, bench, pictured);

            if let Some(told) = told {
                of_the_variables(ui, bench, told);
            }

            ui.add_space(look::PAD);
        });
}

fn of_the_stories(ui: &mut Ui, bench: &mut Bench) {
    bench.looks_over_the_stories();

    if headed(
        ui,
        "Stories",
        Some((MAKES_A_STORY, bench.shelves().is_ok())),
    ) {
        bench.makes_a_story(None);
    }

    let mut opens = None;
    let mut is_empty = true;

    for (file, of) in bench.storying.shelf.stories() {
        let name = name_of(file);

        if !is_sought(&bench.storying.seeks, &[&name, file]) {
            continue;
        }

        is_empty = false;

        let told = if of.is_misread {
            "is not read".to_owned()
        } else {
            [
                counted(of.lines, "line", "lines"),
                counted(of.answers, "answer", "answers"),
            ]
            .join(", ")
        };
        let aside = if of.is_misread {
            "?".to_owned()
        } else {
            format!("{} · {}", of.lines, of.answers)
        };
        let marked = if bench.storying.open.as_deref() == Some(file) {
            Marked::Foremost
        } else {
            Marked::Not
        };

        let shown = Row {
            icon: Some(Icon::Talk),
            says: &name,
            aside: &aside,
            aloud: &format!("Story {name}, {told}"),
            marked,
        };

        if row(ui, &shown, |_, _| {})
            .on_hover_text(format!("{file}\n{told}"))
            .clicked()
        {
            opens = Some(file.to_owned());
        }
    }

    if is_empty {
        nothing(ui, "None");
    }

    if let Some(file) = opens {
        bench.asks.push(Ask::OpenStory(file));
    }
}

fn of_the_people(ui: &mut Ui, bench: &mut Bench, pictured: &mut Pictured) {
    let cast = bench.cast_shown();

    if cast.is_none() && bench.storying.open.is_none() {
        return;
    }

    let adds = headed(
        ui,
        "People",
        cast.is_some().then_some((ADDS_A_PERSON, true)),
    );

    let Some(file) = cast else {
        nothing(ui, "The story has no cast yet");

        return;
    };

    if adds {
        bench.adds_a_person(&file);
    }

    let mut people: Vec<(Id, [String; 3])> = bench
        .document
        .as_ref()
        .and_then(|document| document.cast(&file))
        .into_iter()
        .flat_map(|cast| &cast.people)
        .map(|(id, person)| {
            let name = words_of(&bench.speaking, &person.key, &person.name);
            let name = if name.is_empty() {
                id.to_string()
            } else {
                name
            };

            (
                id.clone(),
                [name, person.group.clone(), person.portrait.clone()],
            )
        })
        .filter(|(id, [name, group, _])| {
            is_sought(&bench.storying.seeks, &[name, group, id.as_str()])
        })
        .collect();

    people.sort_by(|(_, one), (_, other)| [&one[1], &one[0]].cmp(&[&other[1], &other[0]]));

    if people.is_empty() {
        nothing(ui, "None");
    }

    for (id, [name, group, picture]) in people {
        let aloud = if group.is_empty() {
            format!("Person {name}")
        } else {
            format!("Person {name}, {group}")
        };
        let seen = portrait(ui, bench, pictured, &picture);

        let shown = Row {
            icon: seen.is_none().then_some(Icon::Person),
            says: &name,
            aside: &group,
            aloud: &aloud,
            marked: if bench.storying.person.as_ref() == Some(&id) {
                Marked::Foremost
            } else {
                Marked::Not
            },
        };

        let is_clicked = row(ui, &shown, |ui, rect| {
            if let Some(seen) = seen {
                ui.painter()
                    .image(seen.texture, rect, seen.within, egui::Color32::WHITE);
            }
        })
        .clicked();

        if is_clicked {
            bench.storying.picked.chooses_nothing();
            bench.storying.person = Some(id);
        }
    }
}

fn named(nodes: &BTreeSet<Id>) -> String {
    nodes.iter().map(Id::as_str).collect::<Vec<_>>().join(", ")
}

fn who_does(Variable { read_by, set_by }: &Variable) -> String {
    match (read_by.is_empty(), set_by.is_empty()) {
        (false, false) => format!("read by {}, set by {}", named(read_by), named(set_by)),
        (false, true) => format!("read by {}", named(read_by)),
        _ => format!("set by {}", named(set_by)),
    }
}

fn of_the_variables(ui: &mut Ui, bench: &mut Bench, told: &Told) {
    headed(ui, "Variables", None);

    let sought: Vec<_> = told
        .variables
        .iter()
        .filter(|(name, _)| is_sought(&bench.storying.seeks, &[name]))
        .collect();

    if sought.is_empty() {
        nothing(ui, "None");
    }

    for (name, variable) in sought {
        let nodes: BTreeSet<Id> = variable.read_by.union(&variable.set_by).cloned().collect();
        let who_does = who_does(variable);
        let aside = match (variable.read_by.len(), variable.set_by.len()) {
            (read, 0) => format!("{read} read"),
            (0, set) => format!("{set} set"),
            (read, set) => format!("{read} read · {set} set"),
        };

        let shown = Row {
            icon: Some(Icon::Adjust),
            says: name,
            aside: &aside,
            aloud: &format!("Variable {name}, {who_does}"),
            marked: if bench.storying.picked.chosen == nodes {
                Marked::Foremost
            } else {
                Marked::Not
            },
        };

        if row(ui, &shown, |_, _| {})
            .on_hover_text(format!("{name} is {who_does}"))
            .clicked()
        {
            bench.storying.person = None;
            bench.storying.picked.chooses_all(nodes, false);
        }
    }
}
