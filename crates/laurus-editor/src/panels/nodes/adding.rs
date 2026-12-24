use egui::{Color32, Rect, Ui, pos2};
use laurus_scene::nodes::{Nodes, Sort};

use super::{colour_among, icon_of, pictured::Pictures};
use crate::{
    bench::Bench,
    look,
    noding::{Adding, could_be_added},
    panels::canvas::{
        Canvas,
        adding::{self, Offered, Went},
    },
};

pub fn pictures(ui: &Ui, rect: Rect, sort: Sort, pictures: &mut Pictures) {
    match pictures.of_a_sort(sort, rect.width() * ui.ctx().pixels_per_point()) {
        Some(texture) => {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

            ui.painter().image(texture, rect, whole, Color32::WHITE);
        }

        None => {
            ui.painter().rect_filled(rect, look::NESTED, look::INPUT);
            icon_of(sort).paint(ui.painter(), rect.center(), look::QUIET);
        }
    }
}

fn offered(sort: Sort) -> Offered<'static> {
    let about = sort.about();

    Offered {
        title: about.title,
        among: about.among,
        also_called: about.name,
        says: about.says,
        colour: colour_among(sort),
    }
}

pub fn show(
    ui: &Ui,
    (bench, shown): (&mut Bench, &mut Pictures),
    here: &Nodes,
    canvas: &Canvas,
    mut adding: Adding,
) -> Option<Adding> {
    let is_within_a_group = !bench.noding.within.is_empty();
    let sorts = adding.offers.take().unwrap_or_else(|| {
        could_be_added(
            bench.noding.making,
            here,
            is_within_a_group,
            adding.end.as_ref(),
        )
    });

    let at = adding.at.unwrap_or_else(|| canvas.middle());
    let offers: Vec<Offered<'_>> = sorts.iter().map(|sort| offered(*sort)).collect();

    let went = adding::show(
        ui,
        (canvas, at),
        &mut adding.search,
        &offers,
        |ui, rect, at| pictures(ui, rect, sorts[at], shown),
    );

    match went {
        Went::Took(taken) => {
            bench.adds_a_node(sorts[taken], at, adding.end.as_ref());

            None
        }

        Went::Closed => None,

        Went::On => {
            adding.offers = Some(sorts);

            Some(adding)
        }
    }
}
