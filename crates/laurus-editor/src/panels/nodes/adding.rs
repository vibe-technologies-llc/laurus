use egui::{
    Color32, FontId, Id as Salt, Key, Label, Modal, Modifiers, Rect, RichText, ScrollArea, Sense,
    Ui, Vec2, pos2, vec2,
};
use laurus_scene::nodes::{Nodes, Sort};

use super::{colour_among, icon_of, pictured::Pictures};
use crate::{
    aloud,
    bench::Bench,
    look::{self, Marked},
    noding::{Adding, could_be_added},
    palette::sought::matched,
    panels::canvas::Canvas,
};

const LINE: f32 = 32.0;
const WIDE: f32 = 300.0;
const HIGHEST: f32 = 320.0;
const A_PICTURE: f32 = 26.0;
const ROOM_FOR_WHAT_IT_DOES: f32 = 50.0;
pub const SOUGHT: &str = "Search for a node";

pub enum Went {
    On(Adding),
    Closed,
}

impl Went {
    pub const fn is_closed(&self) -> bool {
        matches!(self, Self::Closed)
    }

    pub fn goes_on(self) -> Option<Adding> {
        match self {
            Self::On(adding) => Some(adding),
            Self::Closed => None,
        }
    }
}

fn found(offers: &[Sort], sought: &str) -> Vec<Sort> {
    let sought = sought.trim().to_lowercase();
    let mut found: Vec<(i32, Sort)> = offers
        .iter()
        .filter_map(|sort| {
            let about = sort.about();
            let aside = format!("{} {} {}", about.name, about.among, about.says);

            Some((matched(about.title, &aside, &sought)?.score, *sort))
        })
        .collect();

    if !sought.is_empty() {
        found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    }

    found.into_iter().map(|(_, sort)| sort).collect()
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

fn row(ui: &mut Ui, sort: Sort, stands_here: bool, shown: &mut Pictures) -> egui::Response {
    let about = sort.about();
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
        &format!("{}, {}. {}", about.title, about.among, about.says),
    );

    let within = rect.shrink2(vec2(look::GAP, 0.0));
    let pictured = Rect::from_center_size(
        within.left_center() + vec2(A_PICTURE * 0.5, 0.0),
        Vec2::splat(A_PICTURE),
    );

    pictures(ui, pictured, sort, shown);

    let words = within.with_min_x(pictured.max.x + look::PAD);
    let aside = ui.painter().text(
        words.right_center(),
        egui::Align2::RIGHT_CENTER,
        about.among,
        FontId::proportional(look::SMALL_TYPE),
        colour_among(sort).gamma_multiply(0.8),
    );

    look::name(
        ui,
        words.with_max_x(aside.min.x - look::GAP),
        about.title,
        look::TEXT,
    );

    response
}

pub fn show(
    ui: &Ui,
    (bench, pictures): (&mut Bench, &mut Pictures),
    here: &Nodes,
    canvas: &Canvas,
    mut adding: Adding,
) -> Went {
    let is_within_a_group = !bench.noding.within.is_empty();
    let offers = adding.offers.take().unwrap_or_else(|| {
        could_be_added(
            bench.noding.making,
            here,
            is_within_a_group,
            adding.end.as_ref(),
        )
    });

    let id = Salt::unique("adding a node");
    let room = ui.ctx().content_rect().shrink(look::PAD);
    let at = adding.at.unwrap_or_else(|| canvas.middle());
    let size = vec2(
        WIDE.min(room.width()),
        HIGHEST.min(room.height() - look::SECTION),
    );

    let corner = canvas.shown(at).clamp(
        room.min,
        (room.max - size - vec2(look::INDENT, look::INDENT)).max(room.min),
    );
    let area = Modal::default_area(id)
        .anchor(egui::Align2::LEFT_TOP, corner - ui.ctx().content_rect().min);

    let shown = Modal::new(id)
        .area(area)
        .frame(egui::Frame::window(&ui.ctx().global_style()).inner_margin(look::GAP))
        .backdrop_color(Color32::from_black_alpha(48))
        .show(ui.ctx(), |ui| {
            ui.set_width(size.x - 2.0 * look::GAP);
            ui.spacing_mut().item_spacing.y = 0.0;

            let shown_before = found(&offers, &adding.sought).len();
            let (is_taken, is_stepped) = hears_the_keys(ui, &mut adding.stands_on, shown_before);
            let sought = adding.sought.clone();
            let field = look::search(ui, &mut adding.sought, ui.available_width());

            look::named_as(ui, &field, egui::Role::SearchInput, SOUGHT);
            field.request_focus();

            if adding.sought != sought {
                adding.stands_on = 0;
            }

            let sorts = found(&offers, &adding.sought);
            let mut taken = None;

            ui.add_space(look::SMALL);

            ScrollArea::vertical()
                .max_height(size.y - ROOM_FOR_WHAT_IT_DOES - look::SECTION)
                .auto_shrink(false)
                .show(ui, |ui| {
                    for (at, sort) in sorts.iter().enumerate() {
                        let stands_here = at == adding.stands_on;
                        let response = row(ui, *sort, stands_here, pictures);

                        if stands_here && is_stepped {
                            response.scroll_to_me(None);
                        }

                        if response.hovered()
                            && ui.input(|input| input.pointer.delta() != Vec2::ZERO)
                        {
                            adding.stands_on = at;
                        }

                        if response.clicked() || stands_here && is_taken {
                            taken = Some(*sort);
                        }
                    }
                });

            let said = sorts
                .get(adding.stands_on)
                .map_or("No node is called that or does that", |sort| {
                    sort.about().says
                });

            ui.add_space(look::SMALL);
            ui.allocate_ui(
                vec2(ui.available_width(), ROOM_FOR_WHAT_IT_DOES - look::SMALL),
                |ui| {
                    ui.set_min_height(ROOM_FOR_WHAT_IT_DOES - look::SMALL);
                    ui.add(Label::new(RichText::new(said).small().color(look::QUIET)).wrap());
                },
            );

            let stands_on = sorts
                .get(adding.stands_on)
                .map(|sort| format!("{}. {}", sort.about().title, sort.about().says));

            aloud::says(ui, "the node stood on", &stands_on.unwrap_or_default());

            taken
        });

    if let Some(sort) = shown.inner {
        bench.adds_a_node(sort, at, adding.end.as_ref());

        return Went::Closed;
    }

    if shown.should_close() {
        return Went::Closed;
    }

    adding.offers = Some(offers);
    Went::On(adding)
}
