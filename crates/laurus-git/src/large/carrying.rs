use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use gix::{
    Remote, Url,
    credentials::{helper::Action, protocol::Outcome},
    progress::Count,
};
use reqwest::{
    Method,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use tokio::{
    runtime::{Builder, Runtime},
    task::JoinSet,
};

use crate::{
    Repository,
    error::{Error, Result},
    large::{
        batch::{self, Bound, MOST_OBJECTS_ASKED_AT_ONCE, Way, answered, asking, confirming},
        door::{Door, Person, Web, addressed, headed},
        pointer::Pointer,
        reach::{Errand, Line, Load, Tally, authorized_by, basic, hidden, host_of},
        store::Store,
    },
    progress::{Carrying, Progress},
};

const SPOKEN: HeaderValue = HeaderValue::from_static("application/vnd.git-lfs+json");
const ANY_BYTES: HeaderValue = HeaderValue::from_static("application/octet-stream");
const BATCH: &str = "objects/batch";
const MOST_BYTES_OF_AN_ANSWER: u64 = 8 << 20;
const MOST_CARRIED_AT_ONCE: usize = 8;

struct Carrier<'repository> {
    repository: &'repository Repository,
    bound: Bound,
    branch: &'repository str,
    store: Store,
    line: Arc<Line>,
    person: Person,
    over_ssh: Option<Url>,
    runtime: Option<Runtime>,
    asked: Option<Outcome>,
    is_let_in_again: bool,
    progress: &'repository Progress,
    carried: Arc<AtomicUsize>,
}

struct Trip {
    pointer: Pointer,
    by: Errand,
    confirmed: Option<Errand>,
    tally: Tally,
}

fn spoken() -> HeaderMap {
    [(ACCEPT, SPOKEN), (CONTENT_TYPE, SPOKEN)]
        .into_iter()
        .collect()
}

async fn brought(line: &Line, store: &Store, trip: &Trip) -> Result<()> {
    let mut incoming = store.begins()?;

    line.reads(&trip.by, trip.pointer.bytes, |piece| {
        trip.tally.adds(piece.len());
        incoming.takes(piece)
    })
    .await?;

    incoming.lands(store, &trip.pointer)
}

async fn sent(line: &Line, trip: &Trip) -> Result<()> {
    line.runs(&trip.by).await?;

    if let Some(confirmed) = &trip.confirmed {
        line.runs(confirmed).await?;
    }

    Ok(())
}

async fn made(line: Arc<Line>, store: Store, bound: Bound, trip: Trip) -> (Pointer, Result<()>) {
    let done = match bound {
        Bound::Here => brought(&line, &store, &trip).await,
        Bound::There => sent(&line, &trip).await,
    };

    if done.is_err() {
        trip.tally.is_undone();
    }

    (trip.pointer, done)
}

impl Carrier<'_> {
    fn trip(
        &self,
        pointer: Pointer,
        by: &batch::Action,
        then: Option<&batch::Action>,
    ) -> Result<Trip> {
        let tally = Tally::within(&self.carried);
        let to = |action: &batch::Action, method, load| {
            Ok(Errand {
                method,
                address: addressed(&action.href, self.line.takes_plain())?,
                headers: headed(action.header.as_ref())?,
                load,
            })
        };

        let mut by = match self.bound {
            Bound::Here => to(by, Method::GET, Load::Nothing)?,

            Bound::There => to(
                by,
                Method::PUT,
                Load::Kept {
                    path: self.store.path_of(&pointer.oid),
                    bytes: pointer.bytes,
                    tally: tally.clone(),
                },
            )?,
        };

        if self.bound == Bound::There {
            by.headers.entry(CONTENT_TYPE).or_insert(ANY_BYTES);
        }

        let confirmed = then
            .map(|then| {
                let mut errand = to(then, Method::POST, Load::Words(confirming(&pointer)?))?;

                for (name, value) in spoken() {
                    if let Some(name) = name {
                        errand.headers.entry(name).or_insert(value);
                    }
                }

                Ok(errand)
            })
            .transpose()?;

        Ok(Trip {
            pointer,
            by,
            confirmed,
            tally,
        })
    }

    async fn ways(&self, left: &[Pointer]) -> Result<Vec<(Pointer, Way)>> {
        let address = format!(
            "{}/{BATCH}",
            self.line.home().as_str().trim_end_matches('/')
        );
        let errand = Errand {
            method: Method::POST,
            address: addressed(&address, self.line.takes_plain())?,
            headers: spoken(),
            load: Load::Words(asking(self.bound, self.branch, left)?),
        };
        let mut said = Vec::new();

        self.line
            .reads(&errand, MOST_BYTES_OF_AN_ANSWER, |piece| {
                said.extend_from_slice(piece);

                Ok(())
            })
            .await?;

        answered(&said, left, self.bound)
    }

    async fn goes(&self, left: &mut Vec<Pointer>, lacking: &mut Vec<Pointer>) -> Result<()> {
        let mut trips = Vec::new();
        let mut trouble = None;

        for (pointer, way) in self.ways(left).await? {
            match way {
                Way::Carried { by, confirmed } => {
                    if self.bound == Bound::There && !self.store.has(&pointer) {
                        lacking.push(pointer);
                        left.retain(|other| *other != pointer);
                    } else {
                        trips.push(self.trip(pointer, &by, confirmed.as_ref())?);
                    }
                }

                Way::AlreadyThere => left.retain(|other| *other != pointer),

                Way::Lacking => {
                    lacking.push(pointer);
                    left.retain(|other| *other != pointer);
                }

                Way::Refused { status } => {
                    trouble.get_or_insert(Error::Turned {
                        host: host_of(self.line.home()),
                        status,
                    });
                }
            }
        }

        let mut under_way = JoinSet::new();
        let mut trips = trips.into_iter();

        loop {
            while under_way.len() < MOST_CARRIED_AT_ONCE
                && trouble.is_none()
                && let Some(trip) = trips.next()
            {
                under_way.spawn(made(
                    Arc::clone(&self.line),
                    self.store.clone(),
                    self.bound,
                    trip,
                ));
            }

            match under_way.join_next().await {
                None => break,
                Some(Ok((pointer, Ok(())))) => left.retain(|other| *other != pointer),

                Some(Ok((_, Err(error)))) => {
                    trouble.get_or_insert(error);
                }

                Some(Err(source)) => {
                    trouble.get_or_insert(Error::CutShort { source });
                }
            }
        }

        trouble.map_or(Ok(()), Err)
    }

    fn is_known_now(&mut self, host: &str) -> Result<bool> {
        if host != host_of(self.line.home()) {
            return Ok(false);
        }

        if let Some(url) = self.over_ssh.clone() {
            if self.is_let_in_again {
                return Ok(false);
            }

            let web = self
                .repository
                .let_in_over_ssh(&url, self.bound, self.progress)?;

            self.is_let_in_again = true;
            self.opens(web)?;

            return Ok(true);
        }

        if let Some(refused) = self.asked.take() {
            self.answers()?(refused.next.erase()).ok();

            return Ok(false);
        }

        if !self.line.takes_credentials() || self.line.headers.contains_key(AUTHORIZATION) {
            return Ok(false);
        }

        let mut url = self.url()?;

        url.set_user(self.person.user.clone());

        let outcome = self.answers()?(Action::get_for_url(url.to_bstring()));

        let Ok(Some(outcome)) = outcome else {
            return Ok(false);
        };
        let Some(authorized) = authorized_by(&outcome) else {
            return Ok(false);
        };

        self.asked = Some(outcome);
        self.is_authorized_by(authorized)?;

        Ok(true)
    }

    fn is_authorized_by(&mut self, authorized: HeaderValue) -> Result<()> {
        let mut headers = self.line.headers.clone();

        headers.insert(AUTHORIZATION, authorized);
        self.line = Arc::new(Line::to(
            self.line.home().clone(),
            self.line.takes_plain(),
            headers,
            self.progress.stopping(),
        )?);

        Ok(())
    }

    fn opens(&mut self, web: Web) -> Result<()> {
        self.line = Arc::new(Line::to(
            web.address,
            web.takes_plain,
            web.headers,
            self.progress.stopping(),
        )?);

        Ok(())
    }

    fn url(&self) -> Result<Url> {
        let home = self.line.home().as_str();

        gix::url::parse(home).map_err(|_| Error::LeadsElsewhere {
            address: home.to_owned(),
        })
    }

    fn answers(&self) -> Result<crate::pushing::Answers> {
        self.repository.answers_for(self.url()?)
    }

    fn carries(&mut self, wanted: &[Pointer]) -> Result<Vec<Pointer>> {
        let mut lacking = Vec::new();

        let Some(runtime) = self.runtime.take() else {
            return Ok(lacking);
        };
        let done = self.carries_on(&runtime, wanted, &mut lacking);

        runtime.shutdown_background();
        done?;

        if let Some(asked) = self.asked.take() {
            self.answers()?(asked.next.store()).ok();
        }

        Ok(lacking)
    }

    fn carries_on(
        &mut self,
        runtime: &Runtime,
        wanted: &[Pointer],
        lacking: &mut Vec<Pointer>,
    ) -> Result<()> {
        for asked in wanted.chunks(MOST_OBJECTS_ASKED_AT_ONCE) {
            let mut left = asked.to_vec();

            self.is_let_in_again = false;

            while !left.is_empty() {
                let before = left.len();

                match runtime.block_on(self.goes(&mut left, lacking)) {
                    Ok(()) => break,
                    Err(Error::Stopped) => return Err(Error::Stopped),

                    Err(Error::Unknown { host }) => {
                        self.is_let_in_again &= left.len() == before;

                        if !self.is_known_now(&host)? && left.len() == before {
                            return Err(Error::Unknown { host });
                        }
                    }

                    Err(error) if left.len() == before => return Err(error),

                    Err(error) => {
                        tracing::warn!(%error, left = left.len(), "asking again for the large files left");
                    }
                }
            }
        }

        Ok(())
    }
}

fn handed(
    from: &Store,
    to: &Store,
    wanted: &[Pointer],
    progress: &Progress,
    carried: &AtomicUsize,
) -> Result<Vec<Pointer>> {
    let mut lacking = Vec::new();

    for pointer in wanted {
        progress.unless_stopped()?;

        if to.has(pointer) {
            continue;
        }

        if from.has(pointer) {
            from.hands(pointer, to)?;
            carried.fetch_add(pointer.bytes as usize, Ordering::Relaxed);
        } else {
            lacking.push(*pointer);
        }
    }

    Ok(lacking)
}

impl Repository {
    pub(crate) fn carries_large_files(
        &self,
        wanted: &[Pointer],
        remote: &Remote<'_>,
        branch: &str,
        bound: Bound,
        progress: &Progress,
    ) -> Result<Vec<Pointer>> {
        if wanted.is_empty() {
            return Ok(Vec::new());
        }

        let step = progress.step(match bound {
            Bound::Here => Carrying::Fetching.name(),
            Bound::There => Carrying::Sending.name(),
        });
        let whole: u64 = wanted.iter().map(|pointer| pointer.bytes).sum();

        step.init(Some(whole as usize), None);

        let store = self.store();
        let web = match self.door(remote, bound, progress)? {
            Door::Web(web) => *web,

            Door::Folder(folder) => {
                let there = Store::of(&folder);
                let (from, to) = match bound {
                    Bound::Here => (&there, &store),
                    Bound::There => (&store, &there),
                };

                return handed(from, to, wanted, progress, &step.counter());
            }
        };

        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|source| Error::NoRuntime { source })?;

        let mut headers = web.headers.clone();

        if let Person {
            user,
            password: Some(password),
        } = &web.person
            && let Some(authorized) = hidden(&basic(user.as_deref().unwrap_or_default(), password))
        {
            headers.insert(AUTHORIZATION, authorized);
        }

        let line = Line::to(web.address, web.takes_plain, headers, progress.stopping())?;

        Carrier {
            repository: self,
            bound,
            branch,
            store,
            line: Arc::new(line),
            person: web.person,
            over_ssh: web.over_ssh,
            runtime: Some(runtime),
            asked: None,
            is_let_in_again: false,
            progress,
            carried: step.counter(),
        }
        .carries(wanted)
    }
}
