use egui::{Key, Painter, Rect, Response, Role, Stroke, Ui, Vec2};
use laurus_runtime::Stage;

use crate::{
    aloud::{self, Shown, Thing},
    bench::Bench,
    camera::Camera,
    corners::Cornered,
    look,
    outlining::{
        Handle, Outlining, REACHES_A_CORNER, Reached, choose_a_corner, chosen_corner, middles,
        named, outline_of, shown,
    },
};

const ACROSS_A_CORNER: f32 = 5.0;
const ACROSS_A_MIDDLE: f32 = 3.0;

pub fn outline_there(bench: &Bench, stage: &Stage) -> Option<Cornered> {
    let standing = bench.chosen.first().and_then(|id| stage.standing_of(id));

    outline_of(bench, standing)
}

pub fn reached(ui: &Ui, pointer: Option<egui::Pos2>, is_over_it: bool) -> Reached {
    let types = ui.ctx().egui_wants_keyboard_input();

    ui.input(|input| Reached {
        pointer,
        is_over_it,
        pressed: input.pointer.primary_pressed() && !input.modifiers.alt,
        down: input.pointer.primary_down(),
        stops: !types && input.key_pressed(Key::Escape),
        snaps: input.modifiers.command,
    })
}

pub fn tells(ui: &Ui, stop: &Response, bench: &mut Bench, cornered: &Cornered, camera: &Camera) {
    let chosen = chosen_corner(bench, cornered);
    let count = cornered.corners.all().len();

    let things = cornered
        .corners
        .all()
        .iter()
        .enumerate()
        .filter_map(|(at, corner)| {
            let around = Vec2::splat(2.0 * REACHES_A_CORNER);
            let shown = Rect::from_center_size(shown(cornered, camera, *corner)?, around);

            Some(Thing {
                of: at,
                shown: Shown::At(shown),
                is: Role::Button,
                name: named(at, count),
                is_chosen: chosen == Some(at),
            })
        });

    if let Some(asked) = aloud::things(ui, stop, chosen.as_ref(), things) {
        choose_a_corner(bench, &cornered.id, asked);
    }
}

pub fn paint(
    bench: &Bench,
    outlining: &Outlining,
    cornered: &Cornered,
    (under, camera): (Option<Handle>, &Camera),
    painter: &Painter,
) {
    let chosen = chosen_corner(bench, cornered);
    let standing = outlining
        .pulls()
        .map_or(cornered.standing, |pulling| *pulling.standing());
    let corners = outlining
        .pulls()
        .map_or(&cornered.corners, |pulling| pulling.corners());

    let cornered = Cornered {
        standing,
        corners: corners.clone(),
        ..cornered.clone()
    };
    let circle = |corner, across: f32, filled, ringed| {
        if let Some(at) = shown(&cornered, camera, corner) {
            painter.circle(at, across, filled, Stroke::new(look::RULE, ringed));
        }
    };

    for (at, corner) in cornered.corners.all().iter().enumerate() {
        let (filled, ringed) = if chosen == Some(at) || under == Some(Handle::Corner(at)) {
            (look::ACCENT, look::UNDER_ALL)
        } else {
            (look::UNDER_ALL, look::ACCENT)
        };

        circle(*corner, ACROSS_A_CORNER, filled, ringed);
    }

    for (at, middle) in middles(&cornered.corners) {
        let filled = if under == Some(Handle::Middle(at)) {
            look::ACCENT
        } else {
            look::UNDER_ALL
        };

        circle(middle, ACROSS_A_MIDDLE, filled, look::ACCENT);
    }
}
