use laurus_color::{Curve, Matrix, Pieces, Primaries, Space, Tone};

use super::told::Misread;

const SIGNATURE_AT: usize = 36;
const SIGNATURE: &[u8] = b"acsp";
const COLOURS_ARE_AT: usize = 16;
const MEASURED_IN_AT: usize = 20;
const COUNT_AT: usize = 128;
const FIRST_TAG_AT: usize = 132;
const BYTES_OF_A_TAG: usize = 12;
const MOST_TAGS: usize = 256;
const BEFORE_WHAT_A_TAG_HOLDS: usize = 8;
const CODES_THAT_ARE_THE_FULL_RANGE_OF_RGB: [u8; 2] = [0, 1];

type Read<T> = Result<T, Misread>;

struct Profile<'a>(&'a [u8]);

fn first<const N: usize>(bytes: &[u8], at: usize) -> Read<[u8; N]> {
    bytes
        .get(at..)
        .and_then(|rest| rest.first_chunk())
        .copied()
        .ok_or(Misread::DamagedProfile)
}

fn number(bytes: &[u8], at: usize) -> Read<usize> {
    first(bytes, at).map(|four| u32::from_be_bytes(four) as usize)
}

fn fixed(bytes: &[u8], at: usize) -> Read<f64> {
    first(bytes, at).map(|four| f64::from(i32::from_be_bytes(four)) / 65_536.0)
}

pub fn of_codes([primaries, curve, matrix, range]: [u8; 4]) -> Read<Space> {
    let unknown = Misread::UnknownCodes { primaries, curve };

    if [matrix, range] != CODES_THAT_ARE_THE_FULL_RANGE_OF_RGB {
        return Err(unknown);
    }

    let (primaries, curve) = Primaries::numbered(primaries)
        .zip(Curve::numbered(curve))
        .ok_or(unknown)?;

    Space::of(
        primaries,
        [Tone::Of(curve), Tone::Of(curve), Tone::Of(curve)],
    )
    .ok_or(Misread::SpansNothing)
}

fn power(bytes: &[u8]) -> Read<Tone> {
    first(bytes, 0).map(|two| Tone::Power(f64::from(u16::from_be_bytes(two)) / 256.0))
}

fn sampled(held: &[u8]) -> Read<Tone> {
    let steps = number(held, 0)?;
    let table = steps
        .checked_mul(2)
        .and_then(|bytes| held.get(4..)?.get(..bytes))
        .ok_or(Misread::DamagedProfile)?;

    match steps {
        0 => Ok(Tone::Power(1.0)),
        1 => power(table),

        _ => Ok(Tone::Table(
            table
                .as_chunks()
                .0
                .iter()
                .map(|two| f64::from(u16::from_be_bytes(*two)) / f64::from(u16::MAX))
                .collect(),
        )),
    }
}

fn in_pieces(held: &[u8]) -> Read<Tone> {
    let kind = u16::from_be_bytes(first(held, 0)?);
    let said = |nth: usize| fixed(held, 4 + nth * 4);
    let power = said(0)?;

    if kind == 0 {
        return Ok(Tone::Power(power));
    }

    let (scale, offset) = (said(1)?, said(2)?);

    let where_it_begins = if scale == 0.0 { 0.0 } else { -offset / scale };
    let plain = Pieces {
        power,
        scale,
        offset,
        raised_by: 0.0,
        straight_below: where_it_begins,
        slope: 0.0,
        straight_raised_by: 0.0,
    };

    Ok(Tone::Pieces(match kind {
        1 => plain,

        2 => Pieces {
            raised_by: said(3)?,
            straight_raised_by: said(3)?,
            ..plain
        },

        3 => Pieces {
            slope: said(3)?,
            straight_below: said(4)?,
            ..plain
        },

        4 => Pieces {
            slope: said(3)?,
            straight_below: said(4)?,
            raised_by: said(5)?,
            straight_raised_by: said(6)?,
            ..plain
        },

        _ => return Err(Misread::DamagedProfile),
    }))
}

impl<'a> Profile<'a> {
    fn tag(&self, named: &[u8; 4]) -> Read<Option<([u8; 4], &'a [u8])>> {
        let count = number(self.0, COUNT_AT)?;

        if count > MOST_TAGS {
            return Err(Misread::DamagedProfile);
        }

        for tag in 0..count {
            let at = FIRST_TAG_AT + tag * BYTES_OF_A_TAG;

            if first(self.0, at)? != *named {
                continue;
            }

            let held = self
                .0
                .get(number(self.0, at + 4)?..)
                .and_then(|rest| rest.get(..number(self.0, at + 8).ok()?))
                .ok_or(Misread::DamagedProfile)?;
            let within = held
                .get(BEFORE_WHAT_A_TAG_HOLDS..)
                .ok_or(Misread::DamagedProfile)?;

            return Ok(Some((first(held, 0)?, within)));
        }

        Ok(None)
    }

    fn colourant(&self, named: &[u8; 4]) -> Read<[f64; 3]> {
        match self.tag(named)? {
            Some((kind, held)) if kind == *b"XYZ " => {
                Ok([fixed(held, 0)?, fixed(held, 4)?, fixed(held, 8)?])
            }

            Some(_) => Err(Misread::DamagedProfile),
            None => Err(Misread::MadeOfTables),
        }
    }

    fn tone(&self, named: &[u8; 4]) -> Read<Tone> {
        match self.tag(named)? {
            Some((kind, held)) if kind == *b"curv" => sampled(held),
            Some((kind, held)) if kind == *b"para" => in_pieces(held),
            Some(_) => Err(Misread::DamagedProfile),
            None => Err(Misread::MadeOfTables),
        }
    }

    fn space(&self) -> Read<Space> {
        if first::<4>(self.0, SIGNATURE_AT)? != SIGNATURE {
            return Err(Misread::DamagedProfile);
        }

        if let Some((kind, held)) = self.tag(b"cicp")?
            && kind == *b"cicp"
            && let Ok(space) = of_codes(first(held, 0)?)
        {
            return Ok(space);
        }

        let colours = first(self.0, COLOURS_ARE_AT)?;

        if &colours == b"GRAY" {
            let grey = self.tone(b"kTRC")?;

            return Space::of(Primaries::BT709, [grey.clone(), grey.clone(), grey])
                .ok_or(Misread::SpansNothing);
        }

        if &colours != b"RGB " {
            return Err(Misread::OtherColours { named: colours });
        }

        if &first(self.0, MEASURED_IN_AT)? != b"XYZ " {
            return Err(Misread::MadeOfTables);
        }

        let to_xyz = Matrix::of_columns([
            self.colourant(b"rXYZ")?,
            self.colourant(b"gXYZ")?,
            self.colourant(b"bXYZ")?,
        ]);
        let tones = [
            self.tone(b"rTRC")?,
            self.tone(b"gTRC")?,
            self.tone(b"bTRC")?,
        ];

        Space::of_a_profile(to_xyz, tones).ok_or(Misread::SpansNothing)
    }
}

pub fn read(profile: &[u8]) -> Read<Space> {
    Profile(profile).space()
}
