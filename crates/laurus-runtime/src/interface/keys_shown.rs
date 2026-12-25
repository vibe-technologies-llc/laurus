use std::iter;

use bevy_ecs::world::World;
use laurus_input::{Acts, Context, Controls, Reads, Source};
use laurus_interface::{Around, Shows, Sign, SignToward, Speech};
use laurus_platform::{Caps, Event, PadButton, Press, Side, Way, WiredPad};

use super::{Pointing, menu::UNBOUND};
use crate::{
    game::Bound,
    speech::engine::{EngineWords, said_by_the_name},
    verbs::{SCRIPTED, THE_TURN_OF_THE_PAD},
};

const MICROSOFT: u16 = 0x045e;
const NINTENDO: u16 = 0x057e;
const VALVE: u16 = 0x28de;
const LOGITECH: u16 = 0x046d;
const LETTERED: [u16; 3] = [MICROSOFT, VALVE, LOGITECH];

const LEANS_AS_USED: f32 = 0.5;
const THE_POINTER: &str = "Mouse";
const PAD_MOTION: EngineWords = EngineWords::by("engine.pad-motion");
const SHORTER_ON_A_CAP: [(&str, &str); 8] = [
    ("ShiftLeft", "Shift"),
    ("ControlLeft", "Ctrl"),
    ("AltLeft", "Alt"),
    ("Escape", "Esc"),
    ("ArrowLeft", "←"),
    ("ArrowRight", "→"),
    ("ArrowDown", "↓"),
    ("ArrowUp", "↑"),
];
const AS_THEY_LIE_ON_A_KEYBOARD: [&str; 6] = ["forward", "left", "back", "right", "less", "more"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pads {
    Lettered,
    LetteredCrosswise,
    #[default]
    OfAnyKind,
}

impl Pads {
    fn of(pad: &WiredPad) -> Self {
        match pad.model.vendor {
            NINTENDO => Self::LetteredCrosswise,
            vendor if LETTERED.contains(&vendor) => Self::Lettered,
            _ => Self::OfAnyKind,
        }
    }

    pub fn alike(there: &[WiredPad]) -> Self {
        let mut kinds = there.iter().map(Self::of);

        let first = kinds.next().unwrap_or_default();

        if kinds.all(|kind| kind == first) {
            first
        } else {
            Self::OfAnyKind
        }
    }

    const fn of_these<T: Copy>(self, [lettered, crosswise, any]: [T; 3]) -> T {
        match self {
            Self::Lettered => lettered,
            Self::LetteredCrosswise => crosswise,
            Self::OfAnyKind => any,
        }
    }
}

pub const fn is_of_a_press(event: &Event) -> bool {
    matches!(
        event,
        Event::PadButton { .. } | Event::Key { .. } | Event::PointerButton { .. }
    )
}

pub fn is_used_by_a_pad(event: &Event) -> Option<bool> {
    match event {
        Event::PadButton {
            press: Press::Pressed,
            ..
        } => Some(true),
        Event::PadStick { to, .. } if to.length() > LEANS_AS_USED => Some(true),
        Event::PadTrigger { to, .. } if *to > LEANS_AS_USED => Some(true),

        Event::Key {
            press: Press::Pressed,
            ..
        }
        | Event::PointerButton {
            press: Press::Pressed,
            ..
        } => Some(false),

        _ => None,
    }
}

const fn toward(way: Way) -> SignToward {
    match way {
        Way::Left => SignToward::Left,
        Way::Right => SignToward::Right,
        Way::Down => SignToward::Down,
        Way::Up => SignToward::Up,
    }
}

fn is_on_a_pad(source: Source) -> bool {
    source.struck_last().unwrap_or(source).on_a_pad().is_some()
}

fn cap_of(source: Source, speech: &Speech, caps: &Caps) -> Option<String> {
    let Source::Key(key) = source else {
        return None;
    };

    caps.on(key)
        .filter(|cap| speech.has_a_font_for(*cap))
        .map(String::from)
}

pub fn called(speech: &Speech, caps: &Caps, source: Source) -> String {
    let names: Vec<String> = source
        .parts()
        .map(|part| {
            cap_of(part, speech, caps)
                .or_else(|| said_by_the_name(speech, "source", &part.to_string()))
                .unwrap_or_else(|| part.label())
        })
        .collect();

    names.join(" + ")
}

struct Naming<'a> {
    speech: &'a Speech,
    caps: &'a Caps,
    pads: Pads,
}

impl Naming<'_> {
    fn called(&self, source: Source) -> String {
        called(self.speech, self.caps, source)
    }

    fn sign(&self, sign: Sign, of: Source) -> Shows {
        Shows {
            letters: sign.letter().to_string(),
            around: Around::Nothing,
            called: self.called(of),
        }
    }

    fn of_a_side(&self, side: Side, sign: Sign, of: Source) -> Shows {
        let letter = match side {
            Side::Left => 'L',
            Side::Right => 'R',
        };

        Shows {
            letters: format!("{letter}{}", sign.letter()),
            around: Around::Cap,
            called: self.called(of),
        }
    }

    fn face(&self, place: SignToward, letters: [&str; 2], of: Source) -> Shows {
        let [lettered, crosswise] = letters.map(Some);

        self.pads.of_these([lettered, crosswise, None]).map_or_else(
            || self.sign(Sign::Place(place), of),
            |letter| Shows {
                letters: letter.to_owned(),
                around: Around::Disc,
                called: letter.to_owned(),
            },
        )
    }

    fn cap(&self, letters: [&str; 3]) -> Shows {
        let letters = self.pads.of_these(letters).to_owned();

        Shows {
            called: letters.clone(),
            letters,
            around: Around::Cap,
        }
    }

    fn button(&self, button: PadButton) -> Shows {
        let of = Source::Pad(button);
        let cross_to = |way| self.sign(Sign::CrossTo(way), of);

        match button {
            PadButton::South => self.face(SignToward::Down, ["A", "B"], of),
            PadButton::East => self.face(SignToward::Right, ["B", "A"], of),
            PadButton::West => self.face(SignToward::Left, ["X", "Y"], of),
            PadButton::North => self.face(SignToward::Up, ["Y", "X"], of),

            PadButton::LeftShoulder => self.cap(["LB", "L", "L1"]),
            PadButton::RightShoulder => self.cap(["RB", "R", "R1"]),
            PadButton::Back => self.cap(["View", "−", "Back"]),
            PadButton::Start => self.cap(["Menu", "+", "Start"]),
            PadButton::Guide => self.cap(["Guide"; 3]),

            PadButton::LeftStick => self.of_a_side(Side::Left, Sign::StickPressed, of),
            PadButton::RightStick => self.of_a_side(Side::Right, Sign::StickPressed, of),

            PadButton::Left => cross_to(SignToward::Left),
            PadButton::Right => cross_to(SignToward::Right),
            PadButton::Down => cross_to(SignToward::Down),
            PadButton::Up => cross_to(SignToward::Up),
        }
    }

    fn written_on_a_cap(&self, source: Source) -> Shows {
        let name = source.to_string();
        let shorter = SHORTER_ON_A_CAP
            .iter()
            .find(|(of, _)| *of == name)
            .map(|(_, shorter)| *shorter)
            .filter(|_| said_by_the_name(self.speech, "source", &name).is_none());
        let called = self.called(source);

        Shows {
            letters: shorter.map_or_else(|| called.clone(), str::to_owned),
            around: Around::Cap,
            called,
        }
    }

    fn one(&self, source: Source) -> Shows {
        let of_the_mouse = [
            ("MouseLeft", Sign::MouseLeft),
            ("MouseRight", Sign::MouseRight),
            ("MouseMiddle", Sign::MouseMiddle),
        ];

        match source {
            Source::Pad(button) => self.button(button),
            Source::Trigger(Side::Left) => self.cap(["LT", "ZL", "L2"]),
            Source::Trigger(Side::Right) => self.cap(["RT", "ZR", "R2"]),
            Source::Stick { side, way } => self.of_a_side(side, Sign::StickTo(toward(way)), source),

            Source::WheelUp => self.sign(Sign::WheelUp, source),
            Source::WheelDown => self.sign(Sign::WheelDown, source),

            Source::Button { .. } => of_the_mouse
                .into_iter()
                .find(|(name, _)| Source::named(name) == Some(source))
                .map_or_else(
                    || self.written_on_a_cap(source),
                    |(_, sign)| self.sign(sign, source),
                ),

            Source::Key(_)
            | Source::Pen(_)
            | Source::TabletButton { .. }
            | Source::Together { .. } => self.written_on_a_cap(source),
        }
    }

    fn shows(&self, source: Source) -> Vec<Shows> {
        let mut shows = Vec::new();

        for part in source.parts() {
            if !shows.is_empty() {
                shows.push(Shows {
                    letters: "+".to_owned(),
                    around: Around::Nothing,
                    called: "+".to_owned(),
                });
            }

            shows.push(self.one(part));
        }

        shows
    }

    fn all_four_at_once(&self, sources: &[Source]) -> Option<Shows> {
        let are = |four: [Source; 4]| {
            sources.len() == four.len() && four.iter().all(|one| sources.contains(one))
        };
        let stick = |side, button: PadButton| {
            are(Source::four_ways_of(side)).then(|| Shows {
                called: self.called(button.into()),
                ..self.of_a_side(side, Sign::Stick, button.into())
            })
        };
        let arrows = [
            PadButton::Left,
            PadButton::Right,
            PadButton::Down,
            PadButton::Up,
        ]
        .map(Source::from);

        stick(Side::Left, PadButton::LeftStick)
            .or_else(|| stick(Side::Right, PadButton::RightStick))
            .or_else(|| {
                are(arrows).then(|| Shows {
                    letters: Sign::Cross.letter().to_string(),
                    around: Around::Nothing,
                    called: arrows.map(|arrow| self.called(arrow)).join(" "),
                })
            })
    }

    fn turned_itself(&self) -> Shows {
        let called = said_by_the_name(self.speech, "source", THE_TURN_OF_THE_PAD)
            .unwrap_or_else(|| PAD_MOTION.said_by(self.speech));

        Shows {
            letters: called.clone(),
            around: Around::Cap,
            called,
        }
    }

    fn bound(&self, reads: &Reads, by_a_pad: bool) -> Vec<Shows> {
        if matches!(reads, Reads::Turn { .. }) {
            return vec![self.turned_itself()];
        }

        if matches!(reads, Reads::Push { .. }) {
            return vec![Shows {
                letters: Sign::Mouse.letter().to_string(),
                around: Around::Nothing,
                called: said_by_the_name(self.speech, "source", THE_POINTER)
                    .unwrap_or_else(|| THE_POINTER.to_owned()),
            }];
        }

        let mut sides = reads.sides();

        sides.sort_by_key(|(side, _)| {
            AS_THEY_LIE_ON_A_KEYBOARD
                .iter()
                .position(|known| known == side)
        });

        let first_of_each = |on_a_pad: bool| -> Vec<Source> {
            sides
                .iter()
                .filter_map(|(_, sources)| {
                    sources
                        .iter()
                        .copied()
                        .find(|source| is_on_a_pad(*source) == on_a_pad)
                })
                .collect()
        };
        let sources = Some(first_of_each(by_a_pad))
            .filter(|sources| !sources.is_empty())
            .unwrap_or_else(|| first_of_each(!by_a_pad));

        if sources.is_empty() {
            let unbound = UNBOUND.said_by(self.speech);

            return vec![Shows {
                letters: unbound.clone(),
                around: Around::Cap,
                called: unbound,
            }];
        }

        self.all_four_at_once(&sources).map_or_else(
            || {
                sources
                    .into_iter()
                    .flat_map(|source| self.shows(source))
                    .collect()
            },
            |whole| vec![whole],
        )
    }
}

fn reads_of<'a>(controls: &'a Controls, action: &str) -> Option<&'a Reads> {
    let of = |context: &'a Context| context.reads(action);
    let mut others: Vec<(&str, &Context)> = controls.contexts().collect();

    others.sort_by_key(|(name, _)| !controls.is_in(name));

    iter::once(controls.context(SCRIPTED))
        .flatten()
        .chain(others.into_iter().map(|(_, context)| context))
        .find_map(of)
}

pub fn keys_of(world: &World, action: &str) -> Option<Vec<Shows>> {
    let controls = &world.get_resource::<Bound>()?.0;
    let reads = reads_of(controls, action)?;

    let turns_while_held = reads
        .held_to_turn()
        .filter(|held| !held.is_empty())
        .filter(|_| {
            controls
                .how_it_acts(action, reads)
                .is_some_and(Acts::heeds_what_is_held)
        })
        .map(|held| Reads::button(held.iter().copied()));
    let speech = world.get_resource::<Speech>().cloned().unwrap_or_default();
    let pointing = world.get_resource::<Pointing>()?;

    let naming = Naming {
        speech: &speech,
        caps: &pointing.caps,
        pads: pointing.pads,
    };

    Some(naming.bound(
        turns_while_held.as_ref().unwrap_or(reads),
        pointing.is_by_a_pad,
    ))
}

#[cfg(test)]
mod tests;
