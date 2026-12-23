use std::{fmt::Debug, hash::Hash, ops::Range};

use egui::{
    Context, Event, EventFilter, Id, Key, Modifiers, Pos2, Rect, Response, Role, Sense, Ui,
    WidgetInfo,
    accesskit::{Action, Live, Node},
    vec2,
};

use crate::look;

const MOST_TOLD: usize = 512;
const LEAST_ALONG: f32 = 0.5;
const FARTHER_THAN_ANY_LIST: f32 = 1e6;
const ASIDE_COUNTS: f32 = 2.0;
const WITH_CONTROL_AND_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const ARROWS_ARE_ITS_OWN: EventFilter = EventFilter {
    tab: false,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: false,
};

#[derive(Clone, Copy, Default)]
struct IsRead(bool);

#[derive(Clone, Copy, Default)]
struct StoodOn(Option<Id>);

#[derive(Clone, Copy, Default)]
struct Standing(Option<Rect>);

#[derive(Clone, Default)]
struct Panes {
    seen: Vec<(Id, Rect)>,
    goes_into: Option<Id>,
}

#[derive(Clone, Copy, Default)]
struct IsUsedByKeys(bool);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    pub right: i32,
    pub down: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    First,
    Last,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pressed {
    pub goes: Steps,
    pub adds: Steps,
    pub moves: Steps,
    pub stretches: Steps,
    pub pages: i32,
    pub lifts: i32,
    pub zooms: i32,
    pub ends_at: Option<End>,
    pub opens: bool,
    pub goes_up: bool,
}

pub enum Shown {
    At(Rect),
    As(Response),
}

pub struct Thing<Of> {
    pub of: Of,
    pub shown: Shown,
    pub is: Role,
    pub name: String,
    pub is_chosen: bool,
}

impl Steps {
    pub const fn times(self, times: i32) -> Self {
        Self {
            right: self.right * times,
            down: self.down * times,
        }
    }

    pub fn are_any(self) -> bool {
        self != Self::default()
    }

    pub const fn along(self) -> i32 {
        self.right + self.down
    }

    pub const fn and(self, more: Self) -> Self {
        Self {
            right: self.right + more.right,
            down: self.down + more.down,
        }
    }
}

pub fn is_read(context: &Context) -> bool {
    context
        .data(|data| data.get_temp::<IsRead>(Id::NULL))
        .unwrap_or_default()
        .0
}

pub fn moves_the_focus(context: &Context) -> bool {
    const KEYS: [Key; 5] = [
        Key::Tab,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
    ];

    context.input(|input| KEYS.iter().any(|key| input.key_pressed(*key)))
}

pub fn is_read_from_now(context: &Context, is_read: bool) {
    if self::is_read(context) == is_read {
        return;
    }

    if is_read {
        context.enable_accesskit();
    } else {
        context.disable_accesskit();
    }

    context.data_mut(|data| data.insert_temp(Id::NULL, IsRead(is_read)));
}

pub fn begins_a_nudge(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::PageUp
                | Key::PageDown,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } if modifiers.command
    )
}

pub fn written(metres: f64) -> String {
    egui::emath::format_with_decimals_in_range(metres, 0..=2)
}

pub fn says(ui: &Ui, salt: &str, said: &str) {
    if !is_read(ui.ctx()) || said.is_empty() {
        return;
    }

    let at = Rect::from_min_size(ui.max_rect().min, egui::Vec2::ZERO);
    let told = ui.interact(at, ui.scope_id().with(salt), Sense::hover());

    told.widget_info(|| WidgetInfo::labeled(Role::Status, true, said));
    told.ctx.accesskit_node_builder(told.id, |node| {
        node.set_label(said);
        node.set_live(Live::Polite);
    });
}

pub fn where_one_stands(context: &Context, focused: Id) -> Option<Pos2> {
    let within = match context.data(|data| data.get_temp::<Standing>(focused)) {
        Some(Standing(within)) => within?,
        None => context.read_response(focused)?.interact_rect,
    };

    within.is_positive().then(|| within.center())
}

pub fn stands_at(ui: &Ui, stop: &Response, at: Option<Rect>) {
    let within = at
        .map(|at| at.intersect(ui.clip_rect()))
        .filter(|at| at.is_positive());

    ui.data_mut(|data| data.insert_temp(stop.id, Standing(within)));
}

pub fn told(ui: &Ui, response: &Response, tells: impl FnOnce(&mut Node)) {
    ui.ctx().accesskit_node_builder(response.id, tells);
}

pub fn panes_are_seen_anew(context: &Context) {
    context.data_mut(|data| {
        let panes = data.get_temp_mut_or_default::<Panes>(Id::NULL);

        panes.seen.clear();
    });
}

pub fn goes_between_panes(context: &Context, by: i32) {
    let focused = context.memory(|memory| memory.focused());
    let stands_at = focused
        .and_then(|focused| context.read_response(focused))
        .map(|response| response.rect.center());

    context.data_mut(|data| {
        let panes = data.get_temp_mut_or_default::<Panes>(Id::NULL);
        let seen = &panes.seen;
        let now = seen
            .iter()
            .position(|(id, _)| focused == Some(*id))
            .or_else(|| {
                let at = stands_at?;

                seen.iter().position(|(_, rect)| rect.contains(at))
            });

        let to = match now {
            Some(now) => (now as i32 + by).rem_euclid(seen.len() as i32) as usize,
            None if by < 0 => seen.len().saturating_sub(1),
            None => 0,
        };

        panes.goes_into = seen.get(to).map(|(id, _)| *id);
    });
}

pub fn pane(ui: &Ui, name: &str, place: Option<&str>) -> Option<Response> {
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(Role::Pane);
        node.set_label(name);
    });

    let id = Id::unique(("way into the pane", name));
    let around = ui.max_rect();

    let is_gone_into = ui.data_mut(|data| {
        let panes = data.get_temp_mut_or_default::<Panes>(Id::NULL);

        panes.seen.push((id, around));
        panes.goes_into.take_if(|into| *into == id).is_some()
    });

    if !is_gone_into && !ui.memory(|memory| memory.has_focus(id)) {
        return None;
    }

    let way_in = ui.interact(around, id, Sense::focusable_noninteractive());

    if is_gone_into {
        way_in.request_focus();
    }

    let said = match place {
        Some(place) => format!(
            "{name}, {place}, {:.0} wide, {:.0} high",
            around.width(),
            around.height()
        ),
        None => name.to_owned(),
    };

    look::named_as(ui, &way_in, Role::Pane, &said);

    if place.is_some() {
        told(ui, &way_in, |node| node.set_live(Live::Polite));
    }

    Some(way_in)
}

pub fn stop(ui: &Ui, around: Rect, salt: impl Hash + Debug, name: &str) -> Response {
    let response = ui.interact(
        around,
        ui.scope_id().with(salt),
        Sense::focusable_noninteractive(),
    );

    look::named_as(ui, &response, Role::Group, name);
    response
}

pub fn is_pressed_into(stop: &Response) {
    stop.request_focus();
    is_used_by_keys(stop, false);
}

fn is_used_by_keys(stop: &Response, is_used: bool) {
    stop.ctx
        .data_mut(|data| data.insert_temp(stop.id, IsUsedByKeys(is_used)));
}

pub fn is_by_keys(ui: &Ui, stop: &Response) -> bool {
    stop.has_focus()
        && ui
            .data(|data| data.get_temp::<IsUsedByKeys>(stop.id))
            .unwrap_or_default()
            .0
}

pub fn ring(ui: &Ui, stop: &Response, around: Rect) {
    if is_by_keys(ui, stop) {
        look::ring(ui, stop, around);
    }
}

pub fn keeps_escape(ui: &Ui, stop: &Response) {
    let with_escape = EventFilter {
        escape: true,
        ..ARROWS_ARE_ITS_OWN
    };

    ui.memory_mut(|memory| memory.set_focus_lock_filter(stop.id, with_escape));
}

pub fn pressed(ui: &Ui, stop: &Response) -> Pressed {
    if !stop.has_focus() {
        is_used_by_keys(stop, true);

        return Pressed::default();
    }

    ui.memory_mut(|memory| memory.set_focus_lock_filter(stop.id, ARROWS_ARE_ITS_OWN));

    let pressed = ui.input_mut(|input| {
        let mut taken = |held, key| input.count_and_consume_key(held, key) as i32;

        let mut steps = |held| Steps {
            down: taken(held, Key::ArrowDown) - taken(held, Key::ArrowUp),
            right: taken(held, Key::ArrowRight) - taken(held, Key::ArrowLeft),
        };

        let stretches = steps(WITH_CONTROL_AND_SHIFT);
        let moves = steps(Modifiers::COMMAND);
        let adds = steps(Modifiers::SHIFT);
        let goes = steps(Modifiers::NONE);

        let lifts =
            taken(Modifiers::COMMAND, Key::PageUp) - taken(Modifiers::COMMAND, Key::PageDown);
        let pages = taken(Modifiers::NONE, Key::PageDown) - taken(Modifiers::NONE, Key::PageUp);
        let nearer = taken(Modifiers::NONE, Key::Plus) + taken(Modifiers::NONE, Key::Equals);

        let ends_at = if taken(Modifiers::NONE, Key::Home) > 0 {
            Some(End::First)
        } else if taken(Modifiers::NONE, Key::End) > 0 {
            Some(End::Last)
        } else {
            None
        };

        Pressed {
            goes,
            adds,
            moves,
            stretches,
            pages,
            lifts,
            zooms: nearer - taken(Modifiers::NONE, Key::Minus),
            ends_at,
            opens: taken(Modifiers::NONE, Key::Enter) > 0,
            goes_up: taken(Modifiers::NONE, Key::Backspace) > 0,
        }
    });

    if pressed != Pressed::default() {
        is_used_by_keys(stop, true);
    }

    pressed
}

pub fn line(ui: &Ui, response: &Response, said: &str) {
    look::named_as(ui, response, Role::Label, &said.replace('\n', ", "));
}

pub fn scrolls(ui: &Ui, name: &str) {
    let around = ui.clip_rect();
    let stop = stop(ui, around, "scrolls", name);

    ring(ui, &stop, around);

    let pressed = pressed(ui, &stop);
    let by = pressed.goes.down as f32 * look::ROW + pressed.pages as f32 * around.height();
    let to_an_end = match pressed.ends_at {
        Some(End::First) => FARTHER_THAN_ANY_LIST,
        Some(End::Last) => -FARTHER_THAN_ANY_LIST,
        None => 0.0,
    };

    if by != 0.0 || to_an_end != 0.0 {
        ui.scroll_with_delta(vec2(0.0, to_an_end - by));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub first: Rect,
    pub columns: usize,
    pub across: f32,
    pub down: f32,
}

impl Laid {
    pub fn at(&self, place: usize) -> Rect {
        self.first.translate(vec2(
            (place % self.columns) as f32 * self.across,
            (place / self.columns) as f32 * self.down,
        ))
    }

    pub fn a_page(&self, ui: &Ui) -> i32 {
        ((ui.clip_rect().height() / self.down).floor() as i32 - 1).max(1) * self.columns as i32
    }
}

pub fn about(count: usize, stood: Option<usize>, seen: usize) -> Range<usize> {
    let from = stood
        .unwrap_or(seen)
        .saturating_sub(MOST_TOLD / 2)
        .min(count.saturating_sub(MOST_TOLD));

    from..count.min(from + MOST_TOLD)
}

pub fn toward<Of>(
    from: Pos2,
    goes: Steps,
    places: impl IntoIterator<Item = (Of, Pos2)>,
) -> Option<Of> {
    let way = vec2(goes.right.signum() as f32, goes.down.signum() as f32);
    let farness = |at: Pos2| {
        let apart = at - from;
        let along = apart.dot(way);

        (along > LEAST_ALONG).then(|| along + ASIDE_COUNTS * apart.dot(way.rot90()).abs())
    };

    places
        .into_iter()
        .filter_map(|(of, at)| Some((of, farness(at)?)))
        .min_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(of, _)| of)
}

pub fn after(count: usize, now: Option<usize>, by: i32) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let by = by as isize;

    Some(match now {
        Some(now) => now.saturating_add_signed(by).min(last),
        None if by < 0 => last,
        None => 0,
    })
}

pub fn things<Of: Hash + Debug + PartialEq>(
    ui: &Ui,
    stop: &Response,
    stands_on: Option<&Of>,
    things: impl IntoIterator<Item = Thing<Of>>,
) -> Option<Of> {
    if !is_read(ui.ctx()) {
        return None;
    }

    let stood_before = ui
        .data(|data| data.get_temp::<StoodOn>(stop.id))
        .unwrap_or_default()
        .0;
    let stands_on = stands_on.filter(|_| stop.has_focus());

    let mut asked = None;
    let mut stood_now = None;

    for thing in things.into_iter().take(MOST_TOLD) {
        let told = match thing.shown {
            Shown::At(at) => ui.interact(at, stop.id.with(("thing", &thing.of)), Sense::hover()),
            Shown::As(response) => response,
        };
        let id = told.id;
        let stands_here = stands_on == Some(&thing.of);

        if stands_here {
            stood_now = Some(id);
        }

        told.widget_info(|| WidgetInfo::labeled(thing.is, ui.is_enabled(), &thing.name));
        self::told(ui, &told, |node| {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
            node.set_selected(thing.is_chosen);

            if stands_here && stood_before == Some(id) {
                node.set_live(Live::Polite);
            }
        });

        let is_asked = ui.input(|input| {
            input.has_accesskit_action_request(id, Action::Click)
                || input.has_accesskit_action_request(id, Action::Focus)
        });

        if is_asked {
            stop.request_focus();
            asked = Some(thing.of);
        }
    }

    if let Some(id) = stood_now {
        told(ui, stop, |node| {
            node.set_active_descendant(id.accesskit_id());
        });
    }

    ui.data_mut(|data| data.insert_temp(stop.id, StoodOn(stood_now)));

    asked
}
