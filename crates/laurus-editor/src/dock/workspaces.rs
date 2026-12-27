use std::collections::BTreeSet;

use egui::Vec2;
use egui_tiles::{
    Container, Linear, LinearDir, SimplificationOptions, Tabs, Tile, TileId, Tiles, Tree,
};
use toml::{Table, Value};

use super::{
    Pane,
    carrying::{Carried, carries},
    sides::{Widened, widens},
    writing::{WhereWritten, both},
};
use crate::{glyph::Icon, layout, look, views::Divided};

const BELOW: [Pane; 12] = [
    Pane::Files,
    Pane::Packs,
    Pane::Free,
    Pane::Git,
    Pane::Messages,
    Pane::Findings,
    Pane::Timeline,
    Pane::Motion,
    Pane::Clips,
    Pane::Mind,
    Pane::Costs,
    Pane::Graph,
];
const SHARES_OF_WHAT_IS_ADDED: [f32; 2] = [1.4, 0.6];
const FEWEST_ROWS_BELOW: f32 = 3.0;
const MOST_ROWS_BELOW: f32 = 28.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Workspace {
    #[default]
    Build,
    Animate,
    Script,
    Measure,
}

impl Workspace {
    pub const ALL: [Self; 4] = [Self::Build, Self::Animate, Self::Script, Self::Measure];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Build => "Build",
            Self::Animate => "Animate",
            Self::Script => "Script",
            Self::Measure => "Measure",
        }
    }

    pub const fn says(self) -> &'static str {
        match self {
            Self::Build => "Put a scene together: its entities, files and packs",
            Self::Animate => "Lay out cutscenes, and the motion and minds of characters",
            Self::Script => "Write scripts beside the scene they drive",
            Self::Measure => "See where the time of a frame goes",
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Animate => "animate",
            Self::Script => "script",
            Self::Measure => "measure",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::Build => Icon::Model,
            Self::Animate => Icon::Timeline,
            Self::Script => Icon::Script,
            Self::Measure => Icon::Gauge,
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|workspace| workspace.word() == word)
    }

    pub const fn home_of(pane: Pane) -> Self {
        match pane {
            Pane::Motion | Pane::Clips | Pane::Mind | Pane::Timeline => Self::Animate,
            Pane::Costs | Pane::Graph | Pane::Profiler => Self::Measure,
            _ => Self::Build,
        }
    }
}

struct Laying {
    tiles: Tiles<Pane>,
    size: Vec2,
}

impl Laying {
    fn tabs(&mut self, panes: &[Pane]) -> TileId {
        let tiles = panes
            .iter()
            .map(|pane| self.tiles.insert_pane(*pane))
            .collect();

        self.tiles.insert_tab_tile(tiles)
    }

    fn line(&mut self, dir: LinearDir, shares: &[(TileId, f32)]) -> TileId {
        let average = shares.iter().map(|(_, size)| size).sum::<f32>() / shares.len() as f32;
        let children = shares.iter().map(|(tile, _)| *tile).collect();
        let mut line = Linear::new(dir, children);

        for (tile, size) in shares {
            line.shares.set_share(*tile, size / average);
        }

        self.tiles.insert_container(line)
    }

    fn across(&mut self, shares: &[(TileId, f32)]) -> TileId {
        self.line(LinearDir::Horizontal, shares)
    }

    fn down(&mut self, shares: &[(TileId, f32)]) -> TileId {
        self.line(LinearDir::Vertical, shares)
    }

    fn view_and_scripts(&mut self) -> TileId {
        let view = self.tabs(&[Pane::View]);
        let scripts = self.tabs(&[Pane::Scripts]);

        self.tiles.insert_container(both(view, scripts))
    }

    fn left(&self) -> f32 {
        (self.size.x * 0.15).clamp(148.0, 296.0)
    }

    fn right(&self) -> f32 {
        (self.size.x * 0.23).clamp(236.0, 400.0)
    }

    fn below(&self, share: f32) -> f32 {
        let heads = look::TAB + look::SECTION;
        let rows = ((self.size.y * share - heads) / look::ROW)
            .round()
            .clamp(FEWEST_ROWS_BELOW, MOST_ROWS_BELOW);

        heads + rows * look::ROW
    }

    fn above(&self, below: f32) -> f32 {
        (self.size.y - below - look::GUTTER).max(below)
    }

    fn among_its_sides(&mut self, middle: TileId) -> TileId {
        let entities = self.tabs(&[Pane::Entities]);
        let parts = self.tabs(&[Pane::Parts]);
        let (left, right) = (self.left(), self.right());

        self.across(&[
            (entities, left),
            (middle, (self.size.x - left - right).max(left)),
            (parts, right),
        ])
    }

    fn of(&mut self, workspace: Workspace) -> TileId {
        match workspace {
            Workspace::Build => {
                let ahead = self.view_and_scripts();
                let below = self.tabs(&[
                    Pane::Files,
                    Pane::Packs,
                    Pane::Free,
                    Pane::Git,
                    Pane::Messages,
                ]);
                let high = self.below(0.28);

                let middle = self.down(&[(ahead, self.above(high)), (below, high)]);

                self.among_its_sides(middle)
            }

            Workspace::Animate => {
                let ahead = self.view_and_scripts();
                let below = self.tabs(&[
                    Pane::Timeline,
                    Pane::Motion,
                    Pane::Clips,
                    Pane::Mind,
                    Pane::Files,
                    Pane::Messages,
                ]);
                let high = self.below(0.36);
                let above = self.among_its_sides(ahead);

                self.down(&[(above, self.above(high)), (below, high)])
            }

            Workspace::Script => {
                let files = self.tabs(&[Pane::Files, Pane::Entities]);
                let scripts = self.tabs(&[Pane::Scripts]);
                let view = self.tabs(&[Pane::View]);
                let below = self.tabs(&[Pane::Messages, Pane::Parts, Pane::Git]);

                let beside = self.down(&[(view, 1.0), (below, 1.0)]);
                let left = self.left();
                let right = (self.size.x * 0.34).max(self.right());

                self.across(&[
                    (files, left),
                    (scripts, (self.size.x - left - right).max(left)),
                    (beside, right),
                ])
            }

            Workspace::Measure => {
                let ahead = self.view_and_scripts();
                let costs = self.tabs(&[Pane::Costs, Pane::Messages]);
                let below = self.tabs(&[Pane::Profiler, Pane::Graph]);
                let high = self.below(0.44);
                let beside = (self.size.x * 0.38).max(self.right());

                let above =
                    self.across(&[(ahead, (self.size.x - beside).max(1.0)), (costs, beside)]);

                self.down(&[(above, self.above(high)), (below, high)])
            }
        }
    }
}

pub fn laid_out(workspace: Workspace, size: Vec2) -> Tree<Pane> {
    let mut laying = Laying {
        tiles: Tiles::default(),
        size,
    };

    let root = laying.of(workspace);

    dock_of(workspace, root, laying.tiles)
}

pub fn dock_of(workspace: Workspace, root: TileId, tiles: Tiles<Pane>) -> Tree<Pane> {
    Tree::new(egui::Id::unique(("dock", workspace.word())), root, tiles)
}

pub fn simplified() -> SimplificationOptions {
    SimplificationOptions {
        all_panes_must_have_tabs: true,
        ..SimplificationOptions::default()
    }
}

fn beside_in_tabs(tiles: &mut Tiles<Pane>, beside: Pane, added: TileId) -> bool {
    let Some(stood) = tiles.find_pane(&beside) else {
        return false;
    };
    let Some(around) = tiles.parent_of(stood) else {
        return false;
    };

    let Some(Tile::Container(Container::Tabs(tabs))) = tiles.get_mut(around) else {
        return false;
    };

    tabs.add_child(added);
    true
}

pub fn wraps(dock: &mut Tree<Pane>, stood: TileId, added: TileId, dir: LinearDir, is_after: bool) {
    let parent = dock.tiles.parent_of(stood);
    let children = if is_after {
        vec![stood, added]
    } else {
        vec![added, stood]
    };
    let mut line = Linear::new(dir, children);

    for (tile, share) in [stood, added].into_iter().zip(SHARES_OF_WHAT_IS_ADDED) {
        line.shares.set_share(tile, share);
    }

    let line = dock.tiles.insert_container(line);

    match parent.and_then(|parent| dock.tiles.get_mut(parent)) {
        Some(Tile::Container(container)) => {
            let _ = container.replace_child(stood, line);
        }

        _ => dock.root = Some(line),
    }
}

pub const fn is_shown_once_asked_for(pane: Pane) -> bool {
    matches!(
        pane,
        Pane::Nodes | Pane::Story | Pane::Findings | Pane::Tests | Pane::Tools
    )
}

fn adds(dock: &mut Tree<Pane>, pane: Pane) {
    let added = dock.tiles.insert_pane(pane);
    let companions = match pane {
        Pane::Entities | Pane::Parts => &[][..],
        Pane::Nodes | Pane::Story => &[Pane::View][..],
        Pane::Findings => &[Pane::Messages, Pane::Files, Pane::Git][..],
        Pane::Tests | Pane::Tools => &[Pane::Findings, Pane::Messages, Pane::Files, Pane::Git][..],
        _ => &BELOW[..],
    };

    let is_beside_another = companions
        .iter()
        .any(|companion| beside_in_tabs(&mut dock.tiles, *companion, added));

    if is_beside_another {
        return;
    }

    let alone = dock.tiles.insert_container(Tabs::new(vec![added]));
    let Some(root) = dock.root() else {
        dock.root = Some(alone);

        return;
    };

    match pane {
        Pane::Entities => wraps(dock, root, alone, LinearDir::Horizontal, false),
        Pane::Parts => wraps(dock, root, alone, LinearDir::Horizontal, true),
        _ => wraps(dock, root, alone, LinearDir::Vertical, true),
    }
}

#[derive(Default)]
struct Laid {
    dock: Option<Tree<Pane>>,
    where_written: WhereWritten,
    views: Divided,
    narrowed: BTreeSet<&'static str>,
}

#[derive(Default)]
pub struct Docks {
    now: Workspace,
    laid: [Laid; Workspace::ALL.len()],
}

impl Docks {
    pub fn read(kept: Option<&Table>, now: Option<&str>) -> Self {
        let mut docks = Self {
            now: now.and_then(Workspace::named).unwrap_or_default(),
            ..Self::default()
        };

        for workspace in Workspace::ALL {
            docks.laid[workspace as usize].dock = kept
                .and_then(|kept| kept.get(workspace.word()))
                .and_then(|stored| layout::read(stored, workspace));
        }

        docks
    }

    #[must_use]
    pub fn with_the_views(mut self, kept: &Table) -> Self {
        for workspace in Workspace::ALL {
            if let Some(written) = kept.get(workspace.word()) {
                self.laid[workspace as usize].views = Divided::read(written);
            }
        }

        self
    }

    #[must_use]
    pub fn with_the_narrowed(mut self, kept: &Table) -> Self {
        for workspace in Workspace::ALL {
            let written = kept.get(workspace.word()).and_then(Value::as_array);

            self.laid[workspace as usize].narrowed = written
                .into_iter()
                .flatten()
                .filter_map(|word| Some(Pane::named(word.as_str()?)?.word()))
                .collect();
        }

        self
    }

    pub fn narrowed_written(&self) -> Table {
        Workspace::ALL
            .into_iter()
            .map(|workspace| (workspace, &self.laid[workspace as usize].narrowed))
            .filter(|(_, narrowed)| !narrowed.is_empty())
            .map(|(workspace, narrowed)| {
                let words = narrowed
                    .iter()
                    .map(|word| Value::String((*word).to_owned()))
                    .collect();

                (workspace.word().to_owned(), Value::Array(words))
            })
            .collect()
    }

    pub fn widens_the_sides(&mut self, size: Vec2) -> Widened {
        let now = self.now;
        let Laid { dock, narrowed, .. } = &mut self.laid[now as usize];

        dock.as_mut()
            .map(|dock| widens(now, dock, size, narrowed))
            .unwrap_or_default()
    }

    pub fn gives_the_widths_back(&mut self, widened: Widened) {
        let Laid { dock, narrowed, .. } = &mut self.laid[self.now as usize];

        if let Some(dock) = dock {
            widened.gives_back(dock, narrowed);
        }
    }

    pub fn views_written(&self) -> Table {
        Workspace::ALL
            .into_iter()
            .map(|workspace| (workspace, self.laid[workspace as usize].views))
            .filter(|(_, views)| *views != Divided::default())
            .map(|(workspace, views)| (workspace.word().to_owned(), views.written()))
            .collect()
    }

    pub const fn views(&mut self) -> &mut Divided {
        &mut self.laid[self.now as usize].views
    }

    pub fn written(&self) -> Table {
        Workspace::ALL
            .into_iter()
            .filter_map(|workspace| Some((workspace.word().to_owned(), self.kept(workspace)?)))
            .collect()
    }

    pub fn kept(&self, workspace: Workspace) -> Option<Value> {
        let Laid {
            dock,
            where_written,
            ..
        } = &self.laid[workspace as usize];

        layout::written(&where_written.as_it_is_kept(dock.as_ref()?))
    }

    pub const fn now(&self) -> Workspace {
        self.now
    }

    pub const fn turns_to(&mut self, workspace: Workspace) {
        self.now = workspace;
    }

    pub fn puts_back(&mut self) {
        self.laid[self.now as usize] = Laid::default();
    }

    pub fn dock(&mut self, size: Vec2) -> &mut Tree<Pane> {
        self.laid[self.now as usize]
            .dock
            .get_or_insert_with(|| laid_out(self.now, size))
    }

    pub fn settles(&mut self, size: Vec2, shows_scripts: bool) {
        let shows_scripts = shows_scripts || self.now == Workspace::Script;

        self.dock(size);

        let Laid {
            dock,
            where_written,
            ..
        } = &mut self.laid[self.now as usize];

        if let Some(dock) = dock {
            where_written.settles(dock, shows_scripts);
        }
    }

    pub fn has(&self, pane: Pane) -> bool {
        self.laid[self.now as usize]
            .dock
            .as_ref()
            .is_some_and(|dock| dock.tiles.find_pane(&pane).is_some())
    }

    pub fn shows(&mut self, pane: Pane, size: Vec2) {
        self.dock(size);
        self.shows_here(pane);
    }

    pub fn shows_here(&mut self, pane: Pane) {
        let Some(dock) = self.laid[self.now as usize].dock.as_mut() else {
            return;
        };

        if dock.tiles.find_pane(&pane).is_none() {
            adds(dock, pane);
        }

        dock.make_active(|_, tile| matches!(tile, Tile::Pane(shown) if *shown == pane));
    }

    pub fn shows_among(&mut self, pane: Pane, among: TileId) {
        let Some(dock) = self.laid[self.now as usize].dock.as_mut() else {
            return;
        };

        if dock.tiles.find_pane(&pane).is_some() {
            return;
        }

        let added = dock.tiles.insert_pane(pane);

        if let Some(Tile::Container(Container::Tabs(tabs))) = dock.tiles.get_mut(among) {
            tabs.add_child(added);
            tabs.set_active(added);
        }
    }

    pub fn brings_up(&mut self, pane: Pane, size: Vec2) {
        self.dock(size);

        if !self.has(pane) && !is_shown_once_asked_for(pane) {
            self.turns_to(Workspace::home_of(pane));
        }

        self.shows(pane, size);
    }

    pub fn carries(&mut self, pane: Pane, by: Carried) {
        if let Some(dock) = &mut self.laid[self.now as usize].dock {
            carries(dock, pane, by);
        }
    }

    pub fn hides(&mut self, pane: Pane) {
        let dock = self.laid[self.now as usize].dock.as_mut();

        if let Some(dock) = dock
            && !matches!(pane, Pane::View | Pane::Scripts)
            && let Some(tile) = dock.tiles.find_pane(&pane)
        {
            dock.remove_recursively(tile);
            dock.simplify(&simplified());
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::{Docks, Pane, Workspace, is_shown_once_asked_for, laid_out};
    use crate::layout;

    const SIZE: egui::Vec2 = vec2(1600.0, 900.0);

    #[test]
    fn every_pane_but_those_asked_for_is_laid_out_in_a_workspace_and_the_view_and_the_scripts_in_each()
     {
        for pane in Pane::ALL {
            if is_shown_once_asked_for(pane) {
                continue;
            }

            let home = laid_out(Workspace::home_of(pane), SIZE);

            assert!(home.tiles.find_pane(&pane).is_some(), "{pane:?}");
        }

        for workspace in Workspace::ALL {
            let dock = laid_out(workspace, SIZE);

            assert!(dock.tiles.find_pane(&Pane::View).is_some());
            assert!(dock.tiles.find_pane(&Pane::Scripts).is_some());
            assert_eq!(Workspace::named(workspace.word()), Some(workspace));
        }
    }

    #[test]
    fn a_pane_brought_up_turns_to_its_workspace_unless_it_is_already_here() {
        let mut docks = Docks::default();

        docks.brings_up(Pane::Git, SIZE);

        assert_eq!(docks.now(), Workspace::Build);

        docks.brings_up(Pane::Profiler, SIZE);

        assert_eq!(docks.now(), Workspace::Measure);

        docks.turns_to(Workspace::Build);
        docks.shows(Pane::Profiler, SIZE);
        docks.brings_up(Pane::Profiler, SIZE);

        assert_eq!(docks.now(), Workspace::Build);
        assert!(docks.has(Pane::Profiler));
    }

    #[test]
    fn a_pane_laid_out_nowhere_is_shown_in_the_workspace_one_is_in() {
        for workspace in Workspace::ALL {
            let mut docks = Docks::default();

            docks.turns_to(workspace);
            docks.brings_up(Pane::Findings, SIZE);

            assert_eq!(docks.now(), workspace);
            assert!(docks.has(Pane::Findings));
        }
    }

    #[test]
    fn a_pane_put_away_can_be_shown_again_in_every_workspace_but_the_view_stays() {
        for workspace in Workspace::ALL {
            let mut docks = Docks::default();

            docks.turns_to(workspace);
            docks.dock(SIZE);

            for pane in Pane::ALL {
                docks.hides(pane);
            }

            let is_left = |docks: &Docks| Pane::ALL.map(|pane| docks.has(pane));

            assert_eq!(
                is_left(&docks),
                Pane::ALL.map(|pane| matches!(pane, Pane::View | Pane::Scripts))
            );

            for pane in Pane::ALL {
                docks.shows(pane, SIZE);
            }

            assert!(is_left(&docks).iter().all(|is_there| *is_there));
            assert!(docks.kept(workspace).is_some());
        }
    }

    #[test]
    fn each_workspace_is_kept_apart_and_put_back_alone() {
        let mut docks = Docks::default();

        for workspace in Workspace::ALL {
            docks.turns_to(workspace);
            docks.dock(SIZE);
        }

        docks.turns_to(Workspace::Animate);
        docks.hides(Pane::Motion);
        docks.turns_to(Workspace::Measure);
        docks.hides(Pane::Graph);

        let kept = docks.written();
        let mut again = Docks::read(Some(&kept), Some("measure"));

        assert_eq!(again.now(), Workspace::Measure);
        assert_eq!(again.written(), kept);
        assert!(!again.has(Pane::Graph));

        again.puts_back();
        again.dock(SIZE);

        assert!(again.has(Pane::Graph));

        again.turns_to(Workspace::Animate);

        assert!(!again.has(Pane::Motion));
        assert_eq!(
            again.kept(Workspace::Build),
            layout::written(&laid_out(Workspace::Build, SIZE))
        );
    }
}
