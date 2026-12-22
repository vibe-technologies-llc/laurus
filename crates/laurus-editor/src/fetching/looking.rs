use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread::{Builder, JoinHandle},
};

use egui::ColorImage;
use laurus_asset::shown_in_srgb;
use laurus_fetch::{Asked, Error, Form, Giver, Gives, Kind, Offer, Page, Reach, Stop, Through};
use parking_lot::{Condvar, Mutex};

use super::NotFetched;
use crate::panels::packs::shrunk;

const LOOKER: &str = "laurus-looker";
const MOST_TEXELS_ACROSS: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn(u64);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Known {
    pub giver: Giver,
    pub kind: Kind,
    pub id: String,
}

#[derive(Debug)]
pub enum Told {
    Offers {
        turn: Turn,
        page: Result<Page, Error>,
    },
    Forms {
        of: Known,
        forms: Result<Vec<Form>, Error>,
    },
    Picture {
        of: Known,
        image: Option<ColorImage>,
    },
    PictureGivenUp {
        of: Known,
    },
}

enum Work {
    Offers {
        turn: Turn,
        giver: Giver,
        asked: Asked,
    },
    Forms(Offer),
    Picture(Offer),
}

#[derive(Default)]
struct Board {
    offers: Option<Work>,
    forms: Option<Work>,
    pictures: Vec<Work>,
    now: Option<(Stop, bool)>,
    ends: bool,
}

#[derive(Default)]
struct Shared {
    board: Mutex<Board>,
    changed: Condvar,
}

pub struct Looker {
    shared: Arc<Shared>,
    told: Receiver<Told>,
    thread: Option<JoinHandle<()>>,
    turns: u64,
}

impl From<&Offer> for Known {
    fn from(offer: &Offer) -> Self {
        Self {
            giver: offer.giver,
            kind: offer.kind,
            id: offer.id.clone(),
        }
    }
}

impl Board {
    fn takes(&mut self) -> Option<Work> {
        self.offers
            .take()
            .or_else(|| self.forms.take())
            .or_else(|| self.pictures.pop())
    }

    fn gives_up_a_picture(&self) {
        if let Some((stop, true)) = &self.now {
            stop.asks();
        }
    }

    fn gives_up_what_goes(&self) {
        if let Some((stop, _)) = &self.now {
            stop.asks();
        }
    }
}

impl Shared {
    fn next(&self) -> Option<(Work, Stop)> {
        let mut board = self.board.lock();

        board.now = None;

        loop {
            if board.ends {
                return None;
            }

            if let Some(work) = board.takes() {
                let stop = Stop::default();

                board.now = Some((stop.clone(), matches!(work, Work::Picture(_))));

                return Some((work, stop));
            }

            self.changed.wait(&mut board);
        }
    }

    fn told(&self, changes: impl FnOnce(&mut Board)) {
        changes(&mut self.board.lock());
        self.changed.notify_one();
    }
}

fn pictured(offer: &Offer, reach: &Reach, stop: &Stop) -> Told {
    let of = Known::from(offer);

    let bytes = match offer.picture(reach, stop) {
        Ok(bytes) => bytes,
        Err(Error::GivenUp) => return Told::PictureGivenUp { of },

        Err(error) => {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                id = offer.id,
                "a small picture did not come"
            );

            None
        }
    };
    let image = bytes.and_then(|bytes| {
        shown_in_srgb(&bytes)
            .inspect_err(|error| {
                tracing::debug!(
                    error = error as &dyn std::error::Error,
                    id = offer.id,
                    "a small picture could not be read"
                );
            })
            .ok()
            .map(|picture| shrunk(&picture, MOST_TEXELS_ACROSS))
    });

    Told::Picture { of, image }
}

fn looks(shared: &Shared, reach: &Reach, tells: &Sender<Told>) {
    let mut libraries: BTreeMap<Giver, Box<dyn Gives>> = BTreeMap::new();

    while let Some((work, stop)) = shared.next() {
        let told = match work {
            Work::Offers { turn, giver, asked } => Told::Offers {
                turn,
                page: libraries
                    .entry(giver)
                    .or_insert_with(|| giver.opened())
                    .offers(&asked, reach, &stop),
            },

            Work::Forms(offer) => Told::Forms {
                of: Known::from(&offer),
                forms: libraries
                    .entry(offer.giver)
                    .or_insert_with(|| offer.giver.opened())
                    .forms(&offer, reach, &stop),
            },

            Work::Picture(offer) => pictured(&offer, reach, &stop),
        };

        if tells.send(told).is_err() {
            return;
        }
    }
}

impl Looker {
    pub fn begun(through: Through) -> Result<Self, NotFetched> {
        let reach = Reach::new(through).map_err(|source| NotFetched::Fetch { source })?;
        let shared = Arc::<Shared>::default();
        let its_own = Arc::clone(&shared);
        let (tells, told) = channel();

        let thread = Builder::new()
            .name(LOOKER.to_owned())
            .spawn(move || looks(&its_own, &reach, &tells))
            .map_err(|source| NotFetched::NoThread { source })?;

        Ok(Self {
            shared,
            told,
            thread: Some(thread),
            turns: 0,
        })
    }

    pub fn asks(&mut self, giver: Giver, asked: Asked) -> Turn {
        self.turns += 1;

        let turn = Turn(self.turns);

        self.shared.told(|board| {
            board.gives_up_what_goes();
            board.pictures.clear();
            board.forms = None;
            board.offers = Some(Work::Offers { turn, giver, asked });
        });

        turn
    }

    pub fn wants_the_forms_of(&self, offer: &Offer) {
        self.shared.told(|board| {
            board.gives_up_a_picture();
            board.forms = Some(Work::Forms(offer.clone()));
        });
    }

    pub fn wants_the_picture_of(&self, offer: &Offer) {
        self.shared
            .told(|board| board.pictures.push(Work::Picture(offer.clone())));
    }

    pub fn hears(&self) -> impl Iterator<Item = Told> {
        self.told.try_iter()
    }
}

impl Drop for Looker {
    fn drop(&mut self) {
        self.shared.told(|board| {
            board.gives_up_what_goes();
            board.ends = true;
        });

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}
