use std::collections::VecDeque;

use glam::{DVec3, Vec3};
use laurus_scene::{
    Error as Unread, Feel, Feels, Id, Kinds, Lie, Painted, Part, Place, Standing, Tile, Tilemap,
    Tiles,
};
use toml::Table;

use crate::{
    aloud::Steps,
    bench::Bench,
    camera::{Camera, Ray},
    document::{Document, Hand, tidied},
    glyph::Icon,
    panels::guided::Walked,
};

const TILES: &str = "tiles";
const KINDS: &str = "kinds";
const FEELS: &str = "feels";
const REACHES_PAST_AN_EDGE: i64 = 64;
const MOST_STEPS_OF_A_STROKE: i64 = 4096;
const FARTHEST: f32 = 1e12;
pub const MOST_ACROSS_A_STAMP: i64 = 64;

pub type Cell = [i64; 2];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lay {
    #[default]
    Pencil,
    Erase,
    Rectangle,
    Fill,
    Pick,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    wide: usize,
    cells: Vec<Option<Tile>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Left,
    Right,
    Mirror,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Brush {
    Stamp(Stamp),
    Kind(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Marks {
    #[default]
    Nothing,
    Sides,
    Feels,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tiling {
    pub does: Lay,
    pub stamp: Stamp,
    pub kind: Option<String>,
    pub marks: Marks,
    pub feel: Feel,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Says {
    Kinds(Kinds),
    Feels(Feels),
    KindsAndFeels(Kinds, Feels),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    pub tiles: Tiles,
    pub corner: Cell,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    pub standing: Standing,
    pub metres: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    pub map: Map,
    pub size: Cell,
}

pub struct Laying {
    id: Id,
    hand: Hand,
    lay: Lay,
    kinds: Kinds,
    brush: Brush,
    erases: bool,
    pub map: Map,
    place: Option<Table>,
    before: Laid,
    pub laid: Laid,
    written: Laid,
    pressed: Cell,
    reached: Cell,
    last: Option<Cell>,
    filled: bool,
}

impl Lay {
    pub const ALL: [Self; 5] = [
        Self::Pencil,
        Self::Erase,
        Self::Rectangle,
        Self::Fill,
        Self::Pick,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Pencil => "pencil",
            Self::Erase => "erase",
            Self::Rectangle => "rectangle",
            Self::Fill => "fill",
            Self::Pick => "pick",
        }
    }

    pub const fn said(self) -> &'static str {
        match self {
            Self::Pencil => "Paint the chosen tiles where you drag",
            Self::Erase => "Erase the tiles where you drag",
            Self::Rectangle => "Fill a rectangle with the chosen tiles",
            Self::Fill => "Fill the tiles alike that touch where you click",
            Self::Pick => "Take the tiles you click or drag over to paint with",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::Pencil => Icon::Edit,
            Self::Erase => Icon::Unpaint,
            Self::Rectangle => Icon::Rectangle,
            Self::Fill => Icon::Bucket,
            Self::Pick => Icon::Pick,
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lay| lay.name() == word)
    }

    pub const fn erases(self, inverts: bool) -> bool {
        match self {
            Self::Erase => !inverts,
            Self::Pencil | Self::Rectangle | Self::Fill => inverts,
            Self::Pick => false,
        }
    }

    const fn deed(self, erases: bool) -> &'static str {
        match (self, erases) {
            (Self::Pencil | Self::Erase | Self::Pick, false) => "paint tiles",
            (Self::Pencil | Self::Erase | Self::Pick, true) => "erase tiles",
            (Self::Rectangle, false) => "fill a rectangle",
            (Self::Rectangle, true) => "clear a rectangle",
            (Self::Fill, false) => "fill tiles",
            (Self::Fill, true) => "clear tiles",
        }
    }
}

impl Turn {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Mirror];

    pub const fn said(self) -> &'static str {
        match self {
            Self::Left => "Turn the chosen tiles a quarter left",
            Self::Right => "Turn the chosen tiles a quarter right",
            Self::Mirror => "Mirror the chosen tiles left to right",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::Left => Icon::TurnLeft,
            Self::Right => Icon::TurnRight,
            Self::Mirror => Icon::Mirror,
        }
    }

    const fn lays(self, lie: Lie) -> Lie {
        match self {
            Self::Left => lie.turned_left(),
            Self::Right => lie.turned_right(),
            Self::Mirror => lie.mirrored(),
        }
    }

    const fn comes_from(self, [column, row]: [usize; 2], [wide, high]: [usize; 2]) -> [usize; 2] {
        match self {
            Self::Left => [wide - 1 - row, column],
            Self::Right => [row, high - 1 - column],
            Self::Mirror => [wide - 1 - column, row],
        }
    }
}

impl Default for Tiling {
    fn default() -> Self {
        Self {
            does: Lay::default(),
            stamp: Stamp::default(),
            kind: None,
            marks: Marks::default(),
            feel: Feel::Open,
        }
    }
}

impl Says {
    pub fn followed_by(
        kinds: Kinds,
        feels: Option<&Feels>,
        follow: impl FnOnce(&Feels, &Kinds) -> Result<Feels, Unread>,
    ) -> Result<Self, Unread> {
        let Some(before) = feels else {
            return Ok(Self::Kinds(kinds));
        };
        let after = follow(before, &kinds)?;

        Ok(if after.written() == before.written() {
            Self::Kinds(kinds)
        } else {
            Self::KindsAndFeels(kinds, after)
        })
    }

    fn written(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::Kinds(kinds) => vec![(KINDS, kinds.written())],
            Self::Feels(feels) => vec![(FEELS, feels.written())],

            Self::KindsAndFeels(kinds, feels) => {
                vec![(KINDS, kinds.written()), (FEELS, feels.written())]
            }
        }
    }
}

impl Default for Stamp {
    fn default() -> Self {
        Self::one(Some(0))
    }
}

fn spanned(from: Cell, to: Cell) -> [Cell; 2] {
    [
        [from[0].min(to[0]), from[1].min(to[1])],
        [from[0].max(to[0]), from[1].max(to[1])],
    ]
}

impl Stamp {
    pub fn one(number: Option<u32>) -> Self {
        Self {
            wide: 1,
            cells: vec![number.and_then(Tile::plain)],
        }
    }

    pub fn of_the_set(columns: u32, from: [u32; 2], to: [u32; 2]) -> Self {
        let [least, most] = spanned(from.map(i64::from), to.map(i64::from));
        let columns = i64::from(columns.max(1));

        let cells = (least[1]..=most[1])
            .flat_map(|row| (least[0]..=most[0]).map(move |column| (column, row)))
            .map(|(column, row)| {
                u32::try_from(row * columns + column)
                    .ok()
                    .and_then(Tile::plain)
            })
            .collect();

        Self {
            wide: usize::try_from(most[0] - least[0] + 1).unwrap_or(1),
            cells,
        }
    }

    pub fn of_the_map(tiles: &Tiles, from: Cell, to: Cell) -> Option<Self> {
        let [least, most] = spanned(from, to);
        let last = [tiles.wide(), tiles.high()].map(|side| i64::try_from(side).unwrap_or(0) - 1);

        let least = [least[0].max(0), least[1].max(0)];
        let most = [0, 1].map(|axis| {
            most[axis]
                .min(last[axis])
                .min(least[axis] + MOST_ACROSS_A_STAMP - 1)
        });

        if most[0] < least[0] || most[1] < least[1] {
            return None;
        }

        let cells = (least[1]..=most[1])
            .flat_map(|row| (least[0]..=most[0]).map(move |column| [column, row]))
            .map(|[column, row]| {
                tiles.at(
                    usize::try_from(column).unwrap_or(0),
                    usize::try_from(row).unwrap_or(0),
                )
            })
            .collect();

        Some(Self {
            wide: usize::try_from(most[0] - least[0] + 1).unwrap_or(1),
            cells,
        })
    }

    pub fn size(&self) -> Cell {
        let wide = self.wide.max(1);

        [wide, self.cells.len() / wide].map(|side| i64::try_from(side).unwrap_or(1).max(1))
    }

    #[must_use]
    pub fn turned(&self, turn: Turn) -> Self {
        let [wide, high] = [self.wide.max(1), self.cells.len() / self.wide.max(1)];

        let size = match turn {
            Turn::Left | Turn::Right => [high, wide],
            Turn::Mirror => [wide, high],
        };

        let cells = (0..size[1])
            .flat_map(|row| (0..size[0]).map(move |column| [column, row]))
            .map(|at| {
                let [column, row] = turn.comes_from(at, [wide, high]);

                self.cells[row * wide + column].map(|tile| tile.lying(turn.lays(tile.lie())))
            })
            .collect();

        Self {
            wide: size[0],
            cells,
        }
    }

    pub fn at(&self, [column, row]: Cell) -> Option<Tile> {
        let [wide, high] = self.size();

        let [column, row] = [column.rem_euclid(wide), row.rem_euclid(high)];

        usize::try_from(row * wide + column)
            .ok()
            .and_then(|at| self.cells.get(at).copied().flatten())
    }

    pub fn holds_any(&self) -> bool {
        self.cells.iter().any(Option::is_some)
    }

    pub fn in_the_set(&self, columns: u32) -> Option<[[u32; 2]; 2]> {
        let first = self.cells.first().copied().flatten()?.number();
        let columns = columns.max(1);
        let [wide, high] = self.size();

        let start = [first % columns, first / columns];
        let end = [
            start[0].checked_add(u32::try_from(wide - 1).ok()?)?,
            start[1].checked_add(u32::try_from(high - 1).ok()?)?,
        ];

        let numbers = |stamp: &Self| -> Vec<Option<u32>> {
            stamp
                .cells
                .iter()
                .map(|tile| tile.map(Tile::number))
                .collect()
        };
        let of_the_set = Self::of_the_set(columns, start, end);

        (end[0] < columns && self.wide == of_the_set.wide && numbers(self) == numbers(&of_the_set))
            .then_some([start, end])
    }

    pub fn said(&self) -> String {
        match (self.size(), self.cells.first().copied().flatten()) {
            ([1, 1], Some(tile)) if tile.lie() == Lie::AS_IT_IS => {
                format!("Tile {}", tile.number())
            }

            ([1, 1], Some(tile)) => format!("Tile {}, {}", tile.number(), tile.lie().said()),
            ([1, 1], None) => "No tile".to_owned(),
            ([wide, high], _) => format!("{wide} × {high} tiles"),
        }
    }
}

impl Brush {
    pub fn size(&self) -> Cell {
        match self {
            Self::Stamp(stamp) => stamp.size(),
            Self::Kind(_) => [1, 1],
        }
    }

    fn at(&self, cell: Cell) -> Painted {
        match self {
            Self::Stamp(stamp) => Painted::Tile(stamp.at(cell)),
            Self::Kind(kind) => Painted::Kind(*kind),
        }
    }

    fn holds_any(&self) -> bool {
        match self {
            Self::Stamp(stamp) => stamp.holds_any(),
            Self::Kind(_) => true,
        }
    }
}

impl Tiling {
    pub fn takes(&mut self, stamp: Stamp) {
        self.stamp = stamp;
        self.kind = None;
        self.marks = Marks::Nothing;
        self.lays_again();
    }

    pub fn turns(&mut self, turn: Turn) {
        if self.kind.is_none() {
            self.stamp = self.stamp.turned(turn);
        }
    }

    pub fn paints_with(&mut self, kind: &str) {
        self.kind = Some(kind.to_owned());
        self.lays_again();
    }

    fn lays_again(&mut self) {
        if matches!(self.does, Lay::Erase | Lay::Pick) {
            self.does = Lay::Pencil;
        }
    }

    pub fn kind_among(&self, kinds: &Kinds) -> Option<usize> {
        kinds.named(self.kind.as_ref()?)
    }

    pub fn brush(&self, kinds: &Kinds, erases: bool) -> Brush {
        if erases {
            return Brush::Stamp(Stamp::one(None));
        }

        self.kind_among(kinds)
            .map_or_else(|| Brush::Stamp(self.stamp.clone()), Brush::Kind)
    }
}

pub fn says_of_its_tiles(
    document: &mut Document,
    id: &Id,
    (deed, hand): (&'static str, Option<Hand>),
    says: &Says,
) {
    let says = says.written();

    document.edit(deed, hand, |editing| {
        let Some(table) = editing
            .entity(id)
            .and_then(|written| written.parts.get_mut(Tilemap::NAME))
        else {
            return;
        };

        for (field, text) in says {
            if text.is_empty() {
                table.remove(field);
            } else {
                table.insert(field.to_owned(), text.into());
            }
        }
    });
}

pub fn tiles_are_chosen(bench: &Bench) -> bool {
    let (Some(document), Some(id)) = (&bench.document, &bench.foremost) else {
        return false;
    };

    document
        .scene()
        .entities
        .get(id)
        .is_some_and(|written| written.parts.contains_key(Tilemap::NAME))
}

fn anchored(pressed: Cell, cell: Cell, size: Cell) -> Cell {
    [0, 1].map(|axis| {
        let apart = cell[axis] - pressed[axis];

        pressed[axis] + apart.div_euclid(size[axis]) * size[axis]
    })
}

pub fn footprint(lay: Lay, size: Cell, pressed: Cell, reached: Cell) -> [Cell; 2] {
    match lay {
        Lay::Pencil | Lay::Erase => {
            let at = anchored(pressed, reached, size);

            [at, [at[0] + size[0] - 1, at[1] + size[1] - 1]]
        }

        Lay::Rectangle | Lay::Pick => spanned(pressed, reached),
        Lay::Fill => [pressed, pressed],
    }
}

fn line(from: Cell, to: Cell) -> impl Iterator<Item = Cell> {
    let steps = (to[0] - from[0])
        .abs()
        .max((to[1] - from[1]).abs())
        .min(MOST_STEPS_OF_A_STROKE);

    (0..=steps).map(move |step| {
        let share = if steps == 0 {
            0.0
        } else {
            step as f64 / steps as f64
        };

        [0, 1].map(|axis| {
            let along = (to[axis] - from[axis]) as f64 * share;

            from[axis] + along.round() as i64
        })
    })
}

impl Laid {
    fn within(&self, cell: Cell) -> Option<[usize; 2]> {
        let at = [cell[0] - self.corner[0], cell[1] - self.corner[1]];

        self.tiles
            .holds(at)
            .then(|| at.map(|side| usize::try_from(side).unwrap_or(0)))
    }

    fn paints(&mut self, kinds: &Kinds, cells: impl Iterator<Item = (Cell, Painted)>) {
        let painted: Vec<_> = cells
            .filter_map(|(cell, what)| Some((self.within(cell)?, what)))
            .collect();

        kinds.paints(&mut self.tiles, &painted);
    }

    fn holds(&mut self, least: Cell, most: Cell) -> bool {
        let least = [least[0] - self.corner[0], least[1] - self.corner[1]];
        let most = [most[0] - self.corner[0], most[1] - self.corner[1]];
        let size = [self.tiles.wide(), self.tiles.high()]
            .map(|side| i64::try_from(side).unwrap_or(i64::MAX));

        let reaches = if size.contains(&0) {
            most[0] - least[0] < REACHES_PAST_AN_EDGE && most[1] - least[1] < REACHES_PAST_AN_EDGE
        } else {
            (0..2).all(|axis| {
                least[axis] >= -REACHES_PAST_AN_EDGE
                    && most[axis] < size[axis] + REACHES_PAST_AN_EDGE
            })
        };

        if !reaches {
            return false;
        }

        let Ok(moved) = self.tiles.grown_to_hold(least, most) else {
            return false;
        };

        self.corner = [self.corner[0] + moved[0], self.corner[1] + moved[1]];

        true
    }

    pub fn stamps(&mut self, kinds: &Kinds, brush: &Brush, at: Cell) {
        let [wide, high] = brush.size();

        let most = [at[0] + wide - 1, at[1] + high - 1];

        if brush.holds_any() && !self.holds(at, most) {
            return;
        }

        let cells = (0..high)
            .flat_map(|row| (0..wide).map(move |column| [column, row]))
            .map(|[column, row]| ([at[0] + column, at[1] + row], brush.at([column, row])));

        self.paints(kinds, cells);
    }

    pub fn fills_a_rectangle(&mut self, kinds: &Kinds, brush: &Brush, from: Cell, to: Cell) {
        let [least, most] = spanned(from, to);

        if brush.holds_any() && !self.holds(least, most) {
            return;
        }

        let size = [self.tiles.wide(), self.tiles.high()]
            .map(|side| i64::try_from(side).unwrap_or(i64::MAX));
        let [least, most] = [
            [0, 1].map(|axis| least[axis].max(self.corner[axis])),
            [0, 1].map(|axis| most[axis].min(self.corner[axis] + size[axis] - 1)),
        ];

        let cells = (least[1]..=most[1])
            .flat_map(|row| (least[0]..=most[0]).map(move |column| [column, row]))
            .map(|[column, row]| ([column, row], brush.at([column - from[0], row - from[1]])));

        self.paints(kinds, cells);
    }

    pub fn fills(&mut self, kinds: &Kinds, brush: &Brush, from: Cell) {
        let Some(start) = self.within(from) else {
            return;
        };
        let [wide, high] = [self.tiles.wide(), self.tiles.high()];
        let alike = self.tiles.at(start[0], start[1]);

        let mut filled = Vec::new();
        let mut seen = vec![false; wide * high];
        let mut coming = VecDeque::from([start]);

        seen[start[1] * wide + start[0]] = true;

        while let Some([column, row]) = coming.pop_front() {
            let cell = [0, 1]
                .map(|axis| i64::try_from([column, row][axis]).unwrap_or(0) + self.corner[axis]);

            filled.push((
                [column, row],
                brush.at([cell[0] - from[0], cell[1] - from[1]]),
            ));

            let beside = [
                column.checked_sub(1).map(|left| [left, row]),
                (column + 1 < wide).then_some([column + 1, row]),
                row.checked_sub(1).map(|up| [column, up]),
                (row + 1 < high).then_some([column, row + 1]),
            ];

            for [column, row] in beside.into_iter().flatten() {
                let at = row * wide + column;

                if !seen[at] && kinds.are_alike(self.tiles.at(column, row), alike) {
                    seen[at] = true;
                    coming.push_back([column, row]);
                }
            }
        }

        kinds.paints(&mut self.tiles, &filled);
    }
}

impl Map {
    pub fn cell_under(&self, ray: Ray) -> Option<Cell> {
        let facing = self.standing.toward(Vec3::Z);

        self.cell_at(ray.meets_plane(self.standing.at, facing)?)
    }

    pub fn cell_at(&self, point: DVec3) -> Option<Cell> {
        let local = self.standing.turned.inverse() * (point - self.standing.at).as_vec3();
        let along = [local.x, -local.y].map(|side| side / self.metres);

        along
            .iter()
            .all(|side| side.is_finite())
            .then(|| along.map(|side| side.floor().clamp(-FARTHEST, FARTHEST) as i64))
    }

    pub fn point(&self, [column, row]: Cell) -> DVec3 {
        let along = [column, row].map(|side| side as f32 * self.metres);

        self.standing.point(Vec3::new(along[0], -along[1], 0.0))
    }
}

impl Map {
    fn middle_of(&self, cell: Cell) -> DVec3 {
        let [from, to] = [cell, [cell[0] + 1, cell[1] + 1]].map(|corner| self.point(corner));

        from.midpoint(to)
    }

    fn cells_toward(&self, way: Vec3) -> [f32; 2] {
        [Vec3::X, Vec3::NEG_Y].map(|along| self.standing.toward(along).dot(way))
    }
}

impl Walked for Sheet {
    fn under(&self, ray: Ray) -> Option<DVec3> {
        self.map
            .cell_under(ray)
            .map(|cell| self.map.middle_of(cell))
    }

    fn middle(&self) -> Option<DVec3> {
        Some(self.map.middle_of(self.size.map(|side| side / 2)))
    }

    fn gone(&self, from: DVec3, by: Steps, camera: &Camera) -> Option<DVec3> {
        let [across, up] = [camera.right, camera.up].map(|way| self.map.cells_toward(way));
        let axis = usize::from(across[1].abs() > across[0].abs());
        let cell = self.map.cell_at(from)?;

        let toward = |along: f32, by: i32| if along < 0.0 { -by } else { by };
        let mut gone = cell;

        gone[axis] += i64::from(toward(across[axis], by.right));
        gone[1 - axis] -= i64::from(toward(up[1 - axis], by.down));

        Some(self.map.middle_of(gone))
    }
}

impl Laying {
    pub fn begun(
        document: &Document,
        (id, hand): (&Id, Hand),
        map: Map,
        tiling: &Tiling,
        (pressed, inverts): (Cell, bool),
    ) -> Option<Self> {
        let written = document.scene().entities.get(id)?;
        let tilemap = written.part::<Tilemap>()?;
        let tiles = Tiles::of(&tilemap).ok()?;
        let kinds = Kinds::of(&tilemap).unwrap_or_default();
        let erases = tiling.does.erases(inverts);
        let laid = Laid {
            tiles,
            corner: [0, 0],
        };

        Some(Self {
            id: id.clone(),
            hand,
            lay: tiling.does,
            brush: tiling.brush(&kinds, erases),
            kinds,
            erases,
            map,
            place: written.parts.get(Place::NAME).cloned(),
            before: laid.clone(),
            written: laid.clone(),
            laid,
            pressed,
            reached: pressed,
            last: None,
            filled: false,
        })
    }

    pub const fn lay(&self) -> Lay {
        self.lay
    }

    pub fn footprint(&self) -> [Cell; 2] {
        footprint(self.lay, self.brush.size(), self.pressed, self.reached)
    }

    pub fn goes(&mut self, document: &mut Document, to: Option<Cell>, tiling: &mut Tiling) {
        let Some(to) = to else {
            self.last = None;

            return;
        };

        self.reached = to;

        match self.lay {
            Lay::Pencil | Lay::Erase => {
                let from = self.last.unwrap_or(to);
                let size = self.brush.size();

                for cell in line(from, to) {
                    self.laid
                        .stamps(&self.kinds, &self.brush, anchored(self.pressed, cell, size));
                }
            }

            Lay::Rectangle => {
                self.laid = self.before.clone();
                self.laid
                    .fills_a_rectangle(&self.kinds, &self.brush, self.pressed, to);
            }

            Lay::Fill if !self.filled => {
                self.laid.fills(&self.kinds, &self.brush, self.pressed);
                self.filled = true;
            }

            Lay::Fill => {}

            Lay::Pick => {
                if let Some(stamp) = Stamp::of_the_map(&self.laid.tiles, self.pressed, to) {
                    tiling.stamp = stamp;
                    tiling.kind = None;
                }
            }
        }

        self.last = Some(to);
        self.writes(document);
    }

    fn writes(&mut self, document: &mut Document) {
        if self.laid == self.written {
            return;
        }

        let text = self.laid.tiles.written();
        let corner = self.laid.corner;
        let place = self.place.clone();
        let metres = f64::from(self.map.metres);

        document.edit(self.lay.deed(self.erases), Some(self.hand), |editing| {
            let Some(written) = editing.entity(&self.id) else {
                return;
            };

            if let Some(table) = written.parts.get_mut(Tilemap::NAME) {
                table.insert(TILES.to_owned(), text.into());
            }

            match (corner, place) {
                ([0, 0], Some(table)) => {
                    written.parts.insert(Place::NAME.to_owned(), table);
                }

                ([0, 0], None) => {
                    written.parts.remove(Place::NAME);
                }

                ([across, down], table) => {
                    let before = table
                        .and_then(|table| Place::read(&table).ok())
                        .unwrap_or_default();
                    let turned = (before.turned() * before.scale).as_dmat3();
                    let moved = turned * DVec3::new(across as f64, -down as f64, 0.0) * metres;

                    let after = Place {
                        at: (DVec3::from(before.at) + moved).to_array(),
                        ..before
                    };

                    written.put(&tidied(&before, &after));
                }
            }
        });

        self.written = self.laid.clone();
    }

    pub fn gives_up(self, document: &mut Document) {
        document.takes_back(self.hand);
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::{Kinds, Tile, Tiles};

    use super::{Brush, Laid, Lay, Stamp, line};

    fn laid(text: &str) -> Laid {
        Laid {
            tiles: Tiles::read(text).expect("a grid"),
            corner: [0, 0],
        }
    }

    fn none() -> Kinds {
        Kinds::default()
    }

    fn tile(tile: Option<u32>) -> Brush {
        Brush::Stamp(Stamp::one(tile))
    }

    #[test]
    fn a_line_crosses_every_cell_between_its_ends() {
        let crossed: Vec<_> = line([0, 0], [3, 1]).collect();

        assert_eq!(crossed.first(), Some(&[0, 0]));
        assert_eq!(crossed.last(), Some(&[3, 1]));
        assert_eq!(crossed.len(), 4);
        assert!(crossed.windows(2).all(
            |pair| (pair[1][0] - pair[0][0]).abs() <= 1 && (pair[1][1] - pair[0][1]).abs() <= 1
        ));
    }

    #[test]
    fn a_stamp_of_the_set_is_its_rectangle_counted_along_the_rows_and_is_found_again_in_it() {
        let stamp = Stamp::of_the_set(4, [1, 1], [0, 0]);

        assert_eq!(stamp.size(), [2, 2]);
        assert_eq!(
            [[0, 0], [1, 0], [0, 1], [1, 1]].map(|at| stamp.at(at)),
            [0, 1, 4, 5].map(Tile::plain)
        );
        assert_eq!(stamp.at([2, 3]), Tile::plain(4));
        assert_eq!(stamp.in_the_set(4), Some([[0, 0], [1, 1]]));
        assert_eq!(stamp.in_the_set(3), None);
        assert_eq!(Stamp::one(Some(6)).in_the_set(4), Some([[2, 1], [2, 1]]));
        assert_eq!(Stamp::one(None).in_the_set(4), None);
        assert_eq!(stamp.said(), "2 × 2 tiles");
    }

    #[test]
    fn a_stamp_taken_from_the_map_keeps_to_its_bounds_and_its_empty_cells() {
        let tiles = Tiles::read("0 1 2\n. 4 5\n").expect("a grid");

        let stamp = Stamp::of_the_map(&tiles, [2, 5], [-3, 1]).expect("a stamp");

        assert_eq!(stamp.size(), [3, 1]);
        assert_eq!(stamp.at([0, 0]), None);
        assert_eq!(stamp.at([2, 0]), Tile::plain(5));
        assert_eq!(Stamp::of_the_map(&tiles, [4, 0], [5, 1]), None);
    }

    #[test]
    fn a_rectangle_is_filled_with_the_stamp_repeated_from_where_it_began() {
        let mut laid = laid(". . . .\n. . . .\n. . . .\n");

        laid.fills_a_rectangle(
            &none(),
            &Brush::Stamp(Stamp::of_the_set(4, [0, 0], [1, 0])),
            [3, 1],
            [1, 2],
        );

        assert_eq!(laid.tiles.written(), ". . . .\n. 0 1 0\n. 0 1 0\n");
    }

    #[test]
    fn clearing_a_rectangle_far_larger_than_the_grid_clears_only_the_grid() {
        let mut laid = laid("1 2\n3 4\n");
        let far = 1_000_000_000_000;

        laid.fills_a_rectangle(&none(), &tile(None), [-far, 1], [far, far]);

        assert_eq!(laid.tiles.written(), "1 2\n. .\n");
        assert_eq!(laid.corner, [0, 0]);
    }

    #[test]
    fn a_bucket_fills_what_is_alike_and_touches_and_stops_at_other_tiles_and_the_bounds() {
        let mut laid = laid("1 1 2 1\n1 2 2 1\n2 . . 1\n");

        laid.fills(&none(), &tile(Some(7)), [0, 0]);

        assert_eq!(laid.tiles.written(), "7 7 2 1\n7 2 2 1\n2 . . 1\n");

        laid.fills(&none(), &tile(Some(3)), [2, 2]);

        assert_eq!(laid.tiles.written(), "7 7 2 1\n7 2 2 1\n2 3 3 1\n");

        laid.fills(&none(), &tile(None), [3, 0]);

        assert_eq!(laid.tiles.written(), "7 7 2 .\n7 2 2 .\n2 3 3 .\n");

        let before = laid.clone();

        laid.fills(&none(), &tile(Some(9)), [4, 0]);
        laid.fills(&none(), &tile(Some(7)), [0, 0]);

        assert_eq!(laid, before);
    }

    #[test]
    fn a_stamp_past_an_edge_grows_the_grid_and_moves_its_corner_but_erasing_never_does() {
        let mut laid = laid("1 2\n3 4\n");

        laid.stamps(&none(), &tile(Some(5)), [-1, -2]);

        assert_eq!(laid.corner, [-1, -2]);
        assert_eq!(laid.tiles.written(), "5 . .\n. . .\n. 1 2\n. 3 4\n");

        laid.stamps(&none(), &tile(None), [5, 5]);

        assert_eq!(laid.tiles.wide(), 3);

        laid.stamps(&none(), &tile(Some(6)), [200, 0]);

        assert_eq!(laid.tiles.wide(), 3);
    }

    #[test]
    fn a_kind_is_laid_by_every_tool_and_what_lies_beside_it_follows() {
        let kinds = Kinds::read("grass edges 0 4").expect("a kind");
        let grass = Brush::Kind(0);
        let mut laid = laid(". . .\n. . .\n");

        laid.stamps(&kinds, &grass, [0, 0]);
        laid.stamps(&kinds, &grass, [-1, 0]);

        assert_eq!(laid.tiles.written(), "13 15 . .\n. . . .\n");

        laid.fills_a_rectangle(&kinds, &grass, [-1, 1], [2, 1]);

        assert_eq!(laid.tiles.written(), "1 3 . .\n9 10 14 15\n");

        laid.stamps(&kinds, &tile(None), [-1, 0]);

        assert_eq!(laid.tiles.written(), ". 0 . .\n13 10 14 15\n");

        laid.fills(&kinds, &tile(Some(40)), [2, 1]);

        assert_eq!(laid.tiles.written(), ". 40 . .\n40 40 40 40\n");
    }

    #[test]
    fn a_key_held_turns_painting_into_erasing_and_back() {
        assert!(!Lay::Pencil.erases(false) && Lay::Pencil.erases(true));
        assert!(Lay::Erase.erases(false) && !Lay::Erase.erases(true));
        assert!(Lay::Fill.erases(true) && !Lay::Pick.erases(true));
        assert_eq!(Lay::named("fill"), Some(Lay::Fill));
    }
}
