use std::{error::Error as _, path::Path, sync::LazyLock};

use egui::{
    Align, ComboBox, Id as Salt, Layout, RichText, Role, ScrollArea, Sense, Ui, UiBuilder, vec2,
};
use laurus_scene::{Material, Part as _, Parts, Registry};

use super::{
    DroppedOn, GivenBy, Heeded, Opens, OpensAFile, Outcome, Shown, To,
    coded::{self, GivenTo, Set},
    fields, headline_in, picker, within,
};
use crate::{
    bench::{Ask, Bench, CODE},
    files::Kind,
    glyph::Icon,
    look::{self, Blank},
    panels::{
        files::shows_a_picture,
        nodes::{MAKES_IT_OF_NODES, SHOWS_IT_AS_NODES},
    },
    pictured::{Fit, Look, Pictured},
};

const A_BALL: &str = "A ball";
pub const SHOWN_ON: &str = "What the material is shown on";
pub const CLOSES_IT: &str = "Close the material";
pub const OPENS_ITS_NODES: &str = "Open its nodes";
pub const FINDS_IT: &str = "Show it among the files";
const HIGHEST_OF_ITS_PICTURE: f32 = 208.0;
const SHARE_OF_ITS_PICTURE: f32 = 0.62;
const LEAST_WIDE_FOR_BOTH_IN_A_ROW: f32 = 224.0;
const WHAT_IT_IS: &str = "How a surface looks. Drop it on what is to wear it.";

static OF_A_MATERIAL: LazyLock<Registry> = LazyLock::new(|| Registry::default().with::<Material>());

pub fn name_of(file: &str) -> String {
    Path::new(file).file_stem().map_or_else(
        || file.to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

enum Pressed {
    ClosesIt,
    FindsIt,
}

fn heading(ui: &mut Ui, file: &str) -> Option<Pressed> {
    let mut pressed = None;
    let row = ui.available_rect_before_wrap();
    let row = row.with_max_y(row.top() + look::SECTION);
    let buttons = row.with_min_x(row.right() - 2.0 * look::CONTROL - look::TIGHT);

    headline_in(
        ui,
        ui.available_width() - buttons.width() - look::SMALL,
        Icon::Ball,
        &name_of(file),
    );

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(buttons)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            for (icon, said, does) in [
                (Icon::Folder, FINDS_IT, Pressed::FindsIt),
                (Icon::Remove, CLOSES_IT, Pressed::ClosesIt),
            ] {
                if look::icon_button(ui, icon, said)
                    .on_hover_text(said)
                    .clicked()
                {
                    pressed = Some(does);
                }
            }
        },
    );

    ui.add(egui::Label::new(RichText::new(file).small().color(look::QUIET)).truncate())
        .on_hover_text(file);

    pressed
}

pub fn seen_on(ui: &mut Ui, bench: &mut Bench) {
    let mut on = bench.material_on.clone();

    let said = on.as_deref().map_or_else(|| A_BALL.to_owned(), name_of);

    let menu = ComboBox::from_id_salt("shown on")
        .icon(look::chevron)
        .width(ui.available_width())
        .truncate()
        .selected_text(said)
        .show_ui(ui, |ui| {
            look::choice(ui, &mut on, None, (Icon::Ball.atom(), A_BALL));

            for found in bench.files.of(Kind::Model) {
                look::choice(
                    ui,
                    &mut on,
                    Some(found.file.clone()),
                    (Icon::Model.atom(), found.file.as_str()),
                );
            }
        });

    look::named_as(ui, &menu.response, Role::ComboBox, SHOWN_ON);
    bench.material_on = on;
}

pub fn picture(ui: &mut Ui, bench: &mut Bench, file: &str, pictured: &mut Pictured) {
    let is_there = |on: &String| bench.files.of(Kind::Model).any(|found| found.file == *on);

    bench.material_on = bench.material_on.take().filter(is_there);

    let on = bench.material_on.as_ref().and_then(|on| {
        let found = bench
            .files
            .of(Kind::Model)
            .find(|found| found.file == *on)?;

        bench.files.path_of(found)
    });
    let Some((roots, document)) = bench.where_scripts_are().zip(bench.document.as_ref()) else {
        return;
    };

    let fit = Fit {
        file: file.to_owned(),
        drafts: document.material_drafts(),
        shared: Some(bench.shared.clone()),
        on,
    };
    let seen_as = pictured.fits(ui.input(|input| input.time), fit, &roots);

    let wide = ui.available_width();
    let high = (wide * SHARE_OF_ITS_PICTURE).min(HIGHEST_OF_ITS_PICTURE);

    let (room, response) = ui.allocate_exact_size(vec2(wide, high), Sense::hover());

    look::named_as(
        ui,
        &response,
        Role::Image,
        &format!(
            "{} on {}",
            name_of(file),
            bench.material_on.as_deref().unwrap_or("a ball")
        ),
    );
    ui.painter().rect_filled(room, look::ROUND, look::INPUT);

    match seen_as {
        Look::Picture { texture, size } => {
            shows_a_picture(ui, room, texture, size, false);
        }

        Look::Icon => Icon::Ball.paint_times(ui.painter(), room.center(), look::QUIET, 3),

        Look::Unpictured(why) => {
            Icon::Ball.paint_times(ui.painter(), room.center(), look::QUIET, 3);
            response.on_hover_text(why.to_string());
        }
    }
}

fn offers_its_nodes(ui: &mut Ui, bench: &mut Bench, file: &str) {
    let is_made_of_nodes = bench
        .document
        .as_ref()
        .and_then(|document| document.material(file))
        .is_some_and(|material| material.nodes().is_some());
    let goes_by_code = bench
        .in_whole_is(file)
        .and_then(|known| known.is.as_ref().ok())
        .is_some_and(|resolved| !resolved.material.code.is_empty());

    if is_made_of_nodes {
        if ui
            .button((Icon::Hierarchy.atom(), OPENS_ITS_NODES))
            .clicked()
        {
            bench.asks.push(Ask::OpenNodes(file.to_owned()));
        }
    } else if !goes_by_code
        && ui
            .button((Icon::Hierarchy.atom(), MAKES_IT_OF_NODES))
            .on_hover_text("What it says now becomes the first of its nodes")
            .clicked()
    {
        bench.makes_it_of_nodes(file);
        bench.asks.push(Ask::OpenNodes(file.to_owned()));
    }
}

fn says_why_it_is_not_whole(ui: &mut Ui, why: &laurus_runtime::Error) {
    let mut said = why.to_string();
    let mut cause = why.source();

    while let Some(because) = cause {
        said = format!("{said}, because {because}");
        cause = because.source();
    }

    ui.label(RichText::new(said).small().color(look::WARNING));
}

pub fn show(ui: &mut Ui, bench: &mut Bench, file: &str, pictured: &mut Pictured) {
    let own = bench
        .document
        .as_ref()
        .and_then(|document| document.material(file))
        .map(|material| Parts::from([(Material::NAME.to_owned(), material.table())]));

    let Some(own) = own else {
        look::blank(
            ui,
            Blank {
                icon: Some(Icon::Ball),
                title: "The material is gone",
                line: "Its file is no longer here",
            },
            |_| (),
        );

        return;
    };
    let resolved = bench
        .material_in_whole()
        .and_then(|known| known.is.as_ref().ok())
        .cloned();
    let whole = resolved.as_ref().map(|resolved| {
        let mut written = resolved.material.written();

        if resolved.by_nodes.is_some() {
            written.remove(CODE);
        }

        Parts::from([(Material::NAME.to_owned(), written)])
    });
    let by_code = resolved
        .as_ref()
        .filter(|resolved| !resolved.material.code.is_empty());
    let known = by_code.and_then(|_| bench.code_of_the_material().cloned());
    let own_file = bench
        .document
        .as_ref()
        .and_then(|document| document.material(file))
        .cloned();
    let Some(registered) = OF_A_MATERIAL.part(Material::NAME) else {
        return;
    };

    let shown = Shown {
        registered,
        tables: vec![whole.as_ref().unwrap_or(&own)],
        said_in: vec![&own],
        heeded: by_code.map_or(Heeded::All, |resolved| {
            Heeded::Only(coded::heeded_beside(&resolved.material))
        }),
    };
    let mut pressed = None;
    let mut outcome = None;
    let mut set = None;

    ui.spacing_mut().scroll.floating_allocated_width = 0.0;

    ScrollArea::vertical()
        .id_salt(("material", file))
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            within(ui, look::GAP, |ui| {
                pressed = heading(ui, file);
                picture(ui, bench, file, pictured);

                if ui.available_width() < LEAST_WIDE_FOR_BOTH_IN_A_ROW {
                    seen_on(ui, bench);
                    offers_its_nodes(ui, bench, file);
                } else {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            offers_its_nodes(ui, bench, file);
                            seen_on(ui, bench);
                        });
                    });
                }

                ui.label(RichText::new(WHAT_IT_IS).small().color(look::QUIET));

                if let Some(Err(why)) = bench.material_in_whole().map(|known| known.is.as_ref()) {
                    says_why_it_is_not_whole(ui, why);
                }

                if let Some((resolved, known)) = by_code.zip(known.as_ref()) {
                    let code = resolved.material.code.clone();
                    let opens = if resolved.by_nodes.is_some() {
                        Ask::OpenNodes(code)
                    } else {
                        Ask::OpenScript(code)
                    };

                    coded::says_what_is_wrong(ui, known, (&opens, &mut bench.asks));
                }
            });

            within(ui, look::PAD, |ui| {
                let by = GivenBy {
                    worn: None,
                    moment: None,
                    origin: None,
                };

                outcome = fields(ui, &shown, (bench, by), None);

                if by_code.is_some_and(|resolved| resolved.by_nodes.is_none())
                    && ui.button(SHOWS_IT_AS_NODES).clicked()
                {
                    bench.asks_to_show_it_as_nodes(file);
                }

                if let (Some(whole), Some(own), Some(known)) = (by_code, &own_file, &known) {
                    set = coded::rows(ui, known.properties(), &GivenTo { own, whole }, bench);
                }
            });
        });

    bench.picks = None;

    let (dropped, opens) = ui.data_mut(|data| {
        (
            data.remove_temp::<DroppedOn>(Salt::NULL),
            data.remove_temp::<OpensAFile>(Salt::NULL),
        )
    });

    if let Some(DroppedOn(Some((into, files)))) = dropped {
        bench.brings_into_a_field(files, into);

        return;
    }

    if let Some(OpensAFile(opens, other)) = opens {
        match opens {
            Opens::AMaterial => bench.opens_a_material(&other),
            Opens::AnEffect => bench.asks.push(Ask::OpenNodes(other)),
            Opens::AStory => bench.asks.push(Ask::OpenStory(other)),
            Opens::ItsCode => bench.asks.push(Ask::OpenScript(other)),
            Opens::CodeToBeWritten => bench.works_the_material_out_by_code(file),
        }

        return;
    }

    let hand = bench.hand();

    if let Some(Outcome::Changed(change)) = outcome {
        let value = match &change.value {
            To::This(value) => Some(value),
            To::WhatIsUnsaid => None,
        };

        bench.has_the_material_say(file, &change.field, value, Some(hand));
    }

    if let Some(Set { name, value }) = set {
        bench.has_the_code_given(file, &name, value.as_ref(), Some(hand));
    }

    if picker::is_given_up(ui.ctx())
        && let Some(document) = &mut bench.document
    {
        document.takes_back(hand);
    }

    match pressed {
        Some(Pressed::ClosesIt) => bench.closes_the_material(),
        Some(Pressed::FindsIt) => bench.asks.push(Ask::Reveal(file.to_owned())),
        None => {}
    }
}
