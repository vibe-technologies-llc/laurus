use crate::{
    geometry::{Position, Scale, Size},
    key::Key,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    CloseRequested,
    Resized { size: Size, scale: Scale },
    Focused(bool),
    Key { key: Key, press: Press },
    PointerEntered { at: Position },
    PointerMoved { to: Position },
    PointerLeft,
    PointerButton { button: Button, press: Press },
    Scrolled(Scroll),
    PreferredDescriptionChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Pressed,
    Released,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    Other { code: u32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    pub pixels_right: f64,
    pub pixels_down: f64,
    pub notches_right: f64,
    pub notches_down: f64,
}

impl Scroll {
    pub fn is_nothing(self) -> bool {
        self == Self::default()
    }
}
