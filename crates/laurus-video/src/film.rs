use std::{
    fmt, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_color::{Coded, Tabled};
use laurus_core::av1::Sequence;
use symphonia::core::io::MediaSource;

use crate::{
    colour::coded,
    converting::Converter,
    decoding::checked,
    error::{Error, Result},
    reading::Reading,
    rolling::Rolling,
    screen::{OnTheProcessor, Screen},
};

pub type Opens = fn(&Path) -> io::Result<Box<dyn MediaSource>>;

#[derive(Clone)]
pub struct Film {
    path: PathBuf,
    opens: Opens,
    sequence: Sequence,
    coded: Coded,
    tabled: Arc<Tabled>,
    lasts: Option<f64>,
}

impl fmt::Debug for Film {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Film")
            .field("size", &self.sequence.most)
            .field("bits", &self.sequence.bits)
            .field("coded", &self.coded)
            .field("lasts", &self.lasts)
            .finish_non_exhaustive()
    }
}

pub(crate) fn opened(path: &Path, opens: Opens) -> Result<Reading> {
    let source = opens(path).map_err(|source| Error::Opening { source })?;

    Reading::of(
        source,
        path.extension().and_then(|extension| extension.to_str()),
    )
}

impl Film {
    pub fn open(path: &Path, opens: Opens) -> Result<Self> {
        let reading = opened(path, opens)?;
        let sequence = checked(reading.sequence())?;
        let coded = coded(sequence.described)?;

        let tabled = coded.tabled(sequence.bits).ok_or(Error::UnknownPrimaries {
            code: sequence.described.primaries,
        })?;

        Ok(Self {
            path: path.to_owned(),
            opens,
            sequence,
            coded,
            tabled: Arc::new(tabled),
            lasts: reading.lasts(),
        })
    }

    pub fn converter(&self) -> Converter {
        Converter::of(Arc::clone(&self.tabled))
    }

    pub const fn tabled(&self) -> &Arc<Tabled> {
        &self.tabled
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub const fn size(&self) -> [u32; 2] {
        self.sequence.most
    }

    pub const fn bits(&self) -> u32 {
        self.sequence.bits
    }

    pub const fn coded(&self) -> Coded {
        self.coded
    }

    pub const fn lasts(&self) -> Option<f64> {
        self.lasts
    }

    pub(crate) const fn opens(&self) -> Opens {
        self.opens
    }

    pub(crate) const fn sequence(&self) -> &Sequence {
        &self.sequence
    }

    pub fn rolls(&self, from: f64) -> Result<Rolling> {
        self.rolls_on(OnTheProcessor::of(self), from)
    }

    pub fn rolls_on<S: Screen>(&self, screen: S, from: f64) -> Result<Rolling<S>> {
        Rolling::of(self.clone(), screen, from)
    }
}
