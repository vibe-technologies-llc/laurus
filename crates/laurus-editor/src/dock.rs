pub mod carrying;
pub mod sides;
pub mod workspaces;
pub mod writing;

use egui::{
    Align2, Color32, FontId, HighlightState, Id, Rect, Response, Role, Sense, Shape, Stroke, Ui,
    Visuals, WidgetInfo, WidgetText, vec2,
};
use egui_tiles::{
    Behavior, Container, SimplificationOptions, TabState, Tabs, Tile, TileId, Tiles, Tree,
    UiResponse,
};
use laurus_render::View;

use crate::{
    aloud,
    bench::Bench,
    dock::{carrying::Carried, workspaces::simplified},
    files::{Found, Kind},
    glyph::Icon,
    look,
    panels::{
        clips::Clips,
        costs::Costs,
        files::Files,
        findings::Findings,
        free::Free,
        git::Git,
        graph::Graph,
        inspector,
        messages::Told,
        mind::Thinking,
        motion::Motion,
        nodes::Nodes,
        packs::Packs,
        profiler::Profiler,
        scripts::Writing,
        story::Story,
        tests::Tests,
        timeline::Timeline,
        tools,
        tree::Tree as Entities,
        viewport::{Sight, Viewport},
    },
};

const TAB_INSET: f32 = 8.0;
const SHOWS_ANOTHER_PANE: &str = "Show another pane here";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Entities,
    View,
    Scripts,
    Parts,
    Files,
    Findings,
    Tests,
    Tools,
    Git,
    Messages,
    Costs,
    Graph,
    Profiler,
    Packs,
    Free,
    Motion,
    Mind,
    Timeline,
    Clips,
    Nodes,
    Story,
}

impl Pane {
    pub const ALL: [Self; 21] = [
        Self::Entities,
        Self::View,
        Self::Scripts,
        Self::Parts,
        Self::Files,
        Self::Findings,
        Self::Tests,
        Self::Tools,
        Self::Git,
        Self::Messages,
        Self::Costs,
        Self::Graph,
        Self::Profiler,
        Self::Packs,
        Self::Free,
        Self::Motion,
        Self::Mind,
        Self::Timeline,
        Self::Clips,
        Self::Nodes,
        Self::Story,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Entities => "Entities",
            Self::View => "Viewport",
            Self::Scripts => "Scripts",
            Self::Parts => "Inspector",
            Self::Files => "Files",
            Self::Findings => "Findings",
            Self::Tests => "Tests",
            Self::Tools => "Tools",
            Self::Git => "Git",
            Self::Messages => "Messages",
            Self::Costs => "Costs",
            Self::Graph => "Graph",
            Self::Profiler => "Profiler",
            Self::Packs => "Packs",
            Self::Free => "Free assets",
            Self::Motion => "Motion",
            Self::Mind => "Mind",
            Self::Timeline => "Timeline",
            Self::Clips => "Clips",
            Self::Nodes => "Nodes",
            Self::Story => "Story",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::Entities => Icon::Hierarchy,
            Self::View => Icon::Camera,
            Self::Scripts => Icon::Script,
            Self::Parts => Icon::Adjust,
            Self::Files => Icon::Folder,
            Self::Findings => Icon::Check,
            Self::Tests => Icon::Flag,
            Self::Tools => Icon::Hammer,
            Self::Git => Icon::Branch,
            Self::Messages => Icon::Messages,
            Self::Costs => Icon::Gauge,
            Self::Graph => Icon::States,
            Self::Profiler => Icon::Lanes,
            Self::Packs => Icon::Pack,
            Self::Free => Icon::Fetch,
            Self::Motion => Icon::Motion,
            Self::Mind => Icon::Mind,
            Self::Timeline => Icon::Timeline,
            Self::Clips => Icon::Pose,
            Self::Nodes => Icon::Ball,
            Self::Story => Icon::Talk,
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::Entities => "entities",
            Self::View => "view",
            Self::Scripts => "scripts",
            Self::Parts => "parts",
            Self::Files => "files",
            Self::Findings => "findings",
            Self::Tests => "tests",
            Self::Tools => "tools",
            Self::Git => "git",
            Self::Messages => "messages",
            Self::Costs => "costs",
            Self::Graph => "graph",
            Self::Profiler => "profiler",
            Self::Packs => "packs",
            Self::Free => "free",
            Self::Motion => "motion",
            Self::Mind => "mind",
            Self::Timeline => "timeline",
            Self::Clips => "clips",
            Self::Nodes => "nodes",
            Self::Story => "story",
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
    pub findings: Findings,
    pub tests: Tests,
    pub git: Git,
    pub scripts: Writing,
    pub costs: Costs,
    pub graph: Graph,
    pub profiler: Profiler,
    pub packs: Packs,
    pub free: Free,
    pub messages: Told,
    pub motion: Motion,
    pub mind: Thinking,
    pub timeline: Timeline,
    pub clips: Clips,
    pub nodes: Nodes,
    pub story: Story,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Shown { pane: Pane, among: TileId },
    Hidden(Pane),
    Carried { pane: Pane, by: Carried },
}

pub struct Shown<'a, 'b> {
    pub bench: &'a mut Bench,
    pub panels: &'a mut Panels,
    pub sight: Option<&'a Sight<'b>>,
    pub views: &'a [(String, View)],
    pub hair: f32,
    pub sheets: Vec<TileId>,
    pub alone: Vec<TileId>,
    pub absent: Vec<Pane>,
    pub places: Vec<(Pane, String)>,
    pub room: Room,
    pub moves_the_focus: bool,
    pub wanted: Option<Wanted>,
}

fn tabs_of(tile: &Tile<Pane>) -> Option<&Tabs> {
    match tile {
        Tile::Container(Container::Tabs(tabs)) => Some(tabs),
        _ => None,
    }
}

pub fn sheets(dock: &Tree<Pane>) -> Vec<TileId> {
    dock.tiles
        .iter()
        .filter(|(_, tile)| tabs_of(tile).is_some())
        .map(|(id, _)| *id)
        .collect()
}

pub fn views_alone(dock: &Tree<Pane>) -> Vec<TileId> {
    let is_the_view = |child: &TileId| dock.tiles.get_pane(child) == Some(&Pane::View);
    let stands_alone = |tabs: &Tabs| {
        let mut shown = tabs
            .children
            .iter()
            .filter(|child| dock.tiles.is_visible(**child));

        shown.next().is_some_and(is_the_view) && shown.next().is_none()
    };

    dock.tiles
        .iter()
        .filter(|(_, tile)| tabs_of(tile).is_some_and(stands_alone))
        .map(|(id, _)| *id)
        .collect()
}

pub fn places(dock: &Tree<Pane>) -> Vec<(Pane, String)> {
    Pane::ALL
        .into_iter()
        .filter_map(|pane| Some((pane, carrying::stands_among(dock, pane)?)))
        .collect()
}

pub fn absent(dock: &Tree<Pane>) -> Vec<Pane> {
    Pane::ALL
        .into_iter()
        .filter(|pane| *pane != Pane::Scripts && dock.tiles.find_pane(pane).is_none())
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    IconsAndWords,
    Words,
    Icons,
    Crowded,
}

impl Room {
    const fn inset_of_an_icon_alone(self) -> f32 {
        match self {
            Self::Crowded => 0.0,
            Self::IconsAndWords | Self::Words | Self::Icons => TAB_INSET,
        }
    }
}

fn tab_width(ui: &Ui, name: Option<&str>, with_an_icon: bool, inset: f32) -> f32 {
    let title = name.map_or(0.0, |name| {
        ui.painter()
            .layout_no_wrap(
                name.to_owned(),
                FontId::new(look::BODY, look::medium()),
                look::TEXT,
            )
            .size()
            .x
    });
    let icon = match (with_an_icon, name) {
        (true, Some(_)) => look::ICON + look::GAP,
        (true, None) => look::ICON,
        (false, _) => 0.0,
    };

    2.0 * (inset + look::TIGHT) + icon + title
}

fn around(sheet: Rect) -> [Rect; 4] {
    let whole = sheet.expand(look::GUTTER);

    [
        whole.with_max_y(sheet.top()),
        whole.with_min_y(sheet.bottom()),
        whole.with_max_x(sheet.left()),
        whole.with_min_x(sheet.right()),
    ]
}

fn ground_around(pane: Rect, shows_through: Option<Rect>) -> Shape {
    let sheets = shows_through.map_or_else(
        || vec![pane],
        |hole| {
            vec![
                pane.with_max_y(hole.top()),
                pane.with_min_y(hole.bottom()),
                Rect::from_x_y_ranges(pane.left()..=hole.left(), hole.y_range()),
                Rect::from_x_y_ranges(hole.right()..=pane.right(), hole.y_range()),
            ]
        },
    );

    Shape::Vec(
        sheets
            .into_iter()
            .map(|sheet| Shape::rect_filled(sheet, 0.0, look::PANEL))
            .collect(),
    )
}

impl Panels {
    pub const fn lends_the_scene_to_the_story(&mut self) {
        self.story.is_the_view_beside = self.viewport.is_shown;

        if let Some(within) = self.story.shows_the_scene_in
            && !self.viewport.is_shown
        {
            self.viewport.is_shown = true;
            self.viewport.shown_in = within;
        }
    }
}

impl Shown<'_, '_> {
    fn room_for(tiles: &Tiles<Pane>, ui: &Ui, tabs: &Tabs) -> Room {
        let wide = |has_icons: bool| {
            let wanted: f32 = tabs
                .children
                .iter()
                .filter(|child| tiles.is_visible(**child))
                .filter_map(|child| tiles.get_pane(child))
                .map(|pane| tab_width(ui, Some(pane.title()), has_icons, TAB_INSET))
                .sum();

            wanted + look::CONTROL + 2.0 * look::PAD
        };
        let room = ui.max_rect().width();

        if wide(true) <= room {
            Room::IconsAndWords
        } else if wide(false) <= room {
            Room::Words
        } else if Self::wide_as_icons(tiles, ui, tabs) <= room {
            Room::Icons
        } else {
            Room::Crowded
        }
    }

    fn wide_as_icons(tiles: &Tiles<Pane>, ui: &Ui, tabs: &Tabs) -> f32 {
        let wanted: f32 = tabs
            .children
            .iter()
            .filter(|child| tiles.is_visible(**child))
            .filter_map(|child| Some((*child, tiles.get_pane(child)?)))
            .map(|(child, pane)| {
                let name = (tabs.active == Some(child)).then_some(pane.title());

                tab_width(ui, name, true, TAB_INSET)
            })
            .sum();

        wanted + look::CONTROL + 2.0 * look::PAD
    }

    fn shows_a_pane(&mut self, ui: &mut Ui, pane: Pane) {
        match pane {
            Pane::Entities => self.panels.entities.show(ui, self.bench),

            Pane::Parts => {
                let pictured = self.panels.files.pictured();

                inspector::show(ui, self.bench, self.sight, pictured);
            }

            Pane::Messages => {
                let until = self.bench.looking_back.shown_to();

                self.panels
                    .messages
                    .show(ui, &self.bench.messages, until, &mut self.bench.asks);
            }

            Pane::Findings => self.panels.findings.show(ui, self.bench),
            Pane::Tests => self.panels.tests.show(ui, self.bench),
            Pane::Tools => tools::show(ui, self.bench),
            Pane::Costs => self.panels.costs.show(ui),
            Pane::Graph => self.panels.graph.show(ui),
            Pane::Profiler => self.panels.profiler.show(ui),
            Pane::Git => self.panels.git.show(ui, self.bench),

            Pane::Packs => {
                let pictured = self.panels.files.pictured();

                self.panels.packs.show(ui, self.bench, pictured);
            }

            Pane::Scripts => self.panels.scripts.show(ui, self.bench),
            Pane::Motion => self.panels.motion.show(ui, self.bench, self.sight),
            Pane::Mind => self.panels.mind.show(ui, self.bench, self.sight),
            Pane::Timeline => self.panels.timeline.show(ui, self.bench, self.sight),
            Pane::Clips => self.panels.clips.show(ui, self.bench, self.sight),

            Pane::Nodes => {
                let pictured = self.panels.files.pictured();

                self.panels.nodes.show(ui, self.bench, pictured);
            }

            Pane::Story => {
                let pictured = self.panels.files.pictured();

                self.panels
                    .story
                    .show(ui, (self.bench, self.sight), pictured);
            }

            Pane::View => {}

            Pane::Files | Pane::Free => {
                let found = if pane == Pane::Free {
                    self.panels.free.show(ui, self.bench)
                } else {
                    self.panels.files.show(ui, self.bench)
                };

                match found {
                    Some(Found {
                        kind: Kind::Sky,
                        file,
                    }) => self.bench.sets_the_sky(&file),
                    Some(found) => self.panels.viewport.places_in_the_middle(found),
                    None => {}
                }
            }
        }
    }
}

impl Behavior<Pane> for Shown<'_, '_> {
    fn pane_ui(&mut self, ui: &mut Ui, _: TileId, pane: &mut Pane) -> UiResponse {
        let place = self
            .places
            .iter()
            .find(|(placed, _)| placed == pane)
            .map(|(_, place)| place.as_str());
        let way_in = aloud::pane(ui, pane.title(), place);
        let around = ui.max_rect();

        if *pane == Pane::View {
            self.panels
                .viewport
                .show(ui, self.bench, self.sight, self.views);
        } else {
            let ground = ui.painter().add(Shape::Noop);

            ui.set_min_size(ui.available_size());
            self.shows_a_pane(ui, *pane);

            let shows_through = self
                .panels
                .story
                .shows_the_scene_in
                .filter(|_| *pane == Pane::Story);

            ui.painter()
                .set(ground, ground_around(around, shows_through));
        }

        if let Some(way_in) = way_in {
            look::ring(ui, &way_in, around);

            if let Some(by) = carrying::asked(ui, &way_in) {
                self.wanted = Some(Wanted::Carried { pane: *pane, by });
            }
        }

        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText {
        pane.title().into()
    }

    fn simplification_options(&self) -> SimplificationOptions {
        simplified()
    }

    fn is_tile_draggable(&self, tiles: &Tiles<Pane>, tile: TileId) -> bool {
        !self.moves_the_focus || tiles.get_pane(&tile).is_some()
    }

    fn is_container_resizable(&self, _: &Tiles<Pane>, _: TileId) -> bool {
        !self.moves_the_focus
    }

    fn is_tab_bar_visible(&self, tile: TileId, _: &Tabs) -> bool {
        !self.alone.contains(&tile)
    }

    fn tab_bar_height(&self, _: &egui::Style) -> f32 {
        look::TAB
    }

    fn gap_width(&self, _: &egui::Style) -> f32 {
        look::GUTTER
    }

    fn min_size(&self) -> f32 {
        look::TAB
    }

    fn resize_stroke(&self, _: &Ui, _: Id, state: HighlightState) -> Stroke {
        match state {
            HighlightState::Idle => Stroke::NONE,
            HighlightState::Hovered => Stroke::new(look::RULE, look::BORDER),
            HighlightState::Active => Stroke::new(look::RULE, look::ACCENT),
        }
    }

    fn paint_on_top_of_tile(
        &self,
        painter: &egui::Painter,
        _: &egui::Style,
        tile: TileId,
        rect: Rect,
    ) {
        if !self.sheets.contains(&tile) {
            return;
        }

        for gutter in around(rect) {
            painter.rect_filled(gutter, 0.0, look::UNDER_ALL);
        }

        look::rounds_off(painter, rect, look::SHEET, look::UNDER_ALL);
    }

    fn tab_bar_color(&self, _: &Visuals) -> Color32 {
        look::PANEL
    }

    fn drag_preview_stroke(&self, _: &Visuals) -> Stroke {
        Stroke::new(self.hair, look::ACCENT)
    }

    fn drag_preview_color(&self, _: &Visuals) -> Color32 {
        look::ACCENT.gamma_multiply(0.16)
    }

    fn is_tab_closable(&self, tiles: &Tiles<Pane>, tile: TileId) -> bool {
        tiles
            .get_pane(&tile)
            .is_some_and(|pane| !matches!(pane, Pane::View | Pane::Scripts))
    }

    fn tab_bar_left_ui(&mut self, _: &Tiles<Pane>, ui: &mut Ui, _: TileId, _: &Tabs) {
        ui.add_space(look::SMALL);
    }

    fn tab_bar_trailing_ui(&mut self, _: &Tiles<Pane>, ui: &mut Ui, tile: TileId, tabs: &Tabs) {
        if self.absent.is_empty() || tabs.children.len() < 2 {
            return;
        }

        ui.add_space(look::TIGHT);
        look::icon_menu(ui, Icon::Add, SHOWS_ANOTHER_PANE, |ui| {
            for pane in &self.absent {
                if ui.button((pane.icon().atom(), pane.title())).clicked() {
                    self.wanted = Some(Wanted::Shown {
                        pane: *pane,
                        among: tile,
                    });
                }
            }
        })
        .on_hover_text(SHOWS_ANOTHER_PANE);
    }

    fn top_bar_right_ui(
        &mut self,
        tiles: &Tiles<Pane>,
        ui: &mut Ui,
        _: TileId,
        tabs: &Tabs,
        _: &mut f32,
    ) {
        self.room = Self::room_for(tiles, ui, tabs);
    }

    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<Pane>,
        ui: &mut Ui,
        id: Id,
        tile: TileId,
        state: &TabState,
    ) -> Response {
        let pane = tiles.get_pane(&tile).copied();
        let (name, icon) = pane.map_or(("Group", None), |pane| (pane.title(), Some(pane.icon())));
        let icon = icon.filter(|_| match self.room {
            Room::Words => false,
            Room::Crowded => !state.active,
            Room::IconsAndWords | Room::Icons => true,
        });

        let says_its_name = matches!(self.room, Room::IconsAndWords | Room::Words)
            || state.active
            || icon.is_none();
        let said = says_its_name.then_some(name);
        let inset = if said.is_none() {
            self.room.inset_of_an_icon_alone()
        } else {
            TAB_INSET
        };
        let is_alone = tiles
            .parent_of(tile)
            .and_then(|around| tiles.get(around))
            .and_then(tabs_of)
            .is_some_and(|tabs| tabs.children.len() < 2);

        let (_, rect) = ui.allocate_space(vec2(
            tab_width(ui, said, icon.is_some(), inset),
            ui.available_height(),
        ));
        let response = look::grabs(ui.interact(rect, id, Sense::click_and_drag()));

        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), state.active, name)
        });

        if !state.is_being_dragged {
            paint_a_tab(
                ui,
                rect,
                &response,
                (said, icon, inset),
                state.active,
                is_alone,
            );
        }

        let response = if said.is_none() {
            look::named(ui, &response, name);
            response.on_hover_text(name)
        } else {
            response
        };

        if let Some(pane) = pane.filter(|_| state.closable) {
            let mut is_put_away = response.middle_clicked();

            response.context_menu(|ui| {
                is_put_away |= ui.button("Close the pane").clicked();
            });

            if is_put_away {
                self.wanted = Some(Wanted::Hidden(pane));
            }
        }

        response
    }
}

fn paint_a_tab(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    (name, icon, inset): (Option<&str>, Option<Icon>, f32),
    is_active: bool,
    is_alone: bool,
) {
    let paint = ui.painter();
    let lifted = response.hovered() || response.is_pointer_button_down_on();
    let pill = Rect::from_center_size(
        rect.center(),
        vec2(rect.width() - 2.0 * look::TIGHT, look::CONTROL),
    );
    let (fill, colour, tone) = match (is_active, is_alone, lifted) {
        (true, true, _) => (Color32::TRANSPARENT, look::TEXT, look::QUIET),
        (true, false, _) => (look::HOVERED, look::BRIGHT, look::TEXT),
        (false, _, true) => (look::RAISED, look::TEXT, look::QUIET),
        (false, _, false) => (Color32::TRANSPARENT, look::QUIET, look::DIM),
    };
    let family = if is_alone {
        look::strong()
    } else {
        look::medium()
    };
    let mut words = pill.shrink2(vec2(inset, 0.0));

    paint.rect_filled(pill, look::ROUND, fill);

    if let Some(icon) = icon {
        icon.paint(
            paint,
            words.left_center() + vec2(look::ICON * 0.5, 0.0),
            tone,
        );
        words.min.x += look::ICON + look::GAP;
    }

    look::ring(ui, response, pill);

    let Some(name) = name else {
        return;
    };
    let title = paint.layout_no_wrap(name.to_owned(), FontId::new(look::BODY, family), colour);

    paint.galley(
        Align2::LEFT_CENTER
            .align_size_within_rect(title.size(), words)
            .min,
        title,
        colour,
    );
}
