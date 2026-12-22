mod kinds;

use std::{fmt, fs, path::PathBuf, time::SystemTime};

use egui::{
    Frame, Key, Margin, Painter, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use laurus_asset::{decoded, files};
use laurus_runtime::Stage;
use laurus_scene::{Error as Unread, Id, Kinds, Tilemap, Tiles};

use self::kinds::{Asked, Marking, Naming};
use super::{packs::shrunk, shaping::Pointed, viewport::Sight};
use crate::{
    bench::Bench,
    camera::Camera,
    document::Hand,
    look,
    shaping::Cannot,
    tiling::{Cell, Lay, Laying, Map, Stamp, Tiling, footprint, says_its_kinds},
};

const TILE_SHOWN: f32 = 40.0;
const PICTURE_INSET: f32 = 4.0;
const MOST_TEXELS_ACROSS_A_SET: u32 = 2048;
const MOST_BYTES_OF_A_SET: u64 = 1 << 26;
const SHARE_OF_THE_VIEW_A_PALETTE_TAKES: f32 = 0.4;
const LAYS: [Key; 5] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];

#[derive(Default)]
pub struct Tilework {
    laying: Option<Laying>,
    palette: Palette,
    choosing: Choosing,
    refused: Option<Unread>,
}

#[derive(Default)]
struct Choosing {
    from: Option<u32>,
    marking: Option<Marking>,
    naming: Naming,
}

#[derive(Default)]
struct Palette {
    of: Option<Looked>,
    set: Option<Result<Set, Unshown>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Looked {
    path: PathBuf,
    modified: Option<SystemTime>,
    pixels: u32,
    nearest: bool,
}

struct Set {
    texture: TextureHandle,
    columns: u32,
    rows: u32,
    tile: egui::Vec2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Unshown {
    NoTileset,
    IsNotThere { file: String },
    CannotBeRead { file: String },
    SmallerThanATile { file: String },
}

struct Chosen {
    id: Id,
    map: Map,
    tilemap: Tilemap,
    tiles: Tiles,
    kinds: Result<Kinds, Unread>,
}

struct Shown<'a> {
    set: Result<&'a Set, Unshown>,
    kinds: Result<&'a Kinds, &'a Unread>,
}

struct Held {
    pressed: bool,
    down: bool,
    stops: bool,
    inverts: bool,
    picks: bool,
}

impl Held {
    fn now(ui: &Ui) -> Self {
        ui.input(|input| Self {
            pressed: input.pointer.primary_pressed() && !input.modifiers.alt,
            down: input.pointer.primary_down(),
            stops: input.key_pressed(Key::Escape),
            inverts: input.modifiers.command,
            picks: input.modifiers.alt,
        })
    }
}

impl fmt::Display for Unshown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTileset => formatter.write_str("The tilemap has no tileset to show"),
            Self::IsNotThere { file } => write!(formatter, "{file} is not there"),
            Self::CannotBeRead { file } => write!(formatter, "{file} cannot be read"),
            Self::SmallerThanATile { file } => write!(formatter, "{file} is smaller than a tile"),
        }
    }
}

fn read(ui: &Ui, looked: &Looked, file: &str) -> Result<Set, Unshown> {
    let cannot = || Unshown::CannotBeRead {
        file: file.to_owned(),
    };

    if files::bytes_of(&looked.path).map_err(|_| cannot())? > MOST_BYTES_OF_A_SET {
        return Err(cannot());
    }

    let picture = files::read(&looked.path)
        .ok()
        .and_then(|bytes| decoded(&bytes).ok())
        .ok_or_else(cannot)?;
    let pixels = looked.pixels.max(1);

    let [columns, rows] = [picture.width, picture.height].map(|side| side / pixels);

    if columns == 0 || rows == 0 {
        return Err(Unshown::SmallerThanATile {
            file: file.to_owned(),
        });
    }

    let options = if looked.nearest {
        TextureOptions::NEAREST
    } else {
        TextureOptions::LINEAR
    };
    let texture = ui.ctx().load_texture(
        format!("tileset {}", looked.path.display()),
        shrunk(&picture, MOST_TEXELS_ACROSS_A_SET),
        options,
    );

    Ok(Set {
        texture,
        columns,
        rows,
        tile: vec2(
            pixels as f32 / picture.width as f32,
            pixels as f32 / picture.height as f32,
        ),
    })
}

impl Palette {
    fn set(&mut self, ui: &Ui, stage: &Stage, tilemap: &Tilemap) -> Result<&Set, Unshown> {
        let file = &tilemap.tileset;

        if file.is_empty() {
            return Err(Unshown::NoTileset);
        }

        let path = stage
            .found(file)
            .map_err(|_| Unshown::IsNotThere { file: file.clone() })?;
        let looked = Looked {
            modified: fs::metadata(&path)
                .and_then(|metadata| metadata.modified())
                .ok(),
            path,
            pixels: tilemap.pixels,
            nearest: tilemap.nearest,
        };

        if self.of.as_ref() != Some(&looked) {
            self.set = Some(read(ui, &looked, file));
            self.of = Some(looked);
        }

        match &self.set {
            Some(Ok(set)) => Ok(set),
            Some(Err(unshown)) => Err(unshown.clone()),
            None => Err(Unshown::NoTileset),
        }
    }
}

fn chosen(bench: &Bench, stage: &Stage) -> Result<Chosen, Cannot> {
    let (Some(document), Some(id)) = (&bench.document, &bench.foremost) else {
        return Err(Cannot::NothingIsChosen);
    };

    let tilemap = document
        .scene()
        .entities
        .get(id)
        .and_then(|written| written.part::<Tilemap>())
        .ok_or(Cannot::IsNoTerrain)?;

    let tiles = Tiles::of(&tilemap).map_err(|unread| match unread {
        Unread::NotATile { row, column, word } => Cannot::HoldsNoTile { row, column, word },
        _ => Cannot::HoldsTooManyTiles,
    })?;
    let standing = stage.standing_of(id).ok_or(Cannot::IsNotHereYet)?;

    Ok(Chosen {
        id: id.clone(),
        map: Map {
            standing,
            metres: tilemap.metres,
        },
        kinds: Kinds::of(&tilemap),
        tilemap,
        tiles,
    })
}

impl Tilework {
    pub const fn is_at_work(&self) -> bool {
        self.laying.is_some()
    }

    pub fn let_go(&mut self, bench: &mut Bench) {
        let Some(laying) = self.laying.take() else {
            return;
        };

        if laying.lay() == Lay::Pick {
            bench.tiling.does = Lay::Pencil;
        }

        if let Some(document) = &mut bench.document {
            document.lets_go();
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        sight: &Sight<'_>,
        (camera, within): (&Camera, Rect),
        pointed: &Pointed,
    ) -> bool {
        let held = Held::now(ui);
        let chosen = chosen(bench, sight.stage);

        match &chosen {
            Err(_) => self.let_go(bench),

            Ok(chosen) => {
                let seen_from = self.laying.as_ref().map_or(chosen.map, |laying| laying.map);
                let cell = pointed
                    .at
                    .filter(|_| pointed.is_over_it || self.is_at_work())
                    .and_then(|pointer| seen_from.cell_under(camera.ray(pointer)));

                if held.picks
                    && pointed.clicked
                    && let Some(cell) = cell
                {
                    picks(&mut bench.tiling, &chosen.tiles, cell);
                }

                if held.pressed
                    && pointed.is_over_it
                    && self.laying.is_none()
                    && let Some(cell) = cell
                    && let Some(document) = &bench.document
                {
                    self.laying = Laying::begun(
                        document,
                        (&chosen.id, bench.hand()),
                        chosen.map,
                        &bench.tiling,
                        (cell, held.inverts),
                    );
                }

                self.goes_on(bench, cell, &held);
                self.paint(
                    bench,
                    chosen,
                    cell,
                    held.inverts,
                    (camera, ui.painter_at(within)),
                );
            }
        }

        let shown = match &chosen {
            Ok(chosen) => Some(Shown {
                set: self.palette.set(ui, sight.stage, &chosen.tilemap),
                kinds: chosen.kinds.as_ref(),
            }),
            Err(_) => None,
        };
        let cannot = chosen.as_ref().err();
        let erases = bench.tiling.does.erases(held.inverts);

        let asked = bar(
            ui,
            (bench, &mut self.choosing),
            within,
            (shown, cannot, self.refused.as_ref()),
            erases,
        );

        if let (Some(asked), Ok(chosen)) = (asked, &chosen) {
            self.goes_by(bench, &chosen.id, asked);
        }

        chosen.is_ok()
    }

    fn goes_by(&mut self, bench: &mut Bench, id: &Id, asked: Asked) {
        let Some(document) = &mut bench.document else {
            return;
        };

        self.refused = match asked.kinds {
            Ok(kinds) => {
                says_its_kinds(document, id, (asked.deed, asked.hand), &kinds);

                None
            }

            Err(refused) => Some(refused),
        };
    }

    fn goes_on(&mut self, bench: &mut Bench, cell: Option<Cell>, held: &Held) {
        let Some(document) = &mut bench.document else {
            return;
        };

        if held.stops
            && let Some(laying) = self.laying.take()
        {
            laying.gives_up(document);
        }

        if let Some(laying) = &mut self.laying {
            laying.goes(document, cell, &mut bench.tiling);
        }

        if !held.down {
            self.let_go(bench);
        }
    }

    fn paint(
        &self,
        bench: &Bench,
        chosen: &Chosen,
        cell: Option<Cell>,
        inverts: bool,
        (camera, painter): (&Camera, Painter),
    ) {
        let (map, tiles, corner, under) = match &self.laying {
            Some(laying) => (
                laying.map,
                &laying.laid.tiles,
                laying.laid.corner,
                cell.map(|_| laying.footprint()),
            ),

            None => {
                let lay = bench.tiling.does;
                let nothing = Kinds::default();

                let size = bench
                    .tiling
                    .brush(
                        chosen.kinds.as_ref().unwrap_or(&nothing),
                        lay.erases(inverts),
                    )
                    .size();

                (
                    chosen.map,
                    &chosen.tiles,
                    [0, 0],
                    cell.map(|cell| footprint(lay, size, cell, cell)),
                )
            }
        };

        let size = [tiles.wide(), tiles.high()].map(|side| i64::try_from(side).unwrap_or(0));

        if !size.contains(&0) {
            let bounds = [corner, [corner[0] + size[0] - 1, corner[1] + size[1] - 1]];

            outline(
                &map,
                bounds,
                camera,
                &painter,
                &[(look::RULE * 0.5, look::QUIET.gamma_multiply(0.5))],
            );
        }

        if let Some(under) = under {
            let strokes = [
                (look::RULE + 2.0, look::UNDER_ALL.gamma_multiply(0.5)),
                (look::RULE, look::ACCENT),
            ];

            outline(&map, under, camera, &painter, &strokes);
        }
    }
}

fn picks(tiling: &mut Tiling, tiles: &Tiles, cell: Cell) {
    if let Some(stamp) = Stamp::of_the_map(tiles, cell, cell) {
        tiling.takes(stamp);
    }
}

fn outline(
    map: &Map,
    [least, most]: [Cell; 2],
    camera: &Camera,
    painter: &Painter,
    strokes: &[(f32, egui::Color32)],
) {
    let corners = [
        least,
        [most[0] + 1, least[1]],
        [most[0] + 1, most[1] + 1],
        [least[0], most[1] + 1],
    ]
    .map(|corner| map.point(corner));

    for (wide, colour) in strokes {
        for side in 0..corners.len() {
            let ends = (corners[side], corners[(side + 1) % corners.len()]);

            if let Some(shown) = camera.shows_line(ends.0, ends.1) {
                painter.line_segment(shown, Stroke::new(*wide, *colour));
            }
        }
    }
}

pub fn shortcuts(bench: &mut Bench, pressed: impl Fn(Key) -> bool) {
    for (lay, key) in Lay::ALL.into_iter().zip(LAYS) {
        if pressed(key) {
            bench.tiling.does = lay;
        }
    }
}

fn bar(
    ui: &mut Ui,
    (bench, choosing): (&mut Bench, &mut Choosing),
    within: Rect,
    (shown, cannot, refused): (Option<Shown<'_>>, Option<&Cannot>, Option<&Unread>),
    erases: bool,
) -> Option<Asked> {
    let within = within.shrink(look::PAD);
    let id = ui.scope_id().with("tiles");
    let before = ui.data(|data| data.get_temp::<Rect>(id));

    if let Some(before) = before {
        ui.interact(before, id, Sense::click_and_drag());
    }

    let hand = bench.hand();
    let mut asked = None;

    let bar = ui.scope_builder(UiBuilder::new().max_rect(within), |ui| {
        Frame::popup(ui.style())
            .inner_margin(Margin::symmetric(look::PAD as i8, look::SMALL as i8))
            .show(ui, |ui| {
                let tiling = &mut bench.tiling;

                ui.horizontal(|ui| {
                    lays(ui, tiling, erases);
                    ui.add_space(look::SPACE);

                    let kind = shown
                        .as_ref()
                        .and_then(|shown| shown.kinds.ok())
                        .and_then(|kinds| kinds.at(tiling.kind_among(kinds)?));
                    let said = match kind {
                        _ if erases => "No tile".to_owned(),
                        Some(kind) => format!("Tiles of {}", kind.name()),
                        None => tiling.stamp.said(),
                    };

                    ui.label(RichText::new(said).color(look::QUIET));
                });

                let nothing = Kinds::default();

                match shown.map(|shown| (shown.set, shown.kinds)) {
                    Some((Ok(set), kinds)) => {
                        match kinds {
                            Ok(kinds) => {
                                asked = kinds::row(ui, tiling, &mut choosing.naming, (kinds, set));
                            }

                            Err(unread) => {
                                ui.label(RichText::new(unread.to_string()).color(look::WARNING));
                            }
                        }

                        let room = vec2(
                            within.width() - 2.0 * look::PAD,
                            (within.height() * SHARE_OF_THE_VIEW_A_PALETTE_TAKES).max(TILE_SHOWN),
                        );

                        let marks = ScrollArea::both()
                            .max_width(room.x)
                            .max_height(room.y)
                            .show(ui, |ui| {
                                let kinds = kinds.unwrap_or(&nothing);

                                tiles_of(ui, tiling, (set, kinds), choosing, hand)
                            })
                            .inner;

                        asked = asked.take().or(marks);
                    }

                    Some((Err(unshown), _)) => {
                        ui.label(
                            RichText::new(format!("{unshown}, so its tiles are not shown"))
                                .color(look::WARNING),
                        );
                    }

                    None => {}
                }

                if let Some(cannot) = cannot {
                    ui.label(RichText::new(cannot.to_string()).color(look::WARNING));
                }

                if let Some(refused) = refused {
                    ui.label(RichText::new(refused.to_string()).color(look::WARNING));
                }
            })
            .response
            .rect
    });

    ui.data_mut(|data| data.insert_temp(id, bar.inner));

    asked
}

fn lays(ui: &mut Ui, tiling: &mut Tiling, erases: bool) {
    ui.spacing_mut().item_spacing.x = look::TIGHT;

    let shown = match tiling.does {
        Lay::Pencil if erases => Lay::Erase,
        Lay::Erase if !erases => Lay::Pencil,
        lay => lay,
    };

    for (lay, key) in Lay::ALL.into_iter().zip(LAYS) {
        if lay == Lay::Rectangle {
            ui.add_space(look::PAD);
        }

        if look::icon_toggle(ui, lay.icon(), lay.said(), lay == shown)
            .on_hover_text(format!(
                "{} ({}). Ctrl erases, Alt and a click picks",
                lay.said(),
                key.symbol_or_name()
            ))
            .clicked()
        {
            tiling.does = lay;
        }
    }

    ui.spacing_mut().item_spacing.x = look::GAP;
}

fn tiles_of(
    ui: &mut Ui,
    tiling: &mut Tiling,
    (set, kinds): (&Set, &Kinds),
    choosing: &mut Choosing,
    hand: Hand,
) -> Option<Asked> {
    let marked = tiling.kind_among(kinds).filter(|_| tiling.marks);
    let columns = set.columns;
    let grid = vec2(columns as f32, set.rows as f32) * TILE_SHOWN;
    let (whole, _) = ui.allocate_exact_size(grid, Sense::hover());
    let chosen = tiling
        .stamp
        .in_the_set(columns)
        .filter(|_| tiling.kind_among(kinds).is_none());
    let mut pressed_on = false;
    let (pressed, down, pointer) = ui.input(|input| {
        (
            input.pointer.primary_pressed(),
            input.pointer.primary_down(),
            input.pointer.interact_pos(),
        )
    });
    let painter = ui.painter_at(whole);
    let seen = ui.clip_rect();

    let place_of = |column: u32, row: u32| {
        Rect::from_min_size(
            whole.min + vec2(column as f32, row as f32) * TILE_SHOWN,
            vec2(TILE_SHOWN, TILE_SHOWN),
        )
    };
    let is_chosen = |column: u32, row: u32| {
        chosen.is_some_and(|[from, to]| {
            (from[0]..=to[0]).contains(&column) && (from[1]..=to[1]).contains(&row)
        })
    };

    for row in 0..set.rows {
        for column in 0..columns {
            let rect = place_of(column, row);

            if !seen.intersects(rect) {
                continue;
            }

            let tile = row * columns + column;
            let response = ui.interact(
                rect,
                ui.scope_id().with(("tile", tile)),
                Sense::click_and_drag(),
            );

            look::named(ui, &response, &format!("Tile {tile}"));

            if pressed && response.hovered() {
                pressed_on = true;

                if marked.is_none() {
                    choosing.from = Some(tile);
                }
            }

            let fill = if is_chosen(column, row) {
                look::CHOSEN
            } else if response.hovered() {
                look::RAISED
            } else {
                look::INPUT
            };
            let uv = Rect::from_min_size(
                pos2(column as f32 * set.tile.x, row as f32 * set.tile.y),
                set.tile,
            );

            painter.rect_filled(rect, 0.0, fill);
            painter.image(
                set.texture.id(),
                rect.shrink(if marked.is_some() {
                    look::TIGHT
                } else {
                    PICTURE_INSET
                }),
                uv,
                egui::Color32::WHITE,
            );

            for (over, colour) in marked
                .into_iter()
                .flat_map(|kind| kinds::shown_over(kinds, kind, tile, rect.shrink(look::TIGHT)))
            {
                painter.rect_filled(over, 0.0, colour);
            }
        }
    }

    if let Some([from, to]) = chosen {
        let around = place_of(from[0], from[1]).union(place_of(to[0], to[1]));

        painter.rect_stroke(
            around,
            0.0,
            Stroke::new(look::RULE, look::ACCENT),
            StrokeKind::Inside,
        );
    }

    if let Some(kind) = marked {
        let pointed = pointer
            .filter(|at| whole.contains(*at) && seen.contains(*at))
            .map(|at| {
                let [column, row] = under(whole, at, [columns, set.rows]);

                (row * columns + column, place_of(column, row), at)
            });
        let asked = kinds::marks(
            &mut choosing.marking,
            kinds,
            kind,
            pointed,
            (pressed_on, hand),
        );

        if !down {
            choosing.marking = None;
        }

        return asked;
    }

    let from = choosing.from?;

    if let Some(pointer) = pointer {
        let under = under(whole, pointer, [columns, set.rows]);

        tiling.takes(Stamp::of_the_set(
            columns,
            [from % columns, from / columns],
            under,
        ));
    }

    if !down {
        choosing.from = None;
    }

    None
}

fn under(whole: Rect, pointer: Pos2, [columns, rows]: [u32; 2]) -> [u32; 2] {
    let at = (pointer - whole.min) / TILE_SHOWN;

    [(at.x, columns), (at.y, rows)]
        .map(|(along, count)| (along.floor().max(0.0) as u32).min(count.saturating_sub(1)))
}
