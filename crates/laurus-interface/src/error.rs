use crate::speech::gettext::Slip;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("it is no table of words")]
    NotWords {
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("it holds more than {most} keys")]
    TooManyKeys { most: usize },
    #[error("line {line} {slip}")]
    NoCatalogue { line: usize, slip: Slip },
    #[error("it could not be read to be written into")]
    NotWrittenInto {
        #[source]
        source: Box<toml_edit::TomlError>,
    },
    #[error("there is no room in it for the key `{key}`, whose name something else in it has")]
    NoRoomFor { key: String },
    #[error("there are no words to be said by the key `{key}` where they were")]
    NoPlaceForAKey { key: String },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
