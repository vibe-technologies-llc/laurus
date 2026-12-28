use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    fmt,
    path::PathBuf,
    sync::Arc,
};

use egui::{
    Align2, Color32, Context, DragAndDrop, FontId, Galley, Id as Salt, LayerId, Order, Painter,
    Pos2, Rect, Stroke, StrokeKind, Ui, pos2, scroll_area::ScrollAreaOutput, vec2,
};
use laurus_scene::Id;

use crate::{
    bringing::{Carried, is_under, name_of},
    document::{Document, Placed},
    files::{Found, Kind},
    glyph::Icon,
    in_the_game::Wait,
    look,
    panels::tree::glyph_of,
};

const GHOST_FROM_THE_POINTER: f32 = 16.0;
const SHARE_A_REFUSAL_DIMS: f32 = 0.55;
const FROM_ELSEWHERE: &str = "Files from elsewhere";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Load {
    File(Found),
    Folder(String),
    Entities(BTreeSet<Id>),
    Pack { path: PathBuf, name: String },
    Outside(Vec<PathBuf>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    InTheView,
    Under(String),
    Above(String),
    Below(String),
    AtTheRoot,
    LastAtTheRoot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Places(Where),
    Moves(Where, Placed),
    Sets(String),
    HangsFrom(String),
    MovesInto(String),
    CopiesInto(String),
    MakesAPrefabIn(String),
    AddsThePack(String),
    IsWornWhereItIsDropped,
    IsWornBySlot { slot: String, of: String },
    IsWornByAllOf(String),
    BecomesANode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    IntoItself(String),
    AlreadyThere,
    TakesAnotherKind(Kind),
    TakesOneEntity,
    TakesNoFolder,
    Waits(Wait),
    NoProject,
    NotInTheProject(String),
    OfTheGame(String),
    ChangesStayWithTheirFile,
    IntoItsOwnFolder,
    NameIsTaken(String),
    IsOpen,
    NamedBy(String),
    NamedWhereTheFilesPaneFollows(String),
    ImportedBy(String),
    PlacedHere,
    LeavesItsPictures,
    DrawnHere,
    ClipsAreChanged,
    ClipsStayWithTheirModel,
    NoFileCalledThat(String),
    HasChangesNotSaved(String),
    IsUsed(String),
    NoScene,
    OfNoKind,
    IsSetInAField(Kind),
    IsOfTheWholeScene,
    NothingWears,
    FoldersAreNotDoubled,
    IsOfAPack,
    IsNamedByItsLanguage,
    NotALanguage(String),
    IsNotAFileThere(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Would {
    Do(Does),
    Not(Refused),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Around(Rect),
    Between { at: Pos2, to: f32 },
}

#[derive(Clone, Debug, PartialEq)]
struct Ghost {
    icon: Icon,
    named: String,
    more: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Carrying {
    load: Load,
    ghost: Option<Ghost>,
}

#[derive(Default)]
pub struct Dragging {
    carrying: Option<Carrying>,
    at: Option<Pos2>,
    lets_go: bool,
    from_outside: bool,
    aimed: RefCell<Option<Would>>,
    taken: Cell<bool>,
}

pub const fn one_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Scene => "a scene",
        Kind::Model => "a model",
        Kind::Sound => "a sound",
        Kind::Script => "a script",
        Kind::Picture => "a picture",
        Kind::Video => "a video",
        Kind::Font => "a font",
        Kind::Sky => "a sky",
        Kind::Table => "a table of colours",
        Kind::Profile => "the profile of a lamp",
        Kind::Material => "a material",
        Kind::Effect => "an effect",
        Kind::Shader => "the code of a surface",
        Kind::Values => "a file of shared values",
        Kind::Story => "a story",
        Kind::Data => "a table of data",
        Kind::Words => "a table of words",
        Kind::Clip => "a clip",
    }
}

impl fmt::Display for Where {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InTheView => write!(formatter, "where it is dropped"),
            Self::Under(named) => write!(formatter, "as a child of {named}"),
            Self::Above(named) => write!(formatter, "above {named}"),
            Self::Below(named) => write!(formatter, "below {named}"),
            Self::AtTheRoot => write!(formatter, "at the root"),
            Self::LastAtTheRoot => write!(formatter, "last at the root"),
        }
    }
}

impl fmt::Display for Does {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Places(spot) => write!(formatter, "Place {spot}"),

            Self::Moves(Where::Under(named), placed) => {
                write!(formatter, "Move under {named}{}", Kept(*placed))
            }

            Self::Moves(spot, placed) => write!(formatter, "Move {spot}{}", Kept(*placed)),
            Self::Sets(what) => write!(formatter, "Set {what}"),
            Self::HangsFrom(named) => write!(formatter, "Hang from {named}"),
            Self::MovesInto(folder) => write!(formatter, "Move to {folder}"),
            Self::CopiesInto(folder) => write!(formatter, "Copy into {folder}"),
            Self::MakesAPrefabIn(folder) => write!(formatter, "Make a prefab in {folder}"),
            Self::AddsThePack(name) => write!(formatter, "Add {name} to the project"),
            Self::IsWornWhereItIsDropped => write!(formatter, "Wear it where it is dropped"),

            Self::IsWornBySlot { slot, of } => {
                write!(formatter, "Worn by {slot} of {of}, with Shift by all of it")
            }

            Self::IsWornByAllOf(named) => write!(formatter, "Worn by all of {named}"),
            Self::BecomesANode => write!(formatter, "Becomes a node"),
        }
    }
}

struct Kept(Placed);

impl fmt::Display for Kept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Placed::WhereItStands => Ok(()),
            Placed::AsWritten => write!(formatter, ", its place as written"),
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IntoItself(named) => {
                write!(
                    formatter,
                    "{named} cannot hang from itself or what hangs from it"
                )
            }

            Self::AlreadyThere => write!(formatter, "It is there already"),
            Self::TakesAnotherKind(kind) => write!(formatter, "Takes {}", one_of(*kind)),
            Self::TakesOneEntity => write!(formatter, "Takes one entity"),
            Self::TakesNoFolder => write!(formatter, "Takes no folder"),
            Self::Waits(wait) => write!(formatter, "{wait}"),
            Self::NoProject => write!(formatter, "Open a project to keep files in"),
            Self::NotInTheProject(file) => write!(formatter, "{file} is not in the project"),
            Self::OfTheGame(file) => write!(
                formatter,
                "{file} is the game's, and nothing of the game is written"
            ),
            Self::ChangesStayWithTheirFile => write!(
                formatter,
                "Changes go by the name and the place of the file they change"
            ),
            Self::IntoItsOwnFolder => write!(formatter, "A folder cannot go into itself"),
            Self::NameIsTaken(file) => write!(formatter, "{file} is there already"),
            Self::IsOpen => write!(formatter, "It is open"),
            Self::NamedBy(file) => write!(formatter, "{file} names it and would lose it"),

            Self::NamedWhereTheFilesPaneFollows(file) => write!(
                formatter,
                "{file} names it; renaming it in the Files pane follows it there"
            ),

            Self::ImportedBy(file) => {
                write!(
                    formatter,
                    "{file} could not name what it imports from there"
                )
            }

            Self::LeavesItsPictures => write!(
                formatter,
                "A figure names its pictures from beside them: move the folder they are in"
            ),
            Self::PlacedHere => write!(formatter, "It is placed in this scene as a prefab"),
            Self::DrawnHere => write!(formatter, "It is drawn in this scene and not saved"),
            Self::ClipsAreChanged => write!(formatter, "Its clips are changed and not saved"),

            Self::ClipsStayWithTheirModel => {
                write!(formatter, "A clip stays in the folder of its model")
            }

            Self::NoFileCalledThat(name) => write!(formatter, "A file cannot be called {name}"),

            Self::HasChangesNotSaved(file) => {
                write!(formatter, "{file} is changed and not saved")
            }

            Self::IsUsed(name) => write!(formatter, "{name} is in the project already"),
            Self::NothingWears => write!(formatter, "Nothing here wears a material"),
            Self::NoScene => write!(formatter, "No scene is open"),
            Self::OfNoKind => write!(formatter, "It is of no kind a project takes"),

            Self::FoldersAreNotDoubled => write!(formatter, "A folder is not doubled, only a file"),
            Self::IsOfAPack => write!(formatter, "A pack is read and never written"),

            Self::IsNamedByItsLanguage => {
                write!(formatter, "A table of words is named by its language")
            }

            Self::NotALanguage(word) => {
                write!(
                    formatter,
                    "{word} is no language a table of words is written for"
                )
            }

            Self::IsNotAFileThere(file) => {
                write!(formatter, "{file} is not a file on this machine to show")
            }

            Self::IsOfTheWholeScene => {
                write!(
                    formatter,
                    "A sky is the whole scene's: let it go over the view"
                )
            }

            Self::IsSetInAField(kind) => {
                write!(formatter, "Nothing but a field takes {}", one_of(*kind))
            }
        }
    }
}

impl fmt::Display for Would {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Do(does) => does.fmt(formatter),
            Self::Not(refused) => refused.fmt(formatter),
        }
    }
}

fn last_of(name: &str) -> &str {
    name.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(name)
}

fn ghost_of(load: &Load, document: Option<&Document>) -> Option<Ghost> {
    let entities = document.map(|document| &document.scene().entities);

    match load {
        Load::File(found) => Some(Ghost {
            icon: found.kind.glyph(),
            named: last_of(&found.file).to_owned(),
            more: 0,
        }),

        Load::Folder(folder) => Some(Ghost {
            icon: Icon::Folder,
            named: format!("{}/", last_of(folder)),
            more: 0,
        }),

        Load::Pack { name, .. } => Some(Ghost {
            icon: Icon::Folder,
            named: name.clone(),
            more: 0,
        }),

        Load::Entities(ids) => {
            let first = ids.first()?;
            let written = entities.and_then(|entities| entities.get(first));

            Some(Ghost {
                icon: written.map_or(Icon::Entity, glyph_of),
                named: written
                    .and_then(|written| written.name.clone())
                    .unwrap_or_else(|| last_of(first.as_str()).to_owned()),
                more: ids.len() - 1,
            })
        }

        Load::Outside(files) => Some(files.first().map_or_else(
            || Ghost {
                icon: Icon::List,
                named: FROM_ELSEWHERE.to_owned(),
                more: 0,
            },
            |first| Ghost {
                icon: Kind::of(first).map_or(Icon::List, Kind::glyph),
                named: name_of(first),
                more: files.len() - 1,
            },
        )),
    }
}

impl Load {
    pub fn is_a_material(&self) -> bool {
        match self {
            Self::File(found) => found.kind == Kind::Material,

            Self::Outside(files) => {
                files.iter().find_map(|file| Kind::of(file)) == Some(Kind::Material)
            }

            Self::Folder(_) | Self::Entities(_) | Self::Pack { .. } => false,
        }
    }

    pub fn refused_by_a_scene(&self) -> Option<Refused> {
        let kinds: Vec<Option<Kind>> = match self {
            Self::File(found) => vec![Some(found.kind)],
            Self::Outside(files) => files.iter().map(|file| Kind::of(file)).collect(),
            Self::Folder(_) => return Some(Refused::TakesNoFolder),
            Self::Entities(_) | Self::Pack { .. } => return None,
        };
        let known = kinds.iter().flatten();

        if kinds.is_empty() || known.clone().any(|kind| kind.stands_in_a_scene()) {
            return None;
        }

        Some(
            known
                .copied()
                .next()
                .map_or(Refused::OfNoKind, |kind| match kind {
                    Kind::Sky => Refused::IsOfTheWholeScene,
                    kind => Refused::IsSetInAField(kind),
                }),
        )
    }

    pub fn is_a_sky(&self) -> bool {
        self.refused_by_a_scene() == Some(Refused::IsOfTheWholeScene)
    }

    pub fn refused_by_a_field_of(&self, takes: Kind) -> Option<Refused> {
        let has_one = match self {
            Self::File(found) => found.kind == takes,

            Self::Outside(files) => {
                files.is_empty() || files.iter().any(|file| Kind::of(file) == Some(takes))
            }

            Self::Folder(_) => return Some(Refused::TakesNoFolder),
            Self::Entities(_) | Self::Pack { .. } => return None,
        };

        (!has_one).then_some(Refused::TakesAnotherKind(takes))
    }
}

impl Dragging {
    pub fn begins(&mut self, context: &Context, carried: &Carried, document: Option<&Document>) {
        let inside = DragAndDrop::payload::<Load>(context);

        self.aimed.replace(None);
        self.taken.set(false);

        let (load, at, lets_go, from_outside) = if let Some(load) = inside {
            let (at, lets_go) =
                context.input(|input| (input.pointer.latest_pos(), input.pointer.any_released()));

            ((*load).clone(), at, lets_go, false)
        } else if let Some(dropped) = &carried.dropped {
            (
                Load::Outside(dropped.files.clone()),
                Some(dropped.at),
                true,
                true,
            )
        } else if let Some(over) = carried.over {
            (
                Load::Outside(carried.named.clone()),
                Some(over),
                false,
                true,
            )
        } else {
            self.carrying = None;
            self.at = None;
            self.lets_go = false;

            return;
        };

        let is_the_same = self
            .carrying
            .as_ref()
            .is_some_and(|carrying| carrying.load == load);

        if !is_the_same {
            self.carrying = Some(Carrying {
                ghost: ghost_of(&load, document),
                load,
            });
        }

        self.at = at;
        self.lets_go = lets_go;
        self.from_outside = from_outside;
    }

    pub fn load(&self) -> Option<&Load> {
        self.carrying.as_ref().map(|carrying| &carrying.load)
    }

    pub const fn at(&self) -> Option<Pos2> {
        self.at
    }

    pub const fn lets_go(&self) -> bool {
        self.lets_go
    }

    pub fn over(&self, ui: &Ui, rect: Rect) -> Option<&Load> {
        let at = self.at?;

        if self.taken.get() || self.aimed.borrow().is_some() || !is_under(ui, rect, at) {
            return None;
        }

        self.load()
    }

    pub fn aims(&self, ui: &Ui, mark: Mark, would: Would) -> Option<Load> {
        if self.taken.get() || self.aimed.borrow().is_some() {
            return None;
        }

        let painter = ui.painter();
        let does = matches!(would, Would::Do(_));

        match (mark, does) {
            (Mark::Around(rect), true) => {
                painter.rect_stroke(
                    rect,
                    0.0,
                    look::hairline(ui.ctx(), look::ACCENT),
                    StrokeKind::Inside,
                );
            }

            (Mark::Around(rect), false) => {
                painter.rect_filled(
                    rect,
                    0.0,
                    look::UNDER_ALL.gamma_multiply(SHARE_A_REFUSAL_DIMS),
                );
            }

            (Mark::Between { at, to }, true) => {
                painter.line_segment([at, pos2(to, at.y)], Stroke::new(look::RULE, look::ACCENT));
                painter.circle_stroke(at, look::RULE * 1.5, Stroke::new(look::RULE, look::ACCENT));
            }

            (Mark::Between { .. }, false) => {}
        }

        self.aimed.replace(Some(would));

        if !self.lets_go || !does {
            return None;
        }

        self.taken.set(true);
        DragAndDrop::clear_payload(ui.ctx());

        self.load().cloned()
    }

    pub fn ends(&mut self, context: &Context, carried: &mut Carried) {
        let aimed = self.aimed.borrow().clone();

        if let (Some(carrying), Some(at)) = (&self.carrying, self.at)
            && !self.lets_go
        {
            shows(context, carrying.ghost.as_ref(), aimed.as_ref(), at);
        }

        if self.lets_go {
            if self.from_outside && self.taken.get() {
                carried.dropped = None;
            } else if self.from_outside
                && let Some(Would::Not(refused)) = aimed
            {
                carried.refused = Some(refused);
            }

            self.carrying = None;
            self.at = None;
            self.lets_go = false;
        }
    }
}

pub fn below_the_rows<Shown>(shown: &ScrollAreaOutput<Shown>) -> Option<Rect> {
    let seen = shown.inner_rect;
    let top = seen.top() + shown.content_size.y - shown.state.clamped_offset().y;

    (top < seen.bottom()).then(|| seen.with_min_y(top.max(seen.top())))
}

fn laid(painter: &Painter, text: String, size: f32, colour: Color32) -> Arc<Galley> {
    painter.layout_no_wrap(text, FontId::proportional(size), colour)
}

fn shows(context: &Context, ghost: Option<&Ghost>, aimed: Option<&Would>, at: Pos2) {
    let layer = LayerId::new(Order::Tooltip, Salt::unique("dragging"));
    let painter = context.layer_painter(layer);
    let screen = context.content_rect();

    let named = ghost.map(|ghost| {
        let more = match ghost.more {
            0 => String::new(),
            more => format!(" and {more} more"),
        };

        laid(
            &painter,
            format!("{}{more}", ghost.named),
            look::BODY,
            look::TEXT,
        )
    });
    let hint = aimed.map(|would| {
        let colour = match would {
            Would::Do(_) => look::QUIET,
            Would::Not(_) => look::WARNING,
        };

        laid(&painter, would.to_string(), look::SMALL_TYPE, colour)
    });

    if named.is_none() && hint.is_none() {
        return;
    }

    let icon_room = if named.is_some() {
        look::ICON + look::GAP
    } else {
        0.0
    };
    let first = named
        .as_ref()
        .map_or(0.0, |named| icon_room + named.size().x);
    let second = hint.as_ref().map_or(0.0, |hint| hint.size().x);
    let lines = usize::from(named.is_some()) + usize::from(hint.is_some());

    let size = vec2(
        first.max(second) + 2.0 * look::PAD,
        lines as f32 * look::ROW + look::SMALL,
    );

    let wanted = at + vec2(GHOST_FROM_THE_POINTER, GHOST_FROM_THE_POINTER);
    let room = screen.shrink(look::SMALL);

    let corner = wanted.min(room.max - size).max(room.min);
    let ghost_box = Rect::from_min_size(corner, size);
    let shadow = context.global_style().visuals.popup_shadow;

    painter.add(shadow.as_shape(ghost_box, look::FLOATS));
    painter.rect(
        ghost_box,
        look::FLOATS,
        look::WINDOW,
        look::hairline(context, look::BORDER),
        StrokeKind::Inside,
    );

    let mut line = Rect::from_min_size(
        ghost_box.min + vec2(look::PAD, look::SMALL * 0.5),
        vec2(size.x - 2.0 * look::PAD, look::ROW),
    );

    if let (Some(ghost), Some(named)) = (ghost, named) {
        let icon_at = line.left_center() + vec2(look::ICON * 0.5, 0.0);

        ghost.icon.paint(&painter, icon_at, look::QUIET);
        painter.galley(
            Align2::LEFT_CENTER
                .align_size_within_rect(named.size(), line.with_min_x(line.left() + icon_room))
                .min,
            named,
            look::TEXT,
        );
        line = line.translate(vec2(0.0, look::ROW));
    }

    if let Some(hint) = hint {
        painter.galley(
            Align2::LEFT_CENTER
                .align_size_within_rect(hint.size(), line)
                .min,
            hint,
            look::QUIET,
        );
    }
}
