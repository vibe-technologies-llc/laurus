use egui::{
    Key, PointerButton, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use laurus_scene::{Feel, Feels, Kinds};

use super::{
    Asked, Set, feels,
    feels::Drawn,
    kinds::{self, MARKS_ACROSS_A_TILE, Marking, Naming, OF_A_TILE_NOT_OF_IT},
};
use crate::{
    aloud::{self, End, Laid, Pressed, Shown, Steps, Thing},
    document::Hand,
    look,
    tiling::{Marks, Stamp, Tiling},
};

pub const TILE_SHOWN: f32 = 40.0;
const PICTURE_INSET: f32 = 4.0;
const NAMED: &str = "Tiles of the set";
const SQUARES_ACROSS_A_TILE: u32 = MARKS_ACROSS_A_TILE as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    tile: [u32; 2],
    square: [u32; 2],
}

#[derive(Default)]
pub struct Choosing {
    from: Option<u32>,
    marking: Option<Marking>,
    laying: Option<Hand>,
    pub naming: Naming,
    begun_at: [u32; 2],
    stands: Standing,
    hands_over: bool,
}

#[derive(Clone, Copy)]
pub struct Known<'a> {
    pub set: &'a Set,
    pub kinds: &'a Kinds,
    pub feels: Option<&'a Feels>,
}

#[derive(Clone, Copy)]
struct Grid {
    whole: Rect,
    size: [u32; 2],
}

struct Pointer {
    pressed: bool,
    down: bool,
    at: Option<Pos2>,
}

impl Default for Standing {
    fn default() -> Self {
        Self::on([0, 0])
    }
}

impl Standing {
    const fn on(tile: [u32; 2]) -> Self {
        Self {
            tile,
            square: [1, 1],
        }
    }

    pub fn away(self) -> [i64; 2] {
        self.square.map(|square| i64::from(square) - 1)
    }

    fn gone(self, by: Steps, by_squares: bool, size: [u32; 2]) -> Self {
        let by = [by.right, by.down];
        let gone = |along: u32, axis: usize, count: u32| {
            along
                .saturating_add_signed(by[axis])
                .min(count.saturating_sub(1))
        };

        if !by_squares {
            return Self::on([0, 1].map(|axis| gone(self.tile[axis], axis, size[axis])));
        }

        let squares = [0, 1].map(|axis| {
            gone(
                self.tile[axis] * SQUARES_ACROSS_A_TILE + self.square[axis],
                axis,
                size[axis] * SQUARES_ACROSS_A_TILE,
            )
        });

        Self {
            tile: squares.map(|square| square / SQUARES_ACROSS_A_TILE),
            square: squares.map(|square| square % SQUARES_ACROSS_A_TILE),
        }
    }
}

impl Grid {
    fn number(self, [column, row]: [u32; 2]) -> u32 {
        row * self.size[0] + column
    }

    const fn cell_of(self, tile: u32) -> [u32; 2] {
        [tile % self.size[0], tile / self.size[0]]
    }

    fn at(self, [column, row]: [u32; 2]) -> Rect {
        Rect::from_min_size(
            self.whole.min + vec2(column as f32, row as f32) * TILE_SHOWN,
            vec2(TILE_SHOWN, TILE_SHOWN),
        )
    }

    fn square(self, stands: Standing) -> Rect {
        let each = TILE_SHOWN / MARKS_ACROSS_A_TILE;
        let [across, down] = stands.square.map(|square| square as f32 * each);

        Rect::from_min_size(
            self.at(stands.tile).min + vec2(across, down),
            vec2(each, each),
        )
    }

    fn under(self, pointer: Pos2) -> [u32; 2] {
        let at = (pointer - self.whole.min) / TILE_SHOWN;

        [(at.x, self.size[0]), (at.y, self.size[1])]
            .map(|(along, count)| (along.floor().max(0.0) as u32).min(count.saturating_sub(1)))
    }
}

impl Pointer {
    fn now(ui: &Ui) -> Self {
        ui.input(|input| Self {
            pressed: input.pointer.primary_pressed(),
            down: input.pointer.primary_down(),
            at: input.pointer.interact_pos(),
        })
    }
}

fn told(tile: u32, tiling: &Tiling, known: Known<'_>, stands: Option<Standing>) -> String {
    let marked = tiling
        .kind_among(known.kinds)
        .filter(|_| tiling.marks == Marks::Sides);
    let feel = known.feels.map(|feels| feels.of_tile(tile));

    match (marked, feel) {
        (Some(kind), _) => format!(
            "Tile {tile}, {}",
            kinds::said(known.kinds, kind, tile, stands)
        ),

        (None, Some(feel)) if feel != Feel::Whole || tiling.marks == Marks::Feels => {
            format!("Tile {tile}, {}", feels::said(feel))
        }

        _ => format!("Tile {tile}"),
    }
}

impl Choosing {
    fn goes(&mut self, ui: &Ui, grid: Grid, pressed: Pressed, by_squares: bool) -> bool {
        let steps = if pressed.adds.are_any() {
            pressed.adds
        } else {
            pressed.goes
        };
        let laid = Laid {
            first: grid.at([0, 0]),
            columns: grid.size[0] as usize,
            across: TILE_SHOWN,
            down: TILE_SHOWN,
        };
        let pages = pressed.pages * laid.a_page(ui) / grid.size[0].max(1) as i32;

        self.stands = match pressed.ends_at {
            Some(End::First) => Standing::on([0, 0]),
            Some(End::Last) => Standing::on(grid.size.map(|count| count.saturating_sub(1))),

            None if pages != 0 => self.stands.gone(
                Steps {
                    right: 0,
                    down: pages,
                },
                false,
                grid.size,
            ),

            None => self.stands.gone(steps, by_squares, grid.size),
        };

        steps.are_any() || pages != 0 || pressed.ends_at.is_some()
    }

    fn follows_what_is_chosen(&mut self, chosen: Option<[[u32; 2]; 2]>, size: [u32; 2]) {
        let holds = |tile: [u32; 2]| {
            chosen.is_none_or(|[from, to]| {
                (0..2).all(|axis| (from[axis]..=to[axis]).contains(&tile[axis]))
            })
        };

        if let Some([from, to]) = chosen
            && !(holds(self.stands.tile) && holds(self.begun_at))
        {
            self.begun_at = from;
            self.stands = Standing::on(to);
        }

        self.stands.tile =
            [0, 1].map(|axis| self.stands.tile[axis].min(size[axis].saturating_sub(1)));
    }

    pub const fn hands_over(&mut self) -> bool {
        std::mem::replace(&mut self.hands_over, false)
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        tiling: &mut Tiling,
        known: Known<'_>,
        hand: Hand,
    ) -> Option<Asked> {
        let Known { set, kinds, feels } = known;
        let size = [set.columns, set.rows];
        let marked = tiling
            .kind_among(kinds)
            .filter(|_| tiling.marks == Marks::Sides);
        let felt = feels.filter(|_| tiling.marks == Marks::Feels);

        let is_marked = marked.is_some() || felt.is_some();

        let (whole, _) = ui.allocate_exact_size(
            vec2(size[0] as f32, size[1] as f32) * TILE_SHOWN,
            Sense::hover(),
        );
        let grid = Grid { whole, size };
        let stop = aloud::stop(ui, whole.intersect(ui.clip_rect()), "tiles", NAMED);

        let chosen = tiling
            .stamp
            .in_the_set(size[0])
            .filter(|_| tiling.kind_among(kinds).is_none() && !is_marked);

        if !is_marked {
            self.follows_what_is_chosen(chosen, size);
        }

        let pointer = Pointer::now(ui);
        let shown = paint(ui, grid, tiling, known, chosen);

        let pressed_on = shown
            .iter()
            .find(|(_, response)| pointer.pressed && response.hovered())
            .map(|(tile, _)| *tile);
        let clicked_aloud = shown
            .iter()
            .find(|(_, response)| {
                response.clicked() && !response.clicked_by(PointerButton::Primary)
            })
            .map(|(tile, _)| *tile);

        if let Some(tile) = pressed_on {
            aloud::is_pressed_into(&stop);
            self.stands = Standing::on(grid.cell_of(tile));
        }

        let stands_on = grid.number(self.stands.tile);
        let asked = aloud::things(
            ui,
            &stop,
            Some(&stands_on),
            shown.iter().map(|(tile, response)| Thing {
                of: *tile,
                shown: Shown::As(response.clone()),
                is: Role::Button,
                name: told(
                    *tile,
                    tiling,
                    known,
                    (*tile == stands_on).then_some(self.stands),
                ),
                is_chosen: *tile == stands_on,
            }),
        );

        let pressed = aloud::pressed(ui, &stop);
        let acts = stop.has_focus()
            && (pressed.opens || ui.input(|input| input.key_pressed(Key::Space)))
            || clicked_aloud.is_some();
        let mut is_gone = self.goes(ui, grid, pressed, marked.is_some());

        if let Some(tile) = clicked_aloud.or(asked) {
            self.stands = Standing::on(grid.cell_of(tile));
            is_gone = true;
        }

        if is_gone {
            ui.scroll_to_rect(grid.at(self.stands.tile), None);
        }

        let rung = if marked.is_some() {
            grid.square(self.stands)
        } else {
            grid.at(self.stands.tile)
        };

        aloud::ring(ui, &stop, rung);
        aloud::stands_at(ui, &stop, Some(rung));

        if !is_marked {
            self.hands_over = acts && clicked_aloud.is_none();
            self.chooses_with_the_pointer(tiling, grid, &pointer, pressed_on);

            if is_gone {
                if !pressed.adds.are_any() {
                    self.begun_at = self.stands.tile;
                }

                tiling.takes(Stamp::of_the_set(size[0], self.begun_at, self.stands.tile));
            }

            return None;
        }

        let lays_along = pressed.adds.are_any() && is_gone;
        let by_keys = acts || lays_along;
        let is_over_it = |at: &Pos2| whole.contains(*at) && ui.clip_rect().contains(*at);

        let at = if by_keys {
            Some(grid.square(self.stands).center())
        } else {
            pointer.at.filter(|at| pointer.down && is_over_it(at))
        };
        let tile = at.map(|at| {
            let cell = grid.under(at);

            (grid.number(cell), grid.at(cell))
        });
        let is_begun = self.marking.is_some() || self.laying.is_some();
        let presses = pressed_on.is_some() || acts || lays_along && !is_begun;

        let asked = match (marked, felt) {
            (Some(kind), _) => kinds::marks(
                &mut self.marking,
                kinds,
                kind,
                tile.zip(at).map(|((tile, rect), at)| (tile, rect, at)),
                (presses, hand),
            ),

            (None, Some(felt)) => feels::lays(
                &mut self.laying,
                (felt, kinds),
                tiling.feel,
                tile.map(|(tile, _)| tile),
                (presses, hand),
            ),

            (None, None) => None,
        };

        let goes_on_by_keys = stop.has_focus() && by_keys;

        if !pointer.down && !goes_on_by_keys && (is_gone || !aloud::is_by_keys(ui, &stop)) {
            self.marking = None;
            self.laying = None;
        }

        asked
    }

    fn chooses_with_the_pointer(
        &mut self,
        tiling: &mut Tiling,
        grid: Grid,
        pointer: &Pointer,
        pressed_on: Option<u32>,
    ) {
        if pressed_on.is_some() {
            self.from = pressed_on;
        }

        let Some(from) = self.from else {
            return;
        };

        if let Some(at) = pointer.at {
            let under = grid.under(at);

            self.begun_at = grid.cell_of(from);
            self.stands = Standing::on(under);
            tiling.takes(Stamp::of_the_set(grid.size[0], self.begun_at, under));
        }

        if !pointer.down {
            self.from = None;
        }
    }
}

fn paint(
    ui: &Ui,
    grid: Grid,
    tiling: &Tiling,
    known: Known<'_>,
    chosen: Option<[[u32; 2]; 2]>,
) -> Vec<(u32, Response)> {
    let Known { set, kinds, feels } = known;
    let marked = tiling
        .kind_among(kinds)
        .filter(|_| tiling.marks == Marks::Sides);
    let painter = ui.painter_at(grid.whole);
    let seen = ui.clip_rect();
    let is_chosen = |[column, row]: [u32; 2]| {
        chosen.is_some_and(|[from, to]| {
            (from[0]..=to[0]).contains(&column) && (from[1]..=to[1]).contains(&row)
        })
    };

    let cells =
        (0..grid.size[1]).flat_map(|row| (0..grid.size[0]).map(move |column| [column, row]));
    let mut shown = Vec::new();

    for cell in cells.filter(|cell| seen.intersects(grid.at(*cell))) {
        let rect = grid.at(cell);
        let tile = grid.number(cell);

        let response = ui.interact(
            rect,
            ui.scope_id().with(("tile", tile)),
            Sense::CLICK | Sense::DRAG,
        );

        look::named(ui, &response, &format!("Tile {tile}"));

        let fill = if is_chosen(cell) {
            look::CHOSEN
        } else if response.hovered() {
            look::RAISED
        } else {
            look::INPUT
        };
        let uv = Rect::from_min_size(
            pos2(cell[0] as f32 * set.tile.x, cell[1] as f32 * set.tile.y),
            set.tile,
        );
        let inset = if tiling.marks == Marks::Nothing {
            PICTURE_INSET
        } else {
            look::TIGHT
        };

        painter.rect_filled(rect, 0.0, fill);
        painter.image(
            set.texture.id(),
            set.fitted(rect.shrink(inset)),
            uv,
            egui::Color32::WHITE,
        );

        if let Some(kind) = marked {
            for (over, colour) in kinds::shown_over(kinds, kind, tile, rect.shrink(look::TIGHT)) {
                painter.rect_filled(over, 0.0, colour);
            }
        } else if let Some(feels) = feels {
            let feel = feels.of_tile(tile);

            if tiling.marks == Marks::Feels {
                painter.rect_filled(
                    rect.shrink(inset),
                    0.0,
                    look::UNDER_ALL.gamma_multiply(OF_A_TILE_NOT_OF_IT),
                );
                feels::paint(&painter, rect, feel, Drawn::Over);
            } else {
                feels::paint(&painter, rect, feel, Drawn::Beside);
            }
        }

        shown.push((tile, response));
    }

    if let Some([from, to]) = chosen {
        painter.rect_stroke(
            grid.at(from).union(grid.at(to)),
            0.0,
            Stroke::new(look::RULE, look::ACCENT),
            StrokeKind::Inside,
        );
    }

    shown
}
