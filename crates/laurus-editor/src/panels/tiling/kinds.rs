use egui::{Color32, Image, Pos2, Rect, RichText, TextEdit, Ui, load::SizedTexture, pos2, vec2};
use laurus_scene::{Error as Unread, Feels, Kinds, LaidOut, Layout, Sides, Tile, Weave};

use super::{
    Asked, Set,
    grid::{Standing, TILE_SHOWN},
};
use crate::{
    document::Hand,
    glyph::Icon,
    look,
    tiling::{Marks, Says, Tiling},
};

pub const ADDS: &str = "add a kind of tile";
pub const TAKES_OUT: &str = "take out a kind of tile";
pub const RENAMES: &str = "rename a kind of tile";
pub const MARKS: &str = "mark tiles";
pub const JOINS: &str = "join kinds of tile";
const LIKE: &str = "kind";
const WIDE_OF_A_NAME: f32 = 96.0;
pub const MARKS_ACROSS_A_TILE: f32 = 3.0;
pub const OF_A_TILE_NOT_OF_IT: f32 = 0.35;
const BETWEEN_MARKS: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meant {
    TheTile,
    Side { away: [i64; 2] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marking {
    sets: bool,
    hand: Hand,
}

#[derive(Default)]
pub struct Naming(Option<[String; 2]>);

fn asked(deed: &'static str, hand: Option<Hand>, kinds: Result<Kinds, Unread>) -> Asked {
    Asked {
        deed,
        hand,
        says: kinds.map(Says::Kinds),
    }
}

fn once(deed: &'static str, kinds: Result<Kinds, Unread>) -> Asked {
    asked(deed, None, kinds)
}

fn unused_among(kinds: &Kinds) -> String {
    if kinds.named(LIKE).is_none() {
        return LIKE.to_owned();
    }

    (2..)
        .map(|number| format!("{LIKE}-{number}"))
        .find(|name| kinds.named(name).is_none())
        .unwrap_or_default()
}

fn picture_of(set: &Set, tile: u32) -> Image<'static> {
    let [column, row] = [tile % set.columns, tile / set.columns];

    let shown = set.fitted(Rect::from_min_size(
        Pos2::ZERO,
        vec2(look::ICON, look::ICON),
    ));

    Image::new(SizedTexture::new(set.texture.id(), shown.size())).uv(Rect::from_min_size(
        pos2(column as f32 * set.tile.x, row as f32 * set.tile.y),
        set.tile,
    ))
}

impl Naming {
    fn show(
        &mut self,
        ui: &mut Ui,
        tiling: &mut Tiling,
        (kinds, feels): (&Kinds, Option<&Feels>),
    ) -> Option<Asked> {
        let at = tiling.kind_among(kinds)?;
        let named = kinds.at(at)?.name();

        let [_, typed] = self
            .0
            .take_if(|[of, _]| of == named)
            .unwrap_or_else(|| [named.to_owned(), named.to_owned()]);
        let mut typed = typed;

        let field = ui.add(TextEdit::singleline(&mut typed).desired_width(WIDE_OF_A_NAME));

        look::named_as(ui, &field, egui::Role::TextInput, "Name of the kind");

        if !field.lost_focus() || typed == named {
            self.0 = field.has_focus().then(|| [named.to_owned(), typed]);

            return None;
        }

        let says = kinds.renamed(at, &typed).and_then(|renamed| {
            Says::followed_by(renamed, feels, |feels, renamed| {
                feels.with_a_kind_renamed([named, &typed], renamed)
            })
        });

        if says.is_ok() {
            tiling.paints_with(&typed);
        }

        Some(Asked {
            deed: RENAMES,
            hand: None,
            says,
        })
    }
}

fn adds(ui: &mut Ui, tiling: &mut Tiling, kinds: &Kinds, set: &Set) -> Option<Asked> {
    let first = tiling.stamp.at([0, 0]).map_or(0, Tile::number);
    let mut asked = None;

    let mut adds = |tiling: &mut Tiling, laid_out: Option<LaidOut>| {
        let name = unused_among(kinds);
        let more = kinds.with_a_kind(&name, laid_out);

        if more.is_ok() {
            tiling.paints_with(&name);
            tiling.marks = if laid_out.is_none() {
                Marks::Sides
            } else {
                Marks::Nothing
            };
        }

        asked = Some(once(ADDS, more));
    };

    look::icon_menu(ui, Icon::Add, "Add a kind of tile", |ui| {
        ui.label(
            RichText::new(format!("Laid out in the set from tile {first}")).color(look::QUIET),
        );

        for layout in Layout::every_one_of(kinds.weave()) {
            if ui.button(layout.said()).clicked() {
                adds(
                    tiling,
                    Some(LaidOut {
                        layout,
                        first,
                        across: set.columns,
                    }),
                );
            }
        }

        ui.separator();

        if ui.button("Tiles marked by hand").clicked() {
            adds(tiling, None);
        }
    })
    .on_hover_text("Add a kind, whose tiles are chosen by what lies beside them");

    asked
}

pub fn row(
    ui: &mut Ui,
    tiling: &mut Tiling,
    naming: &mut Naming,
    (kinds, feels, set): (&Kinds, Option<&Feels>, &Set),
) -> Option<Asked> {
    let mut asked = None;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = look::SMALL;
        ui.label(RichText::new("Kinds").color(look::QUIET));

        let chosen = tiling.kind_among(kinds);

        for (at, kind) in kinds.iter().enumerate() {
            let shown = kind
                .looks_like()
                .map(Tile::number)
                .filter(|tile| *tile < set.columns.saturating_mul(set.rows))
                .map(|tile| picture_of(set, tile));
            let is_chosen = chosen == Some(at);

            let chip = match shown {
                Some(picture) => look::toggle(ui, is_chosen, (picture, kind.name())),
                None => look::toggle(ui, is_chosen, kind.name()),
            }
            .on_hover_text("Paint with it: each tile is chosen by what lies beside it");

            if chip.clicked() {
                if is_chosen {
                    tiling.kind = None;
                    tiling.marks = Marks::Nothing;
                } else {
                    tiling.paints_with(kind.name());
                }
            }
        }

        asked = adds(ui, tiling, kinds, set);

        let Some(chosen) = chosen else {
            return;
        };

        ui.add_space(look::PAD);

        if let Some(renamed) = naming.show(ui, tiling, (kinds, feels)) {
            asked = Some(renamed);
        }

        if look::icon_toggle(
            ui,
            Icon::Marks,
            "Mark the sides each tile joins",
            tiling.marks == Marks::Sides,
        )
        .on_hover_text(
            "Mark the sides each tile joins: click the middle of a tile to make it of the kind, and its edges and corners where it goes on",
        )
        .clicked()
        {
            tiling.marks = match tiling.marks {
                Marks::Sides => Marks::Nothing,
                Marks::Nothing | Marks::Feels => Marks::Sides,
            };
        }

        if look::icon_button(ui, Icon::Remove, "Take out the kind")
            .on_hover_text("Take out the kind; its tiles stay where they are and feel as they did")
            .clicked()
        {
            let says = Says::followed_by(kinds.without(chosen), feels, |feels, _| {
                feels.without_a_kind(kinds, chosen)
            });

            if says.is_ok() {
                tiling.kind = None;
                tiling.marks = Marks::Nothing;
            }

            asked = Some(Asked {
                deed: TAKES_OUT,
                hand: None,
                says,
            });
        }

        if tiling.marks == Marks::Sides
            && let Some(joined) = joins(ui, kinds, chosen)
        {
            asked = Some(joined);
        }
    });

    asked
}

fn joins(ui: &mut Ui, kinds: &Kinds, chosen: usize) -> Option<Asked> {
    if kinds.iter().count() < 2 {
        return None;
    }

    ui.add_space(look::PAD);
    ui.label(RichText::new("Joins").color(look::QUIET));

    kinds
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != chosen)
        .fold(None, |asked, (other, kind)| {
            let is_joined = kinds.joins(chosen, other);
            let chip = look::toggle(ui, is_joined, format!("+{}", kind.name()))
                .on_hover_text("Lay it as if tiles of this kind were its own, so it runs into them without an edge");

            if chip.clicked() {
                Some(once(
                    JOINS,
                    Ok(kinds.joining(chosen, other, !is_joined)),
                ))
            } else {
                asked
            }
        })
}

fn meant_at(tile: Rect, at: Pos2) -> Meant {
    let within = (at - tile.min) / TILE_SHOWN * MARKS_ACROSS_A_TILE;
    let away = [within.x, within.y]
        .map(|along| along.floor().clamp(0.0, MARKS_ACROSS_A_TILE - 1.0) as i64 - 1);

    if away == [0, 0] {
        Meant::TheTile
    } else {
        Meant::Side { away }
    }
}

fn sides_meant(weave: Weave, side: Sides) -> Sides {
    if weave.is_of_hexagons() {
        side
    } else {
        side.with_the_edges_of_its_corners()
    }
}

fn marked(
    kinds: &Kinds,
    kind: usize,
    (tile, meant): (u32, Meant),
    sets: bool,
) -> Result<Kinds, Unread> {
    let side_toward = |away| kinds.weave().side_shown_toward(away);
    let now = kinds.at(kind).and_then(|kind| kind.sides_of(tile));
    let is_of_it = kinds.at(kind).is_some_and(|kind| kind.holds(tile));

    match (meant, sets) {
        (Meant::TheTile, true) if is_of_it => Ok(kinds.clone()),
        (Meant::TheTile, true) => kinds.marks(kind, tile, Some(Sides::ALONE)),
        (Meant::TheTile, false) => kinds.lets_go_of(kind, tile),

        (Meant::Side { away }, true) => match side_toward(away) {
            Some(side) => kinds.marks(
                kind,
                tile,
                Some(
                    now.unwrap_or(Sides::ALONE)
                        .with(sides_meant(kinds.weave(), side)),
                ),
            ),
            None => Ok(kinds.clone()),
        },

        (Meant::Side { .. }, false) if !is_of_it => Ok(kinds.clone()),

        (Meant::Side { away }, false) => match side_toward(away) {
            Some(side) => kinds.marks(kind, tile, Some(now.unwrap_or(Sides::ALONE).without(side))),
            None => Ok(kinds.clone()),
        },
    }
}

fn is_marked(kinds: &Kinds, kind: usize, tile: u32, meant: Meant) -> bool {
    let Some(kind) = kinds.at(kind) else {
        return false;
    };

    match meant {
        Meant::TheTile => kind.holds(tile),
        Meant::Side { away } => kind
            .sides_of(tile)
            .zip(kinds.weave().side_shown_toward(away))
            .is_some_and(|(sides, side)| sides.has(side)),
    }
}

const fn side_of([across, down]: [i64; 2]) -> &'static str {
    match (across, down) {
        (-1, -1) => "its upper left corner",
        (0, -1) => "its top",
        (1, -1) => "its upper right corner",
        (-1, 0) => "its left",
        (1, 0) => "its right",
        (-1, 1) => "its lower left corner",
        (0, 1) => "its bottom",
        (1, 1) => "its lower right corner",
        _ => "its middle",
    }
}

const fn side_of_a_diamond([across, down]: [i64; 2]) -> &'static str {
    match (across, down) {
        (-1, -1) => "its upper left side",
        (0, -1) => "its top corner",
        (1, -1) => "its upper right side",
        (-1, 0) => "its left corner",
        (1, 0) => "its right corner",
        (-1, 1) => "its lower left side",
        (0, 1) => "its bottom corner",
        (1, 1) => "its lower right side",
        _ => "its middle",
    }
}

const fn side_of_a_hexagon([across, down]: [i64; 2]) -> &'static str {
    match (across, down) {
        (-1, -1) => "its upper left side",
        (0, -1) => "its top side",
        (1, -1) => "its upper right side",
        (-1, 0) => "its left side",
        (1, 0) => "its right side",
        (-1, 1) => "its lower left side",
        (0, 1) => "its bottom side",
        (1, 1) => "its lower right side",
        _ => "its middle",
    }
}

fn side_named(weave: Weave, away: [i64; 2]) -> &'static str {
    match weave {
        Weave::Square => side_of(away),
        Weave::Isometric => side_of_a_diamond(away),
        Weave::Hexagons | Weave::HexagonsFlat => side_of_a_hexagon(away),
    }
}

pub fn said(kinds: &Kinds, kind: usize, tile: u32, stood: Option<Standing>) -> String {
    let named = kinds.at(kind).map(|kind| kind.name()).unwrap_or_default();
    let is_of_it = is_marked(kinds, kind, tile, Meant::TheTile);

    let whole = if is_of_it {
        format!("of {named}")
    } else {
        format!("not of {named}")
    };

    match stood.map(Standing::away) {
        None | Some([0, 0]) => whole,

        Some(away) if kinds.weave().side_shown_toward(away).is_none() => {
            format!("{whole}, no side there")
        }

        Some(away) => {
            let side = side_named(kinds.weave(), away);
            let joins = if is_marked(kinds, kind, tile, Meant::Side { away }) {
                "joins"
            } else {
                "does not join"
            };

            format!("{whole}, {side} {joins}")
        }
    }
}

pub fn marks(
    marking: &mut Option<Marking>,
    kinds: &Kinds,
    kind: usize,
    pointed: Option<(u32, Rect, Pos2)>,
    (pressed, hand): (bool, Hand),
) -> Option<Asked> {
    let (tile, rect, at) = pointed?;

    let meant = meant_at(rect, at);

    if pressed {
        *marking = Some(Marking {
            sets: !is_marked(kinds, kind, tile, meant),
            hand,
        });
    }

    let marking = marking.as_ref()?;
    let after = marked(kinds, kind, (tile, meant), marking.sets);

    if after.as_ref().is_ok_and(|after| after == kinds) {
        return None;
    }

    Some(asked(MARKS, Some(marking.hand), after))
}

pub fn shown_over(kinds: &Kinds, kind: usize, tile: u32, rect: Rect) -> Vec<(Rect, Color32)> {
    let is_of_it = kinds.at(kind).is_some_and(|kind| kind.holds(tile));

    if !is_of_it {
        return vec![(rect, look::UNDER_ALL.gamma_multiply(OF_A_TILE_NOT_OF_IT))];
    }

    let each = rect.size() / MARKS_ACROSS_A_TILE;

    (-1..=1)
        .flat_map(|down| (-1..=1).map(move |across| [across, down]))
        .filter(|away| {
            let meant = if *away == [0, 0] {
                Meant::TheTile
            } else {
                Meant::Side { away: *away }
            };

            is_marked(kinds, kind, tile, meant)
        })
        .map(|[across, down]| {
            let from = rect.min + vec2((across + 1) as f32 * each.x, (down + 1) as f32 * each.y);

            (
                Rect::from_min_size(from, each).shrink(BETWEEN_MARKS),
                look::ACCENT.gamma_multiply(0.6),
            )
        })
        .collect()
}
