#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this is in no form a sound is read from")]
    OfNoKnownForm {
        #[source]
        source: Box<symphonia::core::errors::Error>,
    },
    #[error("the headers of an Ogg file are damaged")]
    DamagedHeaders,
    #[error("the sound breaks off")]
    BreaksOff {
        #[source]
        source: Box<symphonia::core::errors::Error>,
    },
    #[error("it could not be opened")]
    Opening {
        #[source]
        source: std::io::Error,
    },
    #[error("it is {bytes} bytes long, and not music that can be read as it is heard")]
    TooLarge { bytes: u64 },
    #[error("there is no sound in it")]
    HoldsNoSound,
    #[error("the sound has {channels} channels, where one or two can be played")]
    TooManyChannels { channels: usize },
    #[error("the sound is at {rate} Hz, which none is")]
    AtNoSuchRate { rate: u32 },
    #[error("the sound is longer than {minutes} minutes")]
    TooLong { minutes: u32 },
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
