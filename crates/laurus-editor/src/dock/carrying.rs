use egui::{Key, Modifiers, Rect, Response, Ui};
use egui_tiles::{Container, LinearDir, Tabs, Tile, TileId, Tiles, Tree};

use super::{Pane, tabs_of, workspaces::wraps};
use crate::{
    aloud::{self, Steps},
    look,
};

const WAYS: [(Key, Steps); 4] = [
    (Key::ArrowLeft, Steps { right: -1, down: 0 }),
    (Key::ArrowRight, Steps { right: 1, down: 0 }),
    (Key::ArrowUp, Steps { right: 0, down: -1 }),
    (Key::ArrowDown, Steps { right: 0, down: 1 }),
];
const POINTS_A_PRESS: f32 = look::ROW;
const LEAST_POINTS_LEFT: f32 = look::TAB;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    ItsEdge(Steps),
    Among(Steps),
    Apart(Steps),
    AmongItsTabs(i32),
}

const fn runs(way: Steps) -> LinearDir {
    if way.right != 0 {
        LinearDir::Horizontal
    } else {
        LinearDir::Vertical
    }
}

pub fn asked(ui: &Ui, way_in: &Response) -> Option<Carried> {
    if !way_in.has_focus() {
        return None;
    }

    let taken = |held, key| ui.input_mut(|input| input.count_and_consume_key(held, key) as i32);
    let ways = |held| {
        WAYS.into_iter().find_map(|(key, way)| {
            let times = taken(held, key);

            (times > 0).then_some(Steps {
                right: way.right * times,
                down: way.down * times,
            })
        })
    };

    if let Some(way) = ways(Modifiers::COMMAND.plus(Modifiers::SHIFT)) {
        return Some(Carried::Apart(way));
    }

    if let Some(way) = ways(Modifiers::COMMAND) {
        return Some(Carried::Among(way));
    }

    if let Some(way) = ways(Modifiers::SHIFT) {
        return Some(Carried::ItsEdge(way));
    }

    let along = taken(Modifiers::COMMAND, Key::PageDown) - taken(Modifiers::COMMAND, Key::PageUp);

    (along != 0).then_some(Carried::AmongItsTabs(along))
}

fn shown_among(tiles: &Tiles<Pane>, children: &[TileId]) -> Vec<TileId> {
    children
        .iter()
        .copied()
        .filter(|child| tiles.is_visible_in_layout(*child))
        .collect()
}

fn group_of(tiles: &Tiles<Pane>, pane: Pane) -> Option<(TileId, TileId, &Tabs)> {
    let tile = tiles.find_pane(&pane)?;
    let around = tiles.parent_of(tile)?;

    Some((tile, around, tabs_of(tiles.get(around)?)?))
}

const fn lies_that_way(from: Rect, way: Steps, other: Rect) -> bool {
    match (way.right, way.down) {
        (1.., _) => other.min.x >= from.max.x,
        (..=-1, _) => other.max.x <= from.min.x,
        (_, 1..) => other.min.y >= from.max.y,
        _ => other.max.y <= from.min.y,
    }
}

fn group_toward(tiles: &Tiles<Pane>, from: TileId, way: Steps) -> Option<TileId> {
    let around = tiles.rect(from)?;
    let others = tiles
        .iter()
        .filter(|(id, tile)| tabs_of(tile).is_some() && tiles.is_visible_in_layout(**id))
        .filter_map(|(id, _)| Some((*id, tiles.rect(*id)?)))
        .filter(|(_, rect)| lies_that_way(around, way, *rect))
        .map(|(id, rect)| (id, rect.center()));

    aloud::toward(around.center(), way, others)
}

fn edge_of(tiles: &Tiles<Pane>, pane: Pane, dir: LinearDir) -> Option<(TileId, [TileId; 2])> {
    let mut within = tiles.find_pane(&pane)?;

    while let Some(around) = tiles.parent_of(within) {
        if let Some(Container::Linear(line)) = tiles.get_container(around)
            && line.dir == dir
        {
            let shown = shown_among(tiles, &line.children);
            let at = shown.iter().position(|child| *child == within)?;

            let beside = match (at.checked_sub(1), shown.get(at + 1)) {
                (_, Some(after)) => Some([within, *after]),
                (Some(before), None) => Some([shown[before], within]),
                (None, None) => None,
            };

            if let Some(beside) = beside {
                return Some((around, beside));
            }
        }

        within = around;
    }

    None
}

fn moves_an_edge(tiles: &mut Tiles<Pane>, pane: Pane, way: Steps) -> Option<()> {
    let dir = runs(way);
    let (around, beside) = edge_of(tiles, pane, dir)?;

    let [before, after] = beside.map(|tile| {
        tiles.rect(tile).map(|rect| match dir {
            LinearDir::Horizontal => rect.width(),
            LinearDir::Vertical => rect.height(),
        })
    });

    let (before, after) = before.zip(after)?;

    let both = before + after;

    if both <= 2.0 * LEAST_POINTS_LEFT {
        return None;
    }

    let becomes = (before + way.along() as f32 * POINTS_A_PRESS)
        .clamp(LEAST_POINTS_LEFT, both - LEAST_POINTS_LEFT);

    let Some(Tile::Container(Container::Linear(line))) = tiles.get_mut(around) else {
        return None;
    };
    let shared: f32 = beside.iter().map(|tile| line.shares[*tile]).sum();

    line.shares.set_share(beside[0], shared * becomes / both);
    line.shares
        .set_share(beside[1], shared * (both - becomes) / both);

    Some(())
}

fn joins(dock: &mut Tree<Pane>, pane: Pane, way: Steps) -> Option<()> {
    let (tile, from, _) = group_of(&dock.tiles, pane)?;
    let to = group_toward(&dock.tiles, from, way)?;
    let last = dock.tiles.get_container(to)?.num_children();

    dock.move_tile_to_container(tile, to, last, false);
    stands_in_front(dock, tile);

    Some(())
}

fn parts(dock: &mut Tree<Pane>, pane: Pane, way: Steps) -> Option<()> {
    let (tile, from, tabs) = group_of(&dock.tiles, pane)?;
    let is_alone = shown_among(&dock.tiles, &tabs.children).len() < 2;

    let beside = if is_alone {
        group_toward(&dock.tiles, from, way)?
    } else {
        from
    };

    if let Some(Tile::Container(container)) = dock.tiles.get_mut(from) {
        container.remove_child(tile)?;
    }

    let alone = dock.tiles.insert_container(Tabs::new(vec![tile]));

    wraps(dock, beside, alone, runs(way), way.along() > 0);

    Some(())
}

fn moves_among_its_tabs(dock: &mut Tree<Pane>, pane: Pane, by: i32) -> Option<()> {
    let (tile, around, tabs) = group_of(&dock.tiles, pane)?;
    let shown = shown_among(&dock.tiles, &tabs.children);

    let at = shown.iter().position(|child| *child == tile)?;
    let to = aloud::after(shown.len(), Some(at), by)?;
    let there = tabs.children.iter().position(|child| *child == shown[to])?;

    if let Some(Tile::Container(Container::Tabs(tabs))) = dock.tiles.get_mut(around) {
        tabs.children.retain(|child| *child != tile);
        tabs.children.insert(there, tile);
    }

    Some(())
}

fn stands_in_front(dock: &mut Tree<Pane>, tile: TileId) {
    dock.make_active(|id, _| id == tile);
}

pub fn carries(dock: &mut Tree<Pane>, pane: Pane, carried: Carried) {
    let _ = match carried {
        Carried::ItsEdge(way) => moves_an_edge(&mut dock.tiles, pane, way),
        Carried::Among(way) => joins(dock, pane, way),
        Carried::Apart(way) => parts(dock, pane, way),
        Carried::AmongItsTabs(by) => moves_among_its_tabs(dock, pane, by),
    };
}

pub fn stands_among(dock: &Tree<Pane>, pane: Pane) -> Option<String> {
    let (tile, _, tabs) = group_of(&dock.tiles, pane)?;
    let shown = shown_among(&dock.tiles, &tabs.children);

    let at = shown.iter().position(|child| *child == tile)?;

    let title = |at: usize| Some(dock.tiles.get_pane(shown.get(at)?)?.title());
    let before = at.checked_sub(1).and_then(title);
    let after = title(at + 1);

    let beside = match (before, after) {
        (Some(before), Some(after)) => format!("between {before} and {after}"),
        (Some(before), None) => format!("after {before}"),
        (None, Some(after)) => format!("before {after}"),
        (None, None) => return Some("alone".to_owned()),
    };

    Some(format!("tab {} of {}, {beside}", at + 1, shown.len()))
}
