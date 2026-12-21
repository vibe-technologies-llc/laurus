use std::{
    collections::VecDeque,
    fmt,
    sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    thread::Builder,
};

use crate::{
    converting::Converter,
    decoding::{Decoded, Decoding, MOST_PIXELS},
    error::{Error, Result},
    film::{Film, opened},
    reading::{Packet, Reading},
    sequence::is_a_key_picture,
};

pub const STILLS_AHEAD: usize = 2;

const ROLLER: &str = "laurus-film";
const SECONDS_LOOKED_BACK_FOR_A_KEY: [f64; 8] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0];
const LEEWAY_OF_A_PLACE: f64 = 1e-6;

#[derive(Clone, PartialEq)]
pub struct Still {
    pub seconds: f64,
    pub lasts: f64,
    pub size: [u32; 2],
    pub texels: Vec<u8>,
}

enum Coming {
    Still(Still),
    Ends,
    Fails(Error),
}

pub struct Rolling {
    coming: Receiver<Coming>,
    waiting: VecDeque<Still>,
    shown: Option<f64>,
    has_ended: bool,
    failed: Option<Error>,
    dropped: usize,
}

impl fmt::Debug for Still {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Still")
            .field("seconds", &self.seconds)
            .field("lasts", &self.lasts)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

struct Roller {
    film: Film,
    from: f64,
    into: SyncSender<Coming>,
}

fn keyed_from(film: &Film, from: f64) -> Result<(Reading, Option<Packet>)> {
    if from <= 0.0 {
        let mut reading = opened(film.path(), film.opens())?;

        let first = reading.next()?;

        return Ok((reading, first));
    }

    for back in SECONDS_LOOKED_BACK_FOR_A_KEY {
        let mut reading = opened(film.path(), film.opens())?;
        let looked_from = (from - back).max(0.0);

        reading.seek(looked_from)?;

        while let Some(packet) = reading.next()? {
            if packet.seconds > from + LEEWAY_OF_A_PLACE {
                break;
            }

            if is_a_key_picture(&packet.data) {
                return Ok((reading, Some(packet)));
            }
        }

        if looked_from <= 0.0 {
            break;
        }
    }

    keyed_from(film, 0.0)
}

impl Roller {
    fn gives(&self, decoded: &mut Vec<Decoded>, converter: &Converter) -> bool {
        for one in decoded.drain(..) {
            if one.lasts > 0.0 && one.seconds + one.lasts <= self.from + LEEWAY_OF_A_PLACE {
                continue;
            }

            let still = Still {
                seconds: one.seconds,
                lasts: one.lasts,
                size: one.planes.size,
                texels: converter.halves(&one.planes),
            };

            if self.into.send(Coming::Still(still)).is_err() {
                return false;
            }
        }

        true
    }

    fn rolls(&self) -> Result<()> {
        let converter = self.film.converter()?;
        let (mut reading, first) = keyed_from(&self.film, self.from)?;
        let mut decoding = Decoding::new(reading.sequence(), MOST_PIXELS)?;
        let mut decoded = Vec::new();
        let mut next = first;

        while let Some(packet) = next {
            decoding.give(packet, &mut decoded)?;

            if !self.gives(&mut decoded, &converter) {
                return Ok(());
            }

            next = reading.next()?;
        }

        decoding.drain(&mut decoded)?;
        self.gives(&mut decoded, &converter);

        Ok(())
    }
}

impl Rolling {
    pub(crate) fn of(film: Film, from: f64) -> Result<Self> {
        let (into, coming) = sync_channel(STILLS_AHEAD);
        let roller = Roller { film, from, into };

        Builder::new()
            .name(ROLLER.to_owned())
            .spawn(move || {
                let said = match roller.rolls() {
                    Ok(()) => Coming::Ends,
                    Err(error) => Coming::Fails(error),
                };

                roller.into.send(said).ok();
            })
            .map_err(|source| Error::NoThread { source })?;

        Ok(Self {
            coming,
            waiting: VecDeque::new(),
            shown: None,
            has_ended: false,
            failed: None,
            dropped: 0,
        })
    }

    fn takes_what_came(&mut self) {
        while self.waiting.len() < STILLS_AHEAD && !self.has_ended {
            match self.coming.try_recv() {
                Ok(Coming::Still(still)) => self.waiting.push_back(still),
                Ok(Coming::Ends) | Err(TryRecvError::Disconnected) => self.has_ended = true,

                Ok(Coming::Fails(error)) => {
                    self.failed = Some(error);
                    self.has_ended = true;
                }

                Err(TryRecvError::Empty) => return,
            }
        }
    }

    pub fn at(&mut self, seconds: f64) -> Option<Still> {
        let mut chosen: Option<Still> = None;

        loop {
            self.takes_what_came();

            let Some(front) = self.waiting.front() else {
                break;
            };
            let is_due = front.seconds <= seconds + LEEWAY_OF_A_PLACE;
            let is_the_first = self.shown.is_none() && chosen.is_none();

            if !is_due && !is_the_first {
                break;
            }

            if chosen.is_some() {
                self.dropped += 1;
            }

            chosen = self.waiting.pop_front();
        }

        if let Some(still) = &chosen {
            self.shown = Some(still.seconds);
        }

        chosen
    }

    pub fn waits_for_its_first(&mut self) -> bool {
        self.takes_what_came();

        self.shown.is_none() && self.waiting.is_empty() && !self.has_ended
    }

    pub fn has_ended(&mut self) -> bool {
        self.takes_what_came();

        self.has_ended && self.waiting.is_empty()
    }

    pub const fn shown(&self) -> Option<f64> {
        self.shown
    }

    pub const fn dropped(&self) -> usize {
        self.dropped
    }

    pub const fn take_failure(&mut self) -> Option<Error> {
        self.failed.take()
    }
}
