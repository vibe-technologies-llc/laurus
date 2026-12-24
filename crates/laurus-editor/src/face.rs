use std::{
    collections::{BTreeMap, HashMap},
    mem,
    ops::Range,
};

use egui::{
    Context, CursorIcon, Event as Heard, IMEPurpose, Id, ImeEvent, MouseWheelSource,
    MouseWheelUnit, OutputCommand, PointerButton, Popup, Pos2, RawInput, Rect, Role, TextureId,
    TouchPhase, Ui, accesskit_root_id,
    epaint::{ImageData, Primitive},
    output::{IMEOutput, OutputEvent},
    text_edit::TextEditState,
    text_selection::CCursorRange,
    vec2,
};
use laurus_core::span;
use laurus_platform::{
    Button, Cursor, Edge, Event, Key, Modifiers, Position, Press, Size, Steer, Surrounding,
    TreeUpdate, Writing,
};
use laurus_render::{Area, Corner, Overlay, Piece, SheetId, Sheets, Shows, Standing};
use laurus_runtime::{Around, EyeId};

use crate::{
    aloud,
    decorations::edge_at,
    error::{Error, Result},
    keys::keys_are_capped,
    look,
    pen::AtHand,
};

const OF_SOMEONE_ELSE: u64 = 1 << 63;
const A_PART_OF_WHITE: f32 = 1.0 / 255.0;
const NO_TEXT_SAYS: &str = "\0";
const LINES_A_NOTCH: f32 = 3.0;
const MOST_ACROSS_A_SHEET: usize = 8192;
const STEPS_OF_ONE_SIDE: u32 = 64;
const TITLE: &str = "Laurus editor";
const LANGUAGE: &str = "en";
const SCROLLS: &str = "Scroll";

struct Copied {
    size: [usize; 2],
    pixels: Vec<[u8; 4]>,
}

#[derive(Clone, Default)]
struct StandIn(HashMap<[u32; 4], Standing>);

fn told_apart_as(within: Rect, number: u32) -> Rect {
    let less = |side: f32, steps| f32::from_bits(side.to_bits().saturating_sub(steps));

    Rect {
        min: within.min,
        max: Pos2::new(
            less(within.max.x, number % STEPS_OF_ONE_SIDE),
            less(within.max.y, number / STEPS_OF_ONE_SIDE),
        ),
    }
}

pub fn stands_in_the_world(context: &Context, within: Rect, standing: Standing) -> Rect {
    context.data_mut(|data| {
        let StandIn(told) = data.get_temp_mut_or_default::<StandIn>(Id::NULL);
        let within = told_apart_as(within, told.len() as u32 + 1);

        told.insert(key_of_a_rect(within), standing);

        within
    })
}

#[cfg(test)]
fn said_in(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    use egui::Shape;

    fn collect(shape: &Shape, within: Rect, said: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, within, said);
                }
            }

            Shape::Text(text) => {
                let laid_out = text.galley.rect.translate(text.pos.to_vec2());
                let seen = laid_out.intersect(within);

                if seen.is_positive() {
                    said.push((text.galley.text().to_owned(), seen));
                }
            }

            _ => {}
        }
    }

    let mut said = Vec::new();

    for clipped in shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut said);
    }

    said
}

#[cfg(test)]
fn cut_short_in(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    use egui::Shape;

    const SLACK: f32 = 0.5;

    fn collect(shape: &Shape, within: Rect, cut: &mut Vec<String>) {
        match shape {
            Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, within, cut);
                }
            }

            Shape::Text(text) => {
                let whole = shape.visual_bounding_rect();
                let seen = whole.intersect(within);

                if seen.is_positive() && seen.width() + SLACK < whole.width() {
                    cut.push(text.galley.text().to_owned());
                }
            }

            _ => {}
        }
    }

    let mut cut = Vec::new();

    for clipped in shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut cut);
    }

    cut
}

#[cfg(test)]
fn covered_by(shapes: &[egui::epaint::ClippedShape]) -> Vec<Rect> {
    let filled = |clipped: &egui::epaint::ClippedShape| match &clipped.shape {
        egui::Shape::Rect(plate) if plate.fill.is_opaque() => {
            Some(plate.rect.intersect(clipped.clip_rect))
        }

        _ => None,
    };

    shapes.iter().filter_map(filled).collect()
}

fn shown_by(texture: TextureId) -> Shows {
    match texture {
        TextureId::Managed(id) => Shows::Sheet(SheetId(id)),
        TextureId::User(id) => Shows::Eye(EyeId(id)),
    }
}

const fn key_of_a_rect(rect: Rect) -> [u32; 4] {
    [
        rect.min.x.to_bits(),
        rect.min.y.to_bits(),
        rect.max.x.to_bits(),
        rect.max.y.to_bits(),
    ]
}

struct TypedIn {
    field: Id,
    says: String,
}

pub struct Face {
    pub context: Context,
    modifiers: egui::Modifiers,
    pointer: Pos2,
    held: Vec<Button>,
    pen: AtHand,
    on_an_edge: Option<Edge>,
    steers: Option<Steer>,
    copied: Option<String>,
    selected: Option<String>,
    pub asks_to_paste: bool,
    asks_to_paste_the_selection: bool,
    middle_pressed_at: Option<Pos2>,
    typed_in: Option<TypedIn>,
    writes_at: Option<Writing>,
    tells: Option<TreeUpdate>,
    pointer_is_elsewhere: bool,
    was_stood_on: Option<Id>,
    seconds: f64,
    focused: bool,
    sheets: Option<Sheets>,
    copies: BTreeMap<SheetId, Copied>,
    let_go: Vec<SheetId>,
    #[cfg(test)]
    pub said: Vec<(String, Rect)>,
    #[cfg(test)]
    pub cut_short: Vec<String>,
    #[cfg(test)]
    pub covered: Vec<Rect>,
    #[cfg(test)]
    pub textures: std::collections::BTreeSet<TextureId>,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
}

fn sheet_of(texture: TextureId) -> SheetId {
    match texture {
        TextureId::Managed(id) => SheetId(id),
        TextureId::User(id) => SheetId(id | OF_SOMEONE_ELSE),
    }
}

fn modifiers_of(held: Modifiers) -> egui::Modifiers {
    egui::Modifiers {
        alt: held.alt,
        ctrl: held.control,
        shift: held.shift,
        mac_cmd: false,
        command: held.control,
    }
}

fn button_of(button: Button) -> Option<PointerButton> {
    match button {
        Button::Left => Some(PointerButton::Primary),
        Button::Right => Some(PointerButton::Secondary),
        Button::Middle => Some(PointerButton::Middle),
        Button::Back => Some(PointerButton::Extra1),
        Button::Forward => Some(PointerButton::Extra2),
        Button::Other { .. } => None,
    }
}

fn named(key: Key) -> Option<egui::Key> {
    match key {
        Key::BracketLeft => Some(egui::Key::OpenBracket),
        Key::BracketRight => Some(egui::Key::CloseBracket),
        _ => egui::Key::from_name(&key.to_string()),
    }
}

fn key_of(key: Key, spells: &dyn Fn(Key) -> Option<char>) -> Option<egui::Key> {
    spells(key)
        .filter(|letter| letter.is_alphanumeric())
        .and_then(|letter| egui::Key::from_name(letter.encode_utf8(&mut [0; 4])))
        .or_else(|| named(key))
}

fn cursor_of(icon: CursorIcon) -> Cursor {
    match icon {
        CursorIcon::PointingHand => Cursor::Hand,
        CursorIcon::Text | CursorIcon::VerticalText => Cursor::Text,
        CursorIcon::Crosshair | CursorIcon::Cell => Cursor::Crosshair,
        CursorIcon::Wait | CursorIcon::Progress => Cursor::Wait,
        CursorIcon::Grab => Cursor::Grab,
        CursorIcon::Grabbing | CursorIcon::Copy | CursorIcon::Alias => Cursor::Grabbing,
        CursorIcon::Move | CursorIcon::AllScroll => Cursor::Move,
        CursorIcon::NoDrop | CursorIcon::NotAllowed => Cursor::NotAllowed,

        CursorIcon::ResizeHorizontal
        | CursorIcon::ResizeEast
        | CursorIcon::ResizeWest
        | CursorIcon::ResizeColumn => Cursor::ResizeAcross,

        CursorIcon::ResizeVertical
        | CursorIcon::ResizeNorth
        | CursorIcon::ResizeSouth
        | CursorIcon::ResizeRow => Cursor::ResizeDown,

        CursorIcon::ResizeNwSe | CursorIcon::ResizeNorthWest | CursorIcon::ResizeSouthEast => {
            Cursor::ResizeDownRight
        }

        CursorIcon::ResizeNeSw | CursorIcon::ResizeNorthEast | CursorIcon::ResizeSouthWest => {
            Cursor::ResizeDownLeft
        }

        _ => Cursor::Arrow,
    }
}

pub fn pixels_of(rect: Rect, pixels_a_point: f32, size: Size) -> Area {
    let held = |length: f32, most: u32| (length * pixels_a_point).round().clamp(0.0, most as f32);
    let [left, right] = [rect.min.x, rect.max.x].map(|x| held(x, size.width) as u32);
    let [top, bottom] = [rect.min.y, rect.max.y].map(|y| held(y, size.height) as u32);

    Area {
        at: [left, top],
        size: Size {
            width: right.saturating_sub(left),
            height: bottom.saturating_sub(top),
        },
    }
}

fn letters_of(says: &str, bytes: [usize; 2]) -> Range<usize> {
    let letters_before = |byte: usize| says.char_indices().take_while(|(at, _)| *at < byte).count();
    let [one, other] = bytes.map(letters_before);

    one.min(other)..one.max(other)
}

impl TypedIn {
    fn told_by(events: &[OutputEvent], field: Option<Id>) -> Option<Self> {
        let field = field?;
        let is_entered = |event: &&OutputEvent| {
            matches!(event, OutputEvent::FocusGained(_) | OutputEvent::Clicked(_))
                && event.widget_info().current_text_value.is_some()
        };

        events
            .iter()
            .rfind(is_entered)
            .into_iter()
            .chain(events.iter().rev())
            .find_map(|event| event.widget_info().current_text_value.clone())
            .map(|says| Self { field, says })
    }

    fn remembered_by(context: &Context, field: Id) -> Option<Self> {
        let mut undoer = TextEditState::load(context, field)?.undoer();

        if undoer.is_in_flux() {
            return None;
        }

        let nothing_that_was_typed = (CCursorRange::default(), NO_TEXT_SAYS.to_owned());

        undoer.undo(&nothing_that_was_typed).map(|(_, says)| Self {
            field,
            says: says.clone(),
        })
    }

    fn around(&self, context: &Context, focused: Option<Id>) -> Option<Surrounding> {
        let chosen = TextEditState::load(context, self.field)
            .filter(|_| focused == Some(self.field))?
            .cursor
            .char_range()?;
        let byte_at = |letter: usize| {
            self.says
                .char_indices()
                .map(|(at, _)| at)
                .chain([self.says.len()])
                .nth(letter)
        };

        Some(Surrounding::of(
            &self.says,
            byte_at(chosen.primary.index.0)?,
            byte_at(chosen.secondary.index.0)?,
        ))
    }
}

fn writing_of(
    ime: &IMEOutput,
    around: Option<Surrounding>,
    pixels_a_point: f32,
) -> Option<Writing> {
    if ime.should_interrupt_composition {
        return None;
    }

    let caret = ime.cursor_rect * pixels_a_point;

    caret.is_finite().then(|| Writing {
        caret: Position {
            x: f64::from(caret.min.x),
            y: f64::from(caret.min.y),
        },
        high: f64::from(caret.height()),
        is_of_lines: false,
        is_secret: ime.purpose == IMEPurpose::Password,
        around: around.filter(|_| ime.purpose != IMEPurpose::Password),
    })
}

fn titled(mut told: TreeUpdate) -> TreeUpdate {
    let root = accesskit_root_id().accesskit_id();

    if let Some((_, window)) = told.nodes.iter_mut().find(|(id, _)| *id == root) {
        window.set_label(TITLE);
        window.set_language(LANGUAGE);
    }

    for (_, node) in &mut told.nodes {
        if node.role() == Role::Unknown && node.label().is_none() {
            node.set_hidden();
        }

        if node.role() == Role::ScrollBar && node.label().is_none() {
            node.set_label(SCROLLS);
        }
    }

    told
}

fn asks_for_a_menu(key: egui::Key, held: egui::Modifiers) -> bool {
    key == egui::Key::Menu || key == egui::Key::F10 && held.shift_only()
}

impl Default for Face {
    fn default() -> Self {
        let context = Context::default();

        look::dressed(&context);

        Self {
            context,
            modifiers: egui::Modifiers::NONE,
            pointer: Pos2::ZERO,
            held: Vec::new(),
            pen: AtHand::default(),
            on_an_edge: None,
            steers: None,
            copied: None,
            selected: None,
            asks_to_paste: false,
            asks_to_paste_the_selection: false,
            middle_pressed_at: None,
            typed_in: None,
            writes_at: None,
            tells: None,
            pointer_is_elsewhere: false,
            was_stood_on: None,
            seconds: 0.0,
            focused: true,
            sheets: None,
            copies: BTreeMap::new(),
            let_go: Vec::new(),
            #[cfg(test)]
            said: Vec::new(),
            #[cfg(test)]
            cut_short: Vec::new(),
            #[cfg(test)]
            covered: Vec::new(),
            #[cfg(test)]
            textures: std::collections::BTreeSet::new(),
            corners: Vec::new(),
            indices: Vec::new(),
            pieces: Vec::new(),
        }
    }
}

impl Face {
    pub fn is_typed_in(&self) -> bool {
        self.context.text_edit_focused()
    }

    pub const fn take_what_is_told(&mut self) -> Option<TreeUpdate> {
        self.tells.take()
    }

    pub const fn take_what_was_copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    pub const fn take_what_was_selected(&mut self) -> Option<String> {
        self.selected.take()
    }

    pub fn takes_the_wish_to_paste(&mut self) -> bool {
        mem::take(&mut self.asks_to_paste)
    }

    pub fn takes_the_wish_to_paste_the_selection(&mut self) -> bool {
        mem::take(&mut self.asks_to_paste_the_selection)
    }

    pub fn writes_at(&self) -> Option<Writing> {
        self.writes_at.clone()
    }

    pub const fn take_the_steer(&mut self) -> Option<Steer> {
        self.steers.take()
    }

    pub fn drawn(
        &mut self,
        around: &Around<'_>,
        hears_keys: bool,
        ui: impl FnMut(&mut Ui),
    ) -> Result<Cursor> {
        let pixels_a_point = 1.0 / around.points_a_pixel;

        self.seconds += around.passed.as_secs_f64();

        for gone in self.let_go.drain(..) {
            self.copies.remove(&gone);

            if let Some(sheets) = &mut self.sheets {
                sheets.let_go(gone);
            }
        }

        aloud::is_read_from_now(&self.context, around.asked_aloud.is_some());
        keys_are_capped(&self.context, &around.caps);

        let mut input = self.input(around, hears_keys);

        input
            .viewports
            .entry(input.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(pixels_a_point);
        self.context.set_zoom_factor(1.0);
        look::fitted(&self.context, pixels_a_point);
        self.pen.is_told(&self.context);

        let mut output = {
            let _laying = span("lay the panes");

            self.context.run_ui(input, ui)
        };

        self.tells = output.platform_output.accesskit_update.take().map(titled);

        let focused = self.context.memory(egui::Memory::focused);
        let told = TypedIn::told_by(&output.platform_output.events, focused);

        self.typed_in = told
            .or(self
                .typed_in
                .take()
                .filter(|typed_in| focused == Some(typed_in.field)))
            .or_else(|| TypedIn::remembered_by(&self.context, focused?));
        self.writes_at = output.platform_output.ime.as_ref().and_then(|ime| {
            let around = self
                .typed_in
                .as_ref()
                .and_then(|typed_in| typed_in.around(&self.context, focused));

            writing_of(ime, around, pixels_a_point)
        });

        for command in output.platform_output.commands {
            match command {
                OutputCommand::CopyText(text) => self.copied = Some(text),
                OutputCommand::TextSelectionSettled(text) => self.selected = Some(text),
                OutputCommand::OpenUrl(_) | OutputCommand::CopyImage(_) => {}
            }
        }

        #[cfg(test)]
        {
            self.said = said_in(&output.shapes);
            self.cut_short = cut_short_in(&output.shapes);
            self.covered = covered_by(&output.shapes);
            self.said.extend(self.context.data_mut(|data| {
                mem::take(&mut data.get_temp_mut_or_default::<look::Named>(Id::NULL).0)
            }));
        }

        let _drawing = span("draw the panes");
        let changed = mem::take(&mut output.textures_delta.set);
        let freed = mem::take(&mut output.textures_delta.free);

        self.let_go.extend(freed.into_iter().map(sheet_of));

        for (texture, deltas) in changed {
            for delta in deltas {
                let ImageData::Color(image) = delta.image;

                self.copy(
                    sheet_of(texture),
                    delta.pos,
                    image.resolution(),
                    image.pixels(),
                );
            }

            self.put(around, sheet_of(texture))?;
        }

        let primitives = self
            .context
            .clone()
            .tessellate(output.shapes, pixels_a_point);

        #[cfg(test)]
        {
            self.textures = primitives
                .iter()
                .filter_map(|clipped| match &clipped.primitive {
                    Primitive::Mesh(mesh) => Some(mesh.texture_id),
                    Primitive::Callback(_) | Primitive::Clear(_) => None,
                })
                .collect();
        }

        self.lay(primitives, pixels_a_point, around.size);

        Ok(self.on_an_edge.map_or_else(
            || cursor_of(output.platform_output.cursor_icon),
            Edge::cursor,
        ))
    }

    fn input(&mut self, around: &Around<'_>, hears_keys: bool) -> RawInput {
        let points = around.points_a_pixel;
        let window = vec2(around.size.width as f32, around.size.height as f32) * points;
        let resizes = around.framing.is_resized_by_its_edges();
        let mut events = Vec::with_capacity(around.events.len());

        if !resizes {
            self.on_an_edge = None;
        }

        if let Some(text) = &around.pasted {
            events.push(Heard::Paste(text.clone()));
        }

        if let Some(text) = around
            .pasted_from_the_selection
            .as_ref()
            .filter(|text| !text.is_empty())
            && let Some(pos) = self.middle_pressed_at.take()
        {
            events.push(Heard::MiddleClickPaste {
                pos,
                text: text.clone(),
            });
        }

        if let Some(asked) = &around.asked_aloud {
            events.extend(asked.iter().cloned().map(Heard::AccessKitActionRequest));
        }

        self.goes_back_to_what_was_stood_on(&mut events);

        for event in around.events {
            self.pen.hear(event);

            match *event {
                Event::Focused(focused) => {
                    self.focused = focused;
                    events.push(Heard::WindowFocused(focused));
                }

                Event::Modified(held) => {
                    self.modifiers = modifiers_of(held);
                    events.push(Heard::ModifiersChanged(self.modifiers));
                }

                Event::PointerEntered { at } | Event::PointerMoved { to: at } => {
                    self.pointer = Pos2::new(at.x as f32 * points, at.y as f32 * points);
                    self.on_an_edge = (resizes && self.held.is_empty())
                        .then(|| edge_at(window, self.pointer))
                        .flatten();

                    events.push(match self.on_an_edge {
                        Some(_) => Heard::PointerGone,
                        None => Heard::PointerMoved(self.pointer),
                    });
                }

                Event::PointerLeft => {
                    self.on_an_edge = None;
                    events.push(Heard::PointerGone);
                }

                Event::PointerButton {
                    button,
                    press: Press::Pressed,
                } if self.on_an_edge.is_some() => {
                    if let (Button::Left, Some(edge)) = (button, self.on_an_edge) {
                        self.steers = Some(Steer::Resize(edge));
                    }
                }

                Event::PointerPushed { by } => {
                    events.push(Heard::MouseMoved(vec2(by.x as f32, by.y as f32)));
                }

                Event::PointerButton { button, press } => {
                    self.held.retain(|held| *held != button);

                    if press == Press::Pressed {
                        self.held.push(button);
                    }

                    if press == Press::Pressed && button == Button::Middle {
                        self.asks_to_paste_the_selection = true;
                        self.middle_pressed_at = Some(self.pointer);
                    }

                    if let Some(button) = button_of(button) {
                        events.push(Heard::PointerButton {
                            pos: self.pointer,
                            button,
                            pressed: press == Press::Pressed,
                            modifiers: self.modifiers,
                        });
                    }
                }

                Event::Scrolled(scroll) => {
                    let by_notches = scroll.notches_right != 0.0 || scroll.notches_down != 0.0;

                    let (unit, right, down, source) = if by_notches {
                        (
                            MouseWheelUnit::Line,
                            scroll.notches_right as f32 * LINES_A_NOTCH,
                            scroll.notches_down as f32 * LINES_A_NOTCH,
                            MouseWheelSource::Wheel,
                        )
                    } else {
                        (
                            MouseWheelUnit::Point,
                            scroll.pixels_right as f32 * points,
                            scroll.pixels_down as f32 * points,
                            MouseWheelSource::Unknown,
                        )
                    };

                    events.push(Heard::MouseWheel {
                        unit,
                        delta: vec2(-right, -down),
                        phase: TouchPhase::Move,
                        source,
                        modifiers: self.modifiers,
                    });
                }

                Event::Typed { what } if hears_keys && !what.is_control() => {
                    events.push(Heard::Text(what.to_string()));
                }

                Event::TakenBack { before, after } if hears_keys => {
                    events.push(Heard::Ime(ImeEvent::DeleteSurrounding {
                        before_chars: before,
                        after_chars: after,
                    }));
                }

                Event::Written { ref says } if hears_keys => {
                    events.push(Heard::Ime(ImeEvent::Commit(says.clone())));
                }

                Event::Composing { ref says, caret } if hears_keys => {
                    events.push(Heard::Ime(ImeEvent::Preedit {
                        text: says.clone(),
                        active_range_chars: caret.map(|bytes| letters_of(says, bytes)),
                    }));
                }

                Event::Key { key, press } => {
                    if hears_keys || press == Press::Released {
                        self.key(key, press == Press::Pressed, false, around, &mut events);
                    }
                }

                Event::KeyRepeated { key } if hears_keys => {
                    self.key(key, true, true, around, &mut events);
                }

                _ => {}
            }
        }

        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, window)),
            max_texture_side: Some(MOST_ACROSS_A_SHEET),
            time: Some(self.seconds),
            predicted_dt: around.passed.as_secs_f32().max(1.0 / 1000.0),
            events,
            focused: self.focused,
            ..RawInput::default()
        }
    }

    fn goes_back_to_what_was_stood_on(&mut self, events: &mut Vec<Heard>) {
        if mem::take(&mut self.pointer_is_elsewhere) {
            events.push(Heard::PointerMoved(self.pointer));

            return;
        }

        if Popup::is_any_open(&self.context) {
            return;
        }

        if let Some(id) = self.was_stood_on.take() {
            self.context.memory_mut(|memory| {
                if memory.focused().is_none() {
                    memory.request_focus(id);
                }
            });
        }
    }

    fn asks_for_the_menu_of_what_is_stood_on(&mut self, events: &mut Vec<Heard>) {
        let stood_on = self
            .context
            .memory(|memory| memory.focused())
            .and_then(|id| Some((id, aloud::where_one_stands(&self.context, id)?)));
        let Some((id, at)) = stood_on else {
            return;
        };
        let pressed = |pressed| Heard::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };

        events.extend([Heard::PointerMoved(at), pressed(true), pressed(false)]);
        self.context.memory_mut(|memory| memory.surrender_focus(id));
        self.was_stood_on = Some(id);
        self.pointer_is_elsewhere = true;
    }

    fn key(
        &mut self,
        key: Key,
        pressed: bool,
        repeat: bool,
        around: &Around<'_>,
        events: &mut Vec<Heard>,
    ) {
        let Some(heard) = key_of(key, around.spells) else {
            return;
        };

        if asks_for_a_menu(heard, self.modifiers) {
            if pressed {
                self.asks_for_the_menu_of_what_is_stood_on(events);
            }

            return;
        }

        if pressed && self.modifiers.command && !self.modifiers.alt {
            match heard {
                egui::Key::C => events.push(Heard::Copy),
                egui::Key::X => events.push(Heard::Cut),
                egui::Key::V => self.asks_to_paste = true,
                _ => {}
            }
        }

        events.push(Heard::Key {
            key: heard,
            physical_key: egui::Key::from_name(&key.to_string()),
            pressed,
            repeat,
            modifiers: self.modifiers,
        });
    }

    fn copy(
        &mut self,
        sheet: SheetId,
        at: Option<[usize; 2]>,
        [width, height]: [usize; 2],
        pixels: &[egui::Color32],
    ) {
        let pixels = pixels.iter().map(egui::Color32::to_array);

        let Some([left, top]) = at else {
            self.copies.insert(
                sheet,
                Copied {
                    size: [width, height],
                    pixels: pixels.collect(),
                },
            );

            return;
        };
        let Some(copied) = self.copies.get_mut(&sheet) else {
            return;
        };
        let [across, _] = copied.size;
        let pixels = pixels.collect::<Vec<_>>();

        for (row, line) in pixels.chunks(width.max(1)).take(height).enumerate() {
            let start = (top + row) * across + left;

            if let Some(under) = copied.pixels.get_mut(start..start + width) {
                under.copy_from_slice(line);
            }
        }
    }

    fn put(&mut self, around: &Around<'_>, sheet: SheetId) -> Result<()> {
        let Some(copied) = self.copies.get(&sheet) else {
            return Ok(());
        };
        let [width, height] = copied.size.map(|side| side as u32);

        self.sheets
            .get_or_insert_with(|| Sheets::new(around.gpu))
            .put(sheet, Size { width, height }, &copied.pixels)
            .map_err(|source| Error::Drawing { source })
    }

    fn lay(&mut self, drawn: Vec<egui::ClippedPrimitive>, pixels_a_point: f32, size: Size) {
        self.corners.clear();
        self.indices.clear();
        self.pieces.clear();

        let StandIn(standing) = self
            .context
            .data_mut(|data| data.remove_temp::<StandIn>(Id::NULL))
            .unwrap_or_default();

        for one in drawn {
            let Primitive::Mesh(mesh) = one.primitive else {
                continue;
            };
            let within = pixels_of(one.clip_rect, pixels_a_point, size);
            let shows = shown_by(mesh.texture_id);
            let is_there = match &shows {
                Shows::Sheet(sheet) => self.copies.contains_key(sheet),
                Shows::Eye(_) => true,
            };

            if within.is_empty() || mesh.indices.is_empty() || !is_there {
                continue;
            }

            let first_corner = self.corners.len() as u32;
            let first_index = self.indices.len() as u32;

            self.corners.extend(mesh.vertices.iter().map(|vertex| {
                let [red, green, blue, seen] = vertex.color.to_array();

                Corner {
                    at: [vertex.pos.x * pixels_a_point, vertex.pos.y * pixels_a_point],
                    within: [vertex.uv.x, vertex.uv.y],
                    colour: [
                        f32::from(red) * A_PART_OF_WHITE,
                        f32::from(green) * A_PART_OF_WHITE,
                        f32::from(blue) * A_PART_OF_WHITE,
                        f32::from(seen) * A_PART_OF_WHITE,
                    ],
                }
            }));
            self.indices
                .extend(mesh.indices.iter().map(|index| first_corner + index));
            self.pieces.push(Piece {
                first_index,
                indices: mesh.indices.len() as u32,
                shows,
                within,
                stands: standing.get(&key_of_a_rect(one.clip_rect)).copied(),
            });
        }
    }

    pub fn overlay(&self) -> Option<Overlay<'_>> {
        Some(Overlay {
            corners: &self.corners,
            indices: &self.indices,
            pieces: &self.pieces,
            sheets: self.sheets.as_ref()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, time::Duration};

    use egui::{Rect, pos2};
    use laurus_color::ImageDescription;
    use laurus_platform::{
        Button, Caps, Event, Framing, Key, Modifiers, Position, Press, Size, Surrounding, Writing,
    };
    use laurus_runtime::{Around, Gpu};

    use super::{Face, key_of, key_of_a_rect, letters_of, pixels_of, told_apart_as};
    use crate::device::a_device;

    fn writes_in_a_field(
        face: &mut Face,
        gpu: &Gpu,
        events: &[Event],
        text: &mut String,
    ) -> Option<Writing> {
        in_a_field(face, gpu, events, None, text, false);

        face.writes_at()
    }

    fn in_a_field(
        face: &mut Face,
        gpu: &Gpu,
        events: &[Event],
        pasted_from_the_selection: Option<&str>,
        text: &mut String,
        is_secret: bool,
    ) {
        let around = Around {
            gpu,
            timed: &[],
            account: None,
            told: None,
            culled: None,
            rays: None,
            events,
            size: Size {
                width: 600,
                height: 400,
            },
            framing: Framing::default(),
            points_a_pixel: 0.5,
            display: ImageDescription::UNDESCRIBED,
            passed: Duration::from_millis(16),
            opens_for: None,
            spells: &|_| None,
            caps: Caps::default(),
            pasted: None,
            pasted_from_the_selection: pasted_from_the_selection.map(str::to_owned),
            picture_pasted: None,
            asked_aloud: None,
            wired: &[],
            pads: &[],
            desk: None,
            watched: None,
        };

        face.drawn(&around, true, |ui| {
            let edit = egui::TextEdit::singleline(text).password(is_secret);

            ui.add(edit).request_focus();
        })
        .expect("it is drawn");
    }

    fn composing(says: &str, caret: usize) -> Event {
        Event::Composing {
            says: says.to_owned(),
            caret: Some([caret; 2]),
        }
    }

    #[test]
    fn a_field_takes_what_is_composed_and_what_is_written_of_it() {
        let Some(gpu) = a_device() else {
            return;
        };

        let mut face = Face::default();
        let mut text = "a".to_owned();

        let mut writes = |events: &[Event]| {
            let at = writes_in_a_field(&mut face, &gpu, events, &mut text);

            (text.clone(), at)
        };

        writes(&[]);

        let (_, begins) = writes(&[]);
        let (composed, goes_on) = writes(&[composing("にほ", 6)]);
        let (written, _) = writes(&[
            Event::Written {
                says: "日本".to_owned(),
            },
            composing("", 0),
        ]);
        let (again, _) = writes(&[composing("x", 1)]);
        let (broken_off, _) = writes(&[composing("", 0)]);

        let begins = begins.expect("it is typed in");
        let goes_on = goes_on.expect("it is typed in still");

        assert!(begins.high > 20.0, "{begins:?} is in pixels");
        assert!(!begins.is_secret);
        assert!(goes_on.caret.x > begins.caret.x);
        assert_eq!(composed, "aにほ");
        assert_eq!(written, "a日本");
        assert_eq!(again, "a日本x");
        assert_eq!(broken_off, "a日本");
    }

    #[test]
    fn a_field_says_what_is_around_its_caret_and_lets_an_input_method_take_letters_back() {
        let Some(gpu) = a_device() else {
            return;
        };

        let mut face = Face::default();
        let mut text = "にほん".to_owned();

        let mut around = |events: &[Event]| {
            let at = writes_in_a_field(&mut face, &gpu, events, &mut text);

            (text.clone(), at.and_then(|at| at.around))
        };

        around(&[]);
        around(&[]);

        let ends = Event::Key {
            key: Key::End,
            press: Press::Pressed,
        };

        assert_eq!(
            around(&[ends]),
            ("にほん".to_owned(), Some(Surrounding::of("にほん", 9, 9)))
        );

        let writes = [
            Event::TakenBack {
                before: 2,
                after: 0,
            },
            Event::Written {
                says: "本".to_owned(),
            },
        ];

        assert_eq!(
            around(&writes),
            ("に本".to_owned(), Some(Surrounding::of("に本", 6, 6)))
        );
    }

    #[test]
    fn a_password_is_told_to_no_input_method() {
        let Some((face, ..)) = chooses_all_in_a_field(true) else {
            return;
        };
        let writes = face.writes_at().expect("it is typed in");

        assert!(writes.is_secret);
        assert_eq!(writes.around, None);
    }

    const CONTROL: Modifiers = Modifiers {
        shift: false,
        control: true,
        alt: false,
        logo: false,
    };

    fn chooses_all_in_a_field(is_secret: bool) -> Option<(Face, Gpu, String)> {
        let gpu = a_device()?;
        let mut face = Face::default();
        let mut text = "one two three".to_owned();

        for events in [
            vec![],
            vec![
                Event::Modified(CONTROL),
                Event::Key {
                    key: Key::KeyA,
                    press: Press::Pressed,
                },
            ],
            vec![],
        ] {
            in_a_field(&mut face, &gpu, &events, None, &mut text, is_secret);
        }

        Some((face, gpu, text))
    }

    #[test]
    fn what_is_chosen_in_a_field_is_offered_as_the_selection_and_a_secret_never_is() {
        let Some((mut face, ..)) = chooses_all_in_a_field(false) else {
            return;
        };

        assert_eq!(
            face.take_what_was_selected().as_deref(),
            Some("one two three")
        );
        assert_eq!(face.take_what_was_selected(), None);

        let Some((mut secret, ..)) = chooses_all_in_a_field(true) else {
            return;
        };

        assert_eq!(secret.take_what_was_selected(), None);
    }

    #[test]
    fn a_middle_press_asks_for_the_selection_and_it_comes_into_the_field_where_it_was_pressed() {
        let Some((mut face, gpu, mut text)) = chooses_all_in_a_field(false) else {
            return;
        };

        let at = Position { x: 24.0, y: 24.0 };
        let press = |press| Event::PointerButton {
            button: Button::Middle,
            press,
        };

        in_a_field(
            &mut face,
            &gpu,
            &[Event::PointerMoved { to: at }, press(Press::Pressed)],
            None,
            &mut text,
            false,
        );

        assert!(face.takes_the_wish_to_paste_the_selection());
        assert!(!face.takes_the_wish_to_paste_the_selection());
        assert_eq!(text, "one two three");

        in_a_field(
            &mut face,
            &gpu,
            &[press(Press::Released)],
            Some("[x]"),
            &mut text,
            false,
        );

        assert!(text.contains("[x]"));
        assert_eq!(text.replace("[x]", ""), "one two three");
    }

    #[test]
    fn a_caret_told_in_bytes_is_counted_in_letters_and_never_past_them() {
        assert_eq!(letters_of("にほ", [3, 6]), 1..2);
        assert_eq!(letters_of("にほ", [6, 0]), 0..2);
        assert_eq!(letters_of("にほ", [usize::MAX; 2]), 2..2);
    }

    #[test]
    fn a_shortcut_follows_the_letter_and_not_the_place_on_the_board() {
        let french = |key| match key {
            Key::KeyQ => Some('a'),
            Key::Digit1 => Some('&'),
            _ => None,
        };

        assert_eq!(key_of(Key::KeyQ, &french), Some(egui::Key::A));
        assert_eq!(key_of(Key::Digit1, &french), Some(egui::Key::Num1));
        assert_eq!(key_of(Key::Enter, &french), Some(egui::Key::Enter));
        assert_eq!(key_of(Key::F5, &french), Some(egui::Key::F5));
        assert_eq!(
            key_of(Key::BracketLeft, &french),
            Some(egui::Key::OpenBracket)
        );
    }

    #[test]
    fn what_stands_at_several_depths_in_one_rect_is_told_apart_and_covers_the_same_pixels() {
        let size = Size {
            width: 3000,
            height: 2000,
        };
        let within = Rect::from_min_max(pos2(400.0, 38.0), pos2(1600.0, 1012.0));

        let rects: Vec<Rect> = (0..300)
            .map(|number| told_apart_as(within, number))
            .collect();
        let keys: HashSet<[u32; 4]> = rects.iter().map(|rect| key_of_a_rect(*rect)).collect();

        assert_eq!(rects[0], within);
        assert_eq!(keys.len(), rects.len());
        assert!(
            rects
                .iter()
                .all(|rect| pixels_of(*rect, 1.5, size) == pixels_of(within, 1.5, size))
        );
    }

    #[test]
    fn a_rect_past_the_window_is_cut_to_it() {
        let size = Size {
            width: 100,
            height: 50,
        };
        let area = pixels_of(
            Rect::from_min_max(pos2(-4.0, 10.0), pos2(60.0, 30.0)),
            2.0,
            size,
        );

        assert_eq!(area.at, [0, 20]);
        assert_eq!(
            area.size,
            Size {
                width: 100,
                height: 30
            }
        );
        assert!(pixels_of(Rect::NOTHING, 1.0, size).is_empty());
    }
}
