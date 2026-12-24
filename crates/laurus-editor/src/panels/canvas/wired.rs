use std::{borrow::Cow, collections::BTreeSet, fmt};

use egui::{
    Align2, Color32, CursorIcon, FontId, Id as Salt, Key, Pos2, Rect, Response, Role, Sense, Shape,
    Stroke, StrokeKind, TextureId, Ui, Vec2, epaint::CubicBezierShape, pos2, vec2,
};
use laurus_scene::{
    Id,
    nodes::{A_SOCKET, Carries, HEAD},
};

use super::{
    Canvas, NEAR_A_LINE, NUDGED_BY, PORT, Pan, Place, any_is_pressed, begins_before, distance_to,
    goes_by_keys, within, words_within,
};
use crate::{
    aloud::{self, Shown, Thing},
    glyph::Icon,
    look,
};

pub const WIDE: f32 = 192.0;
pub const PICTURED: f32 = 48.0;
const FOOT: f32 = 6.0;
const FITTED: [f32; 2] = [0.46, 1.0];
const STEPS_OF_A_WIRE: usize = 24;
const LEAST_BEND: f32 = 32.0;
const A_SQUARE_OF_THE_GRID: f32 = 32.0;
const LEAST_ZOOM_WITH_A_GRID: f32 = 0.4;
const LEAST_ZOOM_WITH_PICTURES: f32 = 0.3;
const LEAST_ZOOM_WITH_WORDS: f32 = 0.45;
const LEAST_TYPE_OF_A_HEAD: f32 = 9.5;
const LEAST_TYPE_OF_A_ROW: f32 = 8.0;
const MAP: Vec2 = vec2(132.0, 84.0);
const ROOM_FOR_A_MAP: Vec2 = vec2(360.0, 260.0);
const STRIPE: f32 = 3.0;
pub const ADDS_HERE: &str = "Add a node here…";
pub const PASTES_HERE: &str = "Paste";
pub const CUTS_THE_WIRE: &str = "Cut the wire";
pub const OPENS_A_GROUP: &str = "Open the group";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passes {
    Value(Carries),
    Onward,
}

pub struct Port {
    pub name: String,
    pub said: String,
    pub passes: Passes,
    pub says: String,
    pub is_wired: bool,
}

pub struct Line {
    pub says: String,
    pub is_aside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pictured {
    pub texture: TextureId,
    pub within: Rect,
}

pub struct Boxed<'a> {
    pub id: &'a Id,
    pub title: Cow<'a, str>,
    pub lies: [f32; 2],
    pub wide: f32,
    pub lines: Vec<Line>,
    pub begins: bool,
    pub is_stood_on: bool,
    pub colour: Color32,
    pub icon: Icon,
    pub picture: Option<Pictured>,
    pub takes: Vec<Port>,
    pub gives: Vec<Port>,
    pub wrong: Option<String>,
    pub opens: Option<&'static str>,
    pub is_unread: Option<&'static str>,
}

pub struct Wire<'a> {
    pub from: (&'a Id, String),
    pub to: (&'a Id, &'a str),
    pub passes: Passes,
    pub is_wrong: bool,
}

pub struct Seen<'a> {
    pub named: &'a str,
    pub boxes: Vec<Boxed<'a>>,
    pub wires: Vec<Wire<'a>>,
    pub chosen: &'a BTreeSet<Id>,
    pub foremost: Option<&'a Id>,
    pub deeds: &'a [Deed],
    pub fits: &'a dyn Fn(&End, &Id, &str) -> bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub node: Id,
    pub port: String,
    pub is_given: bool,
    pub passes: Passes,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    Pans(Pan),
    Node {
        id: Id,
        at: [f32; 2],
        from: Pos2,
    },
    Wire {
        end: End,
        was_at: Option<(Id, String)>,
    },
    Frames {
        from: Pos2,
    },
    TheMap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Copies,
    Duplicates,
    Groups,
    Ungroups,
    Begins,
    Removes,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Choose {
        id: Id,
        adds: bool,
    },
    ChooseAll {
        ids: BTreeSet<Id>,
        adds: bool,
    },
    ChooseNothing,
    Open(Id),
    GoesOut,
    Moves {
        id: Id,
        to: [f32; 2],
    },
    Joins {
        from: (Id, String),
        to: (Id, String),
    },
    JoinsWhereItFits {
        from: (Id, String),
        to: Id,
    },
    Cuts {
        at: (Id, String),
    },
    Adds {
        at: [f32; 2],
        end: Option<End>,
    },
    Pastes([f32; 2]),
    Does(Deed),
    GivesUp,
}

struct Drawn<'a> {
    of: &'a Boxed<'a>,
    rect: Rect,
}

struct Plug<'a> {
    of: &'a Boxed<'a>,
    port: &'a Port,
    is_given: bool,
    at: Pos2,
}

impl Pictured {
    pub fn whole(texture: TextureId) -> Self {
        Self {
            texture,
            within: Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        }
    }

    pub fn squared(texture: TextureId, size: Vec2) -> Self {
        let side = size.min_elem().max(1.0);
        let share = vec2(side / size.x.max(1.0), side / size.y.max(1.0));

        Self {
            texture,
            within: Rect::from_min_size(pos2((1.0 - share.x) * 0.5, 0.0), share),
        }
    }
}

impl End {
    pub fn onward_from(node: &Id, port: String) -> Self {
        Self {
            node: node.clone(),
            port,
            is_given: true,
            passes: Passes::Onward,
        }
    }
}

impl Deed {
    pub const OF_VALUES: [Self; 5] = [
        Self::Copies,
        Self::Duplicates,
        Self::Groups,
        Self::Ungroups,
        Self::Removes,
    ];
    pub const OF_STORIES: [Self; 4] = [Self::Begins, Self::Copies, Self::Duplicates, Self::Removes];

    pub const fn said(self) -> &'static str {
        match self {
            Self::Copies => "Copy",
            Self::Duplicates => "Duplicate",
            Self::Groups => "Group",
            Self::Ungroups => "Take the group apart",
            Self::Begins => "Begin here",
            Self::Removes => "Delete",
        }
    }

    pub const fn keys(self) -> &'static str {
        match self {
            Self::Copies => "Ctrl+C",
            Self::Duplicates => "Ctrl+D",
            Self::Groups => "Ctrl+G",
            Self::Ungroups => "Ctrl+Shift+G",
            Self::Begins => "B",
            Self::Removes => "Delete",
        }
    }
}

impl Passes {
    const fn is_owned_by_its_giver(self) -> bool {
        matches!(self, Self::Onward)
    }

    const fn colour(self) -> Color32 {
        match self {
            Self::Value(carries) => colour_of(carries),
            Self::Onward => look::TEXT,
        }
    }
}

impl fmt::Display for Passes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(carries) => carries.fmt(formatter),
            Self::Onward => formatter.write_str("what comes next"),
        }
    }
}

pub const fn colour_of(carries: Carries) -> Color32 {
    match carries {
        Carries::Number => look::QUIET,
        Carries::Two | Carries::Births => look::PART,
        Carries::Three | Carries::Motion => look::VERB,
        Carries::Colour => look::NUMBER,
        Carries::Switch => look::HANDLE,
        Carries::Picture => look::QUOTED,
        Carries::Spot | Carries::Sides | Carries::Strikes => look::HOOK,
        Carries::Surface | Carries::Look | Carries::Particles => look::ACCENT,
    }
}

impl Boxed<'_> {
    fn size(&self) -> Vec2 {
        let rows = self.lines.len() + self.takes.len().max(self.gives.len());

        vec2(
            self.wide,
            HEAD as f32 + A_SOCKET as f32 * rows as f32 + FOOT,
        )
    }

    fn row_of_a_port(&self, rect: Rect, zoom: f32, at: usize) -> Rect {
        Self::row(rect, zoom, self.lines.len() + at)
    }

    fn row(rect: Rect, zoom: f32, at: usize) -> Rect {
        Rect::from_min_size(
            rect.min + vec2(0.0, (HEAD as f32 + A_SOCKET as f32 * at as f32) * zoom),
            vec2(rect.width(), A_SOCKET as f32 * zoom),
        )
    }

    fn told(&self) -> String {
        let mut told = format!("{}, {}", self.id, self.title);

        if self.begins {
            told = format!("{told}, the story begins here");
        }

        for line in &self.lines {
            told = format!("{told}, {}", line.says);
        }

        let given_onward = self
            .gives
            .iter()
            .filter(|port| port.passes == Passes::Onward);
        let taken = self
            .takes
            .iter()
            .filter(|port| port.passes != Passes::Onward);

        for port in taken.chain(given_onward) {
            told = format!("{told}, {} {}", port.said, port.says);
        }

        if let Some(why) = self.is_unread {
            told = format!("{told}, {why}");
        }

        if let Some(wrong) = &self.wrong {
            told = format!("{told}, wrong: {wrong}");
        }

        told
    }
}

fn plugs<'a>(drawn: &'a [Drawn<'a>], zoom: f32) -> Vec<Plug<'a>> {
    drawn
        .iter()
        .flat_map(|Drawn { of, rect }| {
            let taken = of.takes.iter().enumerate().map(|(at, port)| Plug {
                of,
                port,
                is_given: false,
                at: of.row_of_a_port(*rect, zoom, at).left_center(),
            });
            let given = of.gives.iter().enumerate().map(|(at, port)| Plug {
                of,
                port,
                is_given: true,
                at: of.row_of_a_port(*rect, zoom, at).right_center(),
            });

            taken.chain(given)
        })
        .collect()
}

fn curve([from, to]: [Pos2; 2], zoom: f32, stroke: Stroke) -> CubicBezierShape {
    let bend = ((to.x - from.x).abs() * 0.5).max(LEAST_BEND * zoom);

    CubicBezierShape::from_points_stroke(
        [from, from + vec2(bend, 0.0), to - vec2(bend, 0.0), to],
        false,
        Color32::TRANSPARENT,
        stroke,
    )
}

fn is_near(curve: &CubicBezierShape, pointer: Pos2) -> bool {
    let at = |step: usize| curve.sample(step as f32 / STEPS_OF_A_WIRE as f32);

    (0..STEPS_OF_A_WIRE).any(|step| distance_to(pointer, [at(step), at(step + 1)]) < NEAR_A_LINE)
}

fn grid(ui: &Ui, canvas: &Canvas) {
    if canvas.zoom < LEAST_ZOOM_WITH_A_GRID {
        return;
    }

    let rect = canvas.shown_in;
    let square = A_SQUARE_OF_THE_GRID * canvas.zoom;
    let painter = ui.painter_at(rect);
    let begins = vec2(
        canvas.pan.x.rem_euclid(square),
        canvas.pan.y.rem_euclid(square),
    );
    let stroke = look::hairline(ui.ctx(), look::RAISED);
    let lines = |begins: f32, long: f32| {
        (0..=(long / square) as usize).map(move |nth| begins + nth as f32 * square)
    };

    for x in lines(begins.x, rect.width()) {
        painter.vline(rect.min.x + x, rect.y_range(), stroke);
    }

    for y in lines(begins.y, rect.height()) {
        painter.hline(rect.x_range(), rect.min.y + y, stroke);
    }
}

fn snapped(at: [f32; 2], is_free: bool) -> [f32; 2] {
    if is_free {
        at
    } else {
        at.map(|part| (part / NUDGED_BY).round() * NUDGED_BY)
    }
}

fn bounds_of(boxes: &[Boxed<'_>]) -> Rect {
    boxes
        .iter()
        .map(|boxed| Rect::from_min_size(Pos2::from(boxed.lies), boxed.size()))
        .reduce(|one, other| one.union(other))
        .unwrap_or(Rect::from_min_size(Pos2::ZERO, vec2(WIDE, HEAD as f32)))
}

pub fn graph(
    ui: &mut Ui,
    seen: &Seen<'_>,
    canvas: &mut Canvas,
    held: &mut Option<Held>,
) -> (Response, Vec<Asked>) {
    let rect = ui.max_rect();
    let bounds = bounds_of(&seen.boxes);
    let mut asked = Vec::new();

    canvas.frames_within(rect, bounds, FITTED);

    let stop = aloud::stop(ui, rect, "nodes", seen.named);
    let background = ui.interact(
        rect,
        ui.scope_id().with("canvas"),
        Sense::CLICK | Sense::DRAG,
    );

    canvas.zooms(ui);
    grid(ui, canvas);

    let pointer = ui.input(|input| input.pointer.interact_pos());
    let drawn: Vec<Drawn<'_>> = seen
        .boxes
        .iter()
        .map(|of| Drawn {
            of,
            rect: Rect::from_min_size(canvas.shown(of.lies), of.size() * canvas.zoom),
        })
        .collect();
    let plugs = plugs(&drawn, canvas.zoom);

    wires(
        ui,
        (seen, canvas),
        &plugs,
        (&background, pointer),
        &mut asked,
    );

    let boxes: Vec<Response> = drawn
        .iter()
        .map(|drawn| node(ui, (seen, canvas), drawn, held, &mut asked))
        .collect();

    if any_is_pressed(boxes.iter().chain([&background])) {
        aloud::is_pressed_into(&stop);
    }

    aloud::ring(ui, &stop, rect);
    is_told(ui, &stop, seen, &boxes, &mut asked);
    ports(ui, (seen, canvas), &plugs, held, &mut asked);
    is_wired(ui, (canvas, pointer), (&drawn, &plugs), held, &mut asked);
    lies_beneath(ui, canvas, &background, (&drawn, pointer), held, &mut asked);
    map(ui, canvas, bounds, &drawn, held);

    let places: Vec<Place<'_>> = drawn
        .iter()
        .map(|drawn| Place {
            id: drawn.of.id,
            at: drawn.rect,
            lies: Some(drawn.of.lies),
            begins: drawn.of.begins,
            opens: drawn.of.opens.is_some(),
        })
        .collect();
    let steered = goes_by_keys(ui, (&stop, seen.foremost), canvas, &places);

    if let Some(id) = steered.chooses {
        asked.push(Asked::Choose {
            id,
            adds: steered.adds,
        });
    }

    if steered.goes_out {
        asked.push(Asked::GoesOut);
    }

    asked.extend(steered.opens.map(Asked::Open));
    asked.extend(steered.moves.map(|(id, to)| Asked::Moves { id, to }));

    (stop, asked)
}

fn is_told(ui: &Ui, stop: &Response, seen: &Seen<'_>, boxes: &[Response], asked: &mut Vec<Asked>) {
    let stands_on = seen
        .boxes
        .iter()
        .position(|boxed| seen.foremost == Some(boxed.id));
    let things = seen
        .boxes
        .iter()
        .zip(boxes)
        .enumerate()
        .map(|(at, (boxed, response))| Thing {
            of: at,
            shown: Shown::As(response.clone()),
            is: Role::Button,
            name: boxed.told(),
            is_chosen: seen.chosen.contains(boxed.id),
        });

    let told = aloud::things(ui, stop, stands_on.as_ref(), things);

    asked.extend(told.map(|at| Asked::Choose {
        id: seen.boxes[at].id.clone(),
        adds: false,
    }));
}

fn wires(
    ui: &Ui,
    (seen, canvas): (&Seen<'_>, &Canvas),
    plugs: &[Plug<'_>],
    (background, pointer): (&Response, Option<Pos2>),
    asked: &mut Vec<Asked>,
) {
    let plug = |(id, name): (&Id, &str), is_given| {
        plugs
            .iter()
            .find(|plug| plug.is_given == is_given && plug.of.id == id && plug.port.name == name)
            .map(|plug| plug.at)
    };
    let painter = ui.painter_at(canvas.shown_in);
    let mut under = None;

    for wire in &seen.wires {
        let Some((from, to)) = plug((wire.from.0, &wire.from.1), true).zip(plug(wire.to, false))
        else {
            continue;
        };
        let is_chosen = [wire.from.0, wire.to.0]
            .iter()
            .any(|id| seen.chosen.contains(*id));
        let colour = if wire.is_wrong {
            look::WRONG
        } else {
            wire.passes.colour()
        };
        let is_dim = !is_chosen && !seen.chosen.is_empty() && !wire.is_wrong;
        let wide = look::RULE * canvas.zoom.clamp(0.5, 1.0);

        let shape = curve(
            [from, to],
            canvas.zoom,
            Stroke::new(
                wide,
                if is_dim {
                    colour.gamma_multiply(0.5)
                } else {
                    colour
                },
            ),
        );
        let is_under =
            background.hovered() && pointer.is_some_and(|pointer| is_near(&shape, pointer));

        if is_under {
            painter.add(Shape::CubicBezier(CubicBezierShape {
                stroke: Stroke::new(wide * 3.0, look::CHOSEN).into(),
                ..shape
            }));
            under = Some(wire);
        }

        painter.add(Shape::CubicBezier(shape));
    }

    let Some(wire) = under else {
        return;
    };

    let cut = || Asked::Cuts {
        at: if wire.passes.is_owned_by_its_giver() {
            (wire.from.0.clone(), wire.from.1.clone())
        } else {
            (wire.to.0.clone(), wire.to.1.to_owned())
        },
    };

    if background.double_clicked() || ui.input(|input| input.key_pressed(Key::Delete)) {
        asked.push(cut());
    } else if background.clicked() {
        asked.push(Asked::ChooseAll {
            ids: BTreeSet::from([wire.from.0.clone(), wire.to.0.clone()]),
            adds: false,
        });
    }
}

fn plate(ui: &Ui, canvas: &Canvas, drawn: &Drawn<'_>, (is_chosen, is_hovered): (bool, bool)) {
    let Drawn { of, rect } = drawn;
    let painter = ui.painter_at(canvas.shown_in);
    let zoom = canvas.zoom;

    let fill = if is_chosen {
        look::CHOSEN
    } else if is_hovered {
        look::HOVERED
    } else {
        look::RAISED
    };

    if of.begins {
        begins_before(&painter, rect.left_center(), zoom);
    }

    if of.opens.is_some() {
        painter.rect(
            rect.translate(Vec2::splat(super::STACKED * zoom)),
            look::ROUND,
            look::PRESSED,
            look::hairline(ui.ctx(), look::BORDER),
            StrokeKind::Inside,
        );
    }

    painter.rect_filled(*rect, look::ROUND, fill);
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(rect.width(), STRIPE * zoom)),
        look::ROUND,
        if of.is_unread.is_some() {
            look::BORDER
        } else {
            of.colour
        },
    );

    let edge = if of.wrong.is_some() {
        Some(look::WRONG)
    } else {
        is_chosen.then_some(look::ACCENT)
    };
    let edge = if of.is_stood_on {
        Some(look::SUCCESS)
    } else {
        edge
    };

    if let Some(edge) = edge {
        painter.rect_stroke(
            *rect,
            look::ROUND,
            Stroke::new(look::RULE, edge),
            StrokeKind::Inside,
        );
    }
}

fn type_no_smaller(canvas: &Canvas, size: f32, least: f32) -> Option<f32> {
    (canvas.zoom >= LEAST_ZOOM_WITH_WORDS).then_some((size * canvas.zoom).max(least))
}

fn head_of(ui: &Ui, canvas: &Canvas, drawn: &Drawn<'_>, is_chosen: bool) {
    let Drawn { of, rect } = drawn;
    let clip = canvas.shown_in;
    let zoom = canvas.zoom;
    let painter = ui.painter_at(clip);

    let pad = look::PAD * zoom;
    let pictured = Rect::from_min_size(
        rect.min + vec2(pad, pad + STRIPE * zoom),
        Vec2::splat(PICTURED * zoom),
    );

    painter.rect_filled(pictured, look::NESTED, look::INPUT);

    match of.picture.filter(|_| zoom >= LEAST_ZOOM_WITH_PICTURES) {
        Some(Pictured { texture, within }) => {
            painter.image(
                texture,
                pictured.shrink(look::TIGHT * zoom),
                within,
                Color32::WHITE,
            );
        }

        None => of.icon.paint(&painter, pictured.center(), look::QUIET),
    }

    let beside = Rect::from_min_max(
        pos2(pictured.max.x + pad, pictured.min.y),
        pos2(rect.max.x - pad * 0.5, pictured.max.y),
    );
    let middle = beside.center().y;

    if let Some(size) = type_no_smaller(canvas, look::BODY, LEAST_TYPE_OF_A_HEAD) {
        let tone = if is_chosen { look::BRIGHT } else { look::TEXT };

        words_within(ui, beside.with_max_y(middle), clip, &of.title, size, tone);
    }

    if let Some(size) = type_no_smaller(canvas, look::SMALL_TYPE, LEAST_TYPE_OF_A_HEAD) {
        let (said, tone) = if of.wrong.is_some() {
            (of.id.as_str(), look::WRONG)
        } else {
            (of.id.as_str(), look::QUIET)
        };

        words_within(ui, beside.with_min_y(middle), clip, said, size, tone);
    }
}

fn says_beside(
    ui: &Ui,
    (row, clip): (Rect, Rect),
    align: Align2,
    (said, size, tone): (&str, f32, Color32),
) -> Rect {
    let galley = ui
        .painter()
        .layout_no_wrap(said.to_owned(), FontId::proportional(size), tone);
    let within = align.align_size_within_rect(galley.size(), row);

    if clip.expand(super::WHOLLY_WITHIN).contains_rect(within) {
        ui.painter_at(clip).galley(within.min, galley, tone);
    }

    within
}

fn rows_of(ui: &Ui, canvas: &Canvas, drawn: &Drawn<'_>) {
    let Drawn { of, rect } = drawn;
    let clip = canvas.shown_in;
    let zoom = canvas.zoom;

    let Some(size) = type_no_smaller(canvas, look::SMALL_TYPE, LEAST_TYPE_OF_A_ROW) else {
        return;
    };
    let aside = look::SPACE * zoom;

    for (at, line) in of.lines.iter().enumerate() {
        let row = Boxed::row(*rect, zoom, at).shrink2(vec2(aside, 0.0));
        let tone = if line.is_aside { look::DIM } else { look::TEXT };

        words_within(ui, row, clip, &line.says, size, tone);
    }

    for at in 0..of.takes.len().max(of.gives.len()) {
        let row = of.row_of_a_port(*rect, zoom, at).shrink2(vec2(aside, 0.0));
        let mut left = row;

        if let Some(port) = of.gives.get(at) {
            let given = (port.said.as_str(), size, look::QUIET);

            if port.passes == Passes::Onward {
                let taken = of.takes.get(at).map_or(0.0, |port| {
                    super::width_of(ui, &port.said, size) + look::PAD
                });
                let room = row.with_min_x(row.min.x + taken);
                let wide = super::width_of(ui, &port.said, size).min(room.width());

                let within = room.with_min_x(room.max.x - wide - 1.0);

                words_within(ui, within, clip, &port.said, size, look::QUIET);
            } else {
                let said = says_beside(ui, (row, clip), Align2::RIGHT_CENTER, given);

                left.max.x = said.min.x - look::PAD * zoom;
            }
        }

        if let Some(port) = of.takes.get(at) {
            let tone = if port.is_wired {
                look::TEXT
            } else {
                look::QUIET
            };
            let taken = (port.said.as_str(), size, tone);
            let said = says_beside(ui, (row, clip), Align2::LEFT_CENTER, taken);
            let left = left.with_min_x(said.max.x + look::GAP * zoom);

            if !port.is_wired && left.width() > super::width_of(ui, &port.says, size) {
                let own = (port.says.as_str(), size, look::DIM);

                says_beside(ui, (left, clip), Align2::RIGHT_CENTER, own);
            }
        }
    }
}

fn node(
    ui: &mut Ui,
    (seen, canvas): (&Seen<'_>, &Canvas),
    drawn: &Drawn<'_>,
    held: &mut Option<Held>,
    asked: &mut Vec<Asked>,
) -> Response {
    let Drawn { of, rect } = drawn;
    let id = of.id;

    let response = ui.interact(
        within(*rect, canvas.shown_in),
        ui.scope_id().with(("node", id)),
        Sense::CLICK | Sense::DRAG,
    );
    let is_chosen = seen.chosen.contains(id);

    look::named(ui, &response, &of.told());
    plate(ui, canvas, drawn, (is_chosen, response.hovered()));
    head_of(ui, canvas, drawn, is_chosen);
    rows_of(ui, canvas, drawn);

    let adds = ui.input(|input| input.modifiers.shift || input.modifiers.command);

    if response.double_clicked() && of.opens.is_some() {
        asked.push(Asked::Open(id.clone()));
    } else if response.clicked() {
        asked.push(Asked::Choose {
            id: id.clone(),
            adds,
        });
    }

    if response.drag_started()
        && let Some(from) = response.interact_pointer_pos()
    {
        *held = Some(Held::Node {
            id: id.clone(),
            at: of.lies,
            from,
        });

        if !is_chosen {
            asked.push(Asked::Choose {
                id: id.clone(),
                adds,
            });
        }
    }

    if let Some(Held::Node {
        id: held_id,
        at,
        from,
    }) = held.as_ref()
        && held_id == id
    {
        let (is_given_up, is_free, pointer) = ui.input(|input| {
            (
                input.key_pressed(Key::Escape),
                input.modifiers.command,
                input.pointer.interact_pos(),
            )
        });

        if is_given_up {
            asked.push(Asked::GivesUp);
            *held = None;
        } else if let Some(pointer) = pointer {
            let by = (pointer - *from) / canvas.zoom;
            let to = snapped([at[0] + by.x, at[1] + by.y], is_free);

            if to != of.lies {
                asked.push(Asked::Moves { id: id.clone(), to });
            }
        }
    }

    if response.drag_stopped() && matches!(held, Some(Held::Node { .. })) {
        *held = None;
    }

    if response.secondary_clicked() && !is_chosen {
        asked.push(Asked::Choose {
            id: id.clone(),
            adds: false,
        });
    }

    response.context_menu(|ui| {
        if let Some(opens) = of.opens
            && ui.button(opens).clicked()
        {
            asked.push(Asked::Open(id.clone()));
        }

        for deed in seen.deeds.iter().copied() {
            if deed == Deed::Ungroups && of.opens.is_none() {
                continue;
            }

            if ui
                .add(egui::Button::new(deed.said()).shortcut_text(deed.keys()))
                .clicked()
            {
                asked.push(Asked::Does(deed));
            }
        }
    });

    match &of.wrong {
        Some(wrong) => response.on_hover_text(wrong),
        None => response,
    }
}

fn ports(
    ui: &mut Ui,
    (seen, canvas): (&Seen<'_>, &Canvas),
    plugs: &[Plug<'_>],
    held: &mut Option<Held>,
    asked: &mut Vec<Asked>,
) {
    let clip = canvas.shown_in;
    let round = PORT * canvas.zoom.max(0.5);
    let led = match held {
        Some(Held::Wire { end, .. }) => Some(end.clone()),
        _ => None,
    };

    for plug in plugs {
        let grip = Rect::from_center_size(plug.at, Vec2::splat(round * 3.0));
        let response = ui
            .interact(
                within(grip, clip),
                ui.scope_id()
                    .with(("plug", plug.of.id, plug.is_given, &plug.port.name)),
                Sense::CLICK | Sense::DRAG,
            )
            .on_hover_cursor(CursorIcon::Crosshair)
            .on_hover_text(format!("{}: {}", plug.port.said, plug.port.passes));

        if response.drag_started() {
            *held = Some(begins_a_wire(seen, plug));
        }

        response.context_menu(|ui| {
            let owns_a_wire = plug.is_given == plug.port.passes.is_owned_by_its_giver();

            if owns_a_wire && plug.port.is_wired && ui.button(CUTS_THE_WIRE).clicked() {
                asked.push(Asked::Cuts {
                    at: (plug.of.id.clone(), plug.port.name.clone()),
                });
            }
        });

        if !clip.contains(plug.at) {
            continue;
        }

        let colour = plug.port.passes.colour();
        let is_taker = led.as_ref().is_some_and(|end| {
            end.is_given != plug.is_given && (seen.fits)(end, plug.of.id, &plug.port.name)
        });
        let is_quiet = led.is_some() && !is_taker;

        let colour = if is_quiet {
            colour.gamma_multiply(0.3)
        } else {
            colour
        };
        let round = if is_taker || response.hovered() {
            round * 1.4
        } else {
            round
        };
        let is_filled = plug.port.is_wired || plug.is_given && plug.port.passes != Passes::Onward;

        let fill = if is_filled { colour } else { look::PANEL };

        ui.painter_at(clip)
            .circle(plug.at, round, fill, Stroke::new(look::RULE * 0.75, colour));
    }
}

fn begins_a_wire(seen: &Seen<'_>, plug: &Plug<'_>) -> Held {
    let of = |port: &str| (plug.of.id.clone(), port.to_owned());
    let wired = seen
        .wires
        .iter()
        .filter(|_| !plug.is_given && plug.port.passes != Passes::Onward)
        .find(|wire| wire.to == (plug.of.id, plug.port.name.as_str()));

    match wired {
        Some(wire) => Held::Wire {
            end: End {
                node: wire.from.0.clone(),
                port: wire.from.1.clone(),
                is_given: true,
                passes: wire.passes,
            },
            was_at: Some(of(&plug.port.name)),
        },

        None => Held::Wire {
            end: End {
                node: plug.of.id.clone(),
                port: plug.port.name.clone(),
                is_given: plug.is_given,
                passes: plug.port.passes,
            },
            was_at: None,
        },
    }
}

fn is_wired(
    ui: &Ui,
    (canvas, pointer): (&Canvas, Option<Pos2>),
    (drawn, plugs): (&[Drawn<'_>], &[Plug<'_>]),
    held: &mut Option<Held>,
    asked: &mut Vec<Asked>,
) {
    let (Some(Held::Wire { end, was_at }), Some(pointer)) = (held.clone(), pointer) else {
        return;
    };
    let begins = plugs.iter().find(|plug| {
        plug.of.id == &end.node && plug.is_given == end.is_given && plug.port.name == end.port
    });

    if ui.input(|input| input.key_pressed(Key::Escape)) || begins.is_none() {
        *held = None;

        return;
    }

    if let Some(begins) = begins {
        let ends = if end.is_given {
            [begins.at, pointer]
        } else {
            [pointer, begins.at]
        };

        ui.painter_at(canvas.shown_in).add(Shape::CubicBezier(curve(
            ends,
            canvas.zoom,
            Stroke::new(look::RULE, end.passes.colour()),
        )));
    }

    if !ui.input(|input| input.pointer.any_released()) {
        return;
    }

    *held = None;

    let reach = PORT * canvas.zoom.max(0.5) * 3.0;
    let onto = plugs
        .iter()
        .filter(|plug| plug.is_given != end.is_given)
        .find(|plug| plug.at.distance(pointer) < reach);
    let own = (end.node.clone(), end.port.clone());

    if let Some(plug) = onto {
        let other = (plug.of.id.clone(), plug.port.name.clone());

        if was_at.as_ref() == Some(&other) {
            return;
        }

        asked.extend(was_at.map(|at| Asked::Cuts { at }));
        asked.push(if end.is_given {
            Asked::Joins {
                from: own,
                to: other,
            }
        } else {
            Asked::Joins {
                from: other,
                to: own,
            }
        });

        return;
    }

    if let Some(at) = was_at {
        asked.push(Asked::Cuts { at });
    }

    let over = drawn.iter().find(|drawn| drawn.rect.contains(pointer));

    match over {
        Some(over) if end.is_given && over.of.id != &end.node => {
            asked.push(Asked::JoinsWhereItFits {
                from: own,
                to: over.of.id.clone(),
            });
        }

        None if canvas.shown_in.contains(pointer) => {
            asked.push(Asked::Adds {
                at: canvas.meant(pointer),
                end: Some(end),
            });
        }

        _ => {}
    }
}

fn lies_beneath(
    ui: &Ui,
    canvas: &mut Canvas,
    background: &Response,
    (drawn, pointer): (&[Drawn<'_>], Option<Pos2>),
    held: &mut Option<Held>,
    asked: &mut Vec<Asked>,
) {
    let rect = canvas.shown_in;
    let adds = ui.input(|input| input.modifiers.shift);

    if background.clicked() && asked.is_empty() {
        asked.push(Asked::ChooseNothing);
    }

    if background.drag_started()
        && let Some(from) = ui.input(|input| input.pointer.press_origin()).or(pointer)
    {
        *held = Some(if adds {
            Held::Frames { from }
        } else {
            Held::Pans(canvas.begins_to_pan(from))
        });
    }

    match (held.as_ref(), pointer) {
        (Some(Held::Pans(pan)), Some(pointer)) => canvas.pans(pan, pointer),

        (Some(Held::Frames { from }), Some(pointer)) => {
            let framed = Rect::from_two_pos(*from, pointer);

            ui.painter_at(rect).rect(
                framed,
                0.0,
                look::ACCENT.gamma_multiply(0.12),
                Stroke::new(look::RULE * 0.5, look::ACCENT),
                StrokeKind::Inside,
            );

            if background.drag_stopped() {
                asked.push(Asked::ChooseAll {
                    ids: drawn
                        .iter()
                        .filter(|drawn| drawn.rect.intersects(framed))
                        .map(|drawn| drawn.of.id.clone())
                        .collect(),
                    adds: true,
                });
            }
        }

        _ => {}
    }

    if background.drag_stopped() && matches!(held, Some(Held::Pans(_) | Held::Frames { .. })) {
        *held = None;
    }

    let opened_at = Salt::unique("where the menu of the nodes was opened");

    if background.secondary_clicked()
        && let Some(at) = pointer
    {
        ui.data_mut(|data| data.insert_temp(opened_at, at));
    }

    background.context_menu(|ui| {
        let at = ui
            .data(|data| data.get_temp::<Pos2>(opened_at))
            .unwrap_or(rect.center());

        if ui.button(ADDS_HERE).clicked() {
            asked.push(Asked::Adds {
                at: canvas.meant(at),
                end: None,
            });
        }

        if ui.button(PASTES_HERE).clicked() {
            asked.push(Asked::Pastes(canvas.meant(at)));
        }
    });
}

fn map(ui: &Ui, canvas: &mut Canvas, bounds: Rect, drawn: &[Drawn<'_>], held: &mut Option<Held>) {
    let rect = canvas.shown_in;
    let whole = Rect::from_min_max(
        canvas.shown(bounds.min.into()),
        canvas.shown(bounds.max.into()),
    );

    let has_room = rect.width() >= ROOM_FOR_A_MAP.x && rect.height() >= ROOM_FOR_A_MAP.y;

    if !has_room || rect.expand(look::SMALL).contains_rect(whole) {
        return;
    }

    let shown_in = Rect::from_min_size(rect.max - MAP - Vec2::splat(look::PAD), MAP);
    let all = whole.union(rect);
    let share = (MAP.x / all.width()).min(MAP.y / all.height());

    let on_the_map = |at: Rect| {
        (at.translate(-all.center().to_vec2()) * share).translate(shown_in.center().to_vec2())
    };
    let painter = ui.painter_at(shown_in);

    painter.rect(
        shown_in,
        look::NESTED,
        look::GLASS,
        look::hairline(ui.ctx(), look::BORDER),
        StrokeKind::Inside,
    );

    for drawn in drawn {
        let colour = if drawn.of.wrong.is_some() {
            look::WRONG
        } else {
            drawn.of.colour
        };

        painter.rect_filled(on_the_map(drawn.rect), 1.0, colour);
    }

    painter.rect_stroke(
        on_the_map(rect),
        0.0,
        Stroke::new(1.0, look::TEXT),
        StrokeKind::Inside,
    );

    let response = ui.interact(
        shown_in,
        ui.scope_id().with("map"),
        Sense::CLICK | Sense::DRAG,
    );

    if response.drag_started() || response.clicked() {
        *held = Some(Held::TheMap);
    }

    if held.as_ref() == Some(&Held::TheMap)
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let at = all.center() + (pointer - shown_in.center()) / share;

        canvas.pan += rect.center() - at;
        canvas.is_following = false;
    }

    if response.drag_stopped() || response.clicked() {
        *held = None;
    }
}
