use egui::{Context, Id};
use laurus_platform::{Event, Pen, PenEnd};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AtHand {
    pen: Option<Pen>,
    pub was_ever: bool,
}

impl AtHand {
    pub const fn hear(&mut self, event: &Event) {
        match event {
            Event::PenMoved { to } => {
                self.pen = Some(*to);
                self.was_ever = true;
            }

            Event::PenLeft | Event::Focused(false) => self.pen = None,
            _ => {}
        }
    }

    pub fn is_told(self, context: &Context) {
        context.data_mut(|data| data.insert_temp(Id::NULL, self));
    }

    pub fn told(context: &Context) -> Self {
        context.data(|data| data.get_temp(Id::NULL).unwrap_or_default())
    }

    pub fn presses(&self) -> Option<f32> {
        self.pen.map(|pen| pen.pressure)
    }

    pub fn erases(&self) -> bool {
        self.pen.is_some_and(|pen| pen.end == PenEnd::Eraser)
    }
}
