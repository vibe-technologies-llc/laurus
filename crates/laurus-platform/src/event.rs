use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::{
    geometry::{Position, Scale, Size},
    key::Key,
    pad::{Lean, PadButton, PadModel, Side, Wire},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Picture(pub u64);

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    CloseRequested,
    Resized {
        size: Size,
        scale: Scale,
    },
    Focused(bool),
    Key {
        key: Key,
        press: Press,
    },
    KeyRepeated {
        key: Key,
    },
    Typed {
        what: char,
    },
    Written {
        says: String,
    },
    Composing {
        says: String,
        caret: Option<[usize; 2]>,
    },
    Modified(Modifiers),
    PointerEntered {
        at: Position,
    },
    PointerMoved {
        to: Position,
    },
    PointerLeft,
    PointerHeld(bool),
    PointerPushed {
        by: Position,
    },
    PointerButton {
        button: Button,
        press: Press,
    },
    Scrolled(Scroll),
    FilesOver {
        at: Position,
    },
    FilesGone,
    FilesDropped {
        at: Position,
        files: Vec<PathBuf>,
    },
    PadButton {
        button: PadButton,
        press: Press,
    },
    PadStick {
        side: Side,
        to: Lean,
    },
    PadTrigger {
        side: Side,
        to: f32,
    },
    PadWired {
        model: PadModel,
        wire: Wire,
        press: Press,
    },
    PreferredDescriptionChanged,
    Seen {
        picture: Picture,
        at: Instant,
        refresh: Option<Duration>,
    },
    NeverSeen {
        picture: Picture,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Pressed,
    Released,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub logo: bool,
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
