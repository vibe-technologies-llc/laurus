use egui::{
    Align2, Color32, CursorIcon, FontId, Frame, HighlightState, Id, Margin, Response, Role, Sense,
    Stroke, Ui, Vec2, Visuals, WidgetInfo, WidgetText, vec2,
};
use egui_tiles::{
    Behavior, Container, SimplificationOptions, TabState, TileId, Tiles, Tree, UiResponse,
};

use crate::{
    bench::Bench,
    glyph::Icon,
    look,
    panels::{
        costs::Costs,
        files::Files,
        graph::Graph,
        inspector, messages,
        tree::Tree as Entities,
        viewport::{Sight, Viewport},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Entities,
    View,
    Parts,
    Files,
    Messages,
    Costs,
    Graph,
}

impl Pane {
    pub const ALL: [Self; 7] = [
        Self::Entities,
        Self::View,
        Self::Parts,
        Self::Files,
        Self::Messages,
        Self::Costs,
        Self::Graph,
    ];

    const fn title(self) -> (&'static str, Icon) {
        match self {
            Self::Entities => ("Entities", Icon::Tree),
            Self::View => ("Viewport", Icon::Viewport),
            Self::Parts => ("Inspector", Icon::Inspector),
            Self::Files => ("Files", Icon::Folder),
            Self::Messages => ("Messages", Icon::Messages),
            Self::Costs => ("Costs", Icon::Costs),
            Self::Graph => ("Graph", Icon::Graph),
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::Entities => "entities",
            Self::View => "view",
            Self::Parts => "parts",
            Self::Files => "files",
            Self::Messages => "messages",
            Self::Costs => "costs",
            Self::Graph => "graph",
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
    pub costs: Costs,
    pub graph: Graph,
}

pub struct Shown<'a, 'b> {
    pub bench: &'a mut Bench,
    pub panels: &'a mut Panels,
    pub sight: Option<&'a Sight<'b>>,
}

pub fn laid_out(size: Vec2) -> Tree<Pane> {
    let mut tiles = Tiles::default();

    let entities = tiles.insert_pane(Pane::Entities);
    let view = tiles.insert_pane(Pane::View);
    let parts = tiles.insert_pane(Pane::Parts);
    let files = tiles.insert_pane(Pane::Files);
    let messages = tiles.insert_pane(Pane::Messages);
    let costs = tiles.insert_pane(Pane::Costs);
    let graph = tiles.insert_pane(Pane::Graph);

    let below = tiles.insert_tab_tile(vec![files, messages, costs, graph]);
    let middle = tiles.insert_vertical_tile(vec![view, below]);
    let all = tiles.insert_horizontal_tile(vec![entities, middle, parts]);

    let left = (size.x * 0.17).clamp(168.0, 300.0);
    let right = (size.x * 0.26).clamp(252.0, 416.0);
    let pitch = look::ROW + look::TIGHT;
    let above =
        look::TAB + 2.0 * f32::from(look::INSET) + look::CONTROL + 2.0 * look::SMALL + look::GAP;

    let rows = ((size.y * 0.25 - above) / pitch).round().clamp(3.0, 9.0);
    let bottom = above + rows * pitch;

    share(
        &mut tiles,
        middle,
        &[(view, (size.y - bottom).max(bottom)), (below, bottom)],
    );
    share(
        &mut tiles,
        all,
        &[
            (entities, left),
            (middle, (size.x - left - right).max(left)),
            (parts, right),
        ],
    );

    dock_of(all, tiles)
}

pub fn dock_of(root: TileId, tiles: Tiles<Pane>) -> Tree<Pane> {
    Tree::new(egui::Id::unique("dock"), root, tiles)
}

fn share(tiles: &mut Tiles<Pane>, within: TileId, shares: &[(TileId, f32)]) {
    if let Some(egui_tiles::Tile::Container(Container::Linear(line))) = tiles.get_mut(within) {
        let average = shares.iter().map(|(_, size)| size).sum::<f32>() / shares.len() as f32;

        for (tile, size) in shares {
            line.shares.set_share(*tile, size / average);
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
            .inner_margin(Margin::same(look::INSET))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());

                match pane {
                    Pane::Entities => self.panels.entities.show(ui, self.bench),
                    Pane::Parts => inspector::show(ui, self.bench, self.sight),
                    Pane::Messages => messages::show(ui, &self.bench.messages),
                    Pane::Costs => self.panels.costs.show(ui),
                    Pane::Graph => self.panels.graph.show(ui),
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
        pane.title().0.into()
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            all_panes_must_have_tabs: true,
            ..SimplificationOptions::default()
        }
    }

    fn tab_bar_height(&self, _: &egui::Style) -> f32 {
        look::TAB
    }

    fn gap_width(&self, _: &egui::Style) -> f32 {
        look::SPLIT
    }

    fn resize_stroke(&self, _: &Ui, _: Id, state: HighlightState) -> Stroke {
        let colour = match state {
            HighlightState::Idle => look::UNDER_ALL,
            HighlightState::Hovered => look::DOWN,
            HighlightState::Active => look::ACCENT,
        };

        Stroke::new(look::SPLIT, colour)
    }

    fn tab_bar_color(&self, _: &Visuals) -> Color32 {
        look::WINDOW
    }

    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<Pane>,
        ui: &mut Ui,
        id: Id,
        tile: TileId,
        state: &TabState,
    ) -> Response {
        let (name, icon) = match tiles.get(tile) {
            Some(egui_tiles::Tile::Pane(pane)) => pane.title(),
            _ => ("Group", Icon::Panel),
        };
        let colour = if state.active {
            look::TEXT
        } else {
            look::QUIET
        };

        let title =
            ui.painter()
                .layout_no_wrap(name.to_owned(), FontId::proportional(look::BODY), colour);
        let width = look::SPACE * 2.0 + look::ICON + look::GAP + title.size().x;

        let (_, rect) = ui.allocate_space(vec2(width, ui.available_height()));
        let response = ui
            .interact(rect, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);

        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), state.active, name)
        });

        if !state.is_being_dragged {
            let paint = ui.painter();
            let fill = if response.is_pointer_button_down_on() {
                look::PRESSED
            } else if response.hovered() {
                look::HOVERED
            } else if state.active {
                look::PANEL
            } else {
                look::WINDOW
            };

            paint.rect_filled(rect, 0.0, fill);

            if state.active || response.has_focus() {
                paint.hline(
                    rect.x_range(),
                    rect.top() + look::THIN,
                    Stroke::new(look::RULE, look::ACCENT),
                );
            }

            let start = rect.left_center() + vec2(look::SPACE, 0.0);

            icon.paint(
                paint,
                start + vec2(look::ICON * 0.5, 0.0),
                if state.active { look::ACCENT } else { colour },
            );
            paint.galley(
                Align2::LEFT_CENTER
                    .anchor_size(start + vec2(look::ICON + look::GAP, 0.0), title.size())
                    .min,
                title,
                colour,
            );
        }

        response
    }
}
