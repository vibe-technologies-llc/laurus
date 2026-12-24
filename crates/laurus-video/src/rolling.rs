use std::{
    collections::VecDeque,
    fmt,
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    },
    thread::Builder,
};

use laurus_core::{
    av1::{Held, Picture},
    span, waiting,
};

use crate::{
    decoding::{Decoded, Decoding, MOST_PIXELS},
    error::{Error, Result},
    film::{Film, opened},
    pictures::{Pictures, Step, Unfit},
    reading::{Packet, Reading},
    screen::{Handover, OnTheProcessor, Screen, Shot, Stopped},
    sequence::is_a_key_picture,
};

pub const STILLS_AHEAD: usize = 2;

const ROLLER: &str = "laurus-film";
const SECONDS_LOOKED_BACK_FOR_A_KEY: [f64; 8] = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0];
const LEEWAY_OF_A_PLACE: f64 = 1e-6;

#[derive(Clone, PartialEq)]
pub struct Still<Texels = Vec<u8>> {
    pub seconds: f64,
    pub lasts: f64,
    pub size: [u32; 2],
    pub texels: Texels,
}

enum Coming<S: Screen> {
    Still(Still<S::Texels>),
    Ends,
    Fails(Stopped<S::Error>),
}

pub struct Rolling<S: Screen = OnTheProcessor> {
    coming: Receiver<Coming<S>>,
    waiting: VecDeque<Still<S::Texels>>,
    shown: Option<f64>,
    has_ended: bool,
    failed: Option<Stopped<S::Error>>,
    dropped: usize,
}

impl<Texels> fmt::Debug for Still<Texels> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Still")
            .field("seconds", &self.seconds)
            .field("lasts", &self.lasts)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

struct Roller<S: Screen> {
    film: Film,
    screen: S,
    from: f64,
    given: Option<f64>,
    into: SyncSender<Coming<S>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Goes {
    On,
    Unheard,
}

enum Rolled<E: std::error::Error + 'static> {
    Through,
    HandsOver(Handover<E>),
}

struct Kept<Taken>(Vec<(Arc<Picture>, Taken)>);

impl<Taken> Kept<Taken> {
    fn of(&self, picture: &Arc<Picture>) -> Option<&Taken> {
        self.0
            .iter()
            .find(|(kept, _)| Arc::ptr_eq(kept, picture))
            .map(|(_, taken)| taken)
    }

    fn only_what_is(&mut self, held: &Held) {
        self.0
            .retain(|(kept, _)| held.iter().flatten().any(|held| Arc::ptr_eq(held, kept)));
    }
}

fn keyed_from(film: &Film, from: f64) -> Result<(Reading, Option<Packet>)> {
    let _finds = span("find a key picture");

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

impl<S: Screen> Roller<S> {
    fn passes_over(&self, seconds: f64, lasts: f64) -> bool {
        let is_before = lasts > 0.0 && seconds + lasts <= self.from + LEEWAY_OF_A_PLACE;
        let was_given = self
            .given
            .is_some_and(|given| seconds <= given + LEEWAY_OF_A_PLACE);

        is_before || was_given
    }

    fn developed(&mut self, shot: Shot<'_, S::Taken>) -> std::result::Result<S::Texels, S::Error> {
        let _develops = span("develop a picture");

        self.screen.develops(shot)
    }

    fn gives(&mut self, (seconds, lasts): (f64, f64), size: [u32; 2], texels: S::Texels) -> Goes {
        let still = Still {
            seconds,
            lasts,
            size,
            texels,
        };

        self.given = Some(seconds);

        let _waits = waiting("wait until a picture is wanted");

        match self.into.send(Coming::Still(still)) {
            Ok(()) => Goes::On,
            Err(_) => Goes::Unheard,
        }
    }

    fn gives_the_decoded(
        &mut self,
        decoded: &mut Vec<Decoded>,
    ) -> std::result::Result<Goes, Stopped<S::Error>> {
        for one in decoded.drain(..) {
            if self.passes_over(one.seconds, one.lasts) {
                continue;
            }

            let texels = self
                .developed(Shot::Decoded(&one.planes))
                .map_err(|source| Stopped::Screen { source })?;

            if self.gives((one.seconds, one.lasts), one.planes.size, texels) == Goes::Unheard {
                return Ok(Goes::Unheard);
            }
        }

        Ok(Goes::On)
    }

    fn gives_the_taken(
        &mut self,
        packet: &Packet,
        size: [u32; 2],
        taken: &S::Taken,
    ) -> std::result::Result<Goes, Handover<S::Error>> {
        if self.passes_over(packet.seconds, packet.lasts) {
            return Ok(Goes::On);
        }

        let texels = self
            .developed(Shot::Taken(taken))
            .map_err(|source| Handover::Refused { source })?;

        Ok(self.gives((packet.seconds, packet.lasts), size, texels))
    }

    fn takes(
        &mut self,
        packet: &Packet,
        pictures: &mut Pictures,
        kept: &mut Kept<S::Taken>,
    ) -> std::result::Result<Goes, Handover<S::Error>> {
        for step in pictures.steps(&packet.data)? {
            let went = match step {
                Step::Begins(sequence) => {
                    self.screen
                        .takes(&sequence)
                        .map_err(|source| Handover::Refused { source })?;

                    Goes::On
                }

                Step::Decodes(coded) => {
                    let taken = {
                        let _hands = span("hand a picture to the card");

                        self.screen
                            .decodes(&coded.within(&packet.data))
                            .map_err(|source| Handover::Refused { source })?
                    };

                    if coded.picture.can_be_shown_later {
                        kept.0.push((Arc::clone(&coded.picture), taken.clone()));
                    }

                    if coded.picture.is_shown {
                        self.gives_the_taken(packet, coded.picture.size, &taken)?
                    } else {
                        Goes::On
                    }
                }

                Step::ShowsAgain(picture) => {
                    let taken = kept.of(&picture).ok_or(Unfit::ShowsWhatIsNotKept)?;

                    self.gives_the_taken(packet, picture.size, taken)?
                }
            };

            if went == Goes::Unheard {
                return Ok(Goes::Unheard);
            }
        }

        kept.only_what_is(pictures.held());

        Ok(Goes::On)
    }

    fn rolls_on_the_screen(&mut self) -> Result<Rolled<S::Error>> {
        let (mut reading, mut next) = keyed_from(&self.film, self.from)?;
        let mut pictures = Pictures::of(*self.film.sequence());
        let mut kept = Kept(Vec::new());

        while let Some(packet) = next {
            match self.takes(&packet, &mut pictures, &mut kept) {
                Ok(Goes::On) => {}
                Ok(Goes::Unheard) => return Ok(Rolled::Through),
                Err(why) => return Ok(Rolled::HandsOver(why)),
            }

            next = reading.next()?;
        }

        Ok(Rolled::Through)
    }

    fn rolls_by_itself(&mut self) -> std::result::Result<(), Stopped<S::Error>> {
        let from = self.given.unwrap_or(self.from).max(self.from);
        let (mut reading, mut next) = keyed_from(&self.film, from)?;
        let mut decoding = Decoding::new(reading.sequence(), MOST_PIXELS)?;
        let mut decoded = Vec::new();

        while let Some(packet) = next {
            {
                let _decodes = span("decode a picture");

                decoding.give(packet, &mut decoded)?;
            }

            if self.gives_the_decoded(&mut decoded)? == Goes::Unheard {
                return Ok(());
            }

            next = reading.next()?;
        }

        decoding.drain(&mut decoded)?;
        self.gives_the_decoded(&mut decoded)?;

        Ok(())
    }

    fn rolls(&mut self) -> std::result::Result<(), Stopped<S::Error>> {
        if self.screen.decodes_films() {
            match self.rolls_on_the_screen()? {
                Rolled::Through => return Ok(()),
                Rolled::HandsOver(why) => self.screen.hands_over(why),
            }
        }

        self.rolls_by_itself()
    }
}

impl<S: Screen> Rolling<S> {
    pub(crate) fn of(film: Film, screen: S, from: f64) -> Result<Self> {
        let (into, coming) = sync_channel(STILLS_AHEAD);
        let mut roller = Roller {
            film,
            screen,
            from,
            given: None,
            into,
        };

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

    pub fn at(&mut self, seconds: f64) -> Option<Still<S::Texels>> {
        let mut chosen: Option<Still<S::Texels>> = None;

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

    pub fn waits_for_what_comes_next(&mut self) -> bool {
        self.takes_what_came();

        self.waiting.is_empty() && !self.has_ended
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

    pub const fn take_failure(&mut self) -> Option<Stopped<S::Error>> {
        self.failed.take()
    }
}
