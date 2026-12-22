use std::convert::Infallible;

use laurus_core::av1::{Frame, Sequence};

use crate::{
    converting::{Converter, Planes},
    error::Error,
    film::Film,
    pictures::Unfit,
};

pub enum Shot<'a, Taken> {
    Taken(&'a Taken),
    Decoded(&'a Planes),
}

#[derive(Debug, thiserror::Error)]
pub enum Handover<E: std::error::Error + 'static> {
    #[error("its stream is not one that is handed to a card")]
    Unfit {
        #[from]
        source: Unfit,
    },
    #[error("the card does not decode it")]
    Refused {
        #[source]
        source: E,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum Stopped<E: std::error::Error + 'static> {
    #[error(transparent)]
    Film(#[from] Error),
    #[error("a picture of the video could not be made ready to be shown")]
    Screen {
        #[source]
        source: E,
    },
}

pub trait Screen: Send + 'static {
    type Texels: Send + 'static;
    type Taken: Clone + Send + 'static;
    type Error: std::error::Error + Send + Sync + 'static;

    fn decodes_films(&self) -> bool;

    fn takes(&mut self, sequence: &Sequence) -> Result<(), Self::Error>;

    fn decodes(&mut self, frame: &Frame<'_>) -> Result<Self::Taken, Self::Error>;

    fn develops(&mut self, shot: Shot<'_, Self::Taken>) -> Result<Self::Texels, Self::Error>;

    fn hands_over(&mut self, why: Handover<Self::Error>);
}

pub struct OnTheProcessor {
    converter: Converter,
}

impl OnTheProcessor {
    pub(crate) fn of(film: &Film) -> crate::Result<Self> {
        Ok(Self {
            converter: film.converter()?,
        })
    }
}

impl Screen for OnTheProcessor {
    type Texels = Vec<u8>;
    type Taken = Infallible;
    type Error = Unfit;

    fn decodes_films(&self) -> bool {
        false
    }

    fn takes(&mut self, _: &Sequence) -> Result<(), Unfit> {
        Err(Unfit::WithoutASequence)
    }

    fn decodes(&mut self, _: &Frame<'_>) -> Result<Infallible, Unfit> {
        Err(Unfit::WithoutASequence)
    }

    fn develops(&mut self, shot: Shot<'_, Infallible>) -> Result<Vec<u8>, Unfit> {
        match shot {
            Shot::Taken(never) => match *never {},
            Shot::Decoded(planes) => Ok(self.converter.halves(planes)),
        }
    }

    fn hands_over(&mut self, _: Handover<Unfit>) {}
}
