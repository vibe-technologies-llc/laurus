use std::cmp::Reverse;

use egui::{
    Align2, Color32, FontId, Frame, Id as Salt, Key, Label, Modal, Modifiers, Rect, Response,
    RichText, Role, ScrollArea, Sense, Ui, Vec2, vec2,
};

use super::Canvas;
use crate::{
    aloud,
    look::{self, Marked},
    palette::sought::matched,
};

const LINE: f32 = 32.0;
const WIDE: f32 = 300.0;
const HIGHEST: f32 = 320.0;
const A_PICTURE: f32 = 26.0;
const ROOM_FOR_WHAT_IT_DOES: f32 = 50.0;
pub const SOUGHT: &str = "Search for a node";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub sought: String,
    stands_on: usize,
}

pub struct Offered<'a> {
    pub title: &'a str,
    pub among: &'a str,
    pub also_called: &'a str,
    pub says: &'a str,
    pub colour: Color32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    On,
    Closed,
    Took(usize),
}

fn found(offers: &[Offered<'_>], sought: &str) -> Vec<usize> {
    let sought = sought.trim().to_lowercase();
    let mut found: Vec<(i32, usize)> = offers
        .iter()
        .enumerate()
        .filter_map(|(at, offered)| {
            let aside = format!("{} {} {}", offered.also_called, offered.among, offered.says);

            Some((matched(offered.title, &aside, &sought)?.score, at))
        })
        .collect();

    if !sought.is_empty() {
        found.sort_by_key(|(score, _)| Reverse(*score));
    }

    found.into_iter().map(|(_, at)| at).collect()
}

fn hears_the_keys(ui: &Ui, stands_on: &mut usize, count: usize) -> (bool, bool) {
    let pressed = |key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
    let steps = [
        (Key::ArrowDown, 1),
        (Key::ArrowUp, -1),
        (Key::PageDown, 6),
        (Key::PageUp, -6),
    ]
    .into_iter()
    .map(|(key, by)| pressed(key) as i32 * by)
    .sum::<i32>();

    if steps != 0
        && let Some(next) = aloud::after(count, Some(*stands_on), steps)
    {
        *stands_on = next;
    }

    (pressed(Key::Enter) > 0, steps != 0)
}

fn row(
    ui: &mut Ui,
    offered: &Offered<'_>,
    stands_here: bool,
    pictures: impl FnOnce(&Ui, Rect),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::click());

    look::band(
        ui,
        &response,
        if stands_here {
            Marked::Foremost
        } else {
            Marked::Not
        },
    );
    look::named(
        ui,
        &response,
        &format!("{}, {}. {}", offered.title, offered.among, offered.says),
    );

    let within = rect.shrink2(vec2(look::GAP, 0.0));
    let pictured = Rect::from_center_size(
        within.left_center() + vec2(A_PICTURE * 0.5, 0.0),
        Vec2::splat(A_PICTURE),
    );

    pictures(ui, pictured);

    let words = within.with_min_x(pictured.max.x + look::PAD);
    let aside = ui.painter().text(
        words.right_center(),
        Align2::RIGHT_CENTER,
        offered.among,
        FontId::proportional(look::SMALL_TYPE),
        offered.colour.gamma_multiply(0.8),
    );

    look::name(
        ui,
        words.with_max_x(aside.min.x - look::GAP),
        offered.title,
        look::TEXT,
    );

    response
}

pub fn show(
    ui: &Ui,
    (canvas, at): (&Canvas, [f32; 2]),
    search: &mut Search,
    offers: &[Offered<'_>],
    mut pictures: impl FnMut(&Ui, Rect, usize),
) -> Went {
    let id = Salt::unique("adding a node");
    let room = ui.ctx().content_rect().shrink(look::PAD);
    let size = vec2(
        WIDE.min(room.width()),
        HIGHEST.min(room.height() - look::SECTION),
    );

    let corner = canvas.shown(at).clamp(
        room.min,
        (room.max - size - vec2(look::INDENT, look::INDENT)).max(room.min),
    );
    let area =
        Modal::default_area(id).anchor(Align2::LEFT_TOP, corner - ui.ctx().content_rect().min);

    let shown = Modal::new(id)
        .area(area)
        .frame(Frame::window(&ui.ctx().global_style()).inner_margin(look::GAP))
        .backdrop_color(Color32::from_black_alpha(48))
        .show(ui.ctx(), |ui| {
            ui.set_width(size.x - 2.0 * look::GAP);
            ui.spacing_mut().item_spacing.y = 0.0;

            let shown_before = found(offers, &search.sought).len();
            let (is_taken, is_stepped) = hears_the_keys(ui, &mut search.stands_on, shown_before);
            let sought = search.sought.clone();
            let field = look::search(ui, &mut search.sought, ui.available_width());

            look::named_as(ui, &field, Role::SearchInput, SOUGHT);
            field.request_focus();

            if search.sought != sought {
                search.stands_on = 0;
            }

            let rows = found(offers, &search.sought);
            let mut taken = None;

            ui.add_space(look::SMALL);

            ScrollArea::vertical()
                .max_height(size.y - ROOM_FOR_WHAT_IT_DOES - look::SECTION)
                .auto_shrink(false)
                .show(ui, |ui| {
                    for (place, at) in rows.iter().copied().enumerate() {
                        let stands_here = place == search.stands_on;

                        let response = row(ui, &offers[at], stands_here, |ui, rect| {
                            pictures(ui, rect, at);
                        });

                        if stands_here && is_stepped {
                            response.scroll_to_me(None);
                        }

                        if response.hovered()
                            && ui.input(|input| input.pointer.delta() != Vec2::ZERO)
                        {
                            search.stands_on = place;
                        }

                        if response.clicked() || stands_here && is_taken {
                            taken = Some(at);
                        }
                    }
                });

            let stood_on = rows.get(search.stands_on).map(|at| &offers[*at]);
            let said = stood_on.map_or("No node is called that or does that", |offered| {
                offered.says
            });

            ui.add_space(look::SMALL);
            ui.allocate_ui(
                vec2(ui.available_width(), ROOM_FOR_WHAT_IT_DOES - look::SMALL),
                |ui| {
                    ui.set_min_height(ROOM_FOR_WHAT_IT_DOES - look::SMALL);
                    ui.add(Label::new(RichText::new(said).small().color(look::QUIET)).wrap());
                },
            );

            let stands_on = stood_on.map(|offered| format!("{}. {}", offered.title, offered.says));

            aloud::says(ui, "the node stood on", &stands_on.unwrap_or_default());

            taken
        });

    match shown.inner {
        Some(taken) => Went::Took(taken),
        None if shown.should_close() => Went::Closed,
        None => Went::On,
    }
}
