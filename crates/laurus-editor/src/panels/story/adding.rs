use egui::Ui;
use laurus_scene::story::Does;

use super::{colour_among, icon_of, kind_of};
use crate::{
    bench::Bench,
    look,
    panels::canvas::{
        Canvas,
        adding::{self, Offered, Went},
    },
    storying::{Adding, could_be_added},
};

const fn says(does: &Does) -> &'static str {
    match does {
        Does::Talk { .. } => "Lines said one after another, each by somebody of the cast",
        Does::Question { .. } => "Something asked, and answers that each lead their own way",
        Does::If { .. } => "Goes one way where a condition holds, and another where it does not",
        Does::Set { .. } => "Sets or adds to a variable that conditions and scripts read",
        Does::Told { .. } => "Tells a word to the scripts of whoever plays the story",
        Does::Staged { .. } => "Plays a cutscene of the scene, and goes on once it is over",
        Does::Jump { .. } => "Goes on at the beginning of another story",
        Does::Chance { .. } => "Goes one of several ways, chosen by chance",
    }
}

const fn among(does: &Does) -> &'static str {
    match does {
        Does::Talk { .. } | Does::Question { .. } => "Said",
        Does::If { .. } | Does::Jump { .. } | Does::Chance { .. } => "Where it goes",
        Does::Set { .. } | Does::Told { .. } | Does::Staged { .. } => "What it does",
    }
}

fn offered(does: &Does) -> Offered<'static> {
    Offered {
        title: kind_of(does),
        among: among(does),
        also_called: does.called(),
        says: says(does),
        colour: colour_among(does),
    }
}

pub fn show(ui: &Ui, bench: &mut Bench, canvas: &Canvas, mut adding: Adding) -> Option<Adding> {
    let mut could = could_be_added(adding.end.as_ref());

    let offers: Vec<Offered<'_>> = could.iter().map(offered).collect();
    let at = adding.at.unwrap_or_else(|| canvas.middle());

    let went = adding::show(
        ui,
        (canvas, at),
        &mut adding.search,
        &offers,
        |ui, rect, at| {
            ui.painter().rect_filled(rect, look::NESTED, look::INPUT);
            icon_of(&could[at]).paint(ui.painter(), rect.center(), look::QUIET);
        },
    );

    match went {
        Went::Took(taken) => {
            bench.adds_to_the_story(could.swap_remove(taken), at, adding.end.as_ref());

            None
        }

        Went::Closed => None,
        Went::On => Some(adding),
    }
}
