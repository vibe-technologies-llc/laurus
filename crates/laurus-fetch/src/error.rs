use std::{io, path::PathBuf};

use zip::result::ZipError;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("nothing can be fetched here")]
    NoClient {
        #[source]
        source: Box<reqwest::Error>,
    },
    #[error("nothing can be waited for here")]
    NoRuntime {
        #[source]
        source: io::Error,
    },
    #[error("{host} could not be reached")]
    Unreached {
        host: String,
        #[source]
        source: Box<reqwest::Error>,
    },
    #[error("{host} has said nothing for too long")]
    Silent { host: String },
    #[error("{host} answered with {status}")]
    Refused { host: String, status: u16 },
    #[error("{host} asks to be left alone for a while")]
    AskedTooOften { host: String },
    #[error("{host} sends on from one address to the next without end")]
    SentOnWithoutEnd { host: String },
    #[error("{host} sends on without saying where to")]
    SentOnToNowhere { host: String },
    #[error("{address} is not an address of the library's own over HTTPS")]
    LeadsElsewhere { address: String },
    #[error("{host} sends more than the {most} bytes that are taken")]
    TooLarge { host: String, most: u64 },
    #[error("what {host} answers makes no sense")]
    NotUnderstood {
        host: String,
        #[source]
        source: Box<serde_json::Error>,
    },
    #[error("{name} cannot name what is given away")]
    NotAName { name: String },
    #[error("{id} is given away in no form that is read here")]
    InNoFormReadHere { id: String },
    #[error("{file} was said to have {said} bytes and has others")]
    OfAnotherLength { file: String, said: u64 },
    #[error("{file} is not what the library says it is")]
    OfAnotherDigest { file: String },
    #[error("the archive cannot be read")]
    DamagedArchive {
        #[source]
        source: Box<ZipError>,
    },
    #[error("the archive holds {entries} files, more than one asset has")]
    TooManyInTheArchive { entries: usize },
    #[error("the archive holds {file} beside another of its kind")]
    TwiceInTheArchive { file: String },
    #[error("the archive holds no colour")]
    NoColourInTheArchive,
    #[error("the archive holds no model")]
    NoModelInTheArchive,
    #[error("the archive holds no picture of a sky")]
    NoSkyInTheArchive,
    #[error("the archive lacks {file}, which the model asks for")]
    MissingFromTheArchive { file: String },
    #[error("{} holds more files than one asset has", folder.display())]
    TooManyFiles { folder: PathBuf },
    #[error("{} is there already", folder.display())]
    AlreadyThere { folder: PathBuf },
    #[error("{} could not be read", path.display())]
    Reading {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} could not be written", path.display())]
    Writing {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("it was given up")]
    GivenUp,
}

impl Error {
    pub const fn is_out_of_reach(&self) -> bool {
        matches!(self, Self::Unreached { .. } | Self::Silent { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
