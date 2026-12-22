use egui_tiles::{Container, Linear, LinearDir, Tabs, Tile, TileId, Tiles, Tree};

use super::Pane;

pub const SHARES_OF_BOTH: [f32; 2] = [1.125, 0.875];
const LEAST_FOR_BOTH: f32 = 520.0;
const ROOM_TO_PART_AGAIN: f32 = 24.0;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct WhereWritten {
    is_folded_into_the_view: bool,
}

fn tabs_around(tiles: &Tiles<Pane>, pane: Pane) -> Option<(TileId, TileId)> {
    let tile = tiles.find_pane(&pane)?;
    let around = tiles.parent_of(tile)?;

    matches!(tiles.get_container(around)?, Container::Tabs(_)).then_some((tile, around))
}

fn stand_side_by_side(tiles: &Tiles<Pane>, one: TileId, other: TileId) -> bool {
    let parent = tiles.parent_of(one);

    parent == tiles.parent_of(other)
        && parent
            .and_then(|parent| tiles.get_container(parent))
            .is_some_and(|container| {
                matches!(container, Container::Linear(line) if line.dir == LinearDir::Horizontal)
            })
}

pub fn both(view: TileId, scripts: TileId) -> Linear {
    let mut line = Linear::new(LinearDir::Horizontal, vec![view, scripts]);

    for (tile, share) in [view, scripts].into_iter().zip(SHARES_OF_BOTH) {
        line.shares.set_share(tile, share);
    }

    line
}

pub fn put_at_the_right(
    tiles: &mut Tiles<Pane>,
    root: TileId,
    added: TileId,
    of: Pane,
) -> Option<TileId> {
    let stood = match tabs_around(tiles, of) {
        Some((_, around)) => around,
        None => tiles.find_pane(&of)?,
    };
    let parent = tiles.parent_of(stood);
    let line = tiles.insert_container(both(stood, added));

    let Some(parent) = parent else {
        return Some(line);
    };
    let Some(Tile::Container(container)) = tiles.get_mut(parent) else {
        return None;
    };

    container.replace_child(stood, line).map(|_| root)
}

fn unfolded(dock: &mut Tree<Pane>) -> Option<()> {
    let (scripts, _) = tabs_around(&dock.tiles, Pane::Scripts)?;
    let (_, view) = tabs_around(&dock.tiles, Pane::View)?;
    let root = dock.root()?;

    if let Some(Tile::Container(container)) = dock.tiles.get_mut(view) {
        container.remove_child(scripts)?;
    }

    let alone = dock.tiles.insert_container(Tabs::new(vec![scripts]));

    dock.root = Some(put_at_the_right(&mut dock.tiles, root, alone, Pane::View)?);

    Some(())
}

fn stands_alone(tiles: &Tiles<Pane>, tile: TileId) -> bool {
    !matches!(
        tiles.parent_of(tile).and_then(|around| tiles.get_container(around)),
        Some(Container::Tabs(tabs)) if tabs.children.len() > 1
    )
}

impl WhereWritten {
    pub fn settles(&mut self, dock: &mut Tree<Pane>, is_shown: bool) {
        let Some(scripts) = dock.tiles.find_pane(&Pane::Scripts) else {
            return;
        };
        let stands_alone = stands_alone(&dock.tiles, scripts);

        dock.tiles.set_visible(scripts, is_shown || !stands_alone);

        let Some(((_, around), (_, view))) =
            tabs_around(&dock.tiles, Pane::Scripts).zip(tabs_around(&dock.tiles, Pane::View))
        else {
            return;
        };

        let width = |tile| dock.tiles.rect(tile).map(|rect| rect.width());
        let of_the_view = width(view);

        self.is_folded_into_the_view &= around == view;

        if self.is_folded_into_the_view {
            let has_room =
                of_the_view.is_some_and(|width| width >= LEAST_FOR_BOTH + ROOM_TO_PART_AGAIN);

            if (has_room || !is_shown) && unfolded(dock).is_some() {
                self.is_folded_into_the_view = false;
                dock.tiles.set_visible(scripts, is_shown);
            }

            return;
        }

        let has_no_room = of_the_view
            .is_some_and(|across| across + width(around).unwrap_or(0.0) < LEAST_FOR_BOTH);

        if is_shown && stands_alone && has_no_room && stand_side_by_side(&dock.tiles, view, around)
        {
            let last = dock
                .tiles
                .get_container(view)
                .map_or(0, Container::num_children);

            dock.move_tile_to_container(scripts, view, last, false);
            self.is_folded_into_the_view = true;
        }
    }

    pub fn as_it_is_kept(&self, dock: &Tree<Pane>) -> Tree<Pane> {
        let mut kept = dock.clone();

        if self.is_folded_into_the_view {
            unfolded(&mut kept);
        }

        kept
    }
}
