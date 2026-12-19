use std::{any::Any, error::Error, time::Duration};

use laurus_color::ImageDescription;

use crate::{
    event::Event,
    geometry::{Extent, Scale, Size},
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

pub trait Window {
    type Error: Error + Send + Sync + 'static;

    fn pump(&mut self, wait: Wait, events: &mut Vec<Event>) -> Result<(), Self::Error>;

    fn presented_through(&self) -> &dyn Any;

    fn size(&self) -> Size;

    fn scale(&self) -> Scale;

    fn preferred(&self) -> ImageDescription;

    fn declare(&mut self, pixels: &ImageDescription) -> Result<(), Self::Error>;
}
