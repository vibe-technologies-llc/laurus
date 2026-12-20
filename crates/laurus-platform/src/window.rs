use std::{any::Any, error::Error, time::Duration};

use laurus_color::ImageDescription;

use crate::{
    event::{Event, Picture},
    geometry::{Extent, Position, Scale, Size},
    icon::Icon,
    key::Key,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub title: String,
    pub application: String,
    pub extent: Extent,
    pub least: Option<Extent>,
    pub fills_the_screen: bool,
    pub is_a_game: bool,
    pub icon: Vec<Icon>,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Writing {
    pub caret: Position,
    pub high: f64,
    pub is_secret: bool,
}

pub trait Window {
    type Error: Error + Send + Sync + 'static;

    fn pump(&mut self, wait: Wait, events: &mut Vec<Event>) -> Result<(), Self::Error>;

    fn presented_through(&self) -> &dyn Any;

    fn size(&self) -> Size;

    fn scale(&self) -> Scale;

    fn fill_the_screen(&mut self, fills: bool);

    fn fills_the_screen(&self) -> bool;

    fn keep_the_screen_lit(&mut self, lit: bool);

    fn preferred(&self) -> ImageDescription;

    fn typed_by(&self, key: Key) -> Option<char>;

    fn copy(&mut self, text: &str);

    fn ask_to_paste(&mut self);

    fn take_what_was_pasted(&mut self) -> Option<String>;

    fn takes_text(&mut self, writing: Option<Writing>);

    fn point_with(&mut self, cursor: Cursor);

    fn hold_the_pointer(&mut self, held: bool);

    fn ask_when_the_next_picture_is_seen(&mut self) -> Picture;

    fn declare(&mut self, pixels: &ImageDescription) -> Result<(), Self::Error>;
}
