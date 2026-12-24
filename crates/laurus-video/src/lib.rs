mod bits;
mod coding;
mod colour;
mod converting;
mod decoding;
mod error;
mod film;
#[cfg(test)]
mod fuzzed;
mod half;
mod header;
mod pictures;
mod reading;
mod rolling;
mod screen;
mod sequence;
mod subtitles;
mod writing;

pub use laurus_core::av1::Subsampled;
pub use symphonia::core::io::MediaSource;

pub use crate::{
    coding::Coder,
    converting::{Converter, Planes},
    decoding::MOST_A_SIDE,
    error::{Error, Result},
    film::{Film, Opens},
    half::half_of,
    pictures::Unfit,
    rolling::{Rolling, STILLS_AHEAD, Still},
    screen::{Handover, OnTheProcessor, Screen, Shot, Stopped},
    subtitles::{
        Cue, MOST_BYTES_OF_SUBTITLES, MOST_CUES, MOST_LETTERS_OF_A_CUE, Span, Style, Subtitles,
    },
    writing::{BITS_WRITTEN, Colours, FEWEST_A_SIDE, Rate, Writing, is_taken_by_a_film},
};
