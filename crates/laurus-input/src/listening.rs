use laurus_platform::{Event, Lean, Pen, PenEnd, Position, Press, Side};

use crate::source::{PenPart, Source};

pub const DEAD_ZONE: f32 = 0.15;
pub const WIDEST_DEAD_ZONE: f32 = 0.9;

const A_STICK_IS_ALL_THE_WAY_AT: f32 = 0.95;
const A_TRIGGER_IS_LET_GO_UNDER: f32 = 0.05;

pub struct Listening {
    pointer: Option<Position>,
    pub dead_zone: f32,
    touching: Option<PenEnd>,
}

#[derive(Clone, Debug, Default)]
pub struct News {
    pub struck: Vec<Source>,
    pub stays_held: bool,
    pub let_go: Vec<Source>,
    pub pushed: [f32; 2],
    pub notches: f32,
    pub leans: Vec<(Source, f32)>,
}

impl Default for Listening {
    fn default() -> Self {
        Self {
            pointer: None,
            dead_zone: DEAD_ZONE,
            touching: None,
        }
    }
}

fn past(dead: f32, whole: f32, given: f32) -> f32 {
    ((given - dead) / (whole - dead)).clamp(0.0, 1.0)
}

fn leans(side: Side, to: Lean, dead_zone: f32) -> Vec<(Source, f32)> {
    let length = to.length();
    let given = past(dead_zone, A_STICK_IS_ALL_THE_WAY_AT, length);

    let part = |part: f32| {
        if given > 0.0 {
            (part / length).max(0.0) * given
        } else {
            0.0
        }
    };

    Source::four_ways_of(side)
        .into_iter()
        .zip([-to.right, to.right, -to.up, to.up].map(part))
        .collect()
}

fn pressed(source: Source, press: Press) -> News {
    match press {
        Press::Pressed => News {
            struck: vec![source],
            stays_held: true,
            ..News::default()
        },

        Press::Released => News {
            let_go: vec![source],
            ..News::default()
        },
    }
}

fn leans_of(pen: &Pen) -> Vec<(Source, f32)> {
    let Lean { right, up } = pen.tilt;

    Source::four_ways_a_pen_tilts()
        .into_iter()
        .zip([-right, right, -up, up].map(|part| part.max(0.0)))
        .chain([(PenPart::Pressure.into(), pen.pressure)])
        .collect()
}

impl Listening {
    fn a_pen(&mut self, pen: Option<&Pen>) -> News {
        let touches = pen.filter(|pen| pen.touches).map(|pen| pen.end);
        let before = std::mem::replace(&mut self.touching, touches);

        let has_changed = before != touches;
        let end = |end: Option<PenEnd>| {
            end.filter(|_| has_changed)
                .map(|end| PenPart::End(end).into())
        };

        News {
            struck: end(touches).into_iter().collect(),
            stays_held: true,
            let_go: end(before).into_iter().collect(),
            leans: leans_of(&pen.copied().unwrap_or_default()),
            ..News::default()
        }
    }

    pub fn to(&mut self, event: &Event) -> News {
        match *event {
            Event::Key { key, press } => pressed(key.into(), press),
            Event::PointerButton { button, press } => pressed(button.into(), press),

            Event::PadButton { button, press, .. } => pressed(button.into(), press),

            Event::PadStick { side, to, .. } => News {
                leans: leans(side, to, self.dead_zone),
                ..News::default()
            },

            Event::PadTrigger { side, to, .. } => News {
                leans: vec![(
                    Source::Trigger(side),
                    past(A_TRIGGER_IS_LET_GO_UNDER, 1.0, to),
                )],
                ..News::default()
            },

            Event::PointerPushed { by } => News {
                pushed: [by.x as f32, by.y as f32],
                ..News::default()
            },

            Event::PointerEntered { at } => {
                self.pointer = Some(at);

                News::default()
            }

            Event::PointerLeft => {
                self.pointer = None;

                News::default()
            }

            Event::PointerMoved { to } => News {
                pushed: self.pointer.replace(to).map_or([0.0; 2], |from| {
                    [(to.x - from.x) as f32, (to.y - from.y) as f32]
                }),
                ..News::default()
            },

            Event::Scrolled(scroll) => {
                let up = -scroll.notches_down;

                News {
                    struck: if up > 0.0 {
                        vec![Source::WheelUp]
                    } else if up < 0.0 {
                        vec![Source::WheelDown]
                    } else {
                        Vec::new()
                    },
                    notches: up as f32,
                    ..News::default()
                }
            }

            Event::PenMoved { ref to } => self.a_pen(Some(to)),
            Event::PenLeft => self.a_pen(None),
            Event::PenButton { button, press } => pressed(PenPart::Button(button).into(), press),

            Event::TabletButton { number, press } => {
                pressed(Source::TabletButton { number }, press)
            }

            _ => News::default(),
        }
    }
}
