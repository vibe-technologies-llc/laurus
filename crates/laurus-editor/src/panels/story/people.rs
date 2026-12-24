use std::path::PathBuf;

use egui::{Id as Salt, Image, Label, RichText, Ui, vec2};
use laurus_scene::{
    Id, Kind, Value,
    story::{Person, renaming},
};

use super::portrait;
use crate::{
    bench::{Bench, SpotOfAStory},
    glyph::Icon,
    look,
    panels::{
        canvas::side::{aside, name_row_called, row_called, scrolled, title, titled},
        inspector::noded::{KEY, OF_A_STORY, PORTRAIT, Row, take_what_was_dropped},
    },
    pictured::Pictured,
};

const DELETES_A_PERSON: &str = "Delete the person";
pub const ADDS_A_MOOD: &str = "Add a mood";
const LARGE: f32 = 96.0;

fn text(
    ui: &mut Ui,
    bench: &Bench,
    (name, wide): (&str, f32),
    (label, said): (&str, &str),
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
    let value = Value::Text(held.to_owned());

    match row_called(ui, (label, said), wide, |ui| row.show(ui, &value, bench)) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    }
}

fn seen(ui: &mut Ui, bench: &Bench, pictured: &mut Pictured, picture: &str) {
    if let Some(shown) = portrait(ui, bench, pictured, picture) {
        ui.add(
            Image::new((shown.texture, vec2(LARGE, LARGE)))
                .uv(shown.within)
                .corner_radius(look::ROUND),
        );
    }
}

pub fn show(ui: &mut Ui, (bench, pictured): (&mut Bench, &mut Pictured), file: &str, id: &Id) {
    let there = bench
        .document
        .as_ref()
        .and_then(|document| document.cast(file));
    let Some(held) = there.and_then(|cast| cast.people.get(id)).cloned() else {
        return;
    };
    let others: Vec<Id> = there
        .into_iter()
        .flat_map(|cast| cast.people.keys().cloned())
        .collect();

    scrolled(ui, "person beside", |ui, wide| {
        if titled(ui, (Icon::Person, "Person"), DELETES_A_PERSON) {
            bench.deletes_a_person(file, id);
        }

        let called = name_row_called(
            ui,
            (
                Salt::unique("id of a person").with(id),
                "Called in the story",
            ),
            wide,
            id.as_str(),
            |typed| {
                renaming(id, typed, |anew| others.contains(anew))
                    .err()
                    .map(|why| why.to_string())
            },
        );

        let mut person = held.clone();

        let Asked {
            dropped,
            called_anew,
        } = ui
            .push_id(id, |ui| {
                of_a_person(ui, (bench, pictured), &mut person, (id, wide))
            })
            .inner;

        if person != held {
            bench.has_a_person_be(file, id, person.clone());
        }

        for (mood, files) in dropped {
            bench.brings_into_a_story(
                files,
                file,
                SpotOfAStory::Portrait {
                    person: id.clone(),
                    mood,
                },
            );
        }

        for (mood, anew) in called_anew {
            bench.calls_a_mood(file, (id, &mood), &anew);
        }

        if let Some(anew) = called {
            bench.calls_a_person(file, id, &anew);
        }
    });
}

#[derive(Default)]
struct Asked {
    dropped: Vec<(Option<Id>, Vec<PathBuf>)>,
    called_anew: Vec<(Id, String)>,
}

fn of_a_person(
    ui: &mut Ui,
    (bench, pictured): (&Bench, &mut Pictured),
    person: &mut Person,
    (id, wide): (&Id, f32),
) -> Asked {
    let mut asked = Asked::default();
    let moods: Vec<Id> = person.moods.keys().cloned().collect();
    let shown = [
        ("name", "Shown as", "Name that is shown"),
        (KEY, "Key", "Key of the name that is shown"),
        ("group", "Group", "Group of the person"),
        (PORTRAIT, "Portrait", "Portrait of the person"),
    ];

    for (name, label, said) in shown {
        let held = match name {
            KEY => &mut person.key,
            "group" => &mut person.group,
            PORTRAIT => &mut person.portrait,
            _ => &mut person.name,
        };

        if let Some(typed) = text(ui, bench, (name, wide), (label, said), held) {
            typed.trim().clone_into(held);
        }

        if name == KEY && !held.is_empty() {
            aside(ui, &super::words_of(&bench.speaking, held, ""));
        }

        if let Some((_, files)) = take_what_was_dropped(ui) {
            asked.dropped.push((None, files));
        }
    }

    seen(ui, bench, pictured, &person.portrait);
    ui.add_space(look::TIGHT);
    title(ui, "Moods");

    let mut gone = None;

    for (mood, picture) in &mut person.moods {
        ui.push_id(mood, |ui| {
            let salt = Salt::unique("name of a mood").with((id, mood));
            let called = name_row_called(
                ui,
                (salt, &format!("Name of the mood {mood}")),
                wide,
                mood.as_str(),
                |typed| {
                    renaming(mood, typed, |anew| moods.contains(anew))
                        .err()
                        .map(|why| why.to_string())
                },
            );

            if let Some(anew) = called {
                asked.called_anew.push((mood.clone(), anew));
            }

            let said = format!("Portrait in the mood {mood}");

            if let Some(typed) = text(ui, bench, (PORTRAIT, wide), ("Portrait", &said), picture) {
                *picture = typed;
            }

            if let Some((_, files)) = take_what_was_dropped(ui) {
                asked.dropped.push((Some(mood.clone()), files));
            }

            ui.horizontal(|ui| {
                seen(ui, bench, pictured, picture);

                if look::icon_button(ui, Icon::Delete, &format!("Delete the mood {mood}"))
                    .on_hover_text("Delete the mood")
                    .clicked()
                {
                    gone = Some(mood.clone());
                }
            });
        });
    }

    if let Some(gone) = gone {
        person.moods.remove(&gone);
    }

    if ui
        .button((Icon::Add.atom(), ADDS_A_MOOD))
        .on_hover_text("A line said in it is shown with a portrait of its own")
        .clicked()
    {
        person.adds_a_mood().ok();
    }

    if person.moods.is_empty() {
        ui.add(
            Label::new(
                RichText::new(format!("{id} looks the same in every line"))
                    .small()
                    .color(look::DIM),
            )
            .wrap(),
        );
    }

    asked
}
