use std::collections::{BTreeMap, BTreeSet};

use laurus_platform::{
    Event, PadId, PadModel, PadPart, PadState, Press, Toward, Way, Wire, Wiring,
};

use crate::layout::Reach;

const IS_STRUCK_FROM: f32 = 0.6;
const IS_LET_GO_UNDER: f32 = 0.4;
const IS_PRESSED_FROM: f32 = 0.5;
const WAYS: [Toward; 2] = [Toward::Less, Toward::More];

#[derive(Debug)]
pub struct Wires {
    pad: PadId,
    model: PadModel,
    wiring: Wiring,
    reaches: BTreeMap<u16, Reach>,
    held: BTreeSet<Wire>,
    pressed: BTreeSet<u16>,
    leans: BTreeMap<u16, f32>,
}

fn on_its_way(off_the_middle: f32, toward: Toward) -> f32 {
    match toward {
        Toward::Less => -off_the_middle,
        Toward::More => off_the_middle,
    }
}

impl Wires {
    pub fn of(
        (pad, model): (PadId, PadModel),
        wiring: Wiring,
        axes: &BTreeMap<u16, (Reach, i32)>,
        held: impl IntoIterator<Item = u16>,
    ) -> Self {
        let mut wires = Self {
            pad,
            model,
            wiring,
            reaches: axes
                .iter()
                .map(|(axis, (reach, _))| (*axis, *reach))
                .collect(),
            held: held
                .into_iter()
                .map(|number| Wire::Button { number })
                .collect(),
            pressed: BTreeSet::new(),
            leans: BTreeMap::new(),
        };

        for (axis, (_, value)) in axes {
            wires.lean(*axis, *value, &mut Vec::new());
        }

        wires.leans.clear();

        wires
    }

    fn says(&self, wire: Wire, press: Press) -> Event {
        Event::PadWired {
            pad: self.pad,
            model: self.model,
            wire,
            press,
        }
    }

    pub fn press(&mut self, number: u16, is_down: bool, events: &mut Vec<Event>) {
        let wire = Wire::Button { number };

        if is_down {
            self.pressed.insert(number);

            if self.held.insert(wire) {
                events.push(self.says(wire, Press::Pressed));
            }
        } else {
            self.pressed.remove(&number);

            if self.held.remove(&wire) {
                events.push(self.says(wire, Press::Released));
            }
        }
    }

    pub fn lean(&mut self, number: u16, value: i32, events: &mut Vec<Event>) {
        let Some(reach) = self.reaches.get(&number) else {
            return;
        };
        let off_the_middle = reach.off_the_middle(value);

        self.leans.insert(number, off_the_middle);

        for toward in WAYS {
            let by = on_its_way(off_the_middle, toward);
            let wire = Wire::Axis { number, toward };

            if by >= IS_STRUCK_FROM && self.held.insert(wire) {
                events.push(self.says(wire, Press::Pressed));
            } else if by < IS_LET_GO_UNDER && self.held.remove(&wire) {
                events.push(self.says(wire, Press::Released));
            }
        }
    }

    fn gives(&self, wire: Wire) -> f32 {
        match wire {
            Wire::Button { number } => f32::from(u8::from(self.pressed.contains(&number))),

            Wire::Axis { number, toward } => self
                .leans
                .get(&number)
                .map_or(0.0, |lean| on_its_way(*lean, toward).max(0.0)),
        }
    }

    fn is_shared(&self, number: u16, toward: Toward) -> bool {
        let other = Wire::Axis {
            number,
            toward: toward.opposite(),
        };

        self.wiring.values().any(|wire| *wire == other)
    }

    fn pulled(&self, wire: Wire) -> f32 {
        match wire {
            Wire::Axis { number, toward } if !self.is_shared(number, toward) => self
                .leans
                .get(&number)
                .map_or(0.0, |lean| f32::midpoint(on_its_way(*lean, toward), 1.0)),

            wire => self.gives(wire),
        }
    }

    pub fn state(&self) -> PadState {
        let mut state = PadState::default();

        for (part, wire) in &self.wiring {
            match *part {
                PadPart::Button(button) => {
                    if self.gives(*wire) > IS_PRESSED_FROM {
                        state.held.insert(button);
                    }
                }

                PadPart::Trigger(side) => state.triggers[side.index()] = self.pulled(*wire),

                PadPart::Stick { side, way } => {
                    let stick = &mut state.sticks[side.index()];
                    let by = self.gives(*wire);

                    match way {
                        Way::Left => stick.right -= by,
                        Way::Right => stick.right += by,
                        Way::Down => stick.up -= by,
                        Way::Up => stick.up += by,
                    }
                }
            }
        }

        state
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{
        Event, Lean, PadButton, PadId, PadModel, PadPart, PadState, Press, Side, Toward, Way, Wire,
        Wiring,
    };

    use super::Wires;
    use crate::layout::Reach;

    const PAD: PadId = PadId(1);
    const MODEL: PadModel = PadModel {
        vendor: 0x0810,
        product: 0xe501,
        version: 0x0110,
    };
    const A_BYTE: Reach = Reach {
        least: 0,
        most: 255,
    };
    const ACROSS: u16 = 0;
    const PULLS: u16 = 5;
    const FIRST: u16 = 0x120;

    fn axis(number: u16, toward: Toward) -> Wire {
        Wire::Axis { number, toward }
    }

    fn wires(wiring: impl IntoIterator<Item = (PadPart, Wire)>) -> Wires {
        Wires::of(
            (PAD, MODEL),
            Wiring::from_iter(wiring),
            &[(ACROSS, (A_BYTE, 127)), (PULLS, (A_BYTE, 0))].into(),
            [],
        )
    }

    #[test]
    fn a_wire_is_said_once_as_it_is_struck_and_nothing_that_lay_so_is() {
        let mut wires = wires([]);
        let mut events = Vec::new();

        for value in [0, 4, 200, 255] {
            wires.lean(PULLS, value, &mut events);
        }

        wires.press(FIRST, true, &mut events);
        wires.press(FIRST, false, &mut events);
        wires.lean(ACROSS, 10, &mut events);

        let pressed: Vec<Wire> = events
            .iter()
            .filter_map(|event| match event {
                Event::PadWired {
                    pad: PAD,
                    model: MODEL,
                    wire,
                    press: Press::Pressed,
                } => Some(*wire),
                _ => None,
            })
            .collect();

        assert_eq!(
            pressed,
            [
                axis(PULLS, Toward::More),
                Wire::Button { number: FIRST },
                axis(ACROSS, Toward::Less),
            ]
        );
        assert_eq!(wires.state(), PadState::default());
    }

    #[test]
    fn a_pad_a_person_named_is_heard_as_they_named_it() {
        let stick = |way| PadPart::Stick {
            side: Side::Right,
            way,
        };

        let mut wires = wires([
            (
                PadPart::Button(PadButton::South),
                Wire::Button { number: FIRST },
            ),
            (PadPart::Trigger(Side::Left), axis(PULLS, Toward::More)),
            (stick(Way::Right), axis(ACROSS, Toward::More)),
            (stick(Way::Left), axis(ACROSS, Toward::Less)),
        ]);

        assert_eq!(wires.state().triggers, [0.0, 0.0]);

        wires.press(FIRST, true, &mut Vec::new());
        wires.lean(PULLS, 51, &mut Vec::new());
        wires.lean(ACROSS, 0, &mut Vec::new());

        let state = wires.state();

        assert_eq!(state.held, [PadButton::South].into());
        assert!((state.triggers[0] - 0.2).abs() < 1e-6);
        assert_eq!(
            state.sticks[1],
            Lean {
                right: -1.0,
                up: 0.0
            }
        );
    }

    #[test]
    fn two_triggers_on_one_axis_each_have_their_half_of_it() {
        let mut wires = wires([
            (PadPart::Trigger(Side::Left), axis(ACROSS, Toward::More)),
            (PadPart::Trigger(Side::Right), axis(ACROSS, Toward::Less)),
        ]);

        wires.lean(ACROSS, 127, &mut Vec::new());

        assert_eq!(wires.state().triggers, [0.0, 0.0]);

        wires.lean(ACROSS, 0, &mut Vec::new());

        assert_eq!(wires.state().triggers, [0.0, 1.0]);
    }
}
