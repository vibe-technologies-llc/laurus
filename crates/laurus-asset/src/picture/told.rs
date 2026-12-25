use std::io::Cursor;

use image_webp::WebPDecoder;
use laurus_color::{Chromaticity, Primaries, Space, Tone};
use zune_core::bytestream::ZCursor;
use zune_jpeg::JpegDecoder;

use super::{Is, png_in, profile};
use crate::aseprite;

const GAMMA_WRITTEN_FOR_SRGB: f64 = 0.454_55;
const AS_GOOD_AS_THAT_GAMMA: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Misread {
    #[error("its colour profile is damaged")]
    DamagedProfile,
    #[error("its colour profile is of {}", named.escape_ascii())]
    OtherColours { named: [u8; 4] },
    #[error("its colour profile is made of tables, and only one of a matrix and curves is read")]
    MadeOfTables,
    #[error("its colours are said to be of primaries {primaries} and curve {curve}")]
    UnknownCodes { primaries: u8, curve: u8 },
    #[error("the colours it says it is of span nothing")]
    SpansNothing,
    #[error("its colour profile is in a file of Aseprite, where only sRGB and none are read")]
    ProfileOfAseprite,
}

pub type Told = Result<Option<Space>, Misread>;

fn by_its_gamma(info: &png::Info<'_>) -> Told {
    let gamma = info.gama_chunk.map(|gamma| f64::from(gamma.into_value()));

    if gamma.is_none() && info.chrm_chunk.is_none() {
        return Ok(None);
    }

    let primaries = info.chrm_chunk.map_or(Primaries::BT709, |said| {
        let at = |(x, y): (png::ScaledFloat, png::ScaledFloat)| {
            Chromaticity::at(f64::from(x.into_value()), f64::from(y.into_value()))
        };

        Primaries {
            red: at(said.red),
            green: at(said.green),
            blue: at(said.blue),
            white: at(said.white),
        }
    });
    let is_the_gamma_of_srgb =
        |gamma: &f64| (gamma - GAMMA_WRITTEN_FOR_SRGB).abs() < AS_GOOD_AS_THAT_GAMMA;
    let tone = gamma
        .filter(|gamma| !is_the_gamma_of_srgb(gamma))
        .map_or(Tone::SRGB, |gamma| Tone::Power(1.0 / gamma));

    Space::of(primaries, [tone.clone(), tone.clone(), tone])
        .map(Some)
        .ok_or(Misread::SpansNothing)
}

fn by_a_png(bytes: &[u8]) -> Told {
    let Ok(reader) = png_in(bytes, png::Transformations::IDENTITY) else {
        return Ok(None);
    };
    let info = reader.info();

    if let Some(codes) = info.coding_independent_code_points {
        return profile::of_codes([
            codes.color_primaries,
            codes.transfer_function,
            codes.matrix_coefficients,
            u8::from(codes.is_video_full_range_image),
        ])
        .map(Some);
    }

    if let Some(held) = &info.icc_profile {
        return profile::read(held).map(Some);
    }

    if info.srgb.is_some() {
        return Ok(None);
    }

    by_its_gamma(info)
}

fn by_a_jpeg(bytes: &[u8]) -> Told {
    let mut decoder = JpegDecoder::new(ZCursor::new(bytes));

    if decoder.decode_headers().is_err() {
        return Ok(None);
    }

    decoder
        .icc_profile()
        .map(|held| profile::read(&held))
        .transpose()
}

fn by_a_webp(bytes: &[u8]) -> Told {
    let held = WebPDecoder::new(Cursor::new(bytes)).and_then(|mut decoder| decoder.icc_profile());

    match held {
        Ok(Some(held)) => profile::read(&held).map(Some),
        Ok(None) | Err(_) => Ok(None),
    }
}

pub fn told_by(bytes: &[u8]) -> Told {
    match Is::of(bytes) {
        Some(Is::Png) => by_a_png(bytes),
        Some(Is::Jpeg) => by_a_jpeg(bytes),
        Some(Is::Webp) => by_a_webp(bytes),
        Some(Is::Aseprite) => aseprite::misread_of(bytes).map_or(Ok(None), Err),
        None => Ok(None),
    }
}
