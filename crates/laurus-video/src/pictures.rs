use std::{ops::Range, sync::Arc};

use laurus_core::av1::{Frame, Held, Kind, Picture, SLOTS, Sequence};

use crate::{
    bits::{Bits, EndsEarly, Obu, Unit, are_whole, obus},
    header::{self, Header, logs_of},
    sequence::{Point, Said},
};

const SPATIAL_LAYERS_SERVED_FROM: u32 = 8;
const LOWEST_SPATIAL_LAYER: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unfit {
    #[error("the header of a picture ends early")]
    EndsEarly,
    #[error("a picture comes before what says how pictures are coded")]
    WithoutASequence,
    #[error("its pictures are of another size, depth or colour than was said")]
    OtherwiseThanSaid,
    #[error("its pictures are coded in layers of several sizes")]
    InLayers,
    #[error("its pictures are given as lists of tiles")]
    AsAListOfTiles,
    #[error("a picture is cut into more tiles than are taken")]
    InTooManyTiles,
    #[error("the tiles of a picture come out of order")]
    TilesOutOfOrder,
    #[error("a picture refers to slot {slot}, which does not hold what it means")]
    RefersToNothing { slot: u8 },
    #[error("a picture refers to slot {slot}, whose size is too far from its own")]
    RefersToAnotherSize { slot: u8 },
    #[error("slot {slot} is shown, whose picture was not to be")]
    ShowsWhatIsNotShown { slot: u8 },
    #[error("a picture is shown again that was not kept")]
    ShowsWhatIsNotKept,
    #[error("a picture is kept in slots it may not be kept in")]
    KeepsWhatItMayNot,
    #[error("a picture is {width} by {height}, larger than was said")]
    LargerThanSaid { width: u32, height: u32 },
    #[error("the film grain of a picture is out of bounds")]
    GrainOutOfBounds,
}

impl From<EndsEarly> for Unfit {
    fn from(_: EndsEarly) -> Self {
        Self::EndsEarly
    }
}

#[derive(Clone, Debug)]
pub struct Coded {
    pub picture: Arc<Picture>,
    pub before: Held,
    pub lies: Range<usize>,
    pub tiles: Vec<(u32, u32)>,
}

#[derive(Clone, Debug)]
pub enum Step {
    Begins(Sequence),
    Decodes(Coded),
    ShowsAgain(Arc<Picture>),
}

impl Coded {
    pub fn within<'a>(&'a self, packet: &'a [u8]) -> Frame<'a> {
        Frame {
            picture: &self.picture,
            before: &self.before,
            bytes: packet.get(self.lies.clone()).unwrap_or_default(),
            header_at: 0,
            tiles: &self.tiles,
        }
    }
}

struct Begun {
    picture: Arc<Picture>,
    at: usize,
    tiles: Vec<(u32, u32)>,
}

pub struct Pictures {
    promised: Sequence,
    said: Option<Said>,
    held: Held,
}

fn keeps_the_promise(sequence: &Sequence, promised: &Sequence) -> bool {
    sequence.bits == promised.bits
        && sequence.subsampled == promised.subsampled
        && sequence.described == promised.described
        && sequence.most[0] <= promised.most[0]
        && sequence.most[1] <= promised.most[1]
}

impl Pictures {
    pub fn of(promised: Sequence) -> Self {
        Self {
            promised,
            said: None,
            held: Held::default(),
        }
    }

    pub const fn held(&self) -> &Held {
        &self.held
    }

    fn takes(&mut self, payload: &[u8]) -> Result<Option<Step>, Unfit> {
        let said = Said::read(payload).map_err(|_| Unfit::EndsEarly)?;

        if !keeps_the_promise(&said.sequence, &self.promised) {
            return Err(Unfit::OtherwiseThanSaid);
        }

        if served(&said).serves >> SPATIAL_LAYERS_SERVED_FROM > LOWEST_SPATIAL_LAYER {
            return Err(Unfit::InLayers);
        }

        let sequence = said.sequence;
        let was = self.said.replace(said);

        if was.is_some_and(|was| was.sequence == sequence) {
            return Ok(None);
        }

        self.held = Held::default();

        Ok(Some(Step::Begins(sequence)))
    }

    fn is_passed_over(&self, obu: &Obu<'_>) -> bool {
        let serves = self.said.as_ref().map_or(0, |said| served(said).serves);

        obu.layer.is_some_and(|layer| {
            serves != 0
                && (serves >> layer.temporal & 1 == 0
                    || serves >> (layer.spatial + SPATIAL_LAYERS_SERVED_FROM) & 1 == 0)
        })
    }

    pub fn steps(&mut self, packet: &[u8]) -> Result<Vec<Step>, Unfit> {
        let mut steps = Vec::new();
        let mut begun: Option<Begun> = None;

        if !are_whole(packet) {
            return Err(Unfit::EndsEarly);
        }

        for obu in obus(packet) {
            match obu.unit {
                Unit::Sequence => steps.extend(self.takes(obu.payload)?),
                Unit::Delimiter => begun = None,
                Unit::ListOfTiles => return Err(Unfit::AsAListOfTiles),
                Unit::Other => continue,
                _ if self.is_passed_over(&obu) => continue,
                Unit::Header | Unit::HeaderAgain if begun.is_some() => continue,

                Unit::Header | Unit::HeaderAgain | Unit::Whole => {
                    let mut bits = Bits::of(obu.payload);

                    match self.header(&mut bits, &obu)? {
                        Header::ShowsAgain(_) if obu.unit == Unit::Whole => {
                            return Err(Unfit::TilesOutOfOrder);
                        }

                        Header::ShowsAgain(slot) => steps.extend(self.shows_again(slot)),

                        Header::Decodes(picture) => {
                            let mut one = Begun {
                                picture,
                                at: obu.at,
                                tiles: Vec::new(),
                            };

                            if obu.unit == Unit::Whole {
                                one.takes(&obu, bits.bytes_read())?;
                            }

                            begun = Some(one);
                        }
                    }
                }

                Unit::Tiles => begun
                    .as_mut()
                    .ok_or(Unfit::TilesOutOfOrder)?
                    .takes(&obu, 0)?,
            }

            if let Some(whole) = begun.take_if(|begun| begun.is_whole()) {
                let ends = obu.payload_at + obu.payload.len();

                steps.push(Step::Decodes(self.keeps(whole, ends)));
            }
        }

        if begun.is_some() {
            return Err(Unfit::EndsEarly);
        }

        Ok(steps)
    }

    fn header(&self, bits: &mut Bits<'_>, obu: &Obu<'_>) -> Result<Header, Unfit> {
        let said = self.said.as_ref().ok_or(Unfit::WithoutASequence)?;

        header::read(bits, said, &self.held, obu.layer)
    }

    fn shows_again(&mut self, slot: usize) -> Option<Step> {
        let shown = self.held[slot].clone()?;

        if shown.kind == Kind::Key {
            self.held.fill(Some(Arc::clone(&shown)));
        }

        Some(Step::ShowsAgain(shown))
    }

    fn keeps(&mut self, whole: Begun, ends: usize) -> Coded {
        let Begun { picture, at, tiles } = whole;
        let before = self.held.clone();

        for slot in (0..SLOTS).filter(|slot| picture.refreshes >> slot & 1 == 1) {
            self.held[slot] = Some(Arc::clone(&picture));
        }

        Coded {
            picture,
            before,
            lies: at..ends,
            tiles,
        }
    }
}

fn served(said: &Said) -> Point {
    said.timed.points.first().copied().unwrap_or_default()
}

impl Begun {
    fn is_whole(&self) -> bool {
        self.tiles.len() == self.picture.tiles.count()
    }

    fn takes(&mut self, obu: &Obu<'_>, passed: usize) -> Result<(), Unfit> {
        let tiles = &self.picture.tiles;
        let count = tiles.count();
        let group = obu.payload.get(passed..).ok_or(Unfit::EndsEarly)?;
        let mut bits = Bits::of(group);

        let (first, last) = if count > 1 && bits.flag()? {
            let [across, down] = logs_of(tiles);

            (
                bits.read(across + down)? as usize,
                bits.read(across + down)? as usize,
            )
        } else {
            (0, count - 1)
        };

        if first != self.tiles.len() || last < first || last >= count {
            return Err(Unfit::TilesOutOfOrder);
        }

        let starts = obu.payload_at + passed - self.at;
        let bytes_of_a_size = usize::from(tiles.bytes_of_a_size);

        let mut at = bits.bytes_read();

        for tile in first..=last {
            let left = group.get(at..).ok_or(Unfit::EndsEarly)?;

            let size = if tile == last {
                left.len()
            } else {
                let said = left.get(..bytes_of_a_size).ok_or(Unfit::EndsEarly)?;

                at += bytes_of_a_size;

                said.iter()
                    .rev()
                    .fold(0, |size, byte| size << 8 | usize::from(*byte))
                    + 1
            };

            if size == 0 || at + size > group.len() {
                return Err(Unfit::EndsEarly);
            }

            self.tiles.push(((starts + at) as u32, size as u32));
            at += size;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
