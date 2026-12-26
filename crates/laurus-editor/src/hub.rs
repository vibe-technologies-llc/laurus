use std::{path::Path, sync::Arc};

use egui::{Align, Button, Label, Layout, RichText, ScrollArea, Ui, vec2};
use laurus_runtime::{Samples, Template};

use crate::{
    bench::{Ask, Bench},
    glyph::Icon,
    look,
    memory::Visit,
};

mod album;
mod card;
pub mod history;
mod likeness;
pub mod shelf;
mod template;

pub use album::{Album, Portrayed, picture_of_a_scene};
pub(crate) use card::CARD;
use card::Card;
#[cfg(test)]
pub use card::{NO_PICTURE, OPENS_THE_LATEST};
pub use card::{by_its_end, from_home};
use history::{Histories, Standing};
use shelf::Shelf;
pub use template::template;

pub const TEMPLATES: [(Template, &str, &str, Icon); 5] = [
    (
        Template::Empty,
        "Empty",
        "A sky, a view and plain shapes",
        Icon::Scene,
    ),
    (
        Template::Walk,
        "Walk",
        "A lit ground and a person who walks",
        Icon::Person,
    ),
    (
        Template::Flat,
        "Flat",
        "A level from the side, with coins",
        Icon::Tiles,
    ),
    (
        Template::Several,
        "Several",
        "Two players: a host and who joins",
        Icon::Talk,
    ),
    (
        Template::Plugin,
        "Plugin",
        "A part and a verb of its own in Rust",
        Icon::Part,
    ),
];
pub const BEGINS: &str = "Begin a project";
pub const MAKES_A_MOD: &str = "Make a mod of a game…";
const OF_A_MOD: &str = "Changes and additions to a finished game that takes mods";
pub const OPENED_BEFORE: &str = "Recent projects";
pub const OPENS_ANOTHER: &str = "Open…";
pub const IS_GONE: &str = "Folder not found";

pub const WELCOMES: &str = "Welcome to Laurus";

const WIDEST: f32 = 1200.0;

pub struct Hub {
    cards: Vec<Card>,
    histories: Histories,
    shelf: Shelf,
}

pub fn takes_off(name: &str) -> String {
    format!("Remove {name} from the list")
}

fn begins_anew(ui: &mut Ui, (across, card): (usize, f32), asks: &mut Vec<Ask>) {
    let projects =
        TEMPLATES.map(|(this, name, said, icon)| (Ask::NewProject(this), icon, name, said));
    let offered: Vec<_> = projects
        .into_iter()
        .chain([(Ask::NewMod, Icon::Pack, MAKES_A_MOD, OF_A_MOD)])
        .collect();

    for (row, offered) in offered.chunks(across).enumerate() {
        if row > 0 {
            ui.add_space(look::SPACE);
        }

        ui.horizontal_top(|ui| {
            for (asked, icon, name, said) in offered {
                if template(ui, (card, false), *icon, name, said).clicked() {
                    asks.push(asked.clone());
                }
            }
        });
    }
}

fn heading(ui: &mut Ui, said: &str) {
    ui.add_space(look::SPACE);
    ui.label(look::title(said).size(look::HEADING));
    ui.add_space(look::PAD);
}

impl Hub {
    pub fn of(
        visits: &[Visit],
        album: &Album,
        (samples, copied_into): (&Arc<Samples>, Option<&Path>),
        bench: &Bench,
    ) -> Self {
        let mut cards: Vec<Card> = visits
            .iter()
            .filter_map(|visit| Card::of(visit, album, bench))
            .collect();

        let folders = cards
            .iter()
            .filter(|card| !card.is_gone)
            .map(|card| card.folder.clone())
            .collect();
        let histories = bench
            .tried(Histories::of(folders, bench.answers_git_at_once))
            .unwrap_or_else(|| {
                for card in cards.iter_mut().filter(|card| !card.is_gone) {
                    card.standing = Some(Standing::Unreadable);
                }

                Histories::nowhere()
            });

        let shelf = Shelf::of(samples, copied_into, bench);

        Self {
            cards,
            histories,
            shelf,
        }
    }

    pub fn looks_again(&mut self) {
        self.histories.looks_again();
        self.shelf.looks_again();
    }

    #[cfg(test)]
    pub fn standing_of(&self, folder: &Path) -> Option<&Standing> {
        self.cards
            .iter()
            .find(|card| card.folder == folder)?
            .standing
            .as_ref()
    }

    fn hears_of_the_histories(&mut self) {
        for (folder, standing) in self.histories.hears() {
            if let Some(card) = self.cards.iter_mut().find(|card| card.folder == folder) {
                card.standing = Some(standing);
            }
        }
    }

    pub fn takes_off(&mut self, folder: &Path) {
        self.cards.retain(|card| card.folder != folder);
    }

    pub fn show(&mut self, ui: &mut Ui, asks: &mut Vec<Ask>) {
        self.hears_of_the_histories();

        let whole = ui.available_rect_before_wrap();
        let sheet = whole.shrink2(vec2(look::GUTTER, 0.0));

        ui.painter().rect_filled(whole, 0.0, look::UNDER_ALL);
        ui.painter().rect_filled(sheet, 0.0, look::PANEL);

        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let room = ui.available_width();
            let width = (room - 4.0 * look::INDENT).clamp(0.0, WIDEST).round();

            let aside = ((room - width) / 2.0).round();

            ui.add_space(look::SECTION);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(aside);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing = vec2(look::SPACE, 0.0);
                    self.shown_within(ui, width, asks);
                });
            });
            ui.add_space(look::SECTION);
        });

        look::rounds_off(ui.painter(), sheet, look::SHEET, look::UNDER_ALL);
    }

    fn title(&self, ui: &mut Ui, asks: &mut Vec<Ask>) {
        let (said, line) = if self.cards.is_empty() {
            (
                WELCOMES,
                "Begin a project from a template, open one, or look around in a sample.",
            )
        } else {
            (OPENED_BEFORE, "")
        };

        ui.horizontal(|ui| {
            ui.add(Label::new(look::title(said).size(look::DISPLAY)).truncate());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = Button::new((Icon::Folder.atom(), OPENS_ANOTHER));

                if ui
                    .add(button)
                    .on_hover_text("A project or a scene not on the list")
                    .clicked()
                {
                    asks.push(Ask::Open);
                }
            });
        });

        if !line.is_empty() {
            ui.label(RichText::new(line).color(look::QUIET));
        }

        ui.add_space(look::SPACE);
    }

    fn shown_within(&mut self, ui: &mut Ui, width: f32, asks: &mut Vec<Ask>) {
        let across = ((width + look::SPACE) / (CARD + look::SPACE))
            .floor()
            .max(1.0);
        let card = ((width + look::SPACE) / across - look::SPACE).floor();

        self.title(ui, asks);

        let leads = self.cards.first().is_some_and(|first| !first.is_gone);
        let (first, rest) = self.cards.split_at_mut(usize::from(leads));

        for one in first {
            one.show_first(ui, width, asks);
            ui.add_space(look::SPACE);
        }

        for row in rest.chunks_mut(across as usize) {
            ui.horizontal_top(|ui| {
                for one in row {
                    one.show(ui, card, asks);
                }
            });
            ui.add_space(look::SPACE);
        }

        heading(ui, BEGINS);
        begins_anew(ui, (across as usize, card), asks);

        self.shelf.show(ui, (across as usize, card), asks);
    }
}

#[cfg(test)]
mod tests {
    use egui::{Context, FontId, Pos2, RawInput, Rect, vec2};

    use super::{CARD, TEMPLATES};
    use crate::look;

    const HIGH_AS_A_LINE: f32 = 20.0;
    const TOO_LONG_FOR_A_CARD: &str = "A sky, a view and all of the plain shapes to build with";

    fn cut_short_on_the_narrowest_card<'a>(lines: &[&'a str]) -> Vec<&'a str> {
        let context = Context::default();
        let mut cut = Vec::new();

        look::dressed(&context);

        let mut output = context.run_ui(RawInput::default(), |ui| {
            let across = CARD - 2.0 * look::SPACE;
            let line = Rect::from_min_size(Pos2::ZERO, vec2(across, HIGH_AS_A_LINE));
            let font = FontId::proportional(look::SMALL_TYPE);

            cut = lines
                .iter()
                .copied()
                .filter(|said| look::said_in(ui, line, said, look::QUIET, font.clone()))
                .collect();
        });

        output.textures_delta.clear();

        cut
    }

    #[test]
    fn what_a_card_of_a_beginning_says_is_read_whole_on_the_narrowest_one() {
        let said = TEMPLATES.map(|(_, _, said, _)| said);

        let cut = cut_short_on_the_narrowest_card(&said);
        let of_a_long_one = cut_short_on_the_narrowest_card(&[TOO_LONG_FOR_A_CARD]);

        assert_eq!(cut, Vec::<&str>::new());
        assert_eq!(of_a_long_one, [TOO_LONG_FOR_A_CARD]);
    }
}
