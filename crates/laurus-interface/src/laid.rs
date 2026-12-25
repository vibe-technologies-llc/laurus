use std::{collections::BTreeMap, mem};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub at: [f32; 2],
    pub size: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Holds {
    #[default]
    Down,
    Across,
    Over,
    Wraps,
    Grid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Gathers {
    #[default]
    Stretched,
    At(f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scrolled {
    pub inside: Rect,
    pub along: usize,
    pub at: f32,
    pub most: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub holds: Holds,
    pub gathers: Gathers,
    pub stands: [f32; 2],
    pub wide: Option<f32>,
    pub high: Option<f32>,
    pub share: Option<f32>,
    pub fills: bool,
    pub gap: f32,
    pub columns: usize,
    pub within: [f32; 2],
    pub apart: [f32; 2],
    pub scrolls_to: Option<f32>,
    pub rows_stand: f32,
    pub is_given_a_width: bool,
    pub holds_rows_that_turn: bool,
    pub heeds_the_room_down: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub shape: Shape,
    pub children: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letters {
    AsAuthored,
    Larger,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grows {
    pub to: [f32; 2],
    pub air: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asked {
    room: [u32; 2],
    is_grown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sized {
    asked: Asked,
    size: [f32; 2],
    laying: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes {
    last: Option<Sized>,
    before: Vec<Sized>,
    whole: Option<([u32; 2], [f32; 2])>,
    along: Option<Box<OfChildren>>,
}

#[derive(Clone, Debug, PartialEq)]
struct OfChildren {
    inside: [u32; 2],
    is_grown: bool,
    is_each_by_itself: bool,
    sizes: Vec<[f32; 2]>,
    stale: Vec<usize>,
}

pub struct Laying<'a, Words> {
    pub blocks: &'a [Block],
    pub words: Words,
    pub grows: Option<Grows>,
    pub sizes: &'a mut [Sizes],
    pub laying: u32,
    pub rects: Vec<Rect>,
    pub scrolled: BTreeMap<usize, Scrolled>,
    pub rows: Vec<Option<usize>>,
}

struct Placed {
    child: usize,
    size: [f32; 2],
}

#[derive(Default)]
struct Row {
    placed: Vec<Placed>,
    wide: f32,
    high: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub at: Option<[f32; 2]>,
    pub toward: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Below,
    Above,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leans {
    pub toward: Beside,
    pub along_it: f32,
    pub is_as_wide: bool,
    pub goes_round: bool,
}

const LEAST_SHARE_OF_THE_SCREEN: f32 = 0.2;
const STRAIGHT_DOWN: [f32; 2] = [0.0, 1.0];
const AS_LONG_AS_IT_LIKES: f32 = 1e7;
const ACROSS: usize = 0;
const DOWN: usize = 1;
const A_ROW_MAY_BE_OVER_BY: f32 = 0.01;
const ROOMS_REMEMBERED: usize = 4;
const MOST_STALE: usize = 32;

impl Rect {
    pub fn holds(&self, at: [f32; 2]) -> bool {
        [ACROSS, DOWN]
            .into_iter()
            .all(|axis| at[axis] >= self.at[axis] && at[axis] < self.at[axis] + self.size[axis])
    }

    pub fn middle(&self) -> [f32; 2] {
        [ACROSS, DOWN].map(|axis| self.at[axis] + self.size[axis] / 2.0)
    }

    pub fn within(&self, edge: f32) -> Self {
        self.within_by([edge; 2])
    }

    pub fn within_by(&self, edges: [f32; 2]) -> Self {
        let edges = [ACROSS, DOWN].map(|axis| edges[axis].min(self.size[axis] / 2.0));

        Self {
            at: [self.at[0] + edges[0], self.at[1] + edges[1]],
            size: [self.size[0] - 2.0 * edges[0], self.size[1] - 2.0 * edges[1]],
        }
    }

    pub fn grown_about(&self, about: [f32; 2], times: f32) -> Self {
        Self {
            at: [ACROSS, DOWN].map(|axis| about[axis] + (self.at[axis] - about[axis]) * times),
            size: self.size.map(|size| size * times),
        }
    }

    pub fn moved_by(&self, by: [f32; 2]) -> Self {
        Self {
            at: [ACROSS, DOWN].map(|axis| self.at[axis] + by[axis]),
            size: self.size,
        }
    }

    pub fn cut_to(&self, other: Option<&Self>) -> Self {
        let Some(other) = other else {
            return *self;
        };

        let from = [ACROSS, DOWN].map(|axis| self.at[axis].max(other.at[axis]));
        let to = [ACROSS, DOWN]
            .map(|axis| (self.at[axis] + self.size[axis]).min(other.at[axis] + other.size[axis]));

        Self {
            at: from,
            size: [ACROSS, DOWN].map(|axis| (to[axis] - from[axis]).max(0.0)),
        }
    }

    fn left_for(&self, size: [f32; 2], stands: [f32; 2]) -> Self {
        let left = [ACROSS, DOWN].map(|axis| (self.size[axis] - size[axis]).max(0.0));

        Self {
            at: [ACROSS, DOWN].map(|axis| {
                self.at[axis]
                    + (self.size[axis] - left[axis] - size[axis]) / 2.0
                    + size[axis] * stands[axis]
            }),
            size: left,
        }
    }

    fn held_inside(&self, aim: &Aim) -> ([f32; 2], Option<[f32; 2]>) {
        let is_inside = |at: &[f32; 2]| {
            [ACROSS, DOWN].into_iter().all(|axis| {
                (at[axis] - self.at[axis]).clamp(0.0, self.size[axis]) == at[axis] - self.at[axis]
            })
        };

        if let Some(at) = aim.at.filter(is_inside) {
            return (at, None);
        }

        let middle = self.middle();
        let along = aim.at.map_or(aim.toward, |at| {
            [ACROSS, DOWN].map(|axis| at[axis] - middle[axis])
        });
        let long = along[ACROSS].hypot(along[DOWN]);

        let toward = if long.is_finite() && long > 0.0 {
            along.map(|part| part / long)
        } else {
            STRAIGHT_DOWN
        };
        let to_the_edge = [ACROSS, DOWN]
            .into_iter()
            .filter(|axis| toward[*axis] != 0.0)
            .map(|axis| self.size[axis] / 2.0 / toward[axis].abs())
            .fold(f32::MAX, f32::min);

        (
            [ACROSS, DOWN].map(|axis| middle[axis] + toward[axis] * to_the_edge),
            Some(toward),
        )
    }

    fn placing(&self, size: [f32; 2], shares: [f32; 2]) -> Self {
        Self {
            at: [ACROSS, DOWN]
                .map(|axis| self.at[axis] + (self.size[axis] - size[axis]) * shares[axis]),
            size,
        }
    }
}

impl Beside {
    const fn opposite(self) -> Self {
        match self {
            Self::Below => Self::Above,
            Self::Above => Self::Below,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    const fn along(self) -> usize {
        match self {
            Self::Left | Self::Right => ACROSS,
            Self::Below | Self::Above => DOWN,
        }
    }

    const fn across(self) -> [Self; 2] {
        match self {
            Self::Left | Self::Right => [Self::Below, Self::Above],
            Self::Below | Self::Above => [Self::Right, Self::Left],
        }
    }

    fn room(self, of: &Rect, screen: [f32; 2]) -> f32 {
        let along = self.along();

        match self {
            Self::Above | Self::Left => of.at[along],
            Self::Below | Self::Right => screen[along] - of.at[along] - of.size[along],
        }
    }
}

impl Leans {
    fn sides(&self) -> impl Iterator<Item = Beside> {
        [self.toward, self.toward.opposite()]
            .into_iter()
            .chain(self.toward.across().into_iter().filter(|_| self.goes_round))
    }
}

impl<Words: FnMut(usize, f32, Letters) -> [f32; 2]> Laying<'_, Words> {
    fn given(&self, block: usize, room: [f32; 2]) -> [Option<f32>; 2] {
        let shape = &self.blocks[block].shape;

        [
            shape.share.map(|share| share * room[0]).or(shape.wide),
            shape.high,
        ]
    }

    fn needs(&mut self, block: usize, room: [f32; 2], given: [Option<f32>; 2]) -> [f32; 2] {
        let shape = self.blocks[block].shape;
        let edges = shape.within.map(|edge| 2.0 * edge);
        let inside =
            [ACROSS, DOWN].map(|axis| (given[axis].unwrap_or(room[axis]) - edges[axis]).max(0.0));

        let letters = match self.grows {
            Some(_) => Letters::Larger,
            None => Letters::AsAuthored,
        };
        let words = (self.words)(block, inside[0], letters);
        let mut children = self.size_of_children(block, shape.room_for_children(inside));

        if shape.holds_rows_that_turn && shape.scrolls_along() != Some(ACROSS) {
            let is_said = given[ACROSS].is_some() || shape.is_given_a_width;
            let wide = if is_said {
                inside[ACROSS]
            } else {
                words[ACROSS].max(children[ACROSS])
            };

            if shape.holds == Holds::Across || !is_said {
                children[DOWN] = self.high_once_as_wide_as(block, [wide, inside[DOWN]]);
            }
        }

        if let Some(along) = shape.scrolls_along() {
            children[along] = children[along].min(inside[along]);
        }

        [ACROSS, DOWN].map(|axis| words[axis].max(children[axis]) + edges[axis])
    }

    fn high_once_as_wide_as(&mut self, block: usize, inside: [f32; 2]) -> f32 {
        let blocks = self.blocks;
        let Block { shape, children } = &blocks[block];
        let room = shape.room_for_children(inside);

        match shape.holds {
            Holds::Across => self
                .sizes_along(children, ACROSS, shape, room)
                .into_iter()
                .map(|size| size[DOWN])
                .fold(0.0, f32::max),

            Holds::Down | Holds::Over | Holds::Wraps | Holds::Grid => {
                self.size_of_children(block, room)[DOWN]
            }
        }
    }

    fn needs_as_authored(
        &mut self,
        block: usize,
        room: [f32; 2],
        given: [Option<f32>; 2],
    ) -> [f32; 2] {
        let grows = self.grows.take();
        let needs = self.needs(block, room, given);

        self.grows = grows;

        needs
    }

    fn grown(&mut self, block: usize, room: [f32; 2], said: [Option<f32>; 2]) -> [Option<f32>; 2] {
        let Some(Grows { to: most, air }) = self.grows else {
            return said;
        };
        let Block { shape, children } = &self.blocks[block];
        let is_a_share = shape.share.is_some();

        let air = if children.is_empty() { air } else { 0.0 };
        let mut given = said;

        for axis in [ACROSS, DOWN] {
            let Some(said) = said[axis].filter(|_| axis == DOWN || !is_a_share) else {
                continue;
            };
            let larger = self.needs(block, room, given)[axis];

            if larger + air > said {
                let as_authored = self.needs_as_authored(block, room, given)[axis];
                let around = (said - as_authored).clamp(0.0, air);

                let lacks = (larger + around - as_authored.max(said)).max(0.0);

                given[axis] = Some((said + lacks).min(most[axis].max(said)));
            }
        }

        given
    }

    fn size(&mut self, block: usize, room: [f32; 2]) -> [f32; 2] {
        let [wide, high] = room.map(f32::to_bits);

        let asked = Asked {
            room: [
                wide,
                if self.blocks[block].shape.heeds_the_room_down {
                    high
                } else {
                    0
                },
            ],
            is_grown: self.grows.is_some(),
        };

        if let Some(size) = self.sizes[block].of(asked, self.laying) {
            return size;
        }

        let size = self.size_worked_out(block, room);

        self.sizes[block].remembers(Sized {
            asked,
            size,
            laying: self.laying,
        });

        size
    }

    fn size_worked_out(&mut self, block: usize, room: [f32; 2]) -> [f32; 2] {
        let said = self.given(block, room);
        let given = self.grown(block, room, said);

        if let [Some(wide), Some(high)] = given {
            return [wide, high];
        }

        let needs = self.needs(block, room, given);

        [ACROSS, DOWN].map(|axis| given[axis].unwrap_or(needs[axis]))
    }

    fn outer(&mut self, block: usize, room: [f32; 2]) -> [f32; 2] {
        let apart = self.blocks[block].shape.apart.map(|apart| 2.0 * apart);
        let room = [ACROSS, DOWN].map(|axis| (room[axis] - apart[axis]).max(0.0));
        let size = self.size(block, room);

        [ACROSS, DOWN].map(|axis| size[axis] + apart[axis])
    }

    fn size_of_children(&mut self, block: usize, inside: [f32; 2]) -> [f32; 2] {
        let blocks = self.blocks;
        let Block { shape, children } = &blocks[block];

        if matches!(shape.holds, Holds::Wraps | Holds::Grid) {
            return self.size_of_rows(block, inside);
        }

        let mut whole = [0.0_f32; 2];
        let Some(along) = along(shape.holds) else {
            for child in children {
                let size = self.outer(*child, inside);

                whole = [whole[0].max(size[0]), whole[1].max(size[1])];
            }

            return whole;
        };

        let gaps = shape.gap * children.len().saturating_sub(1) as f32;

        if let Some(remembered) = self.those_each_by_itself(block, inside) {
            for size in &remembered.sizes {
                whole[along] += size[along];
                whole[1 - along] = whole[1 - along].max(size[1 - along]);
            }

            whole[along] += gaps;
            self.sizes[block].along = Some(remembered);

            return whole;
        }

        let mut room = inside;

        room[along] = (room[along] - gaps).max(0.0);

        for child in children {
            let size = self.outer(*child, room);

            room[along] = (room[along] - size[along]).max(0.0);
            whole[along] += size[along];
            whole[1 - along] = whole[1 - along].max(size[1 - along]);
        }

        whole[along] += gaps;

        whole
    }

    fn size_of_rows(&mut self, block: usize, inside: [f32; 2]) -> [f32; 2] {
        let shape = self.blocks[block].shape;
        let rows = self.rows_of(block, inside);

        let high: f32 = rows.iter().map(|row| row.high).sum();
        let gaps = shape.gap * rows.len().saturating_sub(1) as f32;

        let wide = match shape.holds {
            Holds::Grid => {
                let columns = shape.columns.max(1);
                let widest = rows
                    .iter()
                    .flat_map(|row| &row.placed)
                    .map(|placed| placed.size[ACROSS])
                    .fold(0.0, f32::max);

                if rows.is_empty() {
                    0.0
                } else {
                    widest * columns as f32 + shape.gap * (columns - 1) as f32
                }
            }

            _ => rows.iter().map(|row| row.wide).fold(0.0, f32::max),
        };

        [wide, high + gaps]
    }

    fn rows_of(&mut self, block: usize, inside: [f32; 2]) -> Vec<Row> {
        let blocks = self.blocks;
        let Block { shape, children } = &blocks[block];

        if shape.holds == Holds::Grid {
            let columns = shape.columns.max(1);
            let mut room = inside;

            room[ACROSS] = shape.wide_of_a_cell(inside[ACROSS]);

            return children
                .chunks(columns)
                .map(|children| {
                    let mut row = Row::default();

                    for child in children {
                        let size = self.outer(*child, room);

                        row.add(*child, size, shape.gap);
                    }

                    row
                })
                .collect();
        }

        let breaks = shape.has_a_width_of_its_own() || shape.is_given_a_width;
        let mut room = inside;

        if !breaks {
            let gaps = shape.gap * children.len().saturating_sub(1) as f32;

            room[ACROSS] = (room[ACROSS] - gaps).max(0.0);
        }

        let mut rows: Vec<Row> = Vec::new();

        for child in children {
            let size = self.outer(*child, room);

            if !breaks {
                room[ACROSS] = (room[ACROSS] - size[ACROSS]).max(0.0);
            }

            let is_full = rows.last().is_none_or(|row| {
                breaks
                    && row.wide + shape.gap + size[ACROSS] > inside[ACROSS] + A_ROW_MAY_BE_OVER_BY
            });

            if is_full {
                rows.push(Row::default());
            }

            if let Some(row) = rows.last_mut() {
                row.add(*child, size, shape.gap);
            }
        }

        rows
    }

    fn lay_rows(&mut self, block: usize, inside: Rect) {
        let shape = self.blocks[block].shape;
        let rows = self.rows_of(block, inside.size);
        let cell = shape.wide_of_a_cell(inside.size[ACROSS]);
        let is_a_grid = shape.holds == Holds::Grid;

        let mut top = inside.at[DOWN];

        for (number, row) in rows.into_iter().enumerate() {
            let used = if is_a_grid {
                let count = row.placed.len();

                cell * count as f32 + shape.gap * count.saturating_sub(1) as f32
            } else {
                row.wide
            };
            let mut left =
                inside.at[ACROSS] + (inside.size[ACROSS] - used).max(0.0) * shape.rows_stand;

            for Placed { child, size } in row.placed {
                let own = self.blocks[child].shape;
                let is_given = self.given(child, inside.size)[DOWN].is_some();

                let mut size = size;
                let mut lower = 0.0;
                let wide_of_its_place = if is_a_grid { cell } else { size[ACROSS] };

                if is_a_grid && own.fills {
                    size = [cell, row.high];
                } else {
                    match shape.gathers {
                        Gathers::Stretched if !is_given => size[DOWN] = row.high,
                        Gathers::Stretched => {}
                        Gathers::At(share) => lower = (row.high - size[DOWN]) * share,
                    }
                }

                let stands = Rect {
                    at: [left, top + lower],
                    size,
                };

                self.rows[child] = Some(number);
                self.lay(child, stands.within_by(own.apart));
                left += wide_of_its_place + shape.gap;
            }

            top += row.high + shape.gap;
        }
    }

    pub fn lay(&mut self, block: usize, rect: Rect) {
        let blocks = self.blocks;
        let Block { shape, children } = &blocks[block];

        self.rects[block] = rect;

        if children.is_empty() && shape.scrolls_to.is_none() {
            return;
        }

        let inside = rect.within_by(shape.within);

        if matches!(shape.holds, Holds::Wraps | Holds::Grid) {
            let inside = self.scrolled_to(block, DOWN, inside);

            self.lay_rows(block, inside);

            return;
        }

        match along(shape.holds) {
            None => {
                for child in children {
                    self.lay_over(*child, inside);
                }
            }

            Some(along) => {
                let inside = self.scrolled_to(block, along, inside);

                self.lay_along(block, along, inside);
            }
        }
    }

    fn scrolled_to(&mut self, block: usize, along: usize, inside: Rect) -> Rect {
        let shape = self.blocks[block].shape;
        let Some(to) = shape.scrolls_to else {
            return inside;
        };

        let whole = self.whole_of_children(block, shape.room_for_children(inside.size))[along];
        let most = (whole - inside.size[along]).max(0.0);
        let at = to.clamp(0.0, most);

        self.scrolled.insert(
            block,
            Scrolled {
                inside,
                along,
                at,
                most,
            },
        );

        let mut moved = inside;

        moved.at[along] -= at;
        moved.size[along] = moved.size[along].max(whole);
        moved
    }

    pub fn lay_over(&mut self, block: usize, inside: Rect) {
        let shape = self.blocks[block].shape;
        let room = inside.within_by(shape.apart);

        let rect = if shape.fills {
            room
        } else {
            room.placing(self.size(block, room.size), shape.stands)
        };

        self.lay(block, rect);
    }

    pub fn lay_at(&mut self, block: usize, at: [f32; 2], room: [f32; 2]) {
        let size = self.size(block, room);
        let stands = self.blocks[block].shape.stands;

        self.lay(
            block,
            Rect {
                at: [ACROSS, DOWN].map(|axis| at[axis] - size[axis] * stands[axis]),
                size,
            },
        );
    }

    pub fn lay_on_screen(&mut self, block: usize, aim: &Aim, room: [f32; 2]) -> Option<[f32; 2]> {
        let size = self.size(block, room);
        let shape = self.blocks[block].shape;

        let stands_within = Rect {
            at: [0.0; 2],
            size: room,
        }
        .within_by(shape.apart)
        .left_for(size, shape.stands);
        let (at, held_toward) = stands_within.held_inside(aim);

        self.lay(
            block,
            Rect {
                at: [ACROSS, DOWN].map(|axis| at[axis] - size[axis] * shape.stands[axis]),
                size,
            },
        );

        held_toward
    }

    pub fn lay_beside(&mut self, block: usize, of: &Rect, leans: Leans, screen: [f32; 2]) {
        let apart = self.blocks[block].shape.apart;
        let within = [ACROSS, DOWN].map(|axis| (screen[axis] - 2.0 * apart[axis]).max(0.0));
        let room_at = |side: Beside| side.room(of, screen) - 2.0 * apart[side.along()];

        let wants = self.size(block, within);
        let fits = leans
            .sides()
            .find(|side| room_at(*side) >= wants[side.along()]);
        let toward = fits.unwrap_or_else(|| {
            leans
                .sides()
                .reduce(|one, other| {
                    if room_at(other) > room_at(one) {
                        other
                    } else {
                        one
                    }
                })
                .unwrap_or(leans.toward)
        });

        let along = toward.along();
        let mut room = within;

        if room_at(toward) >= screen[along] * LEAST_SHARE_OF_THE_SCREEN || fits.is_some() {
            room[along] = room[along].min(room_at(toward));
        }

        let mut size = if wants[along] > room[along] {
            self.size(block, room)
        } else {
            wants
        };

        if leans.is_as_wide && along == DOWN {
            size[ACROSS] = size[ACROSS].max(of.size[ACROSS]);
        }

        let size = [ACROSS, DOWN].map(|axis| size[axis].min(room[axis]));

        let at = [ACROSS, DOWN].map(|axis| {
            let at = if axis != along {
                of.at[axis] + (of.size[axis] - size[axis]) * leans.along_it
            } else if matches!(toward, Beside::Above | Beside::Left) {
                of.at[axis] - apart[axis] - size[axis]
            } else {
                of.at[axis] + of.size[axis] + apart[axis]
            };

            at.min(screen[axis] - apart[axis] - size[axis])
                .max(apart[axis].min(screen[axis] - size[axis]))
        });

        self.lay(block, Rect { at, size });
    }

    fn shared_among_fillers(
        &mut self,
        children: &[usize],
        along: usize,
        room: [f32; 2],
    ) -> Vec<f32> {
        let blocks = self.blocks;
        let fillers: Vec<usize> = children
            .iter()
            .copied()
            .filter(|child| blocks[*child].shape.fills)
            .collect();
        let alike = room[along] / fillers.len().max(1) as f32;

        let shares = vec![alike; fillers.len()];

        let Some(Grows { air, .. }) = self.grows.filter(|_| along == ACROSS && shares.len() > 1)
        else {
            return shares;
        };
        let mut on_one_line = room;

        on_one_line[along] = AS_LONG_AS_IT_LIKES;

        let needs: Vec<f32> = fillers
            .iter()
            .map(|child| {
                let air = if blocks[*child].children.is_empty() {
                    air
                } else {
                    0.0
                };

                self.outer(*child, on_one_line)[along] + air
            })
            .collect();

        shared_by_need(&needs, room[along]).unwrap_or(shares)
    }

    fn sizes_along(
        &mut self,
        children: &[usize],
        along: usize,
        shape: &Shape,
        inside: [f32; 2],
    ) -> Vec<[f32; 2]> {
        let mut room = inside;
        let mut sizes = vec![[0.0; 2]; children.len()];

        room[along] = (room[along] - shape.gap * children.len().saturating_sub(1) as f32).max(0.0);

        for (size, child) in sizes.iter_mut().zip(children) {
            if !self.blocks[*child].shape.fills {
                *size = self.outer(*child, room);
                room[along] = (room[along] - size[along]).max(0.0);
            }
        }

        let mut fillers = self.shared_among_fillers(children, along, room).into_iter();

        for (size, child) in sizes.iter_mut().zip(children) {
            if self.blocks[*child].shape.fills
                && let Some(of_a_filler) = fillers.next()
            {
                let mut room = room;

                room[along] = of_a_filler;
                *size = self.outer(*child, room);
                size[along] = of_a_filler;
            }
        }

        sizes
    }

    fn whole_of_children(&mut self, block: usize, room: [f32; 2]) -> [f32; 2] {
        let asked = room.map(f32::to_bits);
        let remembered = self.sizes[block]
            .whole
            .filter(|(room, _)| *room == asked)
            .map(|(_, whole)| whole);

        remembered.unwrap_or_else(|| {
            let whole = self.size_of_children(block, room);

            self.sizes[block].whole = Some((asked, whole));

            whole
        })
    }

    fn along_as_remembered(
        &mut self,
        block: usize,
        along: usize,
        inside: [f32; 2],
    ) -> Box<OfChildren> {
        if let Some(remembered) = self.those_each_by_itself(block, inside) {
            return remembered;
        }

        let asked = inside.map(f32::to_bits);
        let is_grown = self.grows.is_some();

        let remembered = self.sizes[block].along.take().filter(|remembered| {
            remembered.inside == asked
                && remembered.is_grown == is_grown
                && remembered.stale.is_empty()
        });

        remembered.unwrap_or_else(|| {
            let blocks = self.blocks;
            let Block { shape, children } = &blocks[block];

            Box::new(OfChildren {
                inside: asked,
                is_grown,
                is_each_by_itself: along == DOWN
                    && children.iter().all(|child| self.is_by_itself(*child)),
                sizes: self.sizes_along(children, along, shape, inside),
                stale: Vec::new(),
            })
        })
    }

    fn is_by_itself(&self, child: usize) -> bool {
        let shape = &self.blocks[child].shape;

        !shape.fills && !shape.heeds_the_room_down
    }

    fn those_each_by_itself(&mut self, block: usize, inside: [f32; 2]) -> Option<Box<OfChildren>> {
        let blocks = self.blocks;
        let is_grown = self.grows.is_some();
        let mut remembered = self.sizes[block].along.take_if(|remembered| {
            remembered.is_each_by_itself
                && remembered.is_grown == is_grown
                && remembered.inside[ACROSS] == inside[ACROSS].to_bits()
        })?;

        for child in mem::take(&mut remembered.stale) {
            if !self.is_by_itself(child) {
                return None;
            }

            let at = blocks[block]
                .children
                .iter()
                .position(|one| *one == child)?;

            remembered.sizes[at] = self.outer(child, inside);
        }

        Some(remembered)
    }

    fn lay_along(&mut self, block: usize, along: usize, inside: Rect) {
        let across = 1 - along;
        let blocks = self.blocks;
        let Block { shape, children } = &blocks[block];
        let of_children = self.along_as_remembered(block, along, inside.size);
        let mut at = inside.at;

        for (size, child) in of_children.sizes.iter().copied().zip(children) {
            let own = &blocks[*child].shape;
            let mut size = size;

            let is_given = self.given(*child, inside.size)[across].is_some();
            let shares = match shape.gathers {
                Gathers::Stretched if !is_given => {
                    size[across] = inside.size[across];

                    0.0
                }

                Gathers::Stretched => 0.0,
                Gathers::At(share) => share,
            };
            let mut stands = at;

            stands[across] += (inside.size[across] - size[across]) * shares;
            self.lay(*child, Rect { at: stands, size }.within_by(own.apart));
            at[along] += size[along] + shape.gap;
        }

        self.sizes[block].along = Some(of_children);
    }
}

impl Sizes {
    fn of(&mut self, asked: Asked, laying: u32) -> Option<[f32; 2]> {
        let sized = self
            .last
            .iter_mut()
            .chain(&mut self.before)
            .find(|sized| sized.asked == asked)?;

        sized.laying = laying;

        Some(sized.size)
    }

    fn remembers(&mut self, sized: Sized) {
        let Some(last) = self.last.replace(sized) else {
            return;
        };

        if self.before.len() >= ROOMS_REMEMBERED {
            self.before.retain(|before| before.laying == sized.laying);
        }

        self.before.push(last);
    }

    pub fn forget(&mut self) {
        self.last = None;
        self.before.clear();
        self.whole = None;
        self.along = None;
    }

    pub fn with_children_numbered_anew(mut self) -> Self {
        self.along.take_if(|along| !along.stale.is_empty());

        self
    }

    pub fn forget_one_of_its_children(&mut self, child: usize) {
        self.last = None;
        self.before.clear();
        self.whole = None;

        if let Some(along) = &mut self.along {
            along.stale.push(child);
        }

        self.along
            .take_if(|along| along.stale.len() > MOST_STALE || !along.is_each_by_itself);
    }
}

impl Row {
    fn add(&mut self, child: usize, size: [f32; 2], gap: f32) {
        let gap = if self.placed.is_empty() { 0.0 } else { gap };

        self.wide += gap + size[ACROSS];
        self.high = self.high.max(size[DOWN]);
        self.placed.push(Placed { child, size });
    }
}

impl Shape {
    pub fn is_sized_as(&self, other: &Self) -> bool {
        let as_far_as_the_other = Self {
            scrolls_to: other.scrolls_to,
            ..*self
        };

        self.scrolls_to.is_some() == other.scrolls_to.is_some() && as_far_as_the_other == *other
    }

    fn scrolls_along(&self) -> Option<usize> {
        self.scrolls_to.and(match self.holds {
            Holds::Wraps | Holds::Grid => Some(DOWN),
            holds => along(holds),
        })
    }

    const fn has_a_width_of_its_own(&self) -> bool {
        self.wide.is_some() || self.share.is_some()
    }

    fn wide_of_a_cell(&self, inside: f32) -> f32 {
        let columns = self.columns.max(1);
        let gaps = self.gap * (columns - 1) as f32;

        ((inside - gaps) / columns as f32).max(0.0)
    }

    fn room_for_children(&self, inside: [f32; 2]) -> [f32; 2] {
        let mut room = inside;

        if let Some(along) = self.scrolls_along() {
            room[along] = AS_LONG_AS_IT_LIKES;
        }

        room
    }
}

fn shared_by_need(needs: &[f32], room: f32) -> Option<Vec<f32>> {
    if needs.iter().sum::<f32>() > room {
        return None;
    }

    let mut needing_more = vec![false; needs.len()];

    loop {
        let taken: f32 = needs
            .iter()
            .zip(&needing_more)
            .filter_map(|(need, needs_more)| needs_more.then_some(need))
            .sum();
        let others = needing_more
            .iter()
            .filter(|needs_more| !**needs_more)
            .count();

        let alike = (room - taken) / others.max(1) as f32;
        let before = needing_more.clone();

        for (needs_more, need) in needing_more.iter_mut().zip(needs) {
            *needs_more |= *need > alike;
        }

        if needing_more == before {
            return Some(
                needs
                    .iter()
                    .zip(needing_more)
                    .map(|(need, needs_more)| if needs_more { *need } else { alike })
                    .collect(),
            );
        }
    }
}

pub fn settles_widths(
    blocks: &mut [Block],
    on_the_screen: impl IntoIterator<Item = usize>,
    parents_first: &[usize],
) {
    for top in on_the_screen {
        let shape = &mut blocks[top].shape;

        shape.is_given_a_width = shape.fills && !shape.has_a_width_of_its_own();
    }

    for block in parents_first {
        let holds = blocks[*block].shape.holds;
        let gathers = blocks[*block].shape.gathers;

        for at in 0..blocks[*block].children.len() {
            let child = blocks[*block].children[at];
            let shape = &mut blocks[child].shape;

            let is_given = match holds {
                Holds::Down => gathers == Gathers::Stretched,
                Holds::Across | Holds::Over | Holds::Grid => shape.fills,
                Holds::Wraps => false,
            };

            shape.is_given_a_width = is_given && !shape.has_a_width_of_its_own();
        }
    }

    for block in parents_first.iter().rev() {
        let Block { shape, children } = &blocks[*block];

        let turns_itself = shape.holds == Holds::Wraps && shape.is_given_a_width;
        let turns = turns_itself
            || children
                .iter()
                .any(|child| blocks[*child].shape.holds_rows_that_turn);

        let heeds_the_room_down = shape.high.is_none()
            && (shape.scrolls_along() == Some(DOWN)
                || children
                    .iter()
                    .any(|child| blocks[*child].shape.heeds_the_room_down));

        let shape = &mut blocks[*block].shape;

        shape.holds_rows_that_turn = turns;
        shape.heeds_the_room_down = heeds_the_room_down;
    }
}

fn along(holds: Holds) -> Option<usize> {
    match holds {
        Holds::Across => Some(ACROSS),
        Holds::Down => Some(DOWN),
        Holds::Over | Holds::Wraps | Holds::Grid => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{
        Aim, Block, Gathers, Grows, Holds, Laying, Letters, Rect, Shape, Sizes, settles_widths,
    };

    const SCREEN: Rect = Rect {
        at: [0.0; 2],
        size: [1000.0, 500.0],
    };

    const MOST_ASKED_A_PANEL: usize = 12;
    const MOST_TIMES_AS_OFTEN: usize = 5;

    fn laid(blocks: &[Block], words: fn(usize, f32) -> [f32; 2]) -> Vec<Rect> {
        laid_growing(blocks, |block, room, _| words(block, room), false)
    }

    fn laid_growing(
        blocks: &[Block],
        words: impl FnMut(usize, f32, Letters) -> [f32; 2],
        grows: bool,
    ) -> Vec<Rect> {
        let mut blocks = blocks.to_vec();

        let parents_first: Vec<usize> = (0..blocks.len()).collect();

        settles_widths(&mut blocks, [0], &parents_first);

        let mut laying = Laying {
            blocks: &blocks,
            words,
            grows: grows.then_some(Grows {
                to: SCREEN.size,
                air: 10.0,
            }),
            sizes: &mut vec![Sizes::default(); blocks.len()],
            laying: 1,
            rects: vec![Rect::default(); blocks.len()],
            scrolled: BTreeMap::new(),
            rows: vec![None; blocks.len()],
        };

        laying.lay_over(0, SCREEN);
        laying.rects
    }

    fn of(wide: f32, high: f32) -> Block {
        Block {
            shape: Shape {
                wide: Some(wide),
                high: Some(high),
                ..Shape::default()
            },
            children: Vec::new(),
        }
    }

    #[test]
    fn a_column_is_as_wide_as_the_widest_in_it_and_stands_where_it_is_put() {
        let column = Block {
            shape: Shape {
                stands: [0.5, 1.0],
                gap: 10.0,
                within: [20.0; 2],
                apart: [5.0; 2],
                ..Shape::default()
            },
            children: vec![1, 2],
        };
        let words = Block::default();

        let rects = laid(&[column, words, of(60.0, 40.0)], |block, _| {
            if block == 1 { [100.0, 30.0] } else { [0.0; 2] }
        });

        assert_eq!(rects[0].size, [140.0, 120.0]);
        assert_eq!(rects[0].at, [430.0, 375.0]);
        assert_eq!(rects[1].at, [450.0, 395.0]);
        assert_eq!(rects[1].size, [100.0, 30.0]);
        assert_eq!(rects[2].at, [450.0, 435.0]);
        assert_eq!(rects[2].size, [60.0, 40.0]);
    }

    #[test]
    fn what_fills_takes_what_the_others_leave() {
        let row = Block {
            shape: Shape {
                holds: Holds::Across,
                gathers: Gathers::At(1.0),
                fills: true,
                ..Shape::default()
            },
            children: vec![1, 2, 3],
        };
        let filler = Block {
            shape: Shape {
                fills: true,
                ..Shape::default()
            },
            children: Vec::new(),
        };

        let rects = laid(&[row, of(200.0, 50.0), filler, of(100.0, 20.0)], |_, _| {
            [0.0; 2]
        });

        assert_eq!(rects[0], SCREEN);
        assert_eq!(rects[1].at, [0.0, 450.0]);
        assert_eq!(rects[2].size[0], 700.0);
        assert_eq!(rects[3].at, [900.0, 480.0]);
    }

    #[test]
    fn a_filler_that_needs_more_than_its_share_takes_it_from_those_that_need_less() {
        assert_eq!(
            super::shared_by_need(&[100.0, 50.0, 90.0, 180.0], 480.0),
            Some(vec![100.0, 100.0, 100.0, 180.0])
        );
        assert_eq!(
            super::shared_by_need(&[10.0, 20.0], 100.0),
            Some(vec![50.0, 50.0])
        );
        assert_eq!(super::shared_by_need(&[80.0, 80.0], 100.0), None);
    }

    #[test]
    fn what_is_held_on_screen_stands_at_the_edge_toward_what_it_is_of() {
        let within = Rect {
            at: [100.0, 50.0],
            size: [800.0, 400.0],
        };
        let held = |at, toward| within.held_inside(&Aim { at, toward });

        assert_eq!(held(Some([500.0, 60.0]), [0.0; 2]), ([500.0, 60.0], None));
        assert_eq!(
            held(Some([1300.0, 250.0]), [0.0; 2]),
            ([900.0, 250.0], Some([1.0, 0.0]))
        );
        assert_eq!(held(None, [0.0, -3.0]), ([500.0, 50.0], Some([0.0, -1.0])));
        assert_eq!(held(None, [0.0; 2]), ([500.0, 450.0], Some([0.0, 1.0])));

        let panel = within.left_for([100.0, 40.0], [0.5, 1.0]);

        assert_eq!(panel.at, [150.0, 90.0]);
        assert_eq!(panel.size, [700.0, 360.0]);
        assert_eq!(within.left_for([1000.0, 40.0], [0.5, 1.0]).at[0], 500.0);
    }

    #[test]
    fn a_share_is_of_the_room_there_is() {
        let frame = Block {
            children: vec![1],
            ..of(300.0, 20.0)
        };
        let bar = Block {
            shape: Shape {
                share: Some(0.25),
                high: Some(20.0),
                ..Shape::default()
            },
            children: Vec::new(),
        };

        let rects = laid(&[frame, bar], |_, _| [0.0; 2]);

        assert_eq!(rects[1].size, [75.0, 20.0]);
    }

    #[test]
    fn words_are_given_no_more_room_than_there_is() {
        let narrow = Block {
            shape: Shape {
                wide: Some(120.0),
                within: [10.0; 2],
                ..Shape::default()
            },
            children: vec![1],
        };

        let rects = laid(&[narrow, Block::default()], |block, room| {
            if block == 1 {
                [room.min(400.0), 20.0 * (400.0 / room).ceil()]
            } else {
                [0.0; 2]
            }
        });

        assert_eq!(rects[1].size, [100.0, 80.0]);
        assert_eq!(rects[0].size, [120.0, 100.0]);
    }

    fn letters(wide: f32) -> impl FnMut(usize, f32, Letters) -> [f32; 2] {
        move |block, room, letters| {
            let times = match letters {
                Letters::AsAuthored => 1.0,
                Letters::Larger => 2.0,
            };

            if block == 1 {
                let lines = (wide * times / room).ceil().max(1.0);

                [(wide * times).min(room), 20.0 * times * lines]
            } else {
                [0.0; 2]
            }
        }
    }

    fn around_words(shape: Shape) -> [Block; 2] {
        let around = Block {
            shape,
            children: vec![1],
        };

        [around, Block::default()]
    }

    #[test]
    fn a_panel_grows_by_what_larger_words_lack_and_no_farther_than_the_screen() {
        let blocks = around_words(Shape {
            wide: Some(120.0),
            high: Some(50.0),
            within: [10.0; 2],
            ..Shape::default()
        });
        let grown = |wide, grows| laid_growing(&blocks, letters(wide), grows)[0].size;

        assert_eq!(grown(100.0, false), [120.0, 50.0]);
        assert_eq!(grown(40.0, true), [120.0, 60.0]);
        assert_eq!(grown(100.0, true), [120.0, 100.0]);
        assert_eq!(grown(1500.0, true), [120.0, 500.0]);
    }

    #[test]
    fn what_ran_over_its_panel_before_its_words_were_larger_runs_over_by_as_much() {
        let blocks = around_words(Shape {
            high: Some(10.0),
            ..Shape::default()
        });

        let before = laid_growing(&blocks, letters(40.0), false)[0].size;
        let after = laid_growing(&blocks, letters(40.0), true)[0].size;

        assert_eq!(before, [40.0, 10.0]);
        assert_eq!(after, [80.0, 30.0]);
    }

    #[test]
    fn rows_that_turn_grow_with_larger_words_as_a_column_does() {
        let grown = |holds| {
            let around = Block {
                shape: Shape {
                    high: Some(50.0),
                    within: [10.0; 2],
                    ..Shape::default()
                },
                children: vec![1],
            };
            let held = Block {
                shape: Shape {
                    holds,
                    ..Shape::default()
                },
                children: vec![2],
            };
            let words = |block: usize, _: f32, letters: Letters| match (block, letters) {
                (2, Letters::AsAuthored) => [100.0, 40.0],
                (2, Letters::Larger) => [200.0, 80.0],
                _ => [0.0; 2],
            };

            laid_growing(&[around, held, Block::default()], words, true)
        };

        assert_eq!(grown(Holds::Wraps), grown(Holds::Down));
    }

    #[test]
    fn a_panel_without_larger_words_in_it_keeps_the_size_it_says() {
        let narrow = Block {
            children: vec![1],
            ..of(30.0, 30.0)
        };

        let rects = laid_growing(&[narrow, of(200.0, 90.0)], |_, _, _| [0.0; 2], true);

        assert_eq!(rects[0].size, [30.0, 30.0]);
        assert_eq!(rects[1].size, [200.0, 90.0]);
    }

    #[test]
    fn words_that_grow_keep_the_air_around_them_up_to_some() {
        let on_one_line = |block: usize, _: f32, letters: Letters| match (block, letters) {
            (1, Letters::AsAuthored) => [40.0, 20.0],
            (1, Letters::Larger) => [80.0, 40.0],
            _ => [0.0; 2],
        };
        let grown = |wide| {
            let around = Block {
                children: vec![1],
                ..Block::default()
            };

            laid_growing(&[around, of(wide, 50.0)], on_one_line, true)[1].size
        };

        assert_eq!(grown(200.0), [200.0, 50.0]);
        assert_eq!(grown(60.0), [90.0, 50.0]);
        assert_eq!(grown(45.0), [85.0, 50.0]);
    }

    fn one_inside_another(deep: usize, says: fn(f32) -> Shape) -> Vec<Block> {
        let panel = |level: usize| Block {
            shape: Shape {
                within: [1.0; 2],
                ..says(2.0 * (deep - level) as f32 + 10.0)
            },
            children: vec![level + 1],
        };

        (0..deep).map(panel).chain([Block::default()]).collect()
    }

    fn times_words_are_asked_for(blocks: &[Block], grows: bool) -> usize {
        let innermost = blocks.len() - 1;
        let mut asked = 0;

        laid_growing(
            blocks,
            |block, _, letters| {
                asked += 1;

                match letters {
                    _ if block != innermost => [0.0; 2],
                    Letters::AsAuthored => [10.0, 10.0],
                    Letters::Larger => [20.0, 20.0],
                }
            },
            grows,
        );

        asked
    }

    #[test]
    fn larger_words_are_asked_for_in_proportion_to_the_panels_however_deep_they_are() {
        let of_a_size = |size| Shape {
            wide: Some(size),
            high: Some(size),
            ..Shape::default()
        };

        for deep in [12, 24, 48] {
            let blocks = one_inside_another(deep, of_a_size);

            let as_authored = times_words_are_asked_for(&blocks, false);
            let larger = times_words_are_asked_for(&blocks, true);

            assert_eq!(as_authored, 1);
            assert!(
                larger <= MOST_ASKED_A_PANEL * blocks.len(),
                "{larger} times, {deep} deep"
            );
        }
    }

    #[test]
    fn rows_that_turn_deep_inside_panels_without_a_width_are_measured_in_proportion_to_them() {
        for deep in [12, 24, 48] {
            let mut blocks = one_inside_another(deep, |_| Shape::default());

            let row = blocks.len() - 1;

            blocks[row].shape.holds = Holds::Wraps;
            blocks[row].children = vec![row + 1];
            blocks.push(Block::default());

            let asked = times_words_are_asked_for(&blocks, false);

            assert!(
                asked <= MOST_ASKED_A_PANEL * blocks.len(),
                "{asked} times, {deep} deep"
            );
        }
    }

    #[test]
    fn larger_words_in_panels_that_say_one_size_are_asked_for_a_few_times_as_often_as_others() {
        let as_wide = |wide| Shape {
            wide: Some(wide),
            ..Shape::default()
        };
        let as_high = |high| Shape {
            high: Some(high),
            ..Shape::default()
        };

        for says in [as_wide, as_high] {
            for deep in [12, 24, 48] {
                let blocks = one_inside_another(deep, says);

                let as_authored = times_words_are_asked_for(&blocks, false);
                let larger = times_words_are_asked_for(&blocks, true);

                let where_nothing_is_remembered = (deep + 1) * (deep + 2) / 2;

                assert!(
                    as_authored <= MOST_ASKED_A_PANEL * blocks.len(),
                    "{as_authored} times, {deep} deep"
                );
                assert!(
                    larger <= MOST_TIMES_AS_OFTEN * where_nothing_is_remembered,
                    "{larger} times, {deep} deep"
                );
            }
        }
    }
}
