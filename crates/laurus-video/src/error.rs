use rav1d::Rav1dError;
use rav1e::{EncoderStatus, InvalidConfig};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("it could not be opened")]
    Opening {
        #[source]
        source: std::io::Error,
    },
    #[error("this is in no form a video is read from")]
    OfNoKnownForm {
        #[source]
        source: Box<symphonia::core::errors::Error>,
    },
    #[error("there is no AV1 picture in it")]
    HoldsNoPicture,
    #[error("its AV1 track says nothing of how its pictures are coded")]
    NoSequence,
    #[error("what its AV1 track says of how its pictures are coded ends early")]
    SequenceEndsEarly,
    #[error("its pictures are {width} by {height}, where neither side may pass {most}")]
    TooLarge { width: u32, height: u32, most: u32 },
    #[error("its pictures have {bits} bits a sample, where 8, 10 and 12 are read")]
    OfNoKnownDepth { bits: u32 },
    #[error("its colour is told by primaries numbered {code}, which nothing here shows")]
    UnknownPrimaries { code: u8 },
    #[error("its colour is told by a curve numbered {code}, which nothing here shows")]
    UnknownCurve { code: u8 },
    #[error("its colour is mixed by a matrix numbered {code}, which nothing here undoes")]
    UnknownMatrix { code: u8 },
    #[error("the video breaks off")]
    BreaksOff {
        #[source]
        source: Box<symphonia::core::errors::Error>,
    },
    #[error("a place in the video could not be found")]
    NotFound {
        #[source]
        source: Box<symphonia::core::errors::Error>,
    },
    #[error("the decoder of AV1 would not start")]
    DecoderRefused {
        #[source]
        source: Rav1dError,
    },
    #[error("a picture of the video is damaged")]
    Damaged {
        #[source]
        source: Rav1dError,
    },
    #[error("a picture came out otherwise than the video said it would be")]
    OtherwiseThanSaid,
    #[error("these subtitles do not begin as WebVTT does")]
    NotSubtitles,
    #[error("these subtitles are {bytes} bytes long, where {most} are read")]
    SubtitlesTooLong { bytes: usize, most: usize },
    #[error("these subtitles hold more than {most} cues")]
    TooManyCues { most: usize },
    #[error(
        "a film is not made {width} by {height}: both sides are even, and between {} and {}",
        crate::writing::FEWEST_A_SIDE,
        crate::decoding::MOST_A_SIDE
    )]
    NoSizeOfAFilm { width: u32, height: u32 },
    #[error("the encoder of AV1 would not start")]
    NoEncoderOfPictures {
        #[source]
        source: Box<InvalidConfig>,
    },
    #[error("a picture could not be encoded")]
    PictureRefused {
        #[source]
        source: EncoderStatus,
    },
    #[error("a picture of {size:?} in {bits} bits is not one of this film")]
    OfAnotherShape { size: [u32; 2], bits: u32 },
    #[error("the encoder of Opus would not start")]
    NoEncoderOfSound,
    #[error("packet {packet} of the sound could not be encoded")]
    SoundRefused { packet: u64 },
    #[error("the film could not be written")]
    Writing {
        #[source]
        source: std::io::Error,
    },
    #[error("the film broke off before this was to be written")]
    BrokeOffBefore,
    #[error("the thread that decodes it would not start")]
    NoThread {
        #[source]
        source: std::io::Error,
    },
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
