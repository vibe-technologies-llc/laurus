use std::{
    collections::{BTreeMap, HashMap},
    mem,
};

use egui::{
    Context, CursorIcon, Event as Heard, Id, MouseWheelSource, MouseWheelUnit, OutputCommand,
    PointerButton, Pos2, RawInput, Rect, TextureId, TouchPhase, Ui,
    epaint::{ImageData, Primitive},
    vec2,
};
use laurus_platform::{Button, Cursor, Event, Key, Modifiers, Press, Size};
use laurus_render::{Area, Corner, Overlay, Piece, SheetId, Sheets, Standing};
use laurus_runtime::Around;

use crate::{
    error::{Error, Result},
    look,
};

const OF_SOMEONE_ELSE: u64 = 1 << 63;
const LINES_A_NOTCH: f32 = 3.0;
const MOST_ACROSS_A_SHEET: usize = 8192;

struct Copied {
    size: [usize; 2],
    pixels: Vec<[u8; 4]>,
}

#[derive(Clone, Default)]
struct StandIn(Vec<(Rect, Standing)>);

pub fn stands_in_the_world(context: &Context, within: Rect, standing: Standing) {
    context.data_mut(|data| {
        data.get_temp_mut_or_default::<StandIn>(Id::NULL)
            .0
            .push((within, standing));
    });
}

const fn key_of_a_rect(rect: Rect) -> [u32; 4] {
    [
        rect.min.x.to_bits(),
        rect.min.y.to_bits(),
        rect.max.x.to_bits(),
        rect.max.y.to_bits(),
    ]
}

pub struct Face {
    context: Context,
    modifiers: egui::Modifiers,
    pointer: Pos2,
    copied: Option<String>,
    pub asks_to_paste: bool,
    seconds: f64,
    focused: bool,
    sheets: Option<Sheets>,
    copies: BTreeMap<SheetId, Copied>,
    let_go: Vec<SheetId>,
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

impl Default for Face {
    fn default() -> Self {
        let context = Context::default();

        look::dressed(&context);

        Self {
            context,
            modifiers: egui::Modifiers::NONE,
            pointer: Pos2::ZERO,
            copied: None,
            asks_to_paste: false,
            seconds: 0.0,
            focused: true,
            sheets: None,
            copies: BTreeMap::new(),
            let_go: Vec::new(),
            corners: Vec::new(),
            indices: Vec::new(),
            pieces: Vec::new(),
        }
    }
}

impl Face {
    pub fn wants_the_keyboard(&self) -> bool {
        self.context.egui_wants_keyboard_input()
    }

    pub const fn take_what_was_copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    pub fn takes_the_wish_to_paste(&mut self) -> bool {
        mem::take(&mut self.asks_to_paste)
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

        let mut input = self.input(around, hears_keys);

        input
            .viewports
            .entry(input.viewport_id)
            .or_default()
            .native_pixels_per_point = Some(pixels_a_point);
        self.context.set_zoom_factor(1.0);

        let mut output = self.context.run_ui(input, ui);

        for command in output.platform_output.commands {
            match command {
                OutputCommand::CopyText(text) => self.copied = Some(text),
                OutputCommand::OpenUrl(_)
                | OutputCommand::CopyImage(_)
                | OutputCommand::TextSelectionSettled(_) => {}
            }
        }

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

        self.lay(
            self.context
                .clone()
                .tessellate(output.shapes, pixels_a_point),
            pixels_a_point,
            around.size,
        );

        Ok(cursor_of(output.platform_output.cursor_icon))
    }

    fn input(&mut self, around: &Around<'_>, hears_keys: bool) -> RawInput {
        let points = around.points_a_pixel;
        let mut events = Vec::with_capacity(around.events.len());

        if let Some(text) = &around.pasted {
            events.push(Heard::Paste(text.clone()));
        }

        for event in around.events {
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
                    events.push(Heard::PointerMoved(self.pointer));
                }

                Event::PointerLeft => events.push(Heard::PointerGone),

                Event::PointerPushed { by } => {
                    events.push(Heard::MouseMoved(vec2(by.x as f32, by.y as f32)));
                }

                Event::PointerButton { button, press } => {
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
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(around.size.width as f32, around.size.height as f32) * points,
            )),
            max_texture_side: Some(MOST_ACROSS_A_SHEET),
            time: Some(self.seconds),
            predicted_dt: around.passed.as_secs_f32().max(1.0 / 1000.0),
            events,
            focused: self.focused,
            ..RawInput::default()
        }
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

        let standing: HashMap<[u32; 4], Standing> = self
            .context
            .data_mut(|data| data.remove_temp::<StandIn>(Id::NULL))
            .unwrap_or_default()
            .0
            .into_iter()
            .map(|(within, standing)| (key_of_a_rect(within), standing))
            .collect();

        for one in drawn {
            let Primitive::Mesh(mesh) = one.primitive else {
                continue;
            };
            let within = pixels_of(one.clip_rect, pixels_a_point, size);
            let sheet = sheet_of(mesh.texture_id);

            if within.is_empty() || mesh.indices.is_empty() || !self.copies.contains_key(&sheet) {
                continue;
            }

            let first_corner = self.corners.len() as u32;
            let first_index = self.indices.len() as u32;

            self.corners
                .extend(mesh.vertices.iter().map(|vertex| Corner {
                    at: [vertex.pos.x * pixels_a_point, vertex.pos.y * pixels_a_point],
                    within: [vertex.uv.x, vertex.uv.y],
                    colour: vertex.color.to_array(),
                }));
            self.indices
                .extend(mesh.indices.iter().map(|index| first_corner + index));
            self.pieces.push(Piece {
                first_index,
                indices: mesh.indices.len() as u32,
                sheet,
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
    use egui::{Rect, pos2};
    use laurus_platform::{Key, Size};

    use super::{key_of, pixels_of};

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
