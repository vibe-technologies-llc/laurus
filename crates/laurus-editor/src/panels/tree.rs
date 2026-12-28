use std::{collections::BTreeSet, iter::successors, mem};

use egui::{
    FontId, Key, Modifiers, Rect, Response, Role, ScrollArea, Sense, Ui, WidgetInfo, pos2, vec2,
};
use laurus_runtime::files_named_in;
use laurus_scene::{Block, BlockSort, EVERY_SLOT, Hidden, Id, KnownAs, Place, Resting, Written};

use crate::{
    aloud::{self, End, Laid, Shown, Thing},
    bench::{Ask, Bench},
    commands::{
        CLEAR_PARENT, COPY, CUT, DELETE, DUPLICATE, FRAME, GOES_BACK, HIDES_IN_THE_EDITOR,
        HOLDS_IN_PLACE, MOVE_DOWN, MOVE_UP, OF_ITS_PREFAB, PASTE, SET_DOWN, SET_DOWN_ON_THE_SLOPE,
        SHOWS_ALL_HIDDEN,
    },
    curves::goes_along_a_curve,
    document::{Among, Document, Placed, called_anew},
    dragging::{Does, Load, Mark, Refused, Where, Would, below_the_rows},
    files::Kind,
    glyph::Icon,
    look::{self, INDENT, Marked, ROW},
};

pub const CHOOSES_ALL_FOUND: &str = "Choose all that is found";
const SHARE_OF_THE_NAME: f32 = 0.55;
const NAMED: &str = "Entities of the scene";
const ROOM: &str = "room below the rows";
const OPENS_AFTER: f64 = 0.6;
const SHARE_OF_A_ROW_BETWEEN: f32 = 0.25;
const POINTS_A_SECOND_IT_SCROLLS: f32 = 24.0 * ROW;
const MOST_A_FRAME_SCROLLS: f32 = 0.05;

struct Row {
    id: Id,
    parent: Option<Id>,
    depth: usize,
    has_children: bool,
    named: String,
    kind: &'static str,
    glyph: Icon,
    is_placed: bool,
    stands: InAPrefab,
    out: Option<Out>,
    found_by: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InAPrefab {
    Not,
    Places { has_added: bool },
    Inside,
    Added,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Differs {
    Not,
    IsAdded,
    IsOtherwise,
}

impl Differs {
    fn of(bench: &Bench, row: &Row) -> Self {
        let Some(document) = &bench.document else {
            return Self::Not;
        };
        let within = |placed: &Id| bench.differed.within(document, placed);

        let is_otherwise = match row.stands {
            InAPrefab::Not => false,
            InAPrefab::Added => return Self::IsAdded,
            InAPrefab::Places { has_added } => has_added || !within(&row.id).is_empty(),

            InAPrefab::Inside => document
                .scene()
                .outermost_placed(&row.id)
                .is_some_and(|placed| within(&placed).contains_key(&row.id)),
        };

        if is_otherwise {
            Self::IsOtherwise
        } else {
            Self::Not
        }
    }

    const fn icon(self) -> Option<Icon> {
        match self {
            Self::Not => None,
            Self::IsAdded => Some(Icon::Add),
            Self::IsOtherwise => Some(Icon::Edit),
        }
    }

    const fn says(self) -> &'static str {
        match self {
            Self::Not => "",
            Self::IsAdded => "added to its prefab",
            Self::IsOtherwise => "differs from its prefab",
        }
    }

    const fn is_said_so(self) -> &'static str {
        match self {
            Self::IsAdded => "is added to its prefab",
            Self::Not | Self::IsOtherwise => self.says(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sort {
    Hidden,
    AtRest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Out {
    sort: Sort,
    by_itself: bool,
}

impl Out {
    fn said_by(written: &Written) -> Option<Sort> {
        if written.part::<Resting>().is_some_and(|part| part.rests) {
            Some(Sort::AtRest)
        } else if written.part::<Hidden>().is_some_and(|part| part.is_hidden) {
            Some(Sort::Hidden)
        } else {
            None
        }
    }

    fn of(document: &Document, id: &Id) -> Option<Self> {
        let entities = &document.scene().entities;
        let own = Self::said_by(entities.get(id)?);

        let above = successors(entities.get(id), |written| {
            entities.get(written.parent.as_ref()?)
        })
        .take(entities.len())
        .skip(1)
        .filter_map(Self::said_by)
        .max();

        own.max(above).map(|sort| Self {
            sort,
            by_itself: own == Some(sort),
        })
    }

    const fn glyph(self) -> Icon {
        match self.sort {
            Sort::Hidden => Icon::Unseen,
            Sort::AtRest => Icon::Pause,
        }
    }

    const fn told(self) -> &'static str {
        match self.sort {
            Sort::Hidden => ", hidden in the game",
            Sort::AtRest => ", at rest",
        }
    }

    const fn words(self) -> &'static str {
        match (self.sort, self.by_itself) {
            (Sort::Hidden, true) => "Hidden in the game by its part",
            (Sort::Hidden, false) => "Hidden in the game with what it hangs from",
            (Sort::AtRest, true) => "At rest by its part",
            (Sort::AtRest, false) => "At rest with what it hangs from",
        }
    }
}

#[derive(Default)]
pub struct Tree {
    open: BTreeSet<Id>,
    sought: String,
    rows: Vec<Row>,
    made_of: Option<Made>,
    lingers: Option<(Id, f64)>,
}

struct Made {
    document: u64,
    revision: u64,
    open: BTreeSet<Id>,
    sought: String,
}

impl Made {
    fn of(document: &Document, open: &BTreeSet<Id>, sought: &str) -> Self {
        Self {
            document: document.serial(),
            revision: document.revision(),
            open: open.clone(),
            sought: sought.to_owned(),
        }
    }

    fn is_of(&self, document: &Document, open: &BTreeSet<Id>, sought: &str) -> bool {
        self.document == document.serial()
            && self.revision == document.revision()
            && self.open == *open
            && self.sought == sought
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lands {
    On,
    Above,
    Below,
}

#[derive(Default)]
struct Rowed {
    opens: bool,
    lingers: bool,
}

fn kind_of(written: &Written) -> Option<&'static str> {
    const FIRST_SAID: [&str; 59] = [
        "style",
        "cutscene",
        "dolly",
        "point",
        "act",
        "cue",
        "line",
        "prompt",
        "lane",
        "view",
        "spot",
        "lamp",
        "walker",
        "person",
        "terrain",
        "tilemap",
        "sprite",
        "shape",
        "water",
        "river",
        "basin",
        "opening",
        "gauge",
        "road",
        "row",
        "profile",
        "moulding",
        "cable",
        "block",
        "strewn",
        "ground",
        "footing",
        "region",
        "video",
        "option",
        "choice",
        "aside",
        "drags",
        "takes",
        "button",
        "words",
        "picture",
        "panel",
        "label",
        "pointer",
        "model",
        "sound",
        "music",
        "layer",
        "murk",
        "patch",
        "particles",
        "decal",
        "solid",
        "body",
        "hinge",
        "rope",
        "script",
        "motion",
    ];

    FIRST_SAID
        .into_iter()
        .find(|part| written.parts.contains_key(*part))
}

pub fn glyph_of(written: &Written) -> Icon {
    let sort = written.part::<Block>().map(|block| block.sorted());

    match sort {
        Some(BlockSort::Doorway) => Icon::Doorway,
        Some(BlockSort::Ramp) => Icon::Ramp,
        Some(BlockSort::Stairs { .. }) => Icon::Stairs,
        _ => kind_of(written).map_or(Icon::Entity, Icon::of_part),
    }
}

fn is_sought(id: &Id, written: &Written, sought: &str) -> bool {
    id.as_str().contains(sought)
        || written
            .name
            .as_ref()
            .is_some_and(|name| name.to_lowercase().contains(sought))
        || written.parts.keys().any(|part| part == sought)
        || written
            .part::<KnownAs>()
            .is_some_and(|known| known.names.iter().any(|name| name.contains(sought)))
}

fn file_that_finds(written: &Written, sought: &str) -> Option<String> {
    files_named_in(&written.parts)
        .map(|named| named.file)
        .find(|file| file.to_lowercase().contains(sought))
}

fn is_found(id: &Id, written: &Written, sought: &str) -> bool {
    is_sought(id, written, sought) || file_that_finds(written, sought).is_some()
}

fn found(document: &Document, sought: &str) -> BTreeSet<Id> {
    let sought = sought.to_lowercase();

    if sought.is_empty() {
        return BTreeSet::new();
    }

    document
        .scene()
        .entities
        .iter()
        .filter(|(id, written)| is_found(id, written, &sought))
        .map(|(id, _)| id.clone())
        .collect()
}

fn rows_of(document: &Document, open: &BTreeSet<Id>, sought: &str) -> Vec<Row> {
    let children = document.children();
    let entities = &document.scene().entities;
    let sought = sought.to_lowercase();
    let mut rows = Vec::new();

    let has_added: BTreeSet<Id> = entities
        .iter()
        .filter(|(id, _)| !id.is_inside())
        .filter_map(|(_, written)| document.scene().outermost_placed(written.parent.as_ref()?))
        .collect();
    let stands = |id: &Id, written: &Written| {
        let hangs_in_one = || {
            let parent = written.parent.as_ref();

            parent.is_some_and(|parent| document.scene().outermost_placed(parent).is_some())
        };

        if id.is_inside() {
            InAPrefab::Inside
        } else if hangs_in_one() {
            InAPrefab::Added
        } else if written.from.is_some() {
            InAPrefab::Places {
                has_added: has_added.contains(id),
            }
        } else {
            InAPrefab::Not
        }
    };

    let row = |id: &Id, depth| {
        let written = entities.get(id)?;
        let own = id.as_str().rsplit('/').next().unwrap_or(id.as_str());

        Some(Row {
            id: id.clone(),
            parent: written.parent.clone(),
            depth,
            has_children: children.contains_key(&Some(id)),
            named: written.name.clone().unwrap_or_else(|| own.to_owned()),
            kind: kind_of(written).unwrap_or("entity"),
            glyph: glyph_of(written),
            is_placed: written.from.is_some(),
            stands: stands(id, written),
            out: Out::of(document, id),
            found_by: Some(sought.as_str())
                .filter(|sought| !sought.is_empty())
                .and_then(|sought| file_that_finds(written, sought)),
        })
    };

    if !sought.is_empty() {
        return entities
            .iter()
            .filter(|(id, written)| is_found(id, written, &sought))
            .filter_map(|(id, _)| row(id, 0))
            .collect();
    }

    let mut reached: Vec<(&Id, usize)> = children
        .get(&None)
        .into_iter()
        .flatten()
        .rev()
        .map(|id| (*id, 0))
        .collect();

    while let Some((id, depth)) = reached.pop() {
        rows.extend(row(id, depth));

        if open.contains(id) {
            reached.extend(
                children
                    .get(&Some(id))
                    .into_iter()
                    .flatten()
                    .rev()
                    .map(|child| (*child, depth + 1)),
            );
        }
    }

    rows
}

impl Tree {
    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) {
        ui.spacing_mut().item_spacing.y = 0.0;

        look::head(ui, |ui| {
            let width = ui.available_width() - 2.0 * (look::CONTROL + look::GAP);
            let field = look::search(ui, &mut self.sought, width);
            let is_entered = field.has_focus()
                && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Enter));

            let can_choose = !self.sought.is_empty() && bench.document.is_some();
            let is_clicked = ui
                .add_enabled_ui(can_choose, |ui| {
                    look::icon_button(ui, Icon::Select, CHOOSES_ALL_FOUND)
                        .on_hover_text(format!("{CHOOSES_ALL_FOUND} (Ctrl+Enter)"))
                        .clicked()
                })
                .inner;

            if is_entered || is_clicked {
                self.chooses_all_found(bench);
            }

            look::icon_menu(ui, Icon::Add, "Add entity", |ui| add_menu(ui, bench));
        });

        self.follows_what_is_called_anew(bench);
        self.opens_down_to_the_foremost(bench);

        let Some(document) = &bench.document else {
            look::nothing(
                ui,
                Icon::Hierarchy,
                "No scene open",
                "What stands in a scene is listed here",
            );
            return;
        };

        let is_current = self
            .made_of
            .as_ref()
            .is_some_and(|made| made.is_of(document, &self.open, &self.sought));

        if !is_current {
            self.rows = rows_of(document, &self.open, &self.sought);
            self.made_of = Some(Made::of(document, &self.open, &self.sought));
        }

        let whole = scene_row(ui, bench.chosen.is_empty());

        if whole.clicked() {
            bench.choose_nothing();
        }

        goes_back_button(ui, bench, whole.rect);

        at_the_root(ui, bench, whole.rect, (Among::ByItsId, Where::AtTheRoot));

        look::rule(ui);

        if self.rows.is_empty() {
            let said = if self.sought.is_empty() {
                "No entities"
            } else {
                "No matches"
            };

            look::quiet(ui, said);
        }

        let mut scroll = ScrollArea::vertical().auto_shrink(false);

        if bench.scrolls_to_the_foremost {
            bench.scrolls_to_the_foremost = false;

            let place = self
                .rows
                .iter()
                .position(|row| Some(&row.id) == bench.foremost.as_ref());

            if let Some(place) = place {
                let pitch = ROW + ui.spacing().item_spacing.y;
                let middle = (ui.available_height() - ROW) * 0.5;

                scroll = scroll.vertical_scroll_offset((place as f32 * pitch - middle).max(0.0));
            }
        }

        let mut opened = None;
        let mut lingers = None;

        let shown = scroll.show_rows(ui, ROW, self.rows.len(), |ui, rows| {
            scrolls_near_an_edge(ui, bench);

            let stop = aloud::stop(ui, ui.clip_rect(), "rows", NAMED);
            let first = ui
                .max_rect()
                .translate(vec2(0.0, -(rows.start as f32) * ROW));
            let laid = Laid {
                first: first.with_max_y(first.top() + ROW),
                columns: 1,
                across: 0.0,
                down: ROW,
            };

            opened = self.steps(ui, &stop, (&laid, rows.start), bench);
            aloud::ring(ui, &stop, ui.clip_rect());

            for place in rows {
                let row = &self.rows[place];
                let rowed = self.row(ui, row, bench, &stop);

                if rowed.opens {
                    opened = Some(row.id.clone());
                }

                if rowed.lingers {
                    lingers = Some(row.id.clone());
                }
            }
        });

        if let Some(rest) = below_the_rows(&shown) {
            let room = ui.interact(rest, ui.scope_id().with(ROOM), Sense::CLICK);

            if room.clicked() {
                bench.choose_nothing();
            }

            at_the_root(ui, bench, rest, (Among::Last, Where::LastAtTheRoot));
        }

        if let Some(id) = opened
            && !self.open.remove(&id)
        {
            self.open.insert(id);
        }

        self.lingers_over(ui, lingers);
    }

    fn chooses_all_found(&self, bench: &mut Bench) {
        let Some(document) = &bench.document else {
            return;
        };
        let found = found(document, &self.sought);

        if !found.is_empty() {
            bench.choose_all(found);
        }
    }

    fn lingers_over(&mut self, ui: &Ui, lingers: Option<Id>) {
        let now = ui.input(|input| input.time);

        self.lingers = match (lingers, self.lingers.take()) {
            (Some(id), Some((was, since))) if id == was => {
                if now - since >= OPENS_AFTER {
                    self.open.insert(id);

                    None
                } else {
                    ui.ctx().request_repaint();

                    Some((id, since))
                }
            }

            (Some(id), _) => {
                ui.ctx().request_repaint();

                Some((id, now))
            }

            (None, _) => None,
        };
    }

    fn follows_what_is_called_anew(&mut self, bench: &mut Bench) {
        for [before, now] in bench.called_anew.drain(..) {
            self.open = mem::take(&mut self.open)
                .into_iter()
                .map(|id| called_anew(&id, [&before, &now]).unwrap_or(id))
                .collect();
        }
    }

    fn opens_down_to_the_foremost(&mut self, bench: &Bench) {
        let (Some(document), Some(foremost), true) = (
            &bench.document,
            &bench.foremost,
            bench.scrolls_to_the_foremost,
        ) else {
            return;
        };
        let entities = &document.scene().entities;

        let mut above = entities
            .get(foremost)
            .and_then(|written| written.parent.as_ref());

        while let Some(id) = above {
            self.open.insert(id.clone());
            above = entities.get(id).and_then(|written| written.parent.as_ref());
        }
    }

    fn steps(
        &self,
        ui: &Ui,
        stop: &Response,
        (laid, seen): (&Laid, usize),
        bench: &mut Bench,
    ) -> Option<Id> {
        let count = self.rows.len();
        let place_of = |id: Option<&Id>| self.rows.iter().position(|row| Some(&row.id) == id);
        let now = place_of(bench.foremost.as_ref());

        let told = aloud::things(
            ui,
            stop,
            now.as_ref(),
            aloud::about(count, now, seen).map(|at| {
                let row = &self.rows[at];

                Thing {
                    of: at,
                    shown: Shown::At(laid.at(at).intersect(ui.clip_rect())),
                    is: Role::Button,
                    name: self.told_of(bench, row),
                    is_chosen: bench.chosen.contains(&row.id),
                }
            }),
        );

        aloud::stands_at(ui, stop, now.map(|now| laid.at(now)));

        let pressed = aloud::pressed(ui, stop);
        let stood = now.map(|now| &self.rows[now]);
        let is_open = stood.is_some_and(|row| self.open.contains(&row.id));
        let has_children = stood.is_some_and(|row| row.has_children);

        let along = if pressed.adds.down != 0 {
            pressed.adds.down
        } else {
            pressed.goes.down + pressed.pages * laid.a_page(ui)
        };
        let goes = match pressed.ends_at {
            Some(End::First) => aloud::after(count, Some(0), 0),
            Some(End::Last) => aloud::after(count, None, -1),
            None if along != 0 => aloud::after(count, now, along),

            None if pressed.goes.right < 0 && !(is_open && has_children) => {
                place_of(stood.and_then(|row| row.parent.as_ref()))
            }

            None if pressed.goes.right > 0 && is_open && has_children => {
                aloud::after(count, now, 1)
            }

            None => None,
        };

        if let Some(to) = told.or(goes) {
            let id = &self.rows[to].id;

            if pressed.adds.down != 0 && bench.chosen.contains(id) {
                bench.foremost = Some(id.clone());
            } else {
                bench.choose(id, pressed.adds.down != 0);
            }

            ui.scroll_to_rect(laid.at(to), None);

            return None;
        }

        if pressed.opens && stood.is_some() {
            bench.asks.push(Ask::Frame);
        }

        if pressed.moves.right != 0 {
            self.hangs(bench, now, pressed.moves.right > 0);
        }

        let turns = has_children && pressed.goes.right != 0 && is_open == (pressed.goes.right < 0);

        stood.filter(|_| turns).map(|row| row.id.clone())
    }

    fn told_of(&self, bench: &Bench, row: &Row) -> String {
        let kind = row.kind;
        let turned = match (row.has_children, self.open.contains(&row.id)) {
            (false, _) => "",
            (true, true) => ", unfolded",
            (true, false) => ", folded",
        };
        let level = if row.depth == 0 {
            String::new()
        } else {
            format!(", level {}", row.depth + 1)
        };

        let Kept { hidden, held } = Kept::of(bench, &row.id);
        let hidden = if hidden { ", hidden" } else { "" };
        let held = if held { ", held" } else { "" };
        let differs = match Differs::of(bench, row) {
            Differs::Not => String::new(),
            differs => format!(", {}", differs.says()),
        };

        let out = row.out.map_or("", Out::told);

        let names = row
            .found_by
            .as_ref()
            .map_or_else(String::new, |file| format!(", names {file}"));

        format!(
            "{}, {kind}{turned}{level}{differs}{out}{hidden}{held}{names}",
            row.named
        )
    }

    fn hangs(&self, bench: &mut Bench, now: Option<usize>, under_what_is_above: bool) {
        let Some((now, document)) = now.zip(bench.document.as_mut()) else {
            return;
        };
        let row = &self.rows[now];

        let to = if under_what_is_above {
            self.rows[..now]
                .iter()
                .rev()
                .take_while(|other| other.depth >= row.depth)
                .find(|other| other.depth == row.depth)
                .map(|above| (Some(above.id.clone()), Among::Last))
        } else {
            row.parent.as_ref().map(|parent| {
                let above = document
                    .scene()
                    .entities
                    .get(parent)
                    .and_then(|written| written.parent.clone());

                (above, Among::After(parent.clone()))
            })
        };

        if let Some((under, among)) = to
            && document
                .would_hang_from_itself(&bench.chosen, under.as_ref())
                .is_none()
        {
            document.hang_placed(&bench.chosen, under.as_ref(), &among, Placed::WhereItStands);
            bench.scrolls_to_the_foremost = true;
        }
    }

    fn row(&self, ui: &mut Ui, row: &Row, bench: &mut Bench, stop: &Response) -> Rowed {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::CLICK | Sense::DRAG);
        let is_chosen = bench.chosen.contains(&row.id);
        let marked = match (is_chosen, bench.foremost.as_ref() == Some(&row.id)) {
            (true, true) => Marked::Foremost,
            (true, false) => Marked::Chosen,
            (false, _) => Marked::Not,
        };
        let painter = ui.painter_at(rect);

        look::band(ui, &response, marked);

        let deepest = ((rect.width() - 4.0 * INDENT).max(0.0) / INDENT).floor();
        let depth = (row.depth as f32).min(deepest);
        let first_turn = rect.left() + look::SMALL + INDENT * 0.5;

        let turn_at = pos2(first_turn + depth * INDENT, rect.center().y);
        let icon_at = turn_at + vec2(INDENT, 0.0);
        let mut opens = false;

        for level in 0..depth as usize {
            painter.vline(
                first_turn + level as f32 * INDENT,
                rect.y_range(),
                look::hairline(ui.ctx(), look::LINE),
            );
        }

        if row.has_children {
            let turn = ui.interact(
                Rect::from_center_size(turn_at, vec2(INDENT, ROW)),
                response.id.with("turn"),
                Sense::CLICK,
            );
            let icon = if self.open.contains(&row.id) {
                Icon::Open
            } else {
                Icon::Closed
            };

            icon.paint(
                &painter,
                turn_at,
                if turn.hovered() {
                    look::BRIGHT
                } else {
                    look::QUIET
                },
            );
            opens = turn.clicked();
        }

        let kept = Kept::of(bench, &row.id);
        let (colour, drawn) = if kept.hidden || kept.held || row.out.is_some() {
            (look::DIM, look::DIM)
        } else if is_chosen {
            (look::BRIGHT, look::TEXT)
        } else {
            (look::TEXT, look::QUIET)
        };

        row.glyph.paint(&painter, icon_at, drawn);

        let mut text = rect;

        text.min.x = icon_at.x + look::ICON * 0.5 + look::GAP;
        text.max.x -= look::PAD;

        let actions = kept.offered(ui, bench, row, (&response, rect, text.max.x));

        text.max.x -= actions;

        if row.is_placed {
            let mark_at = pos2(text.max.x - look::ICON * 0.5, rect.center().y);

            Icon::Scene.paint(&painter, mark_at, look::DIM);
            text.max.x -= look::ICON + look::GAP;
        }

        let differs = Differs::of(bench, row);

        if let Some(icon) = differs.icon() {
            let mark_at = pos2(text.max.x - look::ICON * 0.5, rect.center().y);

            icon.paint(&painter, mark_at, look::QUIET);
            text.max.x -= look::ICON + look::GAP;
        }

        if let Some(out) = row.out {
            let mark = Rect::from_center_size(
                pos2(text.max.x - look::ICON * 0.5, rect.center().y),
                vec2(look::ICON, ROW),
            );

            out.glyph().paint(&painter, mark.center(), look::DIM);
            ui.interact(mark, response.id.with("out"), Sense::HOVER)
                .on_hover_text(out.words());
            text.max.x -= look::ICON + look::GAP;
        }

        let name_within = row.found_by.as_ref().map_or(text, |_| {
            text.with_max_x(text.left() + text.width() * SHARE_OF_THE_NAME)
        });
        let is_cut_short = look::name(ui, name_within, &row.named, colour);

        if let Some(file) = &row.found_by {
            look::said_in(
                ui,
                text.with_min_x(name_within.right() + look::GAP),
                file,
                look::DIM,
                FontId::proportional(look::SMALL_TYPE),
            );
        }

        let called = if row.id.as_str() != row.named {
            Some(row.id.as_str())
        } else {
            is_cut_short.then_some(row.named.as_str())
        };
        let response = match (called, differs) {
            (None, Differs::Not) => response,
            (Some(called), Differs::Not) => response.on_hover_text(called),
            (None, differs) => response.on_hover_text(format!("It {}", differs.is_said_so())),

            (Some(called), differs) => {
                response.on_hover_text(format!("{called}\nIt {}", differs.is_said_so()))
            }
        };

        if opens {
            return Rowed {
                opens,
                lingers: false,
            };
        }

        let holds_control = ui.input(|input| input.modifiers.command);
        let holds_shift = ui.input(|input| input.modifiers.shift);

        if response.clicked() || response.drag_started() {
            aloud::is_pressed_into(stop);
        }

        if response.clicked() {
            if holds_shift {
                self.choose_up_to(row, bench);
            } else {
                bench.choose(&row.id, holds_control);
            }
        }

        if response.double_clicked() {
            bench.choose(&row.id, false);
            bench.asks.push(Ask::Frame);
        }

        let carried = if is_chosen {
            bench.chosen.clone()
        } else {
            BTreeSet::from([row.id.clone()])
        };

        response.dnd_set_drag_payload(Load::Entities(carried));

        let is_open = self.open.contains(&row.id);
        let lingers = onto_a_row(ui, bench, row, rect, icon_at.x - look::ICON * 0.5, is_open);

        if response.secondary_clicked() && !is_chosen {
            bench.choose(&row.id, false);
        }

        response.context_menu(|ui| chosen_menu(ui, bench));

        Rowed {
            opens: false,
            lingers: lingers && row.has_children && !is_open,
        }
    }

    fn choose_up_to(&self, row: &Row, bench: &mut Bench) {
        let from = self
            .rows
            .iter()
            .position(|other| Some(&other.id) == bench.foremost.as_ref());
        let to = self.rows.iter().position(|other| other.id == row.id);

        let (Some(from), Some(to)) = (from, to) else {
            return bench.choose(&row.id, false);
        };
        let foremost = bench.foremost.clone();

        bench.choose_all(
            self.rows[from.min(to)..=from.max(to)]
                .iter()
                .map(|row| row.id.clone())
                .collect(),
        );
        bench.foremost = foremost;
    }
}

#[derive(Clone, Copy)]
struct Kept {
    hidden: bool,
    held: bool,
}

impl Kept {
    fn of(bench: &Bench, id: &Id) -> Self {
        let Some(document) = &bench.document else {
            return Self {
                hidden: false,
                held: false,
            };
        };

        Self {
            hidden: bench.kept_back.hides(document, id),
            held: bench.kept_back.holds(document, id),
        }
    }

    fn offered(
        self,
        ui: &mut Ui,
        bench: &mut Bench,
        row: &Row,
        (response, rect, right): (&Response, Rect, f32),
    ) -> f32 {
        let is_pointed_at = ui.rect_contains_pointer(rect) || response.has_focus();
        let side = rect.height();
        let slot = |from_the_end: f32| {
            Rect::from_min_size(
                pos2(right - side * from_the_end, rect.top()),
                vec2(side, side),
            )
        };
        let named = &row.named;
        let holds = bench.kept_back.held.contains(&row.id);
        let hides = bench.kept_back.hidden.contains(&row.id);
        let (eye, shows) = match (hides, self.hidden) {
            (true, _) => (Icon::Unseen, format!("Show {named}, hidden in the editor")),
            (false, true) => (
                Icon::Unseen,
                format!("Hide {named}, hidden with what it hangs from"),
            ),
            (false, false) => (Icon::Marks, format!("Hide {named} in the editor")),
        };
        let lets = match (holds, self.held) {
            (true, _) => format!("Let {named} go, held in place"),
            (false, true) => format!("Hold {named}, held with what it hangs from"),
            (false, false) => format!("Hold {named} in place"),
        };

        ui.push_id(&row.id, |ui| {
            let itself = BTreeSet::from([row.id.clone()]);
            let eye = look::icon_within_a_stop(
                ui,
                slot(2.0),
                (eye, &shows),
                is_pointed_at || self.hidden,
            );

            if eye.on_hover_text(&shows).clicked() {
                bench.kept_back.turns_hidden(&itself);
            }

            let lock = look::icon_within_a_stop(
                ui,
                slot(1.0),
                (Icon::Locked, &lets),
                is_pointed_at || self.held,
            );

            if lock.on_hover_text(&lets).clicked() {
                bench.kept_back.turns_held(&itself);
            }
        });

        side * 2.0
    }
}

fn scene_row(ui: &mut Ui, is_chosen: bool) -> Response {
    const SAID: &str = "Scene settings";

    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let (marked, colour, drawn) = if is_chosen {
        (Marked::Foremost, look::BRIGHT, look::TEXT)
    } else {
        (Marked::Not, look::TEXT, look::QUIET)
    };
    let icon_at = pos2(rect.left() + look::SMALL + INDENT * 1.5, rect.center().y);

    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), is_chosen, SAID));
    look::band(ui, &response, marked);
    Icon::Scene.paint(ui.painter(), icon_at, drawn);
    look::name(
        ui,
        rect.with_min_x(icon_at.x + look::ICON * 0.5 + look::GAP),
        SAID,
        colour,
    );

    response
}

fn goes_back_button(ui: &mut Ui, bench: &mut Bench, row: Rect) {
    let Some(stood) = bench.came_from.last() else {
        return;
    };
    let scene = stood
        .scene
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let said = format!("Back to {scene}");
    let at = Rect::from_center_size(
        pos2(row.right() - look::PAD - ROW * 0.5, row.center().y),
        vec2(ROW, ROW),
    );

    let goes = look::icon_seen_when(ui, at, (GOES_BACK.icon, &said), true)
        .on_hover_text(format!("{said} ({})", GOES_BACK.keys));

    if goes.clicked() {
        (GOES_BACK.does)(bench, ui.ctx());
    }
}

pub fn named(document: &Document, id: &Id) -> String {
    document
        .scene()
        .entities
        .get(id)
        .and_then(|written| written.name.clone())
        .unwrap_or_else(|| {
            id.as_str()
                .rsplit('/')
                .next()
                .unwrap_or(id.as_str())
                .to_owned()
        })
}

fn would_land(
    bench: &Bench,
    load: &Load,
    (under, among): (Option<&Id>, &Among),
    spot: Where,
    placed: Placed,
) -> Option<Would> {
    match load {
        Load::Pack { .. } => None,
        load if load.is_a_material() => Some(Would::Not(Refused::NothingWears)),

        Load::File(_) | Load::Outside(_) | Load::Folder(_) => Some(
            load.refused_by_a_scene()
                .map_or(Would::Do(Does::Places(spot)), Would::Not),
        ),

        Load::Entities(ids) => {
            let document = bench.document.as_ref()?;

            Some(match document.would_hang_from_itself(ids, under) {
                Some(itself) => Would::Not(Refused::IntoItself(named(document, &itself))),

                None if document.stand_already(ids, under, among) => {
                    Would::Not(Refused::AlreadyThere)
                }

                None => Would::Do(Does::Moves(spot, placed)),
            })
        }
    }
}

fn lands(bench: &mut Bench, load: Load, (under, among): (Option<Id>, Among), placed: Placed) {
    if bench.refuses_at_an_earlier_moment() {
        return;
    }

    match load {
        Load::File(found) => bench.place_under(&found, under, among),
        Load::Outside(files) => bench.brings_into_the_tree(files, under, among),

        Load::Entities(ids) => {
            if let Some(document) = &mut bench.document {
                document.hang_placed(&ids, under.as_ref(), &among, placed);
                bench.scrolls_to_the_foremost = true;
            }
        }

        Load::Folder(_) | Load::Pack { .. } => {}
    }
}

fn placed_by(ui: &Ui) -> Placed {
    if ui.input(|input| input.modifiers.shift) {
        Placed::AsWritten
    } else {
        Placed::WhereItStands
    }
}

fn at_the_root(ui: &Ui, bench: &mut Bench, rect: Rect, (among, spot): (Among, Where)) {
    let placed = placed_by(ui);
    let Some(load) = bench.dragging.over(ui, rect) else {
        return;
    };

    let Some(would) = would_land(bench, load, (None, &among), spot, placed) else {
        return;
    };

    if let Some(load) = bench.dragging.aims(ui, Mark::Around(rect), would) {
        lands(bench, load, (None, among), placed);
    }
}

fn dresses_a_row(ui: &Ui, bench: &mut Bench, row: &Row, rect: Rect) {
    let named = bench
        .document
        .as_ref()
        .map(|document| named(document, &row.id));
    let would = named
        .filter(|_| bench.wears_a_material(&row.id))
        .map_or(Would::Not(Refused::NothingWears), |named| {
            Would::Do(Does::IsWornByAllOf(named))
        });
    let by = BTreeSet::from([row.id.clone()]);

    match bench.dragging.aims(ui, Mark::Around(rect), would) {
        Some(Load::File(found)) => bench.has_worn(&by, EVERY_SLOT, &found.file),

        Some(Load::Outside(files)) => {
            bench.brings_to_be_worn(files, by);
        }

        _ => {}
    }
}

fn onto_a_row(
    ui: &Ui,
    bench: &mut Bench,
    row: &Row,
    rect: Rect,
    starts: f32,
    is_open: bool,
) -> bool {
    if bench
        .dragging
        .over(ui, rect)
        .is_some_and(Load::is_a_material)
    {
        dresses_a_row(ui, bench, row, rect);

        return true;
    }

    let placed = placed_by(ui);
    let (Some(load), Some(at)) = (bench.dragging.over(ui, rect), bench.dragging.at()) else {
        return false;
    };
    let edge = rect.height() * SHARE_OF_A_ROW_BETWEEN;
    let opens_below = is_open && row.has_children;

    let lands_where = if at.y < rect.top() + edge {
        Lands::Above
    } else if at.y > rect.bottom() - edge && !opens_below {
        Lands::Below
    } else {
        Lands::On
    };
    let Some(document) = &bench.document else {
        return false;
    };

    let (under, among, spot, mark) = match lands_where {
        Lands::On => (
            Some(row.id.clone()),
            Among::ByItsId,
            Where::Under(named(document, &row.id)),
            Mark::Around(rect),
        ),

        Lands::Above | Lands::Below => {
            let beside = row.id.clone();
            let named = named(document, &row.id);

            let (y, among, spot) = if lands_where == Lands::Above {
                (rect.top(), Among::Before(beside), Where::Above(named))
            } else {
                (rect.bottom(), Among::After(beside), Where::Below(named))
            };

            (
                row.parent.clone(),
                among,
                spot,
                Mark::Between {
                    at: pos2(starts, y),
                    to: rect.right(),
                },
            )
        }
    };

    let Some(would) = would_land(bench, load, (under.as_ref(), &among), spot, placed) else {
        return false;
    };

    if let Some(load) = bench.dragging.aims(ui, mark, would) {
        lands(bench, load, (under, among), placed);
    }

    lands_where == Lands::On
}

fn scrolls_near_an_edge(ui: &Ui, bench: &Bench) {
    let (Some(_), Some(at)) = (bench.dragging.load(), bench.dragging.at()) else {
        return;
    };
    let seen = ui.clip_rect();

    if !seen.x_range().contains(at.x) || !seen.y_range().contains(at.y) {
        return;
    }

    let passed = ui.input(|input| input.stable_dt).min(MOST_A_FRAME_SCROLLS);
    let by = POINTS_A_SECOND_IT_SCROLLS * passed;

    if at.y < seen.top() + ROW {
        ui.scroll_with_delta(vec2(0.0, by));
        ui.ctx().request_repaint();
    } else if at.y > seen.bottom() - ROW {
        ui.scroll_with_delta(vec2(0.0, -by));
        ui.ctx().request_repaint();
    }
}

pub const WEARS: &str = "Wear a material";
pub const AS_IT_WAS_MADE: &str = "As it was made";

pub const POINT_OF_A_CURVE: &str = "Another point of the curve";

pub struct Addable {
    pub said: &'static str,
    pub icon: Icon,
    like: &'static str,
    parts: &'static [&'static str],
}

const fn addable(
    said: &'static str,
    like: &'static str,
    parts: &'static [&'static str],
    icon: Icon,
) -> Addable {
    Addable {
        said,
        icon,
        like,
        parts,
    }
}

pub const ADDABLE: [Addable; 23] = [
    addable("Empty", "entity", &[], Icon::Entity),
    addable("Lamp", "lamp", &["lamp"], Icon::Lamp),
    addable("Spotlight", "spotlight", &["lamp", "spot"], Icon::Spot),
    addable("View", "view", &["view"], Icon::Camera),
    addable("Solid box", "solid", &["solid"], Icon::Solid),
    addable("Box to try a level", "box", &["block"], Icon::Block),
    addable("Mist", "murk", &["murk"], Icon::Fog),
    addable("Patch of weather", "patch", &["patch"], Icon::Cloud),
    addable("Kind of ground", "footing", &["footing"], Icon::Terrain),
    addable("Basin of water", "basin", &["basin"], Icon::Water),
    addable("Opening for water", "opening", &["opening"], Icon::Water),
    addable(
        "Smoke, fire or dust",
        "particles",
        &["particles"],
        Icon::Fire,
    ),
    addable("Decal", "decal", &["decal"], Icon::Paint),
    addable("Row along a curve", "row", &["row"], Icon::Tiles),
    addable(
        "Moulding along a curve",
        "moulding",
        &["moulding"],
        Icon::Tiles,
    ),
    addable(
        "Outline along a curve",
        "outline",
        &["profile"],
        Icon::Dolly,
    ),
    addable("Rope or cable", "cable", &["cable"], Icon::Joint),
    addable("Sound", "sound", &["sound"], Icon::Sound),
    addable("Music", "music", &["music"], Icon::Sound),
    addable("Gives way", "gives-way", &["gives_way"], Icon::Sound),
    addable("Cutscene", "cutscene", &["cutscene"], Icon::Timeline),
    addable("Script", "script", &["script"], Icon::Script),
    addable("Person", "person", &["walker", "person"], Icon::Person),
];

impl Addable {
    pub fn is_added(&self, bench: &mut Bench) {
        let mut written = Written::default().with(&Place {
            at: bench.ahead.to_array(),
            ..Place::default()
        });

        for part in self.parts {
            written.parts.entry((*part).to_owned()).or_default();
        }

        if self.parts.iter().any(|part| goes_along_a_curve(part)) {
            bench.adds_a_curve(self.like, written);
        } else {
            bench.add(self.like, written);
        }
    }
}

pub fn add_menu(ui: &mut Ui, bench: &mut Bench) {
    for kind in &ADDABLE {
        if ui.button((kind.icon.atom(), kind.said)).clicked() {
            kind.is_added(bench);
        }
    }

    if bench.has_a_curve_chosen() && ui.button((Icon::Dolly.atom(), POINT_OF_A_CURVE)).clicked() {
        bench.adds_a_point_to_the_curve();
    }

    ui.separator();

    if bench.edits_a_flat_scene() {
        look::icon_submenu(ui, Icon::Rectangle, "Flat", |ui| flat_menu(ui, bench));
    }

    look::icon_submenu(ui, Icon::Panel, "Interface", |ui| interface_menu(ui, bench));
}

pub const OF_A_FLAT_SCENE: [(&str, &str); 5] = [
    ("Rectangle", "shape = {}"),
    ("Disc", "shape = { form = \"disc\" }"),
    (
        "Polygon",
        "shape = { form = \"polygon\", points = \"-0.5 -0.5, 0.5 -0.5, 0 0.5\" }",
    ),
    (
        "Line",
        "shape = { form = \"line\", points = \"-1 0, 1 0\" }",
    ),
    ("Tilemap", "tilemap = {}"),
];

fn flat_menu(ui: &mut Ui, bench: &mut Bench) {
    for (said, parts) in OF_A_FLAT_SCENE {
        let icon = if said == "Tilemap" {
            Icon::Tiles
        } else {
            Icon::Rectangle
        };

        if ui.button((icon.atom(), said)).clicked()
            && let Ok(parts) = toml::from_str(parts)
        {
            bench.add_to_the_plane(&said.to_lowercase(), parts);
        }
    }
}

pub const OF_AN_INTERFACE: [(&str, &str); 3] = [
    (
        "Panel",
        "panel = { opacity = 0.8, within = 32.0, gap = 12.0, round = 12.0 }",
    ),
    ("Words", "words = { says = \"Words\", size = 28.0 }"),
    (
        "Button",
        "panel = { within = 12.0, round = 8.0 }\nbutton = {}\n\
         words = { says = \"Button\", size = 28.0, stands = \"middle\" }",
    ),
];

fn interface_menu(ui: &mut Ui, bench: &mut Bench) {
    for (said, parts) in OF_AN_INTERFACE {
        let icon = Icon::of_part(&said.to_lowercase());

        if ui.button((icon.atom(), said)).clicked()
            && let Ok(parts) = toml::from_str(parts)
        {
            bench.add_to_the_interface(&said.to_lowercase(), &parts);
        }
    }
}

pub fn chosen_menu(ui: &mut Ui, bench: &mut Bench) {
    for command in [CUT, COPY, PASTE, DUPLICATE] {
        command.offered(ui, bench);
    }

    ui.separator();

    for command in [
        FRAME,
        HIDES_IN_THE_EDITOR,
        HOLDS_IN_PLACE,
        SHOWS_ALL_HIDDEN,
        SET_DOWN,
        SET_DOWN_ON_THE_SLOPE,
        MOVE_UP,
        MOVE_DOWN,
        CLEAR_PARENT,
    ] {
        command.offered(ui, bench);
    }

    wears_menu(ui, bench);

    if bench.placed_about_the_chosen().is_some() {
        ui.separator();

        for command in OF_ITS_PREFAB {
            command.offered(ui, bench);
        }
    }

    ui.separator();
    DELETE.offered(ui, bench);
}

fn wears_menu(ui: &mut Ui, bench: &mut Bench) {
    if !bench.chosen.iter().any(|id| bench.wears_a_material(id)) {
        return;
    }

    let mut wears = None;

    look::icon_submenu(ui, Icon::Ball, WEARS, |ui| {
        look::long_menu(ui, |ui| {
            if ui.button(AS_IT_WAS_MADE).clicked() {
                wears = Some(String::new());
            }

            for found in bench.files.of(Kind::Material) {
                if ui.button(&found.file).clicked() {
                    wears = Some(found.file.clone());
                }
            }
        });
    });

    if let Some(file) = wears {
        let by = bench.chosen.clone();

        bench.has_worn(&by, EVERY_SLOT, &file);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use egui::{Event, Key, Modifiers};
    use laurus_scene::{Id, KnownAs, Written};

    use super::{Out, Sort, Tree, found, is_sought, rows_of};
    use crate::{
        graphing::tests::Scratch,
        popup::tests::{Screen, a_bench},
    };

    const A_CELLAR: &str = r#"laurus = "scene"
version = 1

[entities.cellar]
place = {}
hidden = {}

[entities.crate]
parent = "cellar"
place = {}

[entities.guard]
parent = "cellar"
place = {}
resting = {}

[entities.sword]
parent = "guard"
place = {}
hidden = {}

[entities.tree]
place = {}
hidden.is_hidden = false
resting.rests = false
"#;

    #[test]
    fn a_row_says_what_is_hidden_or_at_rest_and_whether_by_its_own_part() {
        let scratch = Scratch::new("tree-out");
        let document = scratch.opened(A_CELLAR);
        let all = document.scene().entities.keys().cloned().collect();

        let said: Vec<(String, Option<Out>)> = rows_of(&document, &all, "")
            .into_iter()
            .map(|row| (row.id.to_string(), row.out))
            .collect();
        let out = |sort, by_itself| Some(Out { sort, by_itself });

        assert_eq!(
            said,
            [
                ("cellar", out(Sort::Hidden, true)),
                ("crate", out(Sort::Hidden, false)),
                ("guard", out(Sort::AtRest, true)),
                ("sword", out(Sort::AtRest, false)),
                ("tree", None),
            ]
            .map(|(id, out)| (id.to_owned(), out))
        );
        assert_eq!(rows_of(&document, &BTreeSet::new(), "sword").len(), 1);
    }

    const A_SHED: &str = r#"laurus = "scene"
version = 1

[entities.shed]
model.file = "models/Barn.glb"

[entities.radio]
sound.file = "sounds/barn.ogg\nsounds/hum.ogg"

[entities.barn]
place = {}

[entities.tree]
model.file = "models/oak.glb"
"#;

    #[test]
    fn an_entity_is_found_by_part_of_a_file_it_names_and_its_row_says_which() {
        let scratch = Scratch::new("tree-files");
        let document = scratch.opened(A_SHED);

        let said: Vec<(String, Option<String>)> = rows_of(&document, &BTreeSet::new(), "BARN")
            .into_iter()
            .map(|row| (row.id.to_string(), row.found_by))
            .collect();

        assert_eq!(
            said,
            [
                ("barn", None),
                ("radio", Some("sounds/barn.ogg")),
                ("shed", Some("models/Barn.glb")),
            ]
            .map(|(id, file)| (id.to_owned(), file.map(str::to_owned)))
        );
        assert_eq!(
            found(&document, "hum")
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            ["radio"]
        );
        assert!(found(&document, "").is_empty());
    }

    #[test]
    fn all_that_is_found_is_chosen_at_once_by_keys_alone() {
        let scratch = Scratch::new("tree-chooses");
        let mut bench = a_bench("tree-chooses");
        let mut tree = Tree::default();
        let mut screen = Screen::new();

        bench.document = Some(scratch.opened(A_SHED));
        screen.settles(|ui| tree.show(ui, &mut bench));
        screen.presses(Modifiers::NONE, Key::Tab, |ui| tree.show(ui, &mut bench));
        screen.frame(vec![Event::Text("models/".to_owned())], |ui| {
            tree.show(ui, &mut bench);
        });

        assert!(
            screen
                .labels()
                .iter()
                .any(|said| said.contains(", names models/oak.glb")),
            "{:?}",
            screen.labels()
        );

        screen.presses(Modifiers::COMMAND, Key::Enter, |ui| {
            tree.show(ui, &mut bench);
        });

        assert_eq!(
            bench
                .chosen
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            ["shed", "tree"]
        );
    }

    #[test]
    fn an_entity_is_found_by_part_of_a_name_it_is_known_as() {
        let id = Id::new("one").expect("an id");
        let written = Written::default().with(&KnownAs {
            names: vec!["night-guard".to_owned()],
        });

        assert!(is_sought(&id, &written, "guard"));
        assert!(is_sought(&id, &written, "known_as"));
        assert!(!is_sought(&id, &written, "thief"));
    }
}
