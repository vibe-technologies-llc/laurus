use std::collections::BTreeSet;

use egui::Vec2;
use egui_tiles::{Container, LinearDir, Tile, TileId, Tiles, Tree};

use super::{
    Pane,
    workspaces::{Workspace, laid_out},
};
use crate::look;

const LEAST_LEFT_TO_THE_MIDDLE: f32 = 160.0;
const HALF_A_POINT: f32 = 0.5;

struct Stretched {
    child: TileId,
    was: f32,
    set: f32,
    fresh: Option<f32>,
    panes: Vec<Pane>,
}

struct Line {
    tile: TileId,
    room: f32,
    children: Vec<Stretched>,
}

#[derive(Default)]
pub struct Widened {
    lines: Vec<Line>,
}

struct Floors<'a> {
    of: Vec<(Pane, f32)>,
    middle: Pane,
    narrowed: &'a BTreeSet<&'static str>,
}

const fn holds_the_middle(workspace: Workspace) -> Pane {
    match workspace {
        Workspace::Script => Pane::Scripts,
        Workspace::Build | Workspace::Animate | Workspace::Measure => Pane::View,
    }
}

const fn is_the_middle_itself(pane: Pane) -> bool {
    matches!(pane, Pane::View | Pane::Scripts)
}

fn shown_children(tiles: &Tiles<Pane>, container: &Container) -> Vec<TileId> {
    container
        .children()
        .copied()
        .filter(|child| tiles.is_visible(*child))
        .collect()
}

fn panes_within(tiles: &Tiles<Pane>, tile: TileId) -> Vec<Pane> {
    match tiles.get(tile) {
        Some(Tile::Pane(pane)) => vec![*pane],
        Some(Tile::Container(container)) => shown_children(tiles, container)
            .into_iter()
            .flat_map(|child| panes_within(tiles, child))
            .collect(),
        None => Vec::new(),
    }
}

fn split_widths(shares: &[f32], room: f32) -> Vec<f32> {
    let all: f32 = shares.iter().sum();
    let all = if all == 0.0 { 1.0 } else { all };

    shares.iter().map(|share| room * share / all).collect()
}

fn across(tiles: &Tiles<Pane>, tile: TileId) -> Option<(Vec<TileId>, Vec<f32>)> {
    let Some(Tile::Container(container)) = tiles.get(tile) else {
        return None;
    };
    let Container::Linear(line) = container else {
        return None;
    };

    if line.dir != LinearDir::Horizontal {
        return None;
    }

    let children = shown_children(tiles, container);
    let shares = children.iter().map(|child| line.shares[*child]).collect();

    Some((children, shares))
}

fn room_between(width: f32, children: usize) -> f32 {
    (width - look::GUTTER * children.saturating_sub(1) as f32).max(0.0)
}

fn fresh_widths(
    tiles: &Tiles<Pane>,
    tile: TileId,
    width: f32,
    middle: Pane,
    of: &mut Vec<(Pane, f32)>,
) {
    let Some((children, shares)) = across(tiles, tile) else {
        if let Some(Tile::Container(container)) = tiles.get(tile) {
            for child in shown_children(tiles, container) {
                fresh_widths(tiles, child, width, middle, of);
            }
        }

        return;
    };

    let widths = split_widths(&shares, room_between(width, children.len()));
    let has_a_middle = children
        .iter()
        .any(|child| panes_within(tiles, *child).contains(&middle));

    for (child, wide) in children.into_iter().zip(widths) {
        let panes = panes_within(tiles, child);

        if has_a_middle && !panes.contains(&middle) {
            of.extend(
                panes
                    .into_iter()
                    .filter(|pane| !is_the_middle_itself(*pane))
                    .map(|pane| (pane, wide)),
            );
        }

        fresh_widths(tiles, child, wide, middle, of);
    }
}

impl Floors<'_> {
    fn fresh_of(&self, panes: &[Pane]) -> Option<f32> {
        self.of
            .iter()
            .filter(|(pane, _)| panes.contains(pane))
            .map(|(_, wide)| *wide)
            .reduce(f32::max)
    }

    fn is_held_wide(&self, panes: &[Pane]) -> bool {
        !panes.iter().any(|pane| self.narrowed.contains(pane.word()))
    }

    fn widen(&self, tiles: &mut Tiles<Pane>, tile: TileId, width: f32, lines: &mut Vec<Line>) {
        let Some((children, shares)) = across(tiles, tile) else {
            if let Some(Tile::Container(container)) = tiles.get(tile) {
                for child in shown_children(tiles, container) {
                    self.widen(tiles, child, width, lines);
                }
            }

            return;
        };
        let room = room_between(width, children.len());

        let mut widths = split_widths(&shares, room);
        let within: Vec<Vec<Pane>> = children
            .iter()
            .map(|child| panes_within(tiles, *child))
            .collect();

        if let Some(middle) = within.iter().position(|panes| panes.contains(&self.middle))
            && room > 0.0
        {
            let fresh: Vec<Option<f32>> = within
                .iter()
                .enumerate()
                .map(|(at, panes)| (at != middle).then(|| self.fresh_of(panes)).flatten())
                .collect();

            gives_way(
                &mut widths,
                middle,
                fresh
                    .iter()
                    .zip(&within)
                    .map(|(fresh, panes)| fresh.filter(|_| self.is_held_wide(panes))),
            );

            let per_point = shares.iter().sum::<f32>() / room;
            let unmoved = split_widths(&shares, room);

            let stretched: Vec<Stretched> = children
                .iter()
                .zip(&shares)
                .zip(widths.iter().zip(unmoved))
                .zip(fresh.into_iter().zip(within))
                .map(
                    |(((child, was), (wide, stood)), (fresh, panes))| Stretched {
                        child: *child,
                        was: *was,
                        set: if wide.to_bits() == stood.to_bits() {
                            *was
                        } else {
                            wide * per_point
                        },
                        fresh,
                        panes,
                    },
                )
                .collect();

            set_shares(
                tiles,
                tile,
                stretched.iter().map(|one| (one.child, one.set)),
            );
            lines.push(Line {
                tile,
                room,
                children: stretched,
            });
        }

        for (child, wide) in children.into_iter().zip(widths) {
            self.widen(tiles, child, wide, lines);
        }
    }
}

fn gives_way(widths: &mut [f32], middle: usize, floors: impl Iterator<Item = Option<f32>>) {
    let short: Vec<f32> = floors
        .zip(widths.iter())
        .map(|(floor, wide)| floor.map_or(0.0, |floor| (floor - wide).max(0.0)))
        .collect();
    let wanted: f32 = short.iter().sum();
    let spare = (widths[middle] - LEAST_LEFT_TO_THE_MIDDLE).max(0.0);

    if wanted <= 0.0 || spare <= 0.0 {
        return;
    }

    let given = (spare / wanted).min(1.0);

    for (wide, short) in widths.iter_mut().zip(&short) {
        *wide += short * given;
    }

    widths[middle] -= wanted * given;
}

fn set_shares(tiles: &mut Tiles<Pane>, line: TileId, shares: impl Iterator<Item = (TileId, f32)>) {
    if let Some(Tile::Container(Container::Linear(line))) = tiles.get_mut(line) {
        for (child, share) in shares {
            line.shares.set_share(child, share);
        }
    }
}

pub fn widens(
    workspace: Workspace,
    dock: &mut Tree<Pane>,
    size: Vec2,
    narrowed: &BTreeSet<&'static str>,
) -> Widened {
    let fresh = laid_out(workspace, size);
    let middle = holds_the_middle(workspace);
    let mut of = Vec::new();
    let mut widened = Widened::default();

    if let Some(root) = fresh.root {
        fresh_widths(&fresh.tiles, root, size.x, middle, &mut of);
    }

    if let Some(root) = dock.root {
        let floors = Floors {
            of,
            middle,
            narrowed,
        };

        floors.widen(&mut dock.tiles, root, size.x, &mut widened.lines);
    }

    widened
}

impl Widened {
    pub fn gives_back(self, dock: &mut Tree<Pane>, narrowed: &mut BTreeSet<&'static str>) {
        for line in self.lines {
            let Some(Tile::Container(Container::Linear(now))) = dock.tiles.get(line.tile) else {
                continue;
            };
            let kept: Vec<(&Stretched, f32)> = line
                .children
                .iter()
                .filter(|one| now.children.contains(&one.child))
                .map(|one| (one, now.shares[one.child]))
                .collect();
            let is_dragged = kept
                .iter()
                .any(|(one, share)| one.set.to_bits() != share.to_bits());

            if !is_dragged {
                set_shares(
                    &mut dock.tiles,
                    line.tile,
                    kept.iter().map(|(one, _)| (one.child, one.was)),
                );

                continue;
            }

            let shares: Vec<f32> = kept.iter().map(|(_, share)| *share).collect();
            let widths = split_widths(&shares, line.room);

            for ((one, share), wide) in kept.into_iter().zip(widths) {
                if one.set.to_bits() == share.to_bits() {
                    continue;
                }

                let is_narrow = one.fresh.is_some_and(|fresh| wide < fresh - HALF_A_POINT);

                for pane in &one.panes {
                    if is_narrow {
                        narrowed.insert(pane.word());
                    } else {
                        narrowed.remove(pane.word());
                    }
                }
            }
        }
    }
}
