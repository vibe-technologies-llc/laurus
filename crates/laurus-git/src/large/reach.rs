use std::{
    fs::File,
    future::Future,
    io::{self, Read},
    path::PathBuf,
    pin::{Pin, pin},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    task::{Context, Poll},
    time::Instant,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use bytes::Bytes;
use gix::{credentials::protocol::Outcome, sec::identity::Credentials};
use http_body::{Body as Streamed, Frame, SizeHint};
use reqwest::{
    Body, Method, Response, StatusCode, Url as Address,
    header::{
        ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, LOCATION, RANGE,
    },
};
use tokio::time::timeout;

use super::LONGEST_SILENCE;
use crate::{
    error::{Error, Result},
    large::{
        LOOKS_WHETHER_IT_IS_WANTED_EVERY,
        door::{held_to, is_this_machine},
    },
    web::Settings,
};

const MOST_TIMES_SENT_ON: usize = 4;
const BYTES_AT_ONCE: usize = 1 << 17;
const PASSES_TO_ANOTHER_HOST: [HeaderName; 3] = [ACCEPT, CONTENT_TYPE, RANGE];

#[derive(Clone, Debug, Default)]
pub(crate) struct Tally {
    total: Arc<AtomicUsize>,
    mine: Arc<AtomicUsize>,
}

#[derive(Clone, Debug)]
pub(crate) enum Load {
    Nothing,
    Words(Vec<u8>),
    Kept {
        path: PathBuf,
        bytes: u64,
        tally: Tally,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Errand {
    pub method: Method,
    pub address: Address,
    pub headers: HeaderMap,
    pub load: Load,
}

pub(crate) struct Line {
    settings: Arc<Settings>,
    home: Address,
    takes_plain: bool,
    pub headers: HeaderMap,
    stopped: Arc<AtomicBool>,
}

struct Reading {
    file: File,
    left: u64,
    tally: Tally,
}

impl Tally {
    pub(crate) fn within(total: &Arc<AtomicUsize>) -> Self {
        Self {
            total: Arc::clone(total),
            mine: Arc::default(),
        }
    }

    pub(crate) fn adds(&self, bytes: usize) {
        self.total.fetch_add(bytes, Ordering::Relaxed);
        self.mine.fetch_add(bytes, Ordering::Relaxed);
    }

    pub(crate) fn is_undone(&self) {
        self.total
            .fetch_sub(self.mine.swap(0, Ordering::Relaxed), Ordering::Relaxed);
    }

    fn so_far(&self) -> usize {
        self.mine.load(Ordering::Relaxed)
    }
}

impl Streamed for Reading {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<io::Result<Frame<Bytes>>>> {
        let reading = self.get_mut();

        if reading.left == 0 {
            return Poll::Ready(None);
        }

        let most =
            usize::try_from(reading.left).map_or(BYTES_AT_ONCE, |left| left.min(BYTES_AT_ONCE));
        let mut piece = vec![0; most];

        Poll::Ready(Some(reading.file.read(&mut piece).and_then(|read| {
            if read == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }

            piece.truncate(read);
            reading.left -= read as u64;
            reading.tally.adds(read);

            Ok(Frame::data(piece.into()))
        })))
    }

    fn is_end_stream(&self) -> bool {
        self.left == 0
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.left)
    }
}

impl Load {
    fn body(&self) -> Result<Option<Body>> {
        match self {
            Self::Nothing => Ok(None),
            Self::Words(words) => Ok(Some(words.clone().into())),

            Self::Kept { path, bytes, tally } => {
                tally.is_undone();

                let file = File::open(path).map_err(|source| Error::Read {
                    path: path.clone(),
                    source,
                })?;

                Ok(Some(Body::wrap(Reading {
                    file,
                    left: *bytes,
                    tally: tally.clone(),
                })))
            }
        }
    }

    fn so_far(&self) -> usize {
        match self {
            Self::Kept { tally, .. } => tally.so_far(),
            Self::Nothing | Self::Words(_) => 0,
        }
    }
}

fn is_home_to(home: &Address, address: &Address) -> bool {
    home.scheme() == address.scheme()
        && home.host_str() == address.host_str()
        && home.port_or_known_default() == address.port_or_known_default()
}

fn is_out_of_sight(address: &Address) -> bool {
    address.scheme() == "https" || is_this_machine(address)
}

fn is_sent_on(status: StatusCode, method: &Method) -> bool {
    matches!(status.as_u16(), 307 | 308)
        || matches!(status.as_u16(), 301..=303) && *method == Method::GET
}

pub(crate) fn host_of(address: &Address) -> String {
    let host = address.host_str().unwrap_or_default();

    address
        .port()
        .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"))
}

pub(crate) fn authorized_by(outcome: &Outcome) -> Option<HeaderValue> {
    let said = match &outcome.credentials {
        Credentials::UsernamePassword {
            username, password, ..
        } => basic(username, password),

        Credentials::Encoded {
            authtype,
            credential,
            ..
        } => format!("{authtype} {credential}"),
    };

    hidden(&said)
}

pub(crate) fn basic(user: &str, password: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("{user}:{password}")))
}

pub(crate) fn hidden(said: &str) -> Option<HeaderValue> {
    let mut value = HeaderValue::from_str(said).ok()?;

    value.set_sensitive(true);

    Some(value)
}

impl Line {
    pub(crate) fn to(
        home: Address,
        takes_plain: bool,
        headers: HeaderMap,
        stopped: Arc<AtomicBool>,
        settings: Arc<Settings>,
    ) -> Self {
        let mut said = settings.headers_at(&home);

        said.extend(headers);

        Self {
            settings,
            home,
            takes_plain,
            headers: said,
            stopped,
        }
    }

    pub(crate) const fn home(&self) -> &Address {
        &self.home
    }

    pub(crate) const fn takes_plain(&self) -> bool {
        self.takes_plain
    }

    pub(crate) fn takes_credentials(&self) -> bool {
        is_out_of_sight(&self.home)
    }

    pub(crate) fn unless_stopped(&self) -> Result<()> {
        if self.stopped.load(Ordering::Relaxed) {
            Err(Error::Stopped)
        } else {
            Ok(())
        }
    }

    pub(crate) async fn while_wanted<T>(
        &self,
        host: &str,
        so_far: impl Fn() -> usize,
        going: impl Future<Output = reqwest::Result<T>>,
    ) -> Result<T> {
        let mut going = pin!(going);
        let mut heard = Instant::now();
        let mut before = so_far();

        loop {
            self.unless_stopped()?;

            match timeout(LOOKS_WHETHER_IT_IS_WANTED_EVERY, &mut going).await {
                Ok(done) => {
                    return done.map_err(|source| Error::Unreached {
                        host: host.to_owned(),
                        source: Box::new(source.without_url()),
                    });
                }

                Err(_) if so_far() != before => {
                    before = so_far();
                    heard = Instant::now();
                }

                Err(_) if heard.elapsed() >= LONGEST_SILENCE => {
                    return Err(Error::Silent {
                        host: host.to_owned(),
                    });
                }

                Err(_) => {}
            }
        }
    }

    fn headers_for(&self, errand: &Errand, address: &Address) -> HeaderMap {
        let mut headers = errand.headers.clone();

        if !is_home_to(&errand.address, address) {
            headers = headers
                .into_iter()
                .filter_map(|(name, value)| Some((name?, value)))
                .filter(|(name, _)| PASSES_TO_ANOTHER_HOST.contains(name))
                .collect();
        }

        if is_home_to(&self.home, address)
            && is_out_of_sight(address)
            && !headers.contains_key(AUTHORIZATION)
        {
            for (name, value) in &self.headers {
                headers.entry(name).or_insert_with(|| value.clone());
            }
        }

        headers
    }

    pub(crate) async fn runs(&self, errand: &Errand) -> Result<(String, Response)> {
        let (host, answer) = self.asks(errand).await?;
        let status = answer.status();

        if status.is_success() {
            Ok((host, answer))
        } else {
            Err(Error::Turned {
                host,
                status: status.as_u16(),
            })
        }
    }

    pub(crate) async fn says(&self, errand: &Errand, most: u64) -> Result<(StatusCode, Vec<u8>)> {
        let (host, answer) = self.asks(errand).await?;
        let status = answer.status();
        let mut said = Vec::new();

        self.hears(&host, answer, most, |piece| {
            said.extend_from_slice(piece);

            Ok(())
        })
        .await?;

        Ok((status, said))
    }

    async fn asks(&self, errand: &Errand) -> Result<(String, Response)> {
        let mut address = errand.address.clone();

        for _ in 0..=MOST_TIMES_SENT_ON {
            let host = host_of(&address);
            let mut asked = self
                .settings
                .client_for(&address, self.takes_plain)?
                .request(errand.method.clone(), address.clone())
                .headers(self.headers_for(errand, &address));

            if let Some(body) = errand.load.body()? {
                asked = asked.body(body);
            }

            let answer = self
                .while_wanted(&host, || errand.load.so_far(), asked.send())
                .await?;
            let status = answer.status();

            if is_sent_on(status, &errand.method) {
                let location = answer
                    .headers()
                    .get(LOCATION)
                    .and_then(|location| location.to_str().ok())
                    .ok_or_else(|| Error::SentOnToNowhere { host: host.clone() })?;
                let next = address
                    .join(location)
                    .map_err(|_| Error::SentOnToNowhere { host })?;
                let takes_plain = self.takes_plain && address.scheme() == "http";

                address = held_to(next, takes_plain)?;
            } else if status == StatusCode::UNAUTHORIZED {
                return Err(Error::Unknown { host });
            } else {
                return Ok((host, answer));
            }
        }

        Err(Error::SentOnWithoutEnd {
            host: host_of(&errand.address),
        })
    }

    pub(crate) async fn reads(
        &self,
        errand: &Errand,
        most: u64,
        takes: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        let (host, answer) = self.runs(errand).await?;

        self.hears(&host, answer, most, takes).await
    }

    pub(crate) async fn hears(
        &self,
        host: &str,
        mut answer: Response,
        most: u64,
        mut takes: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        let too_long = || Error::TooLong {
            host: host.to_owned(),
            most,
        };
        let mut came = 0;

        if answer.content_length().is_some_and(|bytes| bytes > most) {
            return Err(too_long());
        }

        while let Some(piece) = self.while_wanted(host, || 0, answer.chunk()).await? {
            came += piece.len() as u64;

            if came > most {
                return Err(too_long());
            }

            takes(&piece)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use reqwest::{
        Method, Url as Address,
        header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue},
    };

    use super::{Errand, Line, Load, hidden};

    fn address(text: &str) -> Address {
        Address::parse(text).expect("an address")
    }

    fn line(home: &str) -> Line {
        let mut headers = HeaderMap::new();

        headers.insert(AUTHORIZATION, hidden("Basic secret").expect("a header"));

        Line::to(address(home), true, headers, Arc::default(), Arc::default())
    }

    fn errand(to: &str, authorized: Option<&'static str>) -> Errand {
        let mut headers = HeaderMap::new();

        headers.insert(ACCEPT, HeaderValue::from_static("*/*"));

        if let Some(authorized) = authorized {
            headers.insert(AUTHORIZATION, HeaderValue::from_static(authorized));
        }

        Errand {
            method: Method::GET,
            address: address(to),
            headers,
            load: Load::Nothing,
        }
    }

    #[test]
    fn credentials_go_to_the_host_they_are_for_and_to_no_other() {
        let line = line("https://git.example.org/game.git/info/lfs");
        let sent_to = |to: &str| {
            line.headers_for(&errand(to, None), &address(to))
                .contains_key(AUTHORIZATION)
        };

        assert!(sent_to("https://git.example.org/objects/a"));

        for elsewhere in [
            "https://objects.example.org/a",
            "https://git.example.org:8443/a",
            "https://git.example.org.evil.net/a",
            "http://git.example.org/a",
        ] {
            assert!(!sent_to(elsewhere), "{elsewhere}");
        }
    }

    #[test]
    fn credentials_never_go_in_the_clear_but_to_this_machine() {
        let sends = |home: &str| {
            line(home)
                .headers_for(&errand(home, None), &address(home))
                .contains_key(AUTHORIZATION)
        };

        assert!(sends("http://127.0.0.1:8080/game.git"));
        assert!(!sends("http://git.example.org/game.git"));
    }

    #[test]
    fn what_an_action_is_sent_with_stays_behind_when_it_is_sent_on_to_another_host() {
        let line = line("https://git.example.org/game.git");
        let errand = errand("https://objects.example.org/a", Some("Bearer signed"));

        let stays = line.headers_for(&errand, &address("https://objects.example.org/b"));
        let leaves = line.headers_for(&errand, &address("https://evil.net/b"));

        assert_eq!(stays[AUTHORIZATION], "Bearer signed");
        assert!(leaves.contains_key(ACCEPT));
        assert!(!leaves.contains_key(AUTHORIZATION));
    }
}
