use egui::{Align2, Context, FontId, Key, Modifiers, Rect, ScrollArea, Sense, Ui, vec2};

use crate::{
    bench::Bench,
    document::{Document, OfTheDeeds},
    look::{self, Marked},
    popup,
};

pub const NAMED: &str = "Go back to";
pub const AS_IT_WAS_OPENED: &str = "As the scene was opened";
pub const BEFORE_THESE: &str = "Before all of these";
const PAGE: isize = 8;
const NOW: &str = "now";
const SAVED: &str = "saved";

#[derive(Default)]
pub struct Deeds {
    is_open: bool,
    stands_on: usize,
    scrolls: bool,
}

fn said(listed: &OfTheDeeds<'_>, document: &Document) -> String {
    listed.named.map_or_else(
        || {
            if document.forgot_deeds() {
                BEFORE_THESE.to_owned()
            } else {
                AS_IT_WAS_OPENED.to_owned()
            }
        },
        str::to_owned,
    )
}

fn told(said: &str, listed: &OfTheDeeds<'_>) -> String {
    let done = if listed.is_done { "done" } else { "undone" };
    let present = if listed.is_present {
        ", where the scene stands"
    } else {
        ""
    };
    let saved = if listed.is_saved { ", saved" } else { "" };

    format!("{said}, {done}{present}{saved}")
}

impl Deeds {
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn opens(&mut self, bench: &Bench) {
        let Some(document) = &bench.document else {
            return;
        };

        *self = Self {
            is_open: true,
            stands_on: document.how_many_deeds(),
            scrolls: true,
        };
    }

    pub fn closes(&mut self) {
        *self = Self::default();
    }

    fn hears_the_keys(&mut self, ui: &Ui, deeds: &[OfTheDeeds<'_>]) -> Option<usize> {
        let pressed = |key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
        let steps = [
            (Key::ArrowDown, 1),
            (Key::ArrowUp, -1),
            (Key::PageDown, PAGE),
            (Key::PageUp, -PAGE),
            (Key::End, deeds.len() as isize),
            (Key::Home, -(deeds.len() as isize)),
        ]
        .into_iter()
        .map(|(key, by)| pressed(key) as isize * by)
        .sum::<isize>();

        let at = deeds
            .iter()
            .position(|listed| listed.deeds_done == self.stands_on)
            .or_else(|| deeds.iter().position(|listed| listed.is_present))
            .unwrap_or_default();
        let at = (at as isize + steps).clamp(0, deeds.len().saturating_sub(1) as isize) as usize;
        let stands_on = deeds.get(at)?.deeds_done;

        self.scrolls |= steps != 0;
        self.stands_on = stands_on;

        (pressed(Key::Enter) > 0).then_some(stands_on)
    }

    fn rows(
        &mut self,
        ui: &mut Ui,
        high: f32,
        deeds: &[OfTheDeeds<'_>],
        document: &Document,
    ) -> Option<usize> {
        let mut chosen = None;
        let mut scroll = ScrollArea::vertical()
            .id_salt("deeds")
            .max_height(high)
            .auto_shrink([false, true]);

        ui.spacing_mut().item_spacing.y = 0.0;

        if std::mem::take(&mut self.scrolls) {
            let at = deeds
                .iter()
                .position(|listed| listed.deeds_done == self.stands_on)
                .unwrap_or_default();
            let offset = at as f32 * look::ROW - (high - look::ROW) * 0.5;

            scroll = scroll.vertical_scroll_offset(offset.max(0.0));
        }

        scroll.show_rows(ui, look::ROW, deeds.len(), |ui, rows| {
            for listed in &deeds[rows] {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::click());
                let marked = if listed.deeds_done == self.stands_on {
                    Marked::Foremost
                } else {
                    Marked::Not
                };
                let said = said(listed, document);

                look::band(ui, &response, marked);
                look::named(ui, &response, &told(&said, listed));
                paint(ui, rect, &said, listed);

                if response.clicked() {
                    chosen = Some(listed.deeds_done);
                }
            }
        });

        chosen
    }

    pub fn show(&mut self, context: &Context, bench: &mut Bench) {
        if !self.is_open {
            return;
        }

        let Some(document) = &bench.document else {
            self.closes();

            return;
        };
        let deeds = document.deeds();

        let modal = popup::over_the_bar(context, NAMED, |ui, room| {
            let entered = self.hears_the_keys(ui, &deeds);

            self.rows(ui, room.high, &deeds, document).or(entered)
        });
        let closes = modal.should_close();
        let chosen = modal.inner;

        if let Some(deeds_done) = chosen {
            self.closes();
            bench.goes_back_to(deeds_done);
        } else if closes {
            self.closes();
        }
    }
}

fn paint(ui: &Ui, rect: Rect, said: &str, listed: &OfTheDeeds<'_>) {
    let within = rect.shrink2(vec2(look::SPACE, 0.0));
    let colour = if listed.is_done {
        look::TEXT
    } else {
        look::DIM
    };
    let tags: Vec<&str> = [(listed.is_present, NOW), (listed.is_saved, SAVED)]
        .into_iter()
        .filter_map(|(is_so, tag)| is_so.then_some(tag))
        .collect();
    let tags = tags.join(", ");

    let shown = ui.painter().text(
        within.right_center(),
        Align2::RIGHT_CENTER,
        tags,
        FontId::proportional(look::SMALL_TYPE),
        look::QUIET,
    );

    look::name(
        ui,
        within.with_max_x(shown.left() - look::SPACE),
        said,
        colour,
    );
}

#[cfg(test)]
mod tests;
