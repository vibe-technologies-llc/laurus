use std::{any::Any, error::Error, sync::Arc, time::Duration};

use laurus_color::ImageDescription;

use crate::{
    caps::Caps,
    event::{Event, Picture},
    frame::Letters,
    geometry::{Extent, Scale, Size},
    icon::Icon,
    key::Key,
    pointer_picture::PointerPicture,
    screen::ScreenNamed,
    writing::Writing,
};

#[derive(Clone, Debug)]
pub struct Request {
    pub title: String,
    pub application: String,
    pub extent: Extent,
    pub least: Option<Extent>,
    pub fills_the_screen: bool,
    pub screen: Option<ScreenNamed>,
    pub is_a_game: bool,
    pub icon: Vec<Icon>,
    pub decorations: Decorations,
    pub letters: Option<Letters>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Decorations {
    #[default]
    ByTheCompositor,
    ByTheBackend,
    ByTheWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steer {
    Move,
    Resize(Edge),
    Minimize,
    Maximize,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Framing {
    pub decorations: Decorations,
    pub is_maximized: bool,
    pub fills_the_screen: bool,
    pub is_tiled: bool,
    pub can_be_minimized: bool,
    pub can_be_maximized: bool,
}

impl Default for Framing {
    fn default() -> Self {
        Self {
            decorations: Decorations::default(),
            is_maximized: false,
            fills_the_screen: false,
            is_tiled: false,
            can_be_minimized: true,
            can_be_maximized: true,
        }
    }
}

impl Edge {
    pub const fn cursor(self) -> Cursor {
        match self {
            Self::Left | Self::Right => Cursor::ResizeAcross,
            Self::Top | Self::Bottom => Cursor::ResizeDown,
            Self::TopLeft | Self::BottomRight => Cursor::ResizeDownRight,
            Self::TopRight | Self::BottomLeft => Cursor::ResizeDownLeft,
        }
    }
}

impl Framing {
    pub const fn draws_its_own(self) -> bool {
        matches!(self.decorations, Decorations::ByTheWindow) && !self.fills_the_screen
    }

    pub const fn lies_free(self) -> bool {
        !self.is_maximized && !self.is_tiled && !self.fills_the_screen
    }

    pub const fn is_resized_by_its_edges(self) -> bool {
        self.draws_its_own() && self.lies_free()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    Not,
    UpTo(Duration),
    UntilSomethingHappens,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Text,
    Crosshair,
    Wait,
    Grab,
    Grabbing,
    Move,
    NotAllowed,
    ResizeAcross,
    ResizeDown,
    ResizeDownRight,
    ResizeDownLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Board {
    Clipboard,
    Primary,
}

pub trait Window {
    type Error: Error + Send + Sync + 'static;

    fn pump(&mut self, wait: Wait, events: &mut Vec<Event>) -> Result<(), Self::Error>;

    fn presented_through(&self) -> &dyn Any;

    fn size(&self) -> Size;

    fn scale(&self) -> Scale;

    fn fill_the_screen(&mut self, fills: bool);

    fn fills_the_screen(&self) -> bool;

    fn screens(&self) -> &[ScreenNamed];

    fn choose_the_screen(&mut self, chosen: Option<&ScreenNamed>);

    fn framing(&self) -> Framing;

    fn steer(&mut self, steer: Steer);

    fn keep_the_screen_lit(&mut self, lit: bool);

    fn preferred(&self) -> ImageDescription;

    fn typed_by(&self, key: Key) -> Option<char>;

    fn caps(&self) -> Caps;

    fn copy(&mut self, board: Board, text: &str);

    fn ask_to_paste(&mut self, board: Board);

    fn take_what_was_pasted(&mut self, board: Board) -> Option<String>;

    fn take_the_picture_pasted(&mut self) -> Option<Vec<u8>>;

    fn takes_text(&mut self, writing: Option<Writing>);

    fn point_with(&mut self, cursor: Cursor);

    fn draw_the_pointer(&mut self, picture: Option<Arc<PointerPicture>>);

    fn hold_the_pointer(&mut self, held: bool);

    fn ask_when_the_next_picture_is_seen(&mut self) -> Picture;

    fn declare(&mut self, pixels: &ImageDescription) -> Result<(), Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::{Decorations, Framing};

    #[test]
    fn a_window_is_resized_by_its_edges_only_where_it_draws_them_and_lies_free() {
        let free = Framing {
            decorations: Decorations::ByTheWindow,
            ..Framing::default()
        };

        assert!(free.draws_its_own() && free.is_resized_by_its_edges());
        assert!(!Framing::default().draws_its_own());
        assert!(!Framing::default().is_resized_by_its_edges());

        for held in [
            Framing {
                is_maximized: true,
                ..free
            },
            Framing {
                is_tiled: true,
                ..free
            },
            Framing {
                fills_the_screen: true,
                ..free
            },
        ] {
            assert!(!held.is_resized_by_its_edges(), "{held:?}");
        }

        assert!(
            !Framing {
                fills_the_screen: true,
                ..free
            }
            .draws_its_own()
        );
    }
}
