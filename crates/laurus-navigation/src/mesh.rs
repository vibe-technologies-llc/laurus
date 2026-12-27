use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use glam::{DVec2, DVec3};

use crate::{
    footing::Footing,
    link::{Able, By, End, Link, LinkId, Sought},
    ropes::Hanging,
    stride::Stride,
    tile::{Edge, Side, Tile, TileAt},
};

const LEAST_OVERLAP_OF_A_JOIN: f64 = 0.05;
const SOUGHT_ACROSS: f64 = 2.0;
const HEIGHT_COUNTS_TIMES: f64 = 2.0;
const FARTHEST_ASIDE_OF_A_LINK: f64 = 0.3;
const CELLS_A_BORDER_IS_ROUNDED_BY: f64 = 2.0;
const METRES_OVER_A_BORDER_THAT_ARE_STILL_ON_IT: f64 = 0.02;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    pub tile: TileAt,
    pub polygon: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Join {
    pub side: usize,
    pub to: Spot,
    pub between: [DVec3; 2],
}

#[derive(Clone, Debug)]
struct Laid {
    tile: Arc<Tile>,
    laid: u64,
    joins: BTreeMap<u32, Vec<Join>>,
}

#[derive(Clone, Debug)]
pub struct Mesh {
    stride: Stride,
    tiles: BTreeMap<TileAt, Laid>,
    lays: u64,
    links: Links,
    footings: BTreeMap<Footing, usize>,
    pub(crate) ropes: BTreeMap<u64, Hanging>,
    pub(crate) ropes_anew: BTreeSet<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Leads {
    pub to: Spot,
    pub link: Link,
}

#[derive(Clone, Debug, Default)]
struct Links {
    sought: BTreeMap<LinkId, Sought>,
    beside: BTreeMap<TileAt, BTreeSet<LinkId>>,
    held: BTreeMap<LinkId, [Spot; 2]>,
    passages: BTreeSet<LinkId>,
    from: BTreeMap<Spot, Vec<Leads>>,
}

impl Links {
    fn lets_go(&mut self, id: LinkId) {
        self.passages.remove(&id);

        for spot in self.held.remove(&id).into_iter().flatten() {
            if let Some(leads) = self.from.get_mut(&spot) {
                leads.retain(|leads| leads.link.id != id);

                if leads.is_empty() {
                    self.from.remove(&spot);
                }
            }
        }
    }

    fn holds(&mut self, id: LinkId, [one, other]: [Spot; 2], link: Link, goes_back: bool) {
        self.held.insert(id, [one, other]);

        if link.by == By::Passage {
            self.passages.insert(id);
        }

        self.from
            .entry(one)
            .or_default()
            .push(Leads { to: other, link });

        if goes_back {
            self.from.entry(other).or_default().push(Leads {
                to: one,
                link: link.turned_back(),
            });
        }
    }

    fn seeks(&mut self, id: LinkId, sought: Sought) {
        for tile in tiles_beside(&sought) {
            self.beside.entry(tile).or_default().insert(id);
        }

        self.sought.insert(id, sought);
    }

    fn forgets(&mut self, id: LinkId) -> Option<Sought> {
        self.lets_go(id);

        let sought = self.sought.remove(&id)?;

        for tile in tiles_beside(&sought) {
            if let Some(ids) = self.beside.get_mut(&tile) {
                ids.remove(&id);

                if ids.is_empty() {
                    self.beside.remove(&tile);
                }
            }
        }

        Some(sought)
    }
}

fn tiles_beside(sought: &Sought) -> BTreeSet<TileAt> {
    [sought.from, sought.to]
        .into_iter()
        .flat_map(|end| TileAt::within(end.at, end.across))
        .collect()
}

fn along(edge: Edge, point: DVec3) -> f64 {
    if edge.runs_along_z() {
        point.z
    } else {
        point.x
    }
}

fn at_along(edge: Edge, [one, other]: [DVec3; 2], to: f64) -> DVec3 {
    let (from, by) = (along(edge, one), along(edge, other) - along(edge, one));

    if by.abs() < f64::EPSILON {
        return one;
    }

    one.lerp(other, ((to - from) / by).clamp(0.0, 1.0))
}

fn joins_across(one: &Tile, other: &Tile, edge: Edge, climb: f64) -> BTreeMap<u32, Vec<Join>> {
    let mut joins: BTreeMap<u32, Vec<Join>> = BTreeMap::new();

    let borders = |tile: &Tile, edge: Edge| -> Vec<(u32, usize, [DVec3; 2])> {
        tile.polygons
            .iter()
            .enumerate()
            .flat_map(|(polygon, laid)| {
                laid.sides
                    .iter()
                    .enumerate()
                    .filter(move |(_, side)| **side == Side::Border(edge))
                    .map(move |(side, _)| (polygon as u32, side))
            })
            .map(|(polygon, side)| (polygon, side, tile.side(polygon, side)))
            .collect()
    };
    let theirs = borders(other, edge.opposite());

    for (polygon, side, ours) in borders(one, edge) {
        for (to, _, their) in &theirs {
            let span = |[a, b]: [DVec3; 2]| {
                let (a, b) = (along(edge, a), along(edge, b));

                (a.min(b), a.max(b))
            };
            let ((our_least, our_most), (their_least, their_most)) = (span(ours), span(*their));

            let (least, most) = (our_least.max(their_least), our_most.min(their_most));

            if most - least < LEAST_OVERLAP_OF_A_JOIN {
                continue;
            }

            let ends = [least, most].map(|end| {
                let (mine, yours) = (at_along(edge, ours, end), at_along(edge, *their, end));

                ((mine.y - yours.y).abs(), mine.midpoint(yours))
            });

            if ends.iter().any(|(apart, _)| *apart > climb) {
                continue;
            }

            joins.entry(polygon).or_default().push(Join {
                side,
                to: Spot {
                    tile: other.at,
                    polygon: *to,
                },
                between: ends.map(|(_, at)| at),
            });
        }
    }

    joins
}

impl Mesh {
    pub fn new(stride: Stride) -> Self {
        Self {
            stride,
            tiles: BTreeMap::new(),
            lays: 0,
            links: Links::default(),
            footings: BTreeMap::new(),
            ropes: BTreeMap::new(),
            ropes_anew: BTreeSet::new(),
        }
    }

    pub const fn stride(&self) -> &Stride {
        &self.stride
    }

    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.tiles.values().map(|laid| &*laid.tile)
    }

    pub fn has(&self, at: TileAt) -> bool {
        self.tiles.contains_key(&at)
    }

    pub fn laid_as(&self, at: TileAt) -> Option<u64> {
        self.tiles.get(&at).map(|laid| laid.laid)
    }

    fn climb(&self) -> f64 {
        self.stride.step
    }

    pub fn lay(&mut self, tile: impl Into<Arc<Tile>>) {
        let tile = tile.into();
        let at = tile.at;

        self.lift(at);

        for (number, sought) in tile.links.iter().enumerate() {
            let number = number as u32;

            self.links.seeks(LinkId::Laid { tile: at, number }, *sought);
        }

        if tile.is_empty() {
            self.links_anew(at);

            return;
        }

        let climb = self.climb();
        let mut joins: BTreeMap<u32, Vec<Join>> = BTreeMap::new();

        for (polygon, fork) in &tile.forks {
            joins.entry(*polygon).or_default().push(*fork);
        }

        for edge in Edge::ALL {
            let Some(beyond) = self.tiles.get_mut(&at.beyond(edge)) else {
                continue;
            };

            for (polygon, more) in joins_across(&tile, &beyond.tile, edge, climb) {
                joins.entry(polygon).or_default().extend(more);
            }

            for (polygon, more) in joins_across(&beyond.tile, &tile, edge.opposite(), climb) {
                beyond.joins.entry(polygon).or_default().extend(more);
            }
        }

        for footing in tile.footings_but_plain() {
            *self.footings.entry(footing).or_default() += 1;
        }

        self.lays += 1;
        self.tiles.insert(
            at,
            Laid {
                tile,
                laid: self.lays,
                joins,
            },
        );
        self.links_anew(at);
    }

    fn links_anew(&mut self, at: TileAt) {
        let ids = self.links.beside.get(&at).cloned().unwrap_or_default();

        for id in ids {
            self.is_linked(id);
        }

        self.ropes_are_sought_anew_about(at);
    }

    pub(crate) fn lets_go_of_the_rope(&mut self, rope: u64) {
        let number = |number| LinkId::Hung { rope, number };
        let of_it: Vec<LinkId> = self
            .links
            .held
            .range(number(0)..=number(u32::MAX))
            .map(|(id, _)| *id)
            .collect();

        for id in of_it {
            self.links.lets_go(id);
        }
    }

    pub(crate) fn holds_by_a_rope(&mut self, ends: [Spot; 2], link: Link, goes_back: bool) {
        self.links.holds(link.id, ends, link, goes_back);
    }

    fn is_linked(&mut self, id: LinkId) {
        self.links.lets_go(id);

        let Some(sought) = self.links.sought.get(&id).copied() else {
            return;
        };
        let (Some((one, from)), Some((other, to))) =
            (self.found_at(&sought.from), self.found_at(&sought.to))
        else {
            return;
        };

        let aside = |end: DVec3, meant: DVec3| {
            let along = sought.to.at - sought.from.at;
            let along = DVec2::new(along.x, along.z).normalize_or_zero();

            DVec2::new(end.x - meant.x, end.z - meant.z)
                .perp_dot(along)
                .abs()
        };
        let is_askew = matches!(id, LinkId::Laid { .. })
            && aside(from, sought.from.at).max(aside(to, sought.to.at)) > FARTHEST_ASIDE_OF_A_LINK;

        if one == other || is_askew {
            return;
        }

        let stands_out = sought.by == By::Climb && sought.to.at.y - to.y > self.stride.step;
        let link = Link {
            id,
            from,
            to,
            by: sought.by,
            over: sought.over,
            costs: 0.0,
            in_front_at: sought.in_front_at,
            hangs: None,
        }
        .costing(sought.costs);

        self.links
            .holds(id, [one, other], link, sought.goes_back && !stands_out);
    }

    pub fn places(&mut self, by: u64, sought: Sought) {
        let id = LinkId::Placed(by);

        self.links.forgets(id);
        self.links.seeks(id, sought);
        self.is_linked(id);
    }

    pub fn takes_away(&mut self, by: u64) {
        self.links.forgets(LinkId::Placed(by));
    }

    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.links.from.values().flatten().map(|leads| &leads.link)
    }

    pub fn has_the_link(&self, link: &Link) -> bool {
        self.links.held.get(&link.id).is_some_and(|ends| {
            ends.iter()
                .flat_map(|spot| self.led_from(*spot))
                .any(|leads| leads.link == *link)
        })
    }

    pub(crate) fn passages(&self) -> impl Iterator<Item = &Link> {
        self.links
            .passages
            .iter()
            .filter_map(|id| Some((*id, self.links.held.get(id)?)))
            .flat_map(|(id, ends)| {
                ends.iter()
                    .flat_map(|spot| self.led_from(*spot))
                    .map(|leads| &leads.link)
                    .filter(move |link| link.id == id)
            })
    }

    pub(crate) fn led_from(&self, spot: Spot) -> &[Leads] {
        self.links.from.get(&spot).map_or(&[], Vec::as_slice)
    }

    pub fn climb_beside(&self, feet: DVec3, within: f64) -> Option<Link> {
        TileAt::within(feet, SOUGHT_ACROSS)
            .into_iter()
            .filter_map(|tile| self.links.beside.get(&tile))
            .flatten()
            .filter_map(|id| {
                let [one, _] = self.links.held.get(id)?;

                self.led_from(*one)
                    .iter()
                    .map(|leads| leads.link)
                    .find(|link| link.id == *id && link.by == By::Climb)
            })
            .filter(|link| {
                let (low, high) = (link.from.y.min(link.to.y), link.from.y.max(link.to.y));

                feet.y > low + self.stride.step && feet.y < high
            })
            .map(|link| {
                let from = DVec2::new(link.from.x, link.from.z);
                let share = (DVec2::new(feet.x, feet.z) - from).dot(link.along())
                    / link.along().length_squared().max(f64::EPSILON);

                let beside = from + link.along() * share.clamp(0.0, 1.0);

                (beside.distance(DVec2::new(feet.x, feet.z)), link)
            })
            .filter(|(apart, _)| *apart <= within)
            .min_by(|one, other| one.0.total_cmp(&other.0))
            .map(|(_, link)| link)
    }

    pub fn lift(&mut self, at: TileAt) -> Option<Arc<Tile>> {
        let of_it: Vec<LinkId> = self
            .links
            .sought
            .range(
                LinkId::Laid {
                    tile: at,
                    number: 0,
                }..=LinkId::Laid {
                    tile: at,
                    number: u32::MAX,
                },
            )
            .map(|(id, _)| *id)
            .collect();

        for id in of_it {
            self.links.forgets(id);
        }

        let lifted = self.tiles.remove(&at);

        self.links_anew(at);

        let lifted = lifted?;

        for footing in lifted.tile.footings_but_plain() {
            if let Some(tiles) = self.footings.get_mut(&footing) {
                *tiles -= 1;

                if *tiles == 0 {
                    self.footings.remove(&footing);
                }
            }
        }

        for edge in Edge::ALL {
            if let Some(beyond) = self.tiles.get_mut(&at.beyond(edge)) {
                for joins in beyond.joins.values_mut() {
                    joins.retain(|join| join.to.tile != at);
                }

                beyond.joins.retain(|_, joins| !joins.is_empty());
            }
        }

        Some(lifted.tile)
    }

    pub(crate) fn tile(&self, at: TileAt) -> Option<&Tile> {
        self.tiles.get(&at).map(|laid| &*laid.tile)
    }

    pub(crate) fn sides_of(&self, spot: Spot) -> impl Iterator<Item = [DVec3; 2]> + '_ {
        self.tile(spot.tile).into_iter().flat_map(move |tile| {
            let sides = tile
                .polygons
                .get(spot.polygon as usize)
                .map_or(0, |polygon| polygon.corners.len());

            (0..sides).map(move |side| tile.side(spot.polygon, side))
        })
    }

    pub(crate) fn middle_of(&self, spot: Spot) -> Option<DVec3> {
        Some(
            self.tile(spot.tile)?
                .polygons
                .get(spot.polygon as usize)?
                .middle,
        )
    }

    pub fn footing(&self, spot: Spot) -> Footing {
        self.tile(spot.tile)
            .and_then(|tile| tile.polygons.get(spot.polygon as usize))
            .map_or(Footing::PLAIN, |polygon| polygon.footing)
    }

    pub(crate) fn has_laid(&self, footing: Footing) -> bool {
        self.footings.contains_key(&footing)
    }

    pub(crate) fn has_laid_kinds(&self) -> bool {
        !self.footings.is_empty()
    }

    pub(crate) fn times(&self, able: &Able, spot: Spot) -> f64 {
        if able.tolls.is_empty() {
            1.0
        } else {
            able.tolls.times(self.footing(spot))
        }
    }

    pub(crate) fn is_allowed(&self, able: &Able, spot: Spot) -> bool {
        able.tolls.is_empty() || able.tolls.allows(self.footing(spot))
    }

    pub(crate) fn nearest_allowed(&self, able: &Able, at: DVec3) -> Option<(Spot, DVec3)> {
        let (spot, on) = self.nearest(at)?;

        if self.is_allowed(able, spot) {
            return Some((spot, on));
        }

        let beside = End {
            at: on,
            across: CELLS_A_BORDER_IS_ROUNDED_BY * self.stride.cells().across,
            below: self.stride.step,
            above: self.stride.step,
        };

        self.nearest_among(&beside, HEIGHT_COUNTS_TIMES, |spot| {
            self.is_allowed(able, spot)
        })
    }

    pub(crate) fn next_to(&self, spot: Spot) -> Vec<(Spot, [DVec3; 2])> {
        let Some(laid) = self.tiles.get(&spot.tile) else {
            return Vec::new();
        };
        let tile = &laid.tile;
        let Some(polygon) = tile.polygons.get(spot.polygon as usize) else {
            return Vec::new();
        };

        let within = polygon
            .sides
            .iter()
            .enumerate()
            .filter_map(|(index, side)| match side {
                Side::Within(other) => Some((
                    Spot {
                        tile: spot.tile,
                        polygon: *other,
                    },
                    tile.side(spot.polygon, index),
                )),
                Side::Wall | Side::Border(_) => None,
            });
        let across = laid
            .joins
            .get(&spot.polygon)
            .into_iter()
            .flatten()
            .map(|join| (join.to, join.between));

        within.chain(across).collect()
    }

    pub fn nearest(&self, at: DVec3) -> Option<(Spot, DVec3)> {
        let end = End {
            at,
            across: SOUGHT_ACROSS,
            below: self.stride.height,
            above: self.stride.height,
        };

        self.nearest_among(&end, HEIGHT_COUNTS_TIMES, |_| true)
    }

    fn found_at(&self, end: &End) -> Option<(Spot, DVec3)> {
        self.nearest_among(end, 0.0, |_| true)
    }

    fn nearest_among(
        &self,
        end: &End,
        height_counts: f64,
        counts: impl Fn(Spot) -> bool,
    ) -> Option<(Spot, DVec3)> {
        let End {
            at,
            across,
            below,
            above,
        } = *end;

        let [lower, upper] = [below, above].map(|height| DVec3::new(across, height, across));
        let flat = DVec2::new(at.x, at.z);
        let mut best: Option<(f64, Spot, DVec3)> = None;

        for tile in TileAt::within(at, across) {
            let Some(laid) = self.tile(tile) else {
                continue;
            };

            for (index, polygon) in laid.polygons.iter().enumerate() {
                let is_near = (polygon.least - upper).cmple(at).all()
                    && (polygon.most + lower).cmpge(at).all();

                if !is_near {
                    continue;
                }

                let index = index as u32;
                let on = laid.nearest_within(index, flat);
                let rises = on.y - at.y;

                if rises > above || -rises > below {
                    continue;
                }

                let apart =
                    DVec2::new(on.x, on.z).distance_squared(flat) + (rises * height_counts).powi(2);
                let spot = Spot {
                    tile,
                    polygon: index,
                };

                if apart <= across * across
                    && best.is_none_or(|(nearest, ..)| apart < nearest)
                    && counts(spot)
                {
                    best = Some((apart, spot, on));
                }
            }
        }

        best.map(|(_, spot, on)| (spot, on))
    }

    pub fn is_never_walked(&self, able: &Able, at: DVec3) -> bool {
        self.nearest(at).is_some() && self.nearest_allowed(able, at).is_none()
    }

    pub fn nearest_walked(&self, able: &Able, at: DVec3) -> Option<DVec3> {
        let end = End {
            at,
            across: SOUGHT_ACROSS,
            below: self.stride.height,
            above: self.stride.height,
        };

        self.nearest_among(&end, HEIGHT_COUNTS_TIMES, |spot| {
            self.is_allowed(able, spot)
        })
        .map(|(_, on)| on)
    }

    pub fn is_on_what_is_never_walked(&self, able: &Able, at: DVec3) -> bool {
        able.tolls.has_never()
            && self.nearest(at).is_some()
            && self.nearest_walked(able, at).is_none_or(|on| {
                DVec2::new(on.x, on.z).distance(DVec2::new(at.x, at.z))
                    > METRES_OVER_A_BORDER_THAT_ARE_STILL_ON_IT
            })
    }

    pub fn stands(&self, at: DVec3) -> bool {
        self.stands_of(&Able::default(), at)
    }

    pub fn stands_of(&self, able: &Able, at: DVec3) -> bool {
        self.nearest(at).is_some_and(|(spot, on)| {
            DVec2::new(on.x, on.z).distance(DVec2::new(at.x, at.z)) < 1e-6
                && (on.y - at.y).abs() <= self.stride.step + self.stride.cells().rise
                && self.is_allowed(able, spot)
        })
    }
}
