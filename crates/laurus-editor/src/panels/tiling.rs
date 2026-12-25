mod feels;
mod grid;
mod kinds;

use std::{fmt, fs, path::PathBuf, time::SystemTime};

use egui::{
    Key, Painter, Rect, RichText, ScrollArea, Stroke, TextureHandle, TextureOptions, Ui, vec2,
};
use glam::DVec3;
use laurus_asset::{files, shown_in_srgb};
use laurus_runtime::Stage;
use laurus_scene::{Error as Unread, Feels, Id, Kinds, Lattice, Lie, Tilemap, Tiles, Weave};

use self::grid::{Choosing, Known, TILE_SHOWN};
use super::{
    guided::{Guided, Led},
    packs::shrunk,
    shaping::Pointed,
    viewport::Sight,
};
use crate::{
    bench::Bench,
    camera::Camera,
    document::Hand,
    glyph::Icon,
    look,
    pen::AtHand,
    shaping::Cannot,
    tiling::{
        Cell, Lay, Laying, Map, Marks, Says, Sheet, Stamp, Tiling, Turn, says_of_its_tiles,
        weave_chosen,
    },
};

const MOST_TEXELS_ACROSS_A_SET: u32 = 2048;
const MOST_BYTES_OF_A_SET: u64 = 1 << 26;
const MOST_NAMES_PASSED_OVER_SAID: usize = 3;
const SHARE_OF_THE_VIEW_A_PALETTE_TAKES: f32 = 0.4;
const LAYS: [Key; 5] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
const TURNS: [Key; 3] = [Key::OpenBracket, Key::CloseBracket, Key::M];

#[derive(Default)]
pub struct Tilework {
    laying: Option<Laying>,
    palette: Palette,
    choosing: Choosing,
    refused: Option<Unread>,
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
    pixels: [u32; 2],
    nearest: bool,
}

struct Set {
    texture: TextureHandle,
    columns: u32,
    rows: u32,
    tile: egui::Vec2,
    proportions: f32,
}

impl Set {
    fn fitted(&self, within: Rect) -> Rect {
        let size = within.size();
        let shown = vec2(
            size.x.min(size.y * self.proportions),
            size.y.min(size.x / self.proportions),
        );

        Rect::from_center_size(within.center(), shown)
    }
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
    feels: Result<Feels, Unread>,
}

struct Shown<'a> {
    set: Result<&'a Set, Unshown>,
    kinds: Result<&'a Kinds, &'a Unread>,
    feels: Result<&'a Feels, &'a Unread>,
}

struct Asked {
    deed: &'static str,
    hand: Option<Hand>,
    says: Result<Says, Unread>,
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
        let erases = AtHand::told(ui.ctx()).erases();

        ui.input(|input| Self {
            pressed: input.pointer.primary_pressed() && !input.modifiers.alt,
            down: input.pointer.primary_down(),
            stops: input.key_pressed(Key::Escape),
            inverts: input.modifiers.command != erases,
            picks: input.modifiers.alt,
        })
    }

    const fn by_keys(self, led: Led) -> Self {
        Self {
            pressed: led.begins,
            down: led.is_down,
            stops: led.gives_up,
            picks: false,
            ..self
        }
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
        .and_then(|bytes| shown_in_srgb(&bytes).ok())
        .ok_or_else(cannot)?;
    let pixels = looked.pixels.map(|side| side.max(1));

    let [columns, rows] = [picture.width / pixels[0], picture.height / pixels[1]];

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
            pixels[0] as f32 / picture.width as f32,
            pixels[1] as f32 / picture.height as f32,
        ),
        proportions: pixels[0] as f32 / pixels[1] as f32,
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
            pixels: Lattice::of(tilemap).pixels_of_a_picture(tilemap),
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
            lattice: Lattice::of(&tilemap),
        },
        kinds: Kinds::of(&tilemap),
        feels: Feels::of(&tilemap),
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
        (camera, within, below): (&Camera, Rect, Rect),
        (pointed, guided): (&Pointed, &mut Guided),
    ) -> bool {
        let mut held = Held::now(ui);
        let chosen = chosen(bench, sight.stage);

        match &chosen {
            Err(_) => self.let_go(bench),

            Ok(chosen) => {
                let seen_from = self.laying.as_ref().map_or(chosen.map, |laying| laying.map);
                let sheet = Sheet {
                    map: seen_from,
                    size: [chosen.tiles.wide(), chosen.tiles.high()]
                        .map(|side| i64::try_from(side).unwrap_or(0)),
                };
                let led = guided.goes_over(&sheet, camera);

                let cell = match led {
                    Some((at, led)) => {
                        held = held.by_keys(led);
                        seen_from.cell_at(at)
                    }

                    None => pointed
                        .at
                        .filter(|_| pointed.is_over_it || self.is_at_work())
                        .and_then(|pointer| seen_from.cell_under(camera.ray(pointer))),
                };

                if let Some((at, _)) = led {
                    guided.is_said_to_be(ui, || said_of(chosen, at));
                }

                if held.picks
                    && pointed.clicked
                    && let Some(cell) = cell
                {
                    picks(&mut bench.tiling, &chosen.tiles, cell);
                }

                if held.pressed
                    && (led.is_some() || pointed.is_over_it)
                    && self.laying.is_none()
                    && let Some(cell) = cell
                    && !(bench.tiling.does != Lay::Pick && bench.keeps_the_chosen_still())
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
                feels: chosen.feels.as_ref(),
            }),
            Err(_) => None,
        };
        let cannot = chosen.as_ref().err();
        let erases = bench.tiling.does.erases(held.inverts);

        let asked = bar(
            ui,
            (bench, &mut self.choosing),
            below,
            (shown, cannot, self.refused.as_ref()),
            erases,
        );

        if self.choosing.hands_over() {
            guided.takes_the_focus();
        }

        if let (Some(asked), Ok(chosen)) = (asked, &chosen) {
            self.goes_by(bench, &chosen.id, asked);
        }

        chosen.is_ok()
    }

    fn goes_by(&mut self, bench: &mut Bench, id: &Id, asked: Asked) {
        let Some(document) = &mut bench.document else {
            return;
        };

        self.refused = match asked.says {
            Ok(says) => {
                says_of_its_tiles(document, id, (asked.deed, asked.hand), &says);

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

                let brush = bench.tiling.brush(
                    chosen.kinds.as_ref().unwrap_or(&nothing),
                    lay.erases(inverts),
                );
                let weave = chosen.map.lattice.weave();

                (
                    chosen.map,
                    &chosen.tiles,
                    [0, 0],
                    cell.map(|cell| brush.footprint(weave, lay, [cell; 2])),
                )
            }
        };

        let size = [tiles.wide(), tiles.high()].map(|side| i64::try_from(side).unwrap_or(0));

        if !size.contains(&0) {
            let bounds = [corner, [corner[0] + size[0] - 1, corner[1] + size[1] - 1]];

            outline(
                &map.boxed(bounds),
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

            outline(&map.outline(&under), camera, &painter, &strokes);
        }
    }
}

fn said_of(chosen: &Chosen, at: DVec3) -> String {
    let Some([column, row]) = chosen.map.cell_at(at) else {
        return "nothing".to_owned();
    };
    let size = [chosen.tiles.wide(), chosen.tiles.high()];

    let lies = match [column, row].map(usize::try_from) {
        [Ok(column), Ok(row)] if column < size[0] && row < size[1] => {
            chosen.tiles.at(column, row).map_or_else(
                || "no tile".to_owned(),
                |tile| {
                    let number = tile.number();

                    if tile.lie() == Lie::AS_IT_IS {
                        format!("tile {number}")
                    } else {
                        format!("tile {number} {}", tile.lie().said())
                    }
                },
            )
        }

        _ => "past the edge of the map".to_owned(),
    };

    format!("column {}, row {}, {lies}", column + 1, row + 1)
}

fn picks(tiling: &mut Tiling, tiles: &Tiles, cell: Cell) {
    if let Some(stamp) = Stamp::of_the_map(tiles, cell, cell) {
        tiling.takes(stamp);
    }
}

fn outline(
    sides: &[[DVec3; 2]],
    camera: &Camera,
    painter: &Painter,
    strokes: &[(f32, egui::Color32)],
) {
    for (wide, colour) in strokes {
        for [from, to] in sides {
            if let Some(shown) = camera.shows_line(*from, *to) {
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

    let weave = weave_chosen(bench);

    for (turn, key) in Turn::ALL.into_iter().zip(TURNS) {
        if pressed(key) {
            bench.tiling.turns(weave, turn);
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
    let hand = bench.hand();
    let weave = weave_chosen(bench);

    look::over_the_view(ui, "tiles", within, false, |ui| {
        ui.vertical(|ui| {
            let tiling = &mut bench.tiling;
            let mut asked = None;

            ui.horizontal(|ui| {
                lays(ui, tiling, erases);
                ui.add_space(look::PAD);
                turns(ui, tiling, weave);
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

                if shown.is_some() {
                    turns_to_the_feels(ui, tiling);
                }
            });

            let nothing = Kinds::default();

            match shown.map(|shown| (shown.set, shown.kinds, shown.feels)) {
                Some((Ok(set), kinds, feels)) => {
                    match kinds {
                        Ok(kinds) => {
                            asked = kinds::row(
                                ui,
                                tiling,
                                &mut choosing.naming,
                                (kinds, feels.ok(), set),
                            );
                        }

                        Err(unread) => {
                            ui.label(RichText::new(unread.to_string()).color(look::WARNING));
                        }
                    }

                    for passed_over in feels
                        .iter()
                        .flat_map(|feels| feels.passed_over())
                        .take(MOST_NAMES_PASSED_OVER_SAID)
                    {
                        ui.label(RichText::new(passed_over.to_string()).color(look::WARNING));
                    }

                    if let (Ok(_), Err(unread)) = (kinds, feels) {
                        ui.label(
                            RichText::new(format!("{unread}, so every tile is whole"))
                                .color(look::WARNING),
                        );
                    } else if tiling.marks == Marks::Feels {
                        feels::row(ui, tiling, weave);
                    }

                    let room = vec2(
                        within.width() - 2.0 * look::PAD,
                        (within.height() * SHARE_OF_THE_VIEW_A_PALETTE_TAKES).max(TILE_SHOWN),
                    );

                    let marks = ScrollArea::both()
                        .max_width(room.x)
                        .max_height(room.y)
                        .show(ui, |ui| {
                            let known = Known {
                                set,
                                kinds: kinds.unwrap_or(&nothing),
                                feels: feels.ok(),
                            };

                            choosing.show(ui, tiling, known, hand)
                        })
                        .inner;

                    asked = asked.take().or(marks);
                }

                Some((Err(unshown), ..)) => {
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

            asked
        })
        .inner
    })
    .inner
}

fn turns(ui: &mut Ui, tiling: &mut Tiling, weave: Weave) {
    let is_a_stamp = tiling.kind.is_none();

    ui.add_enabled_ui(is_a_stamp, |ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;

        for (turn, key) in Turn::ALL.into_iter().zip(TURNS) {
            let turned = ui
                .add_enabled_ui(turn.is_for(weave), |ui| {
                    look::icon_button(ui, turn.icon(), turn.said())
                })
                .inner
                .on_hover_text(format!("{} ({})", turn.said(), key.symbol_or_name()))
                .on_disabled_hover_text("Only square tiles are turned");

            if turned.clicked() {
                tiling.turns(weave, turn);
            }
        }
    });
}

fn turns_to_the_feels(ui: &mut Ui, tiling: &mut Tiling) {
    let is_on = tiling.marks == Marks::Feels;
    let turned = look::icon_toggle(ui, Icon::Solid, "Say how each tile feels", is_on)
        .on_hover_text("Say how each tile feels where the map is solid: choose a feel and click or drag over the tiles that are so");

    if turned.clicked() {
        tiling.marks = if is_on { Marks::Nothing } else { Marks::Feels };
    }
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
                "{} ({}). Ctrl erases, Alt and a click picks. By keys, arrows lead it and Space is held",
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
