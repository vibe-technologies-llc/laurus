use std::{any::Any, error::Error, time::Duration};

use laurus_color::ImageDescription;

use crate::{
    event::Event,
    geometry::{Extent, Scale, Size},
    key::Key,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub title: String,
    pub application: String,
    pub extent: Extent,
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

pub trait Window {
    type Error: Error + Send + Sync + 'static;

    fn pump(&mut self, wait: Wait, events: &mut Vec<Event>) -> Result<(), Self::Error>;

    fn presented_through(&self) -> &dyn Any;

    fn size(&self) -> Size;

    fn scale(&self) -> Scale;

    fn preferred(&self) -> ImageDescription;

    fn typed_by(&self, key: Key) -> Option<char>;

    fn copy(&mut self, text: &str);

    fn ask_to_paste(&mut self);

    fn take_what_was_pasted(&mut self) -> Option<String>;

    fn point_with(&mut self, cursor: Cursor);

    fn hold_the_pointer(&mut self, held: bool);

    fn ask_when_the_next_picture_is_seen(&mut self);

    fn declare(&mut self, pixels: &ImageDescription) -> Result<(), Self::Error>;
}
