use std::mem;

use egui::{Event, Key, Response, Ui};
use glam::DVec3;

use crate::{
    aloud::{self, Pressed, Steps},
    camera::{Camera, Ray},
    look,
};

pub trait Walked {
    fn under(&self, ray: Ray) -> Option<DVec3>;

    fn middle(&self) -> Option<DVec3>;

    fn gone(&self, from: DVec3, by: Steps, camera: &Camera) -> Option<DVec3>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Led {
    pub begins: bool,
    pub is_down: bool,
    pub gives_up: bool,
}

#[derive(Default)]
pub struct Guided {
    is_held: bool,
    leads: bool,
    was_by_keys: bool,
    steps: Steps,
    led: Led,
    at: Option<DVec3>,
    eye_goes: Option<DVec3>,
    said: Option<String>,
    takes_the_focus: bool,
    waits: bool,
}

pub fn begins_a_stroke(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Space,
            pressed: true,
            repeat: false,
            ..
        }
    )
}

const fn is_of_the_pointer(event: &Event) -> bool {
    matches!(event, Event::PointerMoved(_) | Event::PointerButton { .. })
}

impl Guided {
    pub fn is_let_go(&mut self) {
        *self = Self {
            at: self.at,
            ..Self::default()
        };
    }

    pub fn is_heard(&mut self, ui: &Ui, view: &Response, pressed: &mut Pressed) {
        let is_held = mem::take(&mut self.is_held);
        let by_keys = is_held && aloud::is_by_keys(ui, view);
        let arrives = by_keys && !mem::replace(&mut self.was_by_keys, by_keys);

        if !by_keys {
            self.is_let_go();

            return;
        }

        let (begins, is_space_down, gives_up, is_pointed) = ui.input(|input| {
            (
                input.events.iter().any(begins_a_stroke),
                input.key_down(Key::Space),
                input.key_pressed(Key::Escape),
                view.hovered() && input.events.iter().any(is_of_the_pointer),
            )
        });
        let was_down = self.led.is_down;
        let waits = mem::take(&mut self.waits);

        self.led = Led {
            begins: begins && !was_down,
            is_down: (begins || was_down) && is_space_down && !gives_up,
            gives_up: (was_down || waits) && gives_up,
        };

        if was_down || begins || waits {
            aloud::keeps_escape(ui, view);
        }

        self.steps = if self.led.is_down {
            let steps = [
                mem::take(&mut pressed.goes),
                mem::take(&mut pressed.adds),
                mem::take(&mut pressed.moves),
                mem::take(&mut pressed.stretches),
            ];

            steps.into_iter().fold(Steps::default(), Steps::and)
        } else {
            mem::replace(&mut pressed.goes, mem::take(&mut pressed.moves))
        };

        if arrives || self.steps.are_any() || begins || was_down {
            self.leads = true;
        } else if is_pointed {
            self.leads = false;
        }
    }

    pub fn goes_over(&mut self, over: &impl Walked, camera: &Camera) -> Option<(DVec3, Led)> {
        self.is_held = true;
        self.said = None;

        if !self.leads {
            return None;
        }

        let steps = mem::take(&mut self.steps);
        let is_within = |at: DVec3, inset: f32| {
            camera
                .shows(at)
                .is_some_and(|shown| camera.shown_in().shrink(inset).contains(shown))
        };

        let stood = self
            .at
            .filter(|at| self.led.is_down && !self.led.begins || is_within(*at, 0.0))
            .or_else(|| over.under(camera.ray(camera.shown_in().center())))
            .or_else(|| over.middle())?;
        let at = if steps.are_any() {
            over.gone(stood, steps, camera).unwrap_or(stood)
        } else {
            stood
        };

        if at != stood && !is_within(at, look::ROW) {
            self.eye_goes = Some(at - stood);
        }

        self.at = Some(at);

        Some((at, self.led))
    }

    pub fn takes_the_eye_along(&mut self) -> Option<DVec3> {
        self.eye_goes.take()
    }

    pub const fn waits(&mut self) {
        self.waits = true;
    }

    pub const fn stands_at(&mut self, at: DVec3) {
        self.at = Some(at);
    }

    pub const fn takes_the_focus(&mut self) {
        self.takes_the_focus = true;
    }

    pub const fn is_to_have_the_focus(&mut self) -> bool {
        mem::replace(&mut self.takes_the_focus, false)
    }

    pub fn is_said_to_be(&mut self, ui: &Ui, where_it_is: impl FnOnce() -> String) {
        if self.leads && aloud::is_read(ui.ctx()) {
            let stands = if self.led.is_down { "down at" } else { "at" };

            self.said = Some(format!("the brush {stands} {}", where_it_is()));
        }
    }

    pub fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }
}
