mod landing;
mod lent;
mod looking;

use std::{
    collections::VecDeque,
    io,
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread::{Builder, JoinHandle},
};

use laurus_fetch::{Asked, Form, Giver, Going, Offer, Reach, Through};

use self::landing::{Taken, taken_in};
pub use self::{
    landing::{any_here, file_here},
    looking::{Known, Looker, Told, Turn},
};
use crate::error::{Error, Result};

const FETCHER: &str = "laurus-fetcher";

#[derive(Debug, thiserror::Error)]
pub enum NotFetched {
    #[error("the thread that fetches could not be started")]
    NoThread {
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Fetch { source: laurus_fetch::Error },
    #[error("what came cannot be made an asset of")]
    Asset {
        #[source]
        source: laurus_asset::Error,
    },
    #[error("{} is asked for by it and did not come with it", file.display())]
    Lacks { file: PathBuf },
    #[error("no colour came with it")]
    NoColour,
    #[error("the thread that fetches stopped before it was done")]
    Stopped,
}

struct Wanted {
    offer: Offer,
    form: Form,
    project: PathBuf,
    settings: PathBuf,
    going: Going,
}

struct Fetcher {
    wants: Option<Sender<Wanted>>,
    came: Receiver<std::result::Result<Taken, NotFetched>>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug)]
pub struct Fetch {
    pub of: Known,
    pub named: String,
    pub form: String,
    bytes: u64,
    going: Going,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Landed {
    pub named: String,
    pub giver: Giver,
    pub file: String,
    pub is_from_another_project: bool,
}

#[derive(Default)]
pub struct Fetching {
    through: Through,
    looker: Option<Looker>,
    fetcher: Option<Fetcher>,
    goes: VecDeque<Fetch>,
}

fn refused(named: String, why: NotFetched) -> Error {
    Error::Fetching {
        named,
        source: Box::new(why),
    }
}

impl NotFetched {
    pub const fn is_given_up(&self) -> bool {
        matches!(
            self,
            Self::Fetch {
                source: laurus_fetch::Error::GivenUp
            }
        )
    }
}

impl Fetcher {
    fn begun(through: Through) -> std::result::Result<Self, NotFetched> {
        let reach = Reach::new(through).map_err(|source| NotFetched::Fetch { source })?;
        let (wants, wanted) = channel::<Wanted>();
        let (says, came) = channel();

        let thread = Builder::new()
            .name(FETCHER.to_owned())
            .spawn(move || {
                for Wanted {
                    offer,
                    form,
                    project,
                    settings,
                    going,
                } in wanted
                {
                    let taken = if going.stop.is_asked() {
                        Err(NotFetched::Fetch {
                            source: laurus_fetch::Error::GivenUp,
                        })
                    } else {
                        taken_in(&reach, (&offer, &form), (&project, &settings), &going)
                    };

                    if says.send(taken).is_err() {
                        return;
                    }
                }
            })
            .map_err(|source| NotFetched::NoThread { source })?;

        Ok(Self {
            wants: Some(wants),
            came,
            thread: Some(thread),
        })
    }
}

impl Fetch {
    pub fn share(&self) -> f32 {
        (self.going.came() as f64 / self.bytes.max(1) as f64).min(1.0) as f32
    }

    pub fn is_stopping(&self) -> bool {
        self.going.stop.is_asked()
    }

    pub fn stops(&self) {
        self.going.stop.asks();
    }
}

impl Fetching {
    #[cfg(test)]
    pub fn through(through: Through) -> Self {
        Self {
            through,
            looker: None,
            fetcher: None,
            goes: VecDeque::new(),
        }
    }

    #[cfg(test)]
    pub const fn has_asked_nothing(&self) -> bool {
        self.looker.is_none() && self.fetcher.is_none()
    }

    pub fn looks_for(&mut self, giver: Giver, asked: Asked) -> Result<Turn> {
        let looker = match &mut self.looker {
            Some(looker) => looker,

            None => {
                let begun = Looker::begun(self.through)
                    .map_err(|why| refused(giver.named().to_owned(), why))?;

                self.looker.insert(begun)
            }
        };

        Ok(looker.asks(giver, asked))
    }

    pub const fn looker(&self) -> Option<&Looker> {
        self.looker.as_ref()
    }

    pub fn fetches(
        &mut self,
        (offer, form): (&Offer, &Form),
        project: PathBuf,
        settings: PathBuf,
    ) -> Result<()> {
        let fetcher = match &self.fetcher {
            Some(fetcher) => fetcher,

            None => {
                let begun =
                    Fetcher::begun(self.through).map_err(|why| refused(offer.name.clone(), why))?;

                self.fetcher.insert(begun)
            }
        };
        let going = Going::default();
        let wanted = Wanted {
            offer: offer.clone(),
            form: form.clone(),
            project,
            settings,
            going: going.clone(),
        };

        if let Some(wants) = &fetcher.wants
            && wants.send(wanted).is_ok()
        {
            self.goes.push_back(Fetch {
                of: Known::from(offer),
                named: offer.name.clone(),
                form: form.word(),
                bytes: form.bytes,
                going,
            });
        }

        Ok(())
    }

    pub fn first(&self) -> Option<&Fetch> {
        self.goes.front()
    }

    pub fn going(&self, of: &Known, form: &str) -> Option<&Fetch> {
        self.goes
            .iter()
            .find(|fetch| fetch.of == *of && fetch.form == form)
    }

    pub fn finishes(&mut self) -> Option<Result<Landed>> {
        let fetcher = self.fetcher.as_ref()?;

        let taken = match fetcher.came.try_recv() {
            Ok(taken) => taken,
            Err(TryRecvError::Empty) => return None,

            Err(TryRecvError::Disconnected) => {
                if self.goes.len() <= 1 {
                    self.fetcher = None;
                }

                Err(NotFetched::Stopped)
            }
        };
        let fetch = self.goes.pop_front()?;

        Some(match taken {
            Ok(Taken {
                file,
                is_from_another_project,
            }) => Ok(Landed {
                named: fetch.named,
                giver: fetch.of.giver,
                file,
                is_from_another_project,
            }),

            Err(why) => Err(refused(fetch.named, why)),
        })
    }
}

impl Drop for Fetching {
    fn drop(&mut self) {
        for fetch in &self.goes {
            fetch.stops();
        }

        if let Some(fetcher) = &mut self.fetcher {
            fetcher.wants = None;

            if let Some(thread) = fetcher.thread.take() {
                thread.join().ok();
            }
        }
    }
}
