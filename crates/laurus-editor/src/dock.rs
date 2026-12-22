pub mod writing;

use egui::{
    Align2, Color32, FontId, Frame, HighlightState, Id, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, Visuals, WidgetInfo, WidgetText, vec2,
};
use egui_tiles::{
    Behavior, Container, SimplificationOptions, TabState, Tabs, TileId, Tiles, Tree, UiResponse,
};
use laurus_render::View;

use crate::{
    bench::Bench,
    dock::writing::{WhereWritten, both},
    glyph::Icon,
    look,
    panels::{
        costs::Costs,
        files::Files,
        free::Free,
        git::Git,
        graph::Graph,
        inspector, messages,
        motion::Motion,
        packs::Packs,
        profiler::Profiler,
        scripts::Writing,
        timeline::Timeline,
        tree::Tree as Entities,
        viewport::{ROOM_FOR_EVERY_CONTROL, Sight, Viewport, menus_of_the_view, tools},
    },
};

const TAB_INSET: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Entities,
    View,
    Scripts,
    Parts,
    Files,
    Git,
    Messages,
    Costs,
    Graph,
    Profiler,
    Packs,
    Free,
    Motion,
    Timeline,
}

impl Pane {
    pub const ALL: [Self; 14] = [
        Self::Entities,
        Self::View,
        Self::Scripts,
        Self::Parts,
        Self::Files,
        Self::Git,
        Self::Messages,
        Self::Costs,
        Self::Graph,
        Self::Profiler,
        Self::Packs,
        Self::Free,
        Self::Motion,
        Self::Timeline,
    ];

    const fn title(self) -> &'static str {
        match self {
            Self::Entities => "Entities",
            Self::View => "Viewport",
            Self::Scripts => "Scripts",
            Self::Parts => "Inspector",
            Self::Files => "Files",
            Self::Git => "Git",
            Self::Messages => "Messages",
            Self::Costs => "Costs",
            Self::Graph => "Graph",
            Self::Profiler => "Profiler",
            Self::Packs => "Packs",
            Self::Free => "Free assets",
            Self::Motion => "Motion",
            Self::Timeline => "Timeline",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::Entities => Icon::Hierarchy,
            Self::View => Icon::Camera,
            Self::Scripts => Icon::Script,
            Self::Parts => Icon::Adjust,
            Self::Files => Icon::Folder,
            Self::Git => Icon::Branch,
            Self::Messages => Icon::Messages,
            Self::Costs => Icon::Gauge,
            Self::Graph => Icon::States,
            Self::Profiler => Icon::Lanes,
            Self::Packs => Icon::Pack,
            Self::Free => Icon::Fetch,
            Self::Motion => Icon::Motion,
            Self::Timeline => Icon::Timeline,
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::Entities => "entities",
            Self::View => "view",
            Self::Scripts => "scripts",
            Self::Parts => "parts",
            Self::Files => "files",
            Self::Git => "git",
            Self::Messages => "messages",
            Self::Costs => "costs",
            Self::Graph => "graph",
            Self::Profiler => "profiler",
            Self::Packs => "packs",
            Self::Free => "free",
            Self::Motion => "motion",
            Self::Timeline => "timeline",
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
    pub git: Git,
    pub scripts: Writing,
    pub where_written: WhereWritten,
    pub costs: Costs,
    pub graph: Graph,
    pub profiler: Profiler,
    pub packs: Packs,
    pub free: Free,
    pub motion: Motion,
    pub timeline: Timeline,
    pub tools_take: f32,
    pub menus_take: f32,
}

pub struct Shown<'a, 'b> {
    pub bench: &'a mut Bench,
    pub panels: &'a mut Panels,
    pub sight: Option<&'a Sight<'b>>,
    pub views: &'a [(String, View)],
    pub hair: f32,
    pub is_folded: bool,
    pub has_room_for_icons: bool,
}

fn shows_the_view(tiles: &Tiles<Pane>, tabs: &Tabs) -> bool {
    tabs.active
        .and_then(|active| tiles.get_pane(&active))
        .is_some_and(|pane| *pane == Pane::View)
}

pub fn laid_out(size: Vec2) -> Tree<Pane> {
    let mut tiles = Tiles::default();

    let entities = tiles.insert_pane(Pane::Entities);
    let view = tiles.insert_pane(Pane::View);
    let scripts = tiles.insert_pane(Pane::Scripts);
    let parts = tiles.insert_pane(Pane::Parts);
    let files = tiles.insert_pane(Pane::Files);
    let git = tiles.insert_pane(Pane::Git);
    let messages = tiles.insert_pane(Pane::Messages);
    let costs = tiles.insert_pane(Pane::Costs);
    let graph = tiles.insert_pane(Pane::Graph);
    let profiler = tiles.insert_pane(Pane::Profiler);
    let packs = tiles.insert_pane(Pane::Packs);
    let free = tiles.insert_pane(Pane::Free);
    let motion = tiles.insert_pane(Pane::Motion);
    let timeline = tiles.insert_pane(Pane::Timeline);

    let below = tiles.insert_tab_tile(vec![
        files, git, messages, costs, graph, profiler, packs, free, timeline,
    ]);
    let seen = tiles.insert_tab_tile(vec![view]);
    let typed = tiles.insert_tab_tile(vec![scripts]);

    let ahead = tiles.insert_container(both(seen, typed));

    let middle = tiles.insert_vertical_tile(vec![ahead, below]);
    let beside = tiles.insert_tab_tile(vec![parts, motion]);

    let all = tiles.insert_horizontal_tile(vec![entities, middle, beside]);

    let left = (size.x * 0.15).clamp(144.0, 280.0);
    let right = (size.x * 0.23).clamp(232.0, 384.0);
    let above = look::TAB + look::SECTION;

    let rows = ((size.y * 0.24 - above) / look::ROW)
        .round()
        .clamp(4.0, 12.0);
    let bottom = above + rows * look::ROW;

    share(
        &mut tiles,
        middle,
        &[(ahead, (size.y - bottom).max(bottom)), (below, bottom)],
    );
    share(
        &mut tiles,
        all,
        &[
            (entities, left),
            (middle, (size.x - left - right).max(left)),
            (beside, right),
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

fn tab_width(ui: &Ui, name: &str, with_an_icon: bool) -> f32 {
    let title = ui
        .painter()
        .layout_no_wrap(
            name.to_owned(),
            FontId::new(look::BODY, look::medium()),
            look::TEXT,
        )
        .size()
        .x;
    let before = if with_an_icon {
        TAB_INSET + look::ICON + look::GAP
    } else {
        look::SPACE
    };

    before + title + look::SPACE
}

impl Shown<'_, '_> {
    fn is_roomy(&self, tiles: &Tiles<Pane>, ui: &Ui, tabs: &Tabs) -> bool {
        let panes = tabs
            .children
            .iter()
            .filter_map(|child| tiles.get_pane(child));
        let wanted: f32 = panes
            .clone()
            .map(|pane| tab_width(ui, pane.title(), true))
            .sum();
        let beside = if panes.clone().any(|pane| *pane == Pane::View) {
            self.panels.tools_take + self.panels.menus_take
        } else {
            0.0
        };

        wanted + beside <= ui.max_rect().width()
    }
}

impl Behavior<Pane> for Shown<'_, '_> {
    fn pane_ui(&mut self, ui: &mut Ui, _: TileId, pane: &mut Pane) -> UiResponse {
        if *pane == Pane::View {
            self.panels.viewport.show(ui, self.bench, self.sight);

            return UiResponse::None;
        }

        Frame::new().fill(look::PANEL).show(ui, |ui| {
            ui.set_min_size(ui.available_size());

            match pane {
                Pane::Entities => self.panels.entities.show(ui, self.bench),
                Pane::Parts => inspector::show(ui, self.bench, self.sight),
                Pane::Messages => messages::show(ui, &self.bench.messages),
                Pane::Costs => self.panels.costs.show(ui),
                Pane::Graph => self.panels.graph.show(ui),
                Pane::Profiler => self.panels.profiler.show(ui),
                Pane::Git => self.panels.git.show(ui, self.bench),
                Pane::Packs => self.panels.packs.show(ui, self.bench),
                Pane::Scripts => self.panels.scripts.show(ui, self.bench),
                Pane::Motion => self.panels.motion.show(ui, self.bench, self.sight),
                Pane::Timeline => self.panels.timeline.show(ui, self.bench, self.sight),
                Pane::View => {}

                Pane::Files | Pane::Free => {
                    let found = if *pane == Pane::Free {
                        self.panels.free.show(ui, self.bench)
                    } else {
                        self.panels.files.show(ui, self.bench)
                    };

                    if let Some(found) = found {
                        self.panels.viewport.places_in_the_middle(found);
                    }
                }
            }
        });

        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText {
        pane.title().into()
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
        self.hair
    }

    fn resize_stroke(&self, _: &Ui, _: Id, state: HighlightState) -> Stroke {
        match state {
            HighlightState::Idle => Stroke::new(self.hair, look::UNDER_ALL),
            HighlightState::Hovered => Stroke::new(look::RULE, look::BORDER),
            HighlightState::Active => Stroke::new(look::RULE, look::ACCENT),
        }
    }

    fn tab_bar_color(&self, _: &Visuals) -> Color32 {
        look::WINDOW
    }

    fn drag_preview_stroke(&self, _: &Visuals) -> Stroke {
        Stroke::new(self.hair, look::ACCENT)
    }

    fn drag_preview_color(&self, _: &Visuals) -> Color32 {
        look::ACCENT.gamma_multiply(0.16)
    }

    fn tab_bar_trailing_ui(&mut self, tiles: &Tiles<Pane>, ui: &mut Ui, _: TileId, tabs: &Tabs) {
        if shows_the_view(tiles, tabs) {
            ui.add_space(look::PAD);

            let shown = ui.scope(|ui| tools(ui, self.bench, self.is_folded));

            self.panels.tools_take = look::PAD + shown.response.rect.width();
        }
    }

    fn top_bar_right_ui(
        &mut self,
        tiles: &Tiles<Pane>,
        ui: &mut Ui,
        _: TileId,
        tabs: &Tabs,
        _: &mut f32,
    ) {
        self.has_room_for_icons = self.is_roomy(tiles, ui, tabs);

        if shows_the_view(tiles, tabs) {
            self.is_folded = ui.max_rect().width() < ROOM_FOR_EVERY_CONTROL;

            let room = ui.available_width();

            ui.add_space(look::SMALL);
            menus_of_the_view(ui, self.bench, self.views, self.is_folded);

            self.panels.menus_take = room - ui.available_width();
        }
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
            Some(egui_tiles::Tile::Pane(pane)) => (pane.title(), Some(pane.icon())),
            _ => ("Group", None),
        };
        let icon = icon.filter(|_| self.has_room_for_icons);

        let title = ui.painter().layout_no_wrap(
            name.to_owned(),
            FontId::new(look::BODY, look::medium()),
            look::TEXT,
        );
        let before = icon.map_or(look::SPACE, |_| TAB_INSET + look::ICON + look::GAP);
        let width = tab_width(ui, name, icon.is_some());

        let (_, rect) = ui.allocate_space(vec2(width, ui.available_height()));
        let response = look::grabs(ui.interact(rect, id, Sense::click_and_drag()));

        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), state.active, name)
        });

        if !state.is_being_dragged {
            let paint = ui.painter();
            let lifted = response.hovered() || response.is_pointer_button_down_on();
            let (fill, colour, tone) = match (state.active, lifted) {
                (true, _) => (look::PANEL, look::TEXT, look::QUIET),
                (false, true) => (
                    look::WINDOW.lerp_to_gamma(look::PANEL, 0.5),
                    look::TEXT,
                    look::QUIET,
                ),
                (false, false) => (look::WINDOW, look::QUIET, look::DIM),
            };
            let words = rect.with_min_x(rect.left() + before);

            paint.rect_filled(rect, 0.0, fill);

            if let Some(icon) = icon {
                let at = rect.left_center() + vec2(TAB_INSET + look::ICON * 0.5, 0.0);

                icon.paint(paint, at, tone);
            }

            paint.galley_with_override_text_color(
                Align2::LEFT_CENTER
                    .align_size_within_rect(title.size(), words)
                    .min,
                title,
                colour,
            );

            if response.has_focus() {
                paint.rect_stroke(
                    rect,
                    0.0,
                    look::hairline(ui.ctx(), look::ACCENT),
                    StrokeKind::Inside,
                );
            }
        }

        response
    }
}
