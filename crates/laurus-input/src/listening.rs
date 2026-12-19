use laurus_platform::{Event, Position, Press};

use crate::source::Source;

#[derive(Default)]
pub struct Listening {
    pointer: Option<Position>,
}

#[derive(Default)]
pub struct News {
    pub struck: Vec<Source>,
    pub stays_held: bool,
    pub let_go: Vec<Source>,
    pub everything_was_let_go: bool,
    pub pushed: [f32; 2],
    pub notches: f32,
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

impl Listening {
    pub fn to(&mut self, event: &Event) -> News {
        match *event {
            Event::Key { key, press } => pressed(key.into(), press),
            Event::PointerButton { button, press } => pressed(button.into(), press),

            Event::Focused(false) => News {
                everything_was_let_go: true,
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

            _ => News::default(),
        }
    }
}
