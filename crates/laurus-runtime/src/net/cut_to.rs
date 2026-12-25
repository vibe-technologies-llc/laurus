use laurus_scene::{Packs, Unpacked};

use crate::{
    net::moves::{Garbled, ROOM},
    panning::MOST_CUTS_TOLD_AT_ONCE,
};

const LATEST: u64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToldCut {
    pub milliseconds_ago: u32,
    pub number: u32,
}

impl ToldCut {
    pub fn of(seconds_ago: f64, number: u32) -> Self {
        Self {
            milliseconds_ago: (seconds_ago.max(0.0) * 1000.0).round() as u32,
            number,
        }
    }

    fn packed(&self, into: &mut Vec<u8>) {
        into.pack_count(self.milliseconds_ago.into());
        into.pack_count(self.number.into());
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let milliseconds_ago = bytes.small_count()?;
        let number = bytes.small_count()?;

        if u64::from(milliseconds_ago) > LATEST {
            return Err(Garbled::TooFar);
        }

        Ok(Self {
            milliseconds_ago,
            number,
        })
    }
}

pub fn cuts_written(at: u32, cuts: &[ToldCut]) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.pack_count(at.into());

    for cut in cuts {
        cut.packed(&mut bytes);
    }

    bytes
}

pub fn cuts_read(bytes: &[u8]) -> Result<(u32, Vec<ToldCut>), Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut cuts = Vec::new();

    let at = bytes.small_count()?;

    while !bytes.is_over() {
        if cuts.len() == MOST_CUTS_TOLD_AT_ONCE {
            return Err(Garbled::TooFar);
        }

        cuts.push(ToldCut::unpacked(&mut bytes)?);
    }

    Ok((at, cuts))
}

#[cfg(test)]
mod tests {
    use super::{ToldCut, cuts_read, cuts_written};
    use crate::{
        net::moves::{Garbled, ROOM},
        panning::MOST_CUTS_TOLD_AT_ONCE,
    };

    fn told(milliseconds_ago: u32) -> ToldCut {
        ToldCut {
            milliseconds_ago,
            number: 12,
        }
    }

    #[test]
    fn broken_words_of_cuts_are_refused_for_what_is_wrong_with_them() {
        let read = |cuts: &[ToldCut]| cuts_read(&cuts_written(5, cuts));

        assert_eq!(read(&[told(20)]), Ok((5, vec![told(20)])));
        assert_eq!(read(&[told(1001)]), Err(Garbled::TooFar));
        assert_eq!(
            read(&[told(20); MOST_CUTS_TOLD_AT_ONCE + 1]),
            Err(Garbled::TooFar)
        );
        assert_eq!(
            cuts_read(&[0; ROOM + 1]),
            Err(Garbled::TooLong { bytes: ROOM + 1 })
        );
    }
}
