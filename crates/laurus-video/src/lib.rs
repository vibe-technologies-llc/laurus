mod colour;
mod converting;
mod decoding;
mod error;
mod film;
#[cfg(test)]
mod fuzzed;
mod half;
mod reading;
mod rolling;
mod sequence;
mod subtitles;

pub use symphonia::core::io::MediaSource;

pub use crate::{
    converting::{Converter, Planes},
    decoding::MOST_A_SIDE,
    error::{Error, Result},
    film::{Film, Opens},
    half::half_of,
    rolling::{Rolling, STILLS_AHEAD, Still},
    sequence::Subsampled,
    subtitles::{
        Cue, MOST_BYTES_OF_SUBTITLES, MOST_CUES, MOST_LETTERS_OF_A_CUE, Span, Style, Subtitles,
    },
};
