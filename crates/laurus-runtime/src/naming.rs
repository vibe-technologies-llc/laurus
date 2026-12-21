use std::collections::BTreeSet;

use laurus_input::{NamedPad, Source};
use laurus_platform::{Event, Key, PadButton, PadPart, Press, Side, Way, Wire, WiredPad, Wiring};

use crate::{settings::Change, speech::engine::EngineWords};

const fn button(button: PadButton) -> PadPart {
    PadPart::Button(button)
}

const fn stick(side: Side, way: Way) -> PadPart {
    PadPart::Stick { side, way }
}

const ASKED: [(PadPart, EngineWords); 21] = [
    (
        button(PadButton::South),
        EngineWords::by("engine.pad-asks.south"),
    ),
    (
        button(PadButton::East),
        EngineWords::by("engine.pad-asks.east"),
    ),
    (
        button(PadButton::West),
        EngineWords::by("engine.pad-asks.west"),
    ),
    (
        button(PadButton::North),
        EngineWords::by("engine.pad-asks.north"),
    ),
    (
        button(PadButton::LeftShoulder),
        EngineWords::by("engine.pad-asks.left-shoulder"),
    ),
    (
        button(PadButton::RightShoulder),
        EngineWords::by("engine.pad-asks.right-shoulder"),
    ),
    (
        PadPart::Trigger(Side::Left),
        EngineWords::by("engine.pad-asks.left-trigger"),
    ),
    (
        PadPart::Trigger(Side::Right),
        EngineWords::by("engine.pad-asks.right-trigger"),
    ),
    (
        button(PadButton::Back),
        EngineWords::by("engine.pad-asks.back"),
    ),
    (
        button(PadButton::Start),
        EngineWords::by("engine.pad-asks.start"),
    ),
    (
        button(PadButton::Guide),
        EngineWords::by("engine.pad-asks.guide"),
    ),
    (
        button(PadButton::LeftStick),
        EngineWords::by("engine.pad-asks.left-stick"),
    ),
    (
        button(PadButton::RightStick),
        EngineWords::by("engine.pad-asks.right-stick"),
    ),
    (button(PadButton::Up), EngineWords::by("engine.pad-asks.up")),
    (
        button(PadButton::Down),
        EngineWords::by("engine.pad-asks.down"),
    ),
    (
        button(PadButton::Left),
        EngineWords::by("engine.pad-asks.left"),
    ),
    (
        button(PadButton::Right),
        EngineWords::by("engine.pad-asks.right"),
    ),
    (
        stick(Side::Left, Way::Right),
        EngineWords::by("engine.pad-asks.left-stick-right"),
    ),
    (
        stick(Side::Left, Way::Up),
        EngineWords::by("engine.pad-asks.left-stick-up"),
    ),
    (
        stick(Side::Right, Way::Right),
        EngineWords::by("engine.pad-asks.right-stick-right"),
    ),
    (
        stick(Side::Right, Way::Up),
        EngineWords::by("engine.pad-asks.right-stick-up"),
    ),
];

pub const HOW_TO_GO_ON: EngineWords = EngineWords::by("engine.pads.how-to-go-on");

#[derive(Clone, Debug)]
pub struct Naming {
    pad: WiredPad,
    at: usize,
    wiring: Wiring,
    still_pressed: Option<Wire>,
    down: BTreeSet<Wire>,
    lay: BTreeSet<Wire>,
    rests: BTreeSet<Wire>,
}

#[derive(Clone, Debug)]
pub enum Heard {
    Nothing,
    AsksForTheNext,
    GivenUp,
    Named(Change),
}

fn opposite(wire: Wire) -> Option<Wire> {
    match wire {
        Wire::Button { .. } => None,

        Wire::Axis { number, toward } => Some(Wire::Axis {
            number,
            toward: toward.opposite(),
        }),
    }
}

const fn opposite_part(part: PadPart) -> Option<PadPart> {
    let PadPart::Stick { side, way } = part else {
        return None;
    };

    let way = match way {
        Way::Left => Way::Right,
        Way::Right => Way::Left,
        Way::Down => Way::Up,
        Way::Up => Way::Down,
    };

    Some(stick(side, way))
}

impl Naming {
    pub const fn of(pad: WiredPad) -> Self {
        Self {
            pad,
            at: 0,
            wiring: Wiring::new(),
            still_pressed: None,
            down: BTreeSet::new(),
            lay: BTreeSet::new(),
            rests: BTreeSet::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.pad.name
    }

    pub fn asks(&self) -> EngineWords {
        let last = ASKED.len() - 1;

        ASKED[self.at.min(last)].1
    }

    pub const fn step(&self) -> (usize, usize) {
        (self.at + 1, ASKED.len())
    }

    fn goes_on(&mut self) -> Heard {
        self.at += 1;

        if self.at < ASKED.len() {
            return Heard::AsksForTheNext;
        }

        if self.wiring.is_empty() {
            return Heard::GivenUp;
        }

        Heard::Named(Change::Wire(
            self.pad.model,
            Some(NamedPad {
                name: self.pad.name.clone(),
                wiring: self.wiring.clone(),
            }),
        ))
    }

    fn goes_back(&mut self) -> Heard {
        self.at = self.at.saturating_sub(1);
        self.still_pressed = None;

        if let Some((part, _)) = ASKED.get(self.at) {
            self.wiring.remove(part);

            if let Some(other) = opposite_part(*part) {
                self.wiring.remove(&other);
            }
        }

        Heard::AsksForTheNext
    }

    fn lets_go(&mut self, wire: Wire) {
        if !self.down.remove(&wire) {
            self.lay.insert(wire);
        }

        if self.still_pressed == Some(wire) {
            self.still_pressed = None;
        }
    }

    fn is_an_answer(&mut self, wire: Wire) -> bool {
        if let Some(other) = opposite(wire)
            && self.lay.remove(&other)
        {
            self.rests.insert(other);
        }

        if self.rests.contains(&wire) {
            return false;
        }

        self.lay.remove(&wire);
        self.down.insert(wire);

        self.still_pressed.is_none() && !self.wiring.values().any(|taken| *taken == wire)
    }

    fn strikes(&mut self, wire: Wire) -> Heard {
        if !self.is_an_answer(wire) {
            return Heard::Nothing;
        }

        let Some((part, _)) = ASKED.get(self.at) else {
            return Heard::Nothing;
        };

        self.still_pressed = Some(wire);
        self.wiring.insert(*part, wire);

        if let (Some(part), Some(wire)) = (opposite_part(*part), opposite(wire)) {
            self.wiring.insert(part, wire);
        }

        self.goes_on()
    }

    pub fn heard(&mut self, events: &[Event]) -> Heard {
        let mut all = Heard::Nothing;

        for event in events {
            let heard = match *event {
                Event::PadWired {
                    model, wire, press, ..
                } if model == self.pad.model => match press {
                    Press::Pressed => self.strikes(wire),

                    Press::Released => {
                        self.lets_go(wire);

                        Heard::Nothing
                    }
                },

                Event::Key {
                    key: Key::Space,
                    press: Press::Pressed,
                } => self.goes_on(),

                Event::Key {
                    key: Key::Backspace,
                    press: Press::Pressed,
                } => self.goes_back(),

                ref event => match Source::struck(event) {
                    Some(Source::Key(Key::F10 | Key::Escape)) => Heard::GivenUp,

                    _ => Heard::Nothing,
                },
            };

            match heard {
                Heard::Nothing => {}
                Heard::AsksForTheNext => all = heard,
                Heard::GivenUp | Heard::Named(_) => return heard,
            }
        }

        all
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{
        Event, Key, PadButton, PadId, PadModel, PadPart, Press, Side, Toward, Way, Wire, WiredPad,
        Wiring,
    };

    use super::{ASKED, Heard, Naming};
    use crate::settings::Change;

    const MODEL: PadModel = PadModel {
        vendor: 1,
        product: 2,
        version: 3,
    };

    fn naming() -> Naming {
        Naming::of(WiredPad {
            model: MODEL,
            name: "A pad".to_owned(),
            is_known: false,
        })
    }

    fn wired(wire: Wire, press: Press) -> Event {
        Event::PadWired {
            pad: PadId(1),
            model: MODEL,
            wire,
            press,
        }
    }

    fn tapped(wire: Wire) -> [Event; 2] {
        [Press::Pressed, Press::Released].map(|press| wired(wire, press))
    }

    fn axis(number: u16, toward: Toward) -> Wire {
        Wire::Axis { number, toward }
    }

    fn struck(key: Key) -> Event {
        Event::Key {
            key,
            press: Press::Pressed,
        }
    }

    fn skips_to(naming: &mut Naming, asks: &str) {
        while naming.asks().to_string() != asks {
            assert!(
                matches!(naming.heard(&[struck(Key::Space)]), Heard::AsksForTheNext),
                "{asks}"
            );
        }
    }

    fn ends(naming: &mut Naming) -> Wiring {
        loop {
            match naming.heard(&[struck(Key::Space)]) {
                Heard::AsksForTheNext => {}
                Heard::Named(Change::Wire(MODEL, Some(named))) => return named.wiring,
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_pad_is_named_by_pressing_what_is_asked_for() {
        let mut naming = naming();

        for number in [291, 290, 292, 289] {
            assert!(matches!(
                naming.heard(&tapped(Wire::Button { number })),
                Heard::AsksForTheNext
            ));
        }

        skips_to(&mut naming, "Push the left stick up");
        naming.heard(&tapped(axis(1, Toward::Less)));

        let wiring = ends(&mut naming);
        let stick = |way| PadPart::Stick {
            side: Side::Left,
            way,
        };

        assert_eq!(wiring.len(), 6);
        assert_eq!(
            wiring[&PadPart::Button(PadButton::South)],
            Wire::Button { number: 291 }
        );
        assert_eq!(wiring[&stick(Way::Up)], axis(1, Toward::Less));
        assert_eq!(wiring[&stick(Way::Down)], axis(1, Toward::More));
    }

    #[test]
    fn a_trigger_that_is_also_a_button_and_rests_at_one_end_answers_once() {
        let mut naming = naming();

        skips_to(&mut naming, "Pull the left trigger");

        let pulled = [
            wired(axis(3, Toward::Less), Press::Released),
            wired(Wire::Button { number: 294 }, Press::Pressed),
            wired(axis(3, Toward::More), Press::Pressed),
        ];
        let let_go = [
            wired(axis(3, Toward::More), Press::Released),
            wired(Wire::Button { number: 294 }, Press::Released),
            wired(axis(3, Toward::Less), Press::Pressed),
        ];

        naming.heard(&pulled);
        naming.heard(&let_go);

        assert_eq!(naming.asks().to_string(), "Pull the right trigger");

        naming.heard(&tapped(axis(4, Toward::More)));

        assert_eq!(naming.asks().to_string(), "Press Back or Select");
        assert_eq!(
            ends(&mut naming)[&PadPart::Trigger(Side::Left)],
            Wire::Button { number: 294 }
        );
    }

    #[test]
    fn a_cross_that_is_an_axis_has_both_its_ends() {
        let mut naming = naming();

        naming.heard(&[
            wired(axis(0, Toward::Less), Press::Released),
            wired(axis(1, Toward::Less), Press::Released),
        ]);
        skips_to(&mut naming, "Press up on the cross");

        for wire in [
            axis(1, Toward::Less),
            axis(1, Toward::More),
            axis(0, Toward::Less),
            axis(0, Toward::More),
        ] {
            naming.heard(&tapped(wire));
        }

        assert_eq!(
            naming.asks().to_string(),
            "Push the left stick to the right"
        );
        assert_eq!(ends(&mut naming).len(), 4);
    }

    #[test]
    fn what_was_said_is_taken_back_and_the_whole_is_given_up() {
        let mut naming = naming();
        let first = Wire::Button { number: 1 };

        naming.heard(&tapped(first));
        naming.heard(&tapped(first));

        assert_eq!(naming.step(), (2, ASKED.len()));

        naming.heard(&[struck(Key::Backspace)]);

        assert_eq!(naming.step(), (1, ASKED.len()));
        assert!(matches!(
            naming.clone().heard(&[struck(Key::Escape)]),
            Heard::GivenUp
        ));

        for _ in 1..ASKED.len() {
            naming.heard(&[struck(Key::Space)]);
        }

        assert!(matches!(
            naming.heard(&[struck(Key::Space)]),
            Heard::GivenUp
        ));
    }

    #[test]
    fn a_pad_button_the_driver_calls_guide_is_an_answer_and_does_not_give_up_the_naming() {
        let mut naming = naming();

        skips_to(&mut naming, "Press Guide, the button in the middle");

        assert!(matches!(
            naming.heard(&[Event::PadButton {
                pad: PadId(1),
                button: PadButton::Guide,
                press: Press::Pressed,
            }]),
            Heard::Nothing
        ));
        assert!(matches!(
            naming.heard(&tapped(Wire::Button { number: 316 })),
            Heard::AsksForTheNext
        ));
        assert!(matches!(naming.heard(&[struck(Key::F10)]), Heard::GivenUp));
    }
}
