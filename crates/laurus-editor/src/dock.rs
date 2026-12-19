use egui::{Color32, Frame, Margin, Stroke, Ui, Visuals, WidgetText};
use egui_tiles::{
    Behavior, Container, SimplificationOptions, TabState, TileId, Tiles, Tree, UiResponse,
};

use crate::{
    bench::Bench,
    look,
    panels::{
        files::Files,
        inspector, messages,
        tree::Tree as Entities,
        viewport::{Sight, Viewport},
    },
};

const HEIGHT_OF_THE_TABS: f32 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Entities,
    View,
    Parts,
    Files,
    Messages,
}

impl Pane {
    pub const ALL: [Self; 5] = [
        Self::Entities,
        Self::View,
        Self::Parts,
        Self::Files,
        Self::Messages,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Entities => "entities",
            Self::View => "view",
            Self::Parts => "parts",
            Self::Files => "files",
            Self::Messages => "messages",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|pane| pane.word() == word)
    }
}

#[derive(Default)]
pub struct Panels {
    pub entities: Entities,
    pub viewport: Viewport,
    pub files: Files,
}

pub struct Shown<'a, 'b> {
    pub bench: &'a mut Bench,
    pub panels: &'a mut Panels,
    pub sight: Option<&'a Sight<'b>>,
}

pub fn laid_out() -> Tree<Pane> {
    let mut tiles = Tiles::default();

    let entities = tiles.insert_pane(Pane::Entities);
    let view = tiles.insert_pane(Pane::View);
    let parts = tiles.insert_pane(Pane::Parts);
    let files = tiles.insert_pane(Pane::Files);
    let messages = tiles.insert_pane(Pane::Messages);

    let below = tiles.insert_tab_tile(vec![files, messages]);
    let middle = tiles.insert_vertical_tile(vec![view, below]);
    let all = tiles.insert_horizontal_tile(vec![entities, middle, parts]);

    share(&mut tiles, middle, &[(view, 3.4), (below, 1.0)]);
    share(
        &mut tiles,
        all,
        &[(entities, 0.85), (middle, 3.6), (parts, 1.15)],
    );

    dock_of(all, tiles)
}

pub fn dock_of(root: TileId, tiles: Tiles<Pane>) -> Tree<Pane> {
    Tree::new(egui::Id::unique("dock"), root, tiles)
}

fn share(tiles: &mut Tiles<Pane>, within: TileId, shares: &[(TileId, f32)]) {
    if let Some(egui_tiles::Tile::Container(Container::Linear(line))) = tiles.get_mut(within) {
        for (tile, share) in shares {
            line.shares.set_share(*tile, *share);
        }
    }
}

impl Behavior<Pane> for Shown<'_, '_> {
    fn pane_ui(&mut self, ui: &mut Ui, _: TileId, pane: &mut Pane) -> UiResponse {
        if *pane == Pane::View {
            self.panels.viewport.show(ui, self.bench, self.sight);

            return UiResponse::None;
        }

        Frame::new()
            .fill(look::PANEL)
            .inner_margin(Margin::same(6))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());

                match pane {
                    Pane::Entities => self.panels.entities.show(ui, self.bench),
                    Pane::Parts => inspector::show(ui, self.bench),
                    Pane::Messages => messages::show(ui, &self.bench.messages),
                    Pane::View => {}

                    Pane::Files => {
                        if let Some(found) = self.panels.files.show(ui, self.bench) {
                            self.panels.viewport.places_in_the_middle(found);
                        }
                    }
                }
            });

        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText {
        look::spoken(pane.word()).into()
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..SimplificationOptions::default()
        }
    }

    fn tab_bar_height(&self, _: &egui::Style) -> f32 {
        HEIGHT_OF_THE_TABS
    }

    fn gap_width(&self, _: &egui::Style) -> f32 {
        2.0
    }

    fn tab_bar_color(&self, _: &Visuals) -> Color32 {
        look::UNDER_ALL
    }

    fn tab_bg_color(&self, _: &Visuals, _: &Tiles<Pane>, _: TileId, state: &TabState) -> Color32 {
        if state.active {
            look::PANEL
        } else {
            look::UNDER_ALL
        }
    }

    fn tab_text_color(&self, _: &Visuals, _: &Tiles<Pane>, _: TileId, state: &TabState) -> Color32 {
        if state.active {
            look::TEXT
        } else {
            look::QUIET
        }
    }

    fn tab_outline_stroke(&self, _: &Visuals, _: &Tiles<Pane>, _: TileId, _: &TabState) -> Stroke {
        Stroke::NONE
    }

    fn tab_bar_hline_stroke(&self, _: &Visuals) -> Stroke {
        Stroke::NONE
    }
}
