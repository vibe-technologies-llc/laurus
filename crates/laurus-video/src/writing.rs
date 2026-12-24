mod colours;
mod ebml;
mod pictures;
mod sound;
mod webm;

use std::{
    collections::VecDeque,
    io::{Seek, Write},
    mem,
};

pub use self::{colours::Colours, pictures::BITS as BITS_WRITTEN};
use self::{
    pictures::{Pictures, Shown, told_by},
    sound::{Sound, Spoken},
    webm::{Shape, Webm},
};
use crate::{
    converting::Planes,
    decoding::MOST_A_SIDE,
    error::{Error, Result},
};

pub const FEWEST_A_SIDE: u32 = 16;

const TICKS_A_SECOND: u64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rate {
    TwentyFour,
    Thirty,
    Sixty,
}

pub struct Writing<W> {
    size: [u32; 2],
    rate: Rate,
    colours: Colours,
    pictures: Pictures,
    sound: Sound,
    spoken: VecDeque<Spoken>,
    shown: u64,
    into: Into<W>,
}

enum Into<W> {
    WaitsForItsFirst(W),
    Goes(Webm<W>),
    BrokeOff,
}

impl Rate {
    pub const ALL: [Self; 3] = [Self::TwentyFour, Self::Thirty, Self::Sixty];

    pub const fn a_second(self) -> u32 {
        match self {
            Self::TwentyFour => 24,
            Self::Thirty => 30,
            Self::Sixty => 60,
        }
    }

    const fn ticks_at(self, picture: u64) -> u64 {
        let a_second = self.a_second() as u64;

        (picture * TICKS_A_SECOND + a_second / 2) / a_second
    }
}

const fn writes(source: std::io::Error) -> Error {
    Error::Writing { source }
}

pub fn is_taken_by_a_film(size: [u32; 2]) -> Result<()> {
    let [width, height] = size;
    let is_a_size =
        |side: u32| side.is_multiple_of(2) && (FEWEST_A_SIDE..=MOST_A_SIDE).contains(&side);

    if is_a_size(width) && is_a_size(height) {
        Ok(())
    } else {
        Err(Error::NoSizeOfAFilm { width, height })
    }
}

impl<W: Write + Seek> Writing<W> {
    pub fn begins(into: W, size: [u32; 2], rate: Rate, colours: Colours) -> Result<Self> {
        is_taken_by_a_film(size)?;

        Ok(Self {
            size,
            rate,
            colours,
            pictures: Pictures::begins(size, rate, colours)?,
            sound: Sound::begins()?,
            spoken: VecDeque::new(),
            shown: 0,
            into: Into::WaitsForItsFirst(into),
        })
    }

    pub fn takes(&mut self, planes: &Planes) -> Result<()> {
        let shown = self.pictures.takes(planes)?;

        self.writes(shown)
    }

    pub fn hears(&mut self, samples: &[f32]) -> Result<()> {
        self.spoken.extend(self.sound.hears(samples)?);

        Ok(())
    }

    fn goes(&mut self, first: &[u8]) -> Result<&mut Webm<W>> {
        if let Into::WaitsForItsFirst(_) = &self.into
            && let Into::WaitsForItsFirst(into) = mem::replace(&mut self.into, Into::BrokeOff)
        {
            let shape = Shape {
                size: self.size,
                rate: self.rate,
                colours: self.colours,
                bits: pictures::BITS,
                pictures_told_by: &told_by(first),
                sound_told_by: &self.sound.told(),
                frames_before_the_sound: self.sound.frames_before_it(),
            };

            self.into = Into::Goes(Webm::begins(into, &shape).map_err(writes)?);
        }

        match &mut self.into {
            Into::Goes(webm) => Ok(webm),
            Into::WaitsForItsFirst(_) | Into::BrokeOff => Err(Error::BrokeOffBefore),
        }
    }

    fn writes(&mut self, shown: Vec<Shown>) -> Result<()> {
        for shown in shown {
            let ticks = self.rate.ticks_at(shown.number);
            let earlier = self
                .spoken
                .iter()
                .take_while(|spoken| spoken.ticks() < ticks)
                .count();
            let earlier: Vec<Spoken> = self.spoken.drain(..earlier).collect();

            let webm = self.goes(&shown.data)?;

            for spoken in &earlier {
                webm.sounds(spoken).map_err(writes)?;
            }

            webm.shows(ticks, shown.is_a_key, &shown.data)
                .map_err(writes)?;

            self.shown = shown.number + 1;
        }

        Ok(())
    }

    pub fn ends(mut self) -> Result<W> {
        let shown = self.pictures.ends()?;
        let spoken = self.sound.ends()?;

        self.spoken.extend(spoken);
        self.writes(shown)?;

        let seen = self.shown as f64 / f64::from(self.rate.a_second());
        let heard = self.sound.frames() as f64 / f64::from(sound::FRAMES_A_SECOND);

        let Into::Goes(mut webm) = self.into else {
            return Err(Error::HoldsNoPicture);
        };

        for spoken in &self.spoken {
            webm.sounds(spoken).map_err(writes)?;
        }

        webm.ends(seen.max(heard)).map_err(writes)
    }
}

#[cfg(test)]
mod tests {
    use super::Rate;

    #[test]
    fn every_picture_is_told_within_half_a_tick_of_its_time() {
        for rate in Rate::ALL {
            for picture in 0..100_000 {
                let ticks = rate.ticks_at(picture) as f64;
                let wanted = picture as f64 * 1000.0 / f64::from(rate.a_second());

                assert!((ticks - wanted).abs() <= 0.5, "{rate:?} at {picture}");
            }
        }
    }
}
