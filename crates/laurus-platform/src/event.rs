use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::{
    geometry::{Position, Scale, Size},
    key::Key,
    pad::{Lean, Motion, PadButton, PadId, PadModel, Side, Wire},
    pen::{Pen, PenButton},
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
    TakenBack {
        before: usize,
        after: usize,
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
    PenMoved {
        to: Pen,
    },
    PenLeft,
    PenButton {
        button: PenButton,
        press: Press,
    },
    TabletButton {
        number: u32,
        press: Press,
    },
    FilesOver {
        at: Position,
    },
    FilesNamed {
        files: Vec<PathBuf>,
    },
    FilesGone,
    FilesDropped {
        at: Position,
        files: Vec<PathBuf>,
    },
    PadCame {
        pad: PadId,
    },
    PadGone {
        pad: PadId,
    },
    PadButton {
        pad: PadId,
        button: PadButton,
        press: Press,
    },
    PadStick {
        pad: PadId,
        side: Side,
        to: Lean,
    },
    PadTrigger {
        pad: PadId,
        side: Side,
        to: f32,
    },
    PadMoved {
        pad: PadId,
        motion: Motion,
    },
    PadWired {
        pad: PadId,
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

impl Event {
    pub const fn struck_on(&self) -> Option<PadId> {
        match self {
            Self::PadButton { pad, .. }
            | Self::PadStick { pad, .. }
            | Self::PadTrigger { pad, .. } => Some(*pad),

            _ => None,
        }
    }
}

impl Scroll {
    pub fn is_nothing(self) -> bool {
        self == Self::default()
    }
}
