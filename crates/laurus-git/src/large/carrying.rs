use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use gix::{Remote, progress::Count};
use reqwest::{
    Method, Response, StatusCode,
    header::{CONTENT_RANGE, CONTENT_TYPE, HeaderValue, RANGE},
};
use tokio::task::JoinSet;

use crate::{
    Repository,
    error::{Error, Result},
    large::{
        batch::{self, Bound, MOST_OBJECTS_ASKED_AT_ONCE, Way, answered, asking, confirming},
        caller::{Caller, Reached, beside, spoken},
        door::{addressed, headed},
        pointer::Pointer,
        reach::{Errand, Line, Load, Tally, host_of},
        store::{Incoming, Store},
    },
    progress::{Carrying, Progress},
};

const ANY_BYTES: HeaderValue = HeaderValue::from_static("application/octet-stream");
const IN_BYTES: &str = "bytes";
const BATCH: &str = "objects/batch";
const MOST_BYTES_OF_AN_ANSWER: u64 = 8 << 20;
const MOST_CARRIED_AT_ONCE: usize = 8;

struct Carrier<'going, 'repository> {
    caller: &'going mut Caller<'repository>,
    bound: Bound,
    branch: &'going str,
    store: Store,
    asks_alone: bool,
    carried: Arc<AtomicUsize>,
}

struct Trip {
    pointer: Pointer,
    by: Errand,
    confirmed: Option<Errand>,
    tally: Tally,
}

fn goes_on_from(answer: &Response, from: u64) -> bool {
    answer.status() == StatusCode::PARTIAL_CONTENT
        && answer
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|range| range.to_str().ok())
            .and_then(|range| range.strip_prefix(IN_BYTES))
            .and_then(|range| range.trim_start().split_once('-'))
            .is_some_and(|(begins, _)| begins.parse() == Ok(from))
}

async fn the_rest(line: &Line, trip: &Trip, incoming: &mut Incoming) -> Result<()> {
    let whole = trip.pointer.bytes;
    let from = incoming.bytes();

    if from == whole {
        return Ok(());
    }

    if from > 0 {
        let mut by = trip.by.clone();

        if let Ok(range) = HeaderValue::from_str(&format!("{IN_BYTES}={from}-")) {
            by.headers.insert(RANGE, range);
        }

        match line.runs(&by).await {
            Ok((host, answer)) if goes_on_from(&answer, from) => {
                return line
                    .hears(&host, answer, whole - from, |piece| {
                        trip.tally.adds(piece.len());
                        incoming.takes(piece)
                    })
                    .await;
            }

            Ok(_) => {}
            Err(Error::Turned { status, .. }) if status == StatusCode::RANGE_NOT_SATISFIABLE => {}
            Err(error) => return Err(error),
        }

        trip.tally.is_undone();
        incoming.starts_over()?;
    }

    line.reads(&trip.by, whole, |piece| {
        trip.tally.adds(piece.len());
        incoming.takes(piece)
    })
    .await
}

async fn brought(line: &Line, store: &Store, trip: &Trip) -> Result<()> {
    let mut incoming = store.goes_on_with(&trip.pointer, || line.unless_stopped())?;

    let had = incoming.bytes();

    trip.tally.adds(had as usize);
    the_rest(line, trip, &mut incoming).await?;

    match incoming.lands(store, &trip.pointer) {
        Err(Error::AnotherDigest { oid }) if had > 0 => {
            tracing::warn!(%oid, "a large file half fetched before was not what it was and is fetched whole");
            trip.tally.is_undone();
            drop(incoming);

            let mut incoming = store.goes_on_with(&trip.pointer, || line.unless_stopped())?;

            the_rest(line, trip, &mut incoming).await?;
            incoming.lands(store, &trip.pointer)
        }

        landed => landed,
    }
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

impl Carrier<'_, '_> {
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
                address: addressed(&action.href, self.caller.line.takes_plain())?,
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
        let errand = Errand {
            method: Method::POST,
            address: beside(&self.caller.line, BATCH)?,
            headers: spoken(),
            load: Load::Words(asking(self.bound, self.branch, left)?),
        };
        let mut said = Vec::new();

        self.caller
            .line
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
                Way::Carried { .. } if self.asks_alone => left.retain(|other| *other != pointer),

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
                        host: host_of(self.caller.line.home()),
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
                    Arc::clone(&self.caller.line),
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

    fn carries(&mut self, wanted: &[Pointer]) -> Result<Vec<Pointer>> {
        let mut lacking = Vec::new();

        self.carries_on(wanted, &mut lacking)?;
        self.caller.is_served()?;

        Ok(lacking)
    }

    fn carries_on(&mut self, wanted: &[Pointer], lacking: &mut Vec<Pointer>) -> Result<()> {
        for asked in wanted.chunks(MOST_OBJECTS_ASKED_AT_ONCE) {
            let mut left = asked.to_vec();

            self.caller.asks_anew();

            while !left.is_empty() {
                let before = left.len();

                match self.caller.waits_for(self.goes(&mut left, lacking)) {
                    Ok(()) => break,
                    Err(Error::Stopped) => return Err(Error::Stopped),

                    Err(Error::Unknown { host }) => {
                        if left.len() < before {
                            self.caller.asks_anew();
                        }

                        if !self.caller.is_known_now(&host)? && left.len() == before {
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
        reached: &mut Reached<'_>,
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

        match reached {
            Reached::Folder(there) => {
                let (from, to) = match bound {
                    Bound::Here => (&*there, &store),
                    Bound::There => (&store, &*there),
                };

                handed(from, to, wanted, progress, &step.counter())
            }

            Reached::Web(caller) => Carrier {
                caller,
                bound,
                branch,
                store,
                asks_alone: false,
                carried: step.counter(),
            }
            .carries(wanted),
        }
    }

    pub(crate) fn lacked_by(
        &self,
        remote: &Remote<'_>,
        wanted: &[Pointer],
        branch: &str,
        progress: &Progress,
    ) -> Result<Vec<Pointer>> {
        if wanted.is_empty() {
            return Ok(Vec::new());
        }

        let bound = Bound::Here;

        match self.reaches(remote, bound, progress)? {
            Reached::Folder(there) => Ok(wanted
                .iter()
                .filter(|pointer| !there.has(pointer))
                .copied()
                .collect()),

            Reached::Web(mut caller) => Carrier {
                caller: &mut caller,
                bound,
                branch,
                store: self.store(),
                asks_alone: true,
                carried: Arc::default(),
            }
            .carries(wanted),
        }
    }
}
