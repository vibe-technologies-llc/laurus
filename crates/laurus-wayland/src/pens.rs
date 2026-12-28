use std::mem;

use laurus_platform::{Event, Lean, Pen, PenButton, PenEnd, Press, tilted_by};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop, event_created_child,
    protocol::{wl_seat::WlSeat, wl_surface::WlSurface},
};
use wayland_protocols::wp::{
    cursor_shape::v1::client::{
        wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
        wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
    },
    tablet::zv2::client::{
        zwp_tablet_manager_v2::ZwpTabletManagerV2,
        zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2,
        zwp_tablet_pad_group_v2::{self, ZwpTabletPadGroupV2},
        zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2,
        zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2,
        zwp_tablet_pad_v2::{self, ZwpTabletPadV2},
        zwp_tablet_seat_v2::{self, ZwpTabletSeatV2},
        zwp_tablet_tool_v2::{self, Capability, Type, ZwpTabletToolV2},
        zwp_tablet_v2::{self, ZwpTabletV2},
    },
};

use crate::{
    frame::painted::Part,
    keys::{BACK_BUTTON, LEFT_BUTTON, MIDDLE_BUTTON, RIGHT_BUTTON},
    pointers::{DrawnPointer, Pointed, Pointers},
    seats::{Owner, SeatName, Seated},
    state::State,
};

const LOWER_BUTTON: u32 = 0x14b;
const UPPER_BUTTON: u32 = 0x14c;
const THIRD_BUTTON: u32 = 0x149;
const HARDEST: f32 = 65535.0;
const MOST_TOOLS: usize = 64;
const MOST_STRUCK_IN_A_FRAME: usize = 32;
const MOST_BUTTONS_OF_A_TABLET: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Pen(PenEnd),
    Puck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    End,
    Button(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Struck {
    what: What,
    press: Press,
    serial: Option<u32>,
}

#[derive(Debug, Default)]
struct Coming {
    entered: Option<(u32, Option<WlSurface>)>,
    has_left: bool,
    at: Option<[f64; 2]>,
    pressure: Option<u32>,
    tilt: Option<Lean>,
    struck: Vec<Struck>,
}

struct Tool {
    tool: ZwpTabletToolV2,
    cursor: Option<WpCursorShapeDeviceV1>,
    drawn: Option<DrawnPointer>,
    kind: Kind,
    says_how_hard: bool,
    coming: Coming,
}

struct Near {
    tool: ZwpTabletToolV2,
    serial: u32,
    over: Option<Part>,
    pen: Pen,
    presses: f32,
    held: Vec<PenButton>,
}

#[derive(Default)]
pub struct Pens {
    seat: Option<ZwpTabletSeatV2>,
    tools: Vec<Tool>,
    near: Option<Near>,
    held_on_pads: Vec<(ZwpTabletPadV2, u32)>,
}

const fn button_of_a_pen(code: u32) -> Option<PenButton> {
    match code {
        LOWER_BUTTON => Some(PenButton::Lower),
        UPPER_BUTTON => Some(PenButton::Upper),
        THIRD_BUTTON => Some(PenButton::Third),
        _ => None,
    }
}

const fn as_of_a_mouse(what: What) -> u32 {
    match what {
        What::End => LEFT_BUTTON,
        What::Button(LOWER_BUTTON) => RIGHT_BUTTON,
        What::Button(UPPER_BUTTON) => MIDDLE_BUTTON,
        What::Button(THIRD_BUTTON) => BACK_BUTTON,
        What::Button(code) => code,
    }
}

fn how_hard(told: u32) -> f32 {
    (told as f32 / HARDEST).min(1.0)
}

impl Coming {
    fn is_struck(&mut self, struck: Struck) {
        if self.struck.len() < MOST_STRUCK_IN_A_FRAME {
            self.struck.push(struck);
        }
    }
}

impl Tool {
    fn goes_back(self) {
        if let Some(cursor) = self.cursor {
            cursor.destroy();
        }

        if let Some(drawn) = self.drawn {
            drawn.goes_back();
        }

        self.tool.destroy();
    }
}

impl Near {
    fn is_as_told(&mut self, coming: &Coming, kind: Kind, says_how_hard: bool) {
        self.presses = coming.pressure.map_or(self.presses, how_hard);
        self.pen.tilt = coming.tilt.unwrap_or(self.pen.tilt);

        for struck in &coming.struck {
            if struck.what == What::End {
                self.pen.touches = struck.press == Press::Pressed;
            }
        }

        if let Kind::Pen(end) = kind {
            self.pen.end = end;
        }

        self.pen.pressure = match (self.pen.touches, says_how_hard) {
            (false, _) => 0.0,
            (true, true) => self.presses,
            (true, false) => 1.0,
        };
    }
}

impl Pens {
    pub fn at(
        (name, seat): (SeatName, &WlSeat),
        manager: Option<&ZwpTabletManagerV2>,
        queue: &QueueHandle<State>,
    ) -> Self {
        Self {
            seat: manager.map(|manager| manager.get_tablet_seat(seat, queue, name)),
            ..Self::default()
        }
    }

    pub const fn is_over_the_window(&self) -> bool {
        matches!(self.near, Some(Near { over: None, .. }))
    }

    pub fn goes_back(self) {
        for tool in self.tools {
            tool.goes_back();
        }

        if let Some(seat) = self.seat {
            seat.destroy();
        }
    }

    fn has_come(&mut self, tool: ZwpTabletToolV2, cursor: Option<WpCursorShapeDeviceV1>) {
        if self.tools.len() < MOST_TOOLS {
            self.tools.push(Tool {
                tool,
                cursor,
                drawn: None,
                kind: Kind::Pen(PenEnd::Tip),
                says_how_hard: false,
                coming: Coming::default(),
            });
        } else {
            if let Some(cursor) = cursor {
                cursor.destroy();
            }

            tool.destroy();
        }
    }

    fn known(&mut self, tool: &ZwpTabletToolV2) -> Option<&mut Tool> {
        self.tools.iter_mut().find(|known| known.tool == *tool)
    }

    fn is_forgotten(&mut self, tool: &ZwpTabletToolV2) {
        let Some(at) = self.tools.iter().position(|known| known.tool == *tool) else {
            return;
        };

        self.tools.swap_remove(at).goes_back();
    }

    pub fn show(
        &mut self,
        shape: Shape,
        over_the_frame: bool,
        pointers: &Pointers,
        queue: &QueueHandle<State>,
    ) {
        let Some(near) = &self.near else {
            return;
        };
        let Some(tool) = self.tools.iter_mut().find(|known| known.tool == near.tool) else {
            return;
        };

        let is_drawn = !over_the_frame
            && near.over.is_none()
            && pointers.draws(
                &mut tool.drawn,
                (Pointed::Pen(&tool.tool), near.serial),
                queue,
            );

        if let Some(cursor) = tool.cursor.as_ref().filter(|_| !is_drawn) {
            cursor.set_shape(near.serial, shape);
        }
    }

    pub fn hide(&self) {
        if let Some(near) = &self.near {
            near.tool.set_cursor(near.serial, None, 0, 0);
        }
    }

    fn is_struck_on(&mut self, pad: &ZwpTabletPadV2, number: u32, press: Press) -> bool {
        let before = self.held_on_pads.len();

        self.held_on_pads
            .retain(|held| held.0 != *pad || held.1 != number);

        let was_held = self.held_on_pads.len() < before;

        match press {
            Press::Pressed => {
                self.held_on_pads.push((pad.clone(), number));

                !was_held
            }

            Press::Released => was_held,
        }
    }

    pub fn lets_every_pad_go(&mut self, events: &mut Vec<Event>) {
        for (pad, number) in mem::take(&mut self.held_on_pads) {
            pad.destroy();
            events.push(Event::TabletButton {
                number,
                press: Press::Released,
            });
        }
    }

    fn lets_go_of(&mut self, pad: &ZwpTabletPadV2, events: &mut Vec<Event>) {
        self.held_on_pads.retain(|(held, number)| {
            let stays = held != pad;

            if !stays {
                events.push(Event::TabletButton {
                    number: *number,
                    press: Press::Released,
                });
            }

            stays
        });
    }
}

impl State {
    fn a_tool_did(&mut self, name: SeatName, tool: &ZwpTabletToolV2, time: u32) {
        let Some(Seated { pens, .. }) = self.seats.known(name) else {
            return;
        };
        let Some(known) = pens.known(tool) else {
            return;
        };

        let coming = mem::take(&mut known.coming);
        let (kind, says_how_hard) = (known.kind, known.says_how_hard);

        if let Some((serial, surface)) = &coming.entered
            && pens.near.is_none()
        {
            let over = surface
                .as_ref()
                .and_then(|surface| self.frame.as_ref().and_then(|frame| frame.part_of(surface)));

            pens.near = Some(Near {
                tool: tool.clone(),
                serial: *serial,
                over,
                pen: Pen::default(),
                presses: 0.0,
                held: Vec::new(),
            });
            self.show_the_cursor(name);
        }

        let Some(near) = self
            .seats
            .known(name)
            .and_then(|seated| seated.pens.near.as_mut())
            .filter(|near| near.tool == *tool)
        else {
            return;
        };

        near.is_as_told(&coming, kind, says_how_hard);

        if let Some(at) = coming.at {
            near.pen.at = self.scale.position_in_pixels(at[0], at[1]);
        }

        let (over, pen) = (near.over, near.pen);

        match (over, coming.at) {
            (Some(part), Some(at)) => self.moves_over_the_frame(name, part, at),
            (Some(_), None) => {}

            (None, at) => {
                if matches!(kind, Kind::Pen(_)) {
                    self.events.push(Event::PenMoved { to: pen });
                }

                if coming.entered.is_some() {
                    self.events.push(Event::PointerEntered { at: pen.at });
                } else if at.is_some() {
                    self.events.push(Event::PointerMoved { to: pen.at });
                }
            }
        }

        for struck in coming.struck {
            self.a_tool_struck(name, struck, time);
        }

        if coming.has_left {
            self.the_tool_leaves(name);
        }
    }

    fn a_tool_struck(&mut self, name: SeatName, struck: Struck, time: u32) {
        let Struck {
            what,
            press,
            serial,
        } = struck;

        if let What::Button(code) = what
            && let Some(button) = button_of_a_pen(code)
            && let Some(near) = self
                .seats
                .known(name)
                .and_then(|seated| seated.pens.near.as_mut())
                .filter(|near| near.over.is_none())
        {
            near.held.retain(|held| *held != button);

            if press == Press::Pressed {
                near.held.push(button);
            }

            self.events.push(Event::PenButton { button, press });
        }

        self.a_button_is_struck(name, (as_of_a_mouse(what), press), serial, time);
    }

    pub fn the_tool_leaves(&mut self, name: SeatName) {
        let Some(near) = self
            .seats
            .known(name)
            .and_then(|seated| seated.pens.near.take())
        else {
            return;
        };

        if near.over.is_some() {
            self.leaves_the_frame(name);

            return;
        }

        for button in near.held {
            self.events.push(Event::PenButton {
                button,
                press: Press::Released,
            });
        }

        self.events.push(Event::PenLeft);
        self.is_pointed_away_from(name);
    }

    fn a_tool_is_gone(&mut self, name: SeatName, tool: &ZwpTabletToolV2) {
        let is_near = self
            .seats
            .known(name)
            .and_then(|seated| seated.pens.near.as_ref())
            .is_some_and(|near| near.tool == *tool);

        if is_near {
            self.the_tool_leaves(name);
        }

        if let Some(seated) = self.seats.known(name) {
            seated.pens.is_forgotten(tool);
        }
    }
}

impl Dispatch<ZwpTabletSeatV2, SeatName> for State {
    event_created_child!(State, ZwpTabletSeatV2, [
        zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => (ZwpTabletV2, ()),
        zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => (ZwpTabletToolV2, Owner::default()),
        zwp_tablet_seat_v2::EVT_PAD_ADDED_OPCODE => (ZwpTabletPadV2, Owner::default()),
    ]);

    fn event(
        state: &mut Self,
        _: &ZwpTabletSeatV2,
        event: zwp_tablet_seat_v2::Event,
        name: &SeatName,
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        match event {
            zwp_tablet_seat_v2::Event::ToolAdded { id } => {
                Owner::is_told(&id, *name);

                let cursor =
                    state
                        .seats
                        .through
                        .shapes
                        .as_ref()
                        .map(|shapes: &WpCursorShapeManagerV1| {
                            shapes.get_tablet_tool_v2(&id, queue, ())
                        });

                if let Some(seated) = state.seats.known(*name) {
                    seated.pens.has_come(id, cursor);
                }
            }

            zwp_tablet_seat_v2::Event::PadAdded { id } => Owner::is_told(&id, *name),
            _ => {}
        }
    }
}

impl Dispatch<ZwpTabletToolV2, Owner> for State {
    fn event(
        state: &mut Self,
        tool: &ZwpTabletToolV2,
        event: zwp_tablet_tool_v2::Event,
        owner: &Owner,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(name) = owner.name() else {
            return;
        };

        match event {
            zwp_tablet_tool_v2::Event::Frame { time } => {
                return state.a_tool_did(name, tool, time);
            }

            zwp_tablet_tool_v2::Event::Removed => return state.a_tool_is_gone(name, tool),
            _ => {}
        }

        let Some(known) = state
            .seats
            .known(name)
            .and_then(|seated| seated.pens.known(tool))
        else {
            return;
        };
        let coming = &mut known.coming;

        match event {
            zwp_tablet_tool_v2::Event::Type {
                tool_type: WEnum::Value(is),
            } => {
                known.kind = match is {
                    Type::Eraser => Kind::Pen(PenEnd::Eraser),
                    Type::Mouse | Type::Lens => Kind::Puck,
                    _ => Kind::Pen(PenEnd::Tip),
                };
            }

            zwp_tablet_tool_v2::Event::Capability {
                capability: WEnum::Value(Capability::Pressure),
            } => known.says_how_hard = true,

            zwp_tablet_tool_v2::Event::ProximityIn {
                serial, surface, ..
            } => coming.entered = Some((serial, Some(surface))),

            zwp_tablet_tool_v2::Event::ProximityOut => coming.has_left = true,

            zwp_tablet_tool_v2::Event::Down { serial } => coming.is_struck(Struck {
                what: What::End,
                press: Press::Pressed,
                serial: Some(serial),
            }),

            zwp_tablet_tool_v2::Event::Up => coming.is_struck(Struck {
                what: What::End,
                press: Press::Released,
                serial: None,
            }),

            zwp_tablet_tool_v2::Event::Button {
                serial,
                button,
                state: WEnum::Value(is),
            } => coming.is_struck(Struck {
                what: What::Button(button),
                press: if is == zwp_tablet_tool_v2::ButtonState::Pressed {
                    Press::Pressed
                } else {
                    Press::Released
                },
                serial: Some(serial),
            }),

            zwp_tablet_tool_v2::Event::Motion { x, y } => coming.at = Some([x, y]),

            zwp_tablet_tool_v2::Event::Pressure { pressure } => coming.pressure = Some(pressure),

            zwp_tablet_tool_v2::Event::Tilt { tilt_x, tilt_y } => {
                coming.tilt = Some(tilted_by(tilt_x, tilt_y));
            }

            _ => {}
        }
    }
}

impl Dispatch<ZwpTabletV2, ()> for State {
    fn event(
        _: &mut Self,
        tablet: &ZwpTabletV2,
        event: zwp_tablet_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, zwp_tablet_v2::Event::Removed) {
            tablet.destroy();
        }
    }
}

impl Dispatch<ZwpTabletPadV2, Owner> for State {
    event_created_child!(State, ZwpTabletPadV2, [
        zwp_tablet_pad_v2::EVT_GROUP_OPCODE => (ZwpTabletPadGroupV2, ()),
    ]);

    fn event(
        state: &mut Self,
        pad: &ZwpTabletPadV2,
        event: zwp_tablet_pad_v2::Event,
        owner: &Owner,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(Seated { pens, .. }) = owner.name().and_then(|name| state.seats.known(name))
        else {
            return;
        };

        match event {
            zwp_tablet_pad_v2::Event::Button {
                button,
                state: WEnum::Value(is),
                ..
            } if button < MOST_BUTTONS_OF_A_TABLET => {
                let number = button + 1;
                let press = if is == zwp_tablet_pad_v2::ButtonState::Pressed {
                    Press::Pressed
                } else {
                    Press::Released
                };

                if pens.is_struck_on(pad, number, press) {
                    state.events.push(Event::TabletButton { number, press });
                }
            }

            zwp_tablet_pad_v2::Event::Leave { .. } => {
                pens.lets_go_of(pad, &mut state.events);
            }

            zwp_tablet_pad_v2::Event::Removed => {
                pens.lets_go_of(pad, &mut state.events);
                pad.destroy();
            }

            _ => {}
        }
    }
}

impl Dispatch<ZwpTabletPadGroupV2, ()> for State {
    event_created_child!(State, ZwpTabletPadGroupV2, [
        zwp_tablet_pad_group_v2::EVT_RING_OPCODE => (ZwpTabletPadRingV2, ()),
        zwp_tablet_pad_group_v2::EVT_STRIP_OPCODE => (ZwpTabletPadStripV2, ()),
        zwp_tablet_pad_group_v2::EVT_DIAL_OPCODE => (ZwpTabletPadDialV2, ()),
    ]);

    fn event(
        _: &mut Self,
        _: &ZwpTabletPadGroupV2,
        _: zwp_tablet_pad_group_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ZwpTabletManagerV2);
delegate_noop!(State: ignore ZwpTabletPadRingV2);
delegate_noop!(State: ignore ZwpTabletPadStripV2);
delegate_noop!(State: ignore ZwpTabletPadDialV2);

#[cfg(test)]
mod tests {
    use super::how_hard;

    #[test]
    fn how_hard_a_pen_is_pressed_is_a_part_of_the_hardest_whatever_is_told() {
        assert_eq!([0, 65535, u32::MAX].map(how_hard), [0.0, 1.0, 1.0]);
        assert!((how_hard(16384) - 0.25).abs() < 1e-3);
    }
}
