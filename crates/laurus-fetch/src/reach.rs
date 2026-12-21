use std::{
    future::Future,
    pin::pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use reqwest::{Client, Response, StatusCode, Url, header::LOCATION, redirect::Policy};
use rustls::crypto::CryptoProvider;
use tokio::{
    runtime::{Builder, Runtime},
    time::timeout,
};

use crate::error::{Error, Result};

const SAYS_IT_IS: &str = concat!("laurus/", env!("CARGO_PKG_VERSION"));
const LOOKS_WHETHER_IT_IS_WANTED_EVERY: Duration = Duration::from_millis(50);
const LONGEST_SILENCE: Duration = Duration::from_secs(20);
const MOST_TIMES_SENT_ON: usize = 4;
const SECURE: &str = "https";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Through {
    #[default]
    Https,
    Loopback(u16),
}

#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    url: Url,
    hosts: &'static [&'static str],
}

pub struct Reach {
    runtime: Option<Runtime>,
    client: Client,
    through: Through,
}

impl Stop {
    pub fn asks(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub(crate) fn unless_asked(&self) -> Result<()> {
        if self.is_asked() {
            Err(Error::GivenUp)
        } else {
            Ok(())
        }
    }
}

impl Address {
    pub(crate) fn within(hosts: &'static [&'static str], text: &str) -> Result<Self> {
        let elsewhere = || Error::LeadsElsewhere {
            address: text.chars().take(LETTERS_SHOWN_OF_AN_ADDRESS).collect(),
        };

        let url = Url::parse(text).map_err(|_| elsewhere())?;

        Self::of(hosts, url).ok_or_else(elsewhere)
    }

    fn of(hosts: &'static [&'static str], url: Url) -> Option<Self> {
        let is_plain = url.scheme() == SECURE
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str().is_some_and(|host| hosts.contains(&host));

        is_plain.then_some(Self { url, hosts })
    }

    pub(crate) fn asking(mut self, pairs: &[(&str, &str)]) -> Self {
        self.url.query_pairs_mut().extend_pairs(pairs);
        self
    }

    fn sent_on_to(&self, location: &str) -> Result<Self> {
        self.url
            .join(location)
            .ok()
            .and_then(|url| Self::of(self.hosts, url))
            .ok_or_else(|| Error::LeadsElsewhere {
                address: location.chars().take(LETTERS_SHOWN_OF_AN_ADDRESS).collect(),
            })
    }

    pub fn host(&self) -> &str {
        self.url.host_str().unwrap_or_default()
    }

    pub fn as_str(&self) -> &str {
        self.url.as_str()
    }
}

const LETTERS_SHOWN_OF_AN_ADDRESS: usize = 200;

#[expect(deprecated)]
fn speaks_tls() {
    if CryptoProvider::get_default().is_none() {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
    }
}

async fn while_wanted<T>(
    host: &str,
    stop: &Stop,
    going: impl Future<Output = reqwest::Result<T>>,
) -> Result<T> {
    let mut going = pin!(going);
    let began = Instant::now();

    loop {
        stop.unless_asked()?;

        match timeout(LOOKS_WHETHER_IT_IS_WANTED_EVERY, &mut going).await {
            Ok(done) => {
                return done.map_err(|source| Error::Unreached {
                    host: host.to_owned(),
                    source: Box::new(source.without_url()),
                });
            }

            Err(_) if began.elapsed() >= LONGEST_SILENCE => {
                return Err(Error::Silent {
                    host: host.to_owned(),
                });
            }

            Err(_) => {}
        }
    }
}

impl Reach {
    pub fn new(through: Through) -> Result<Self> {
        speaks_tls();

        let building = Client::builder()
            .user_agent(SAYS_IT_IS)
            .referer(false)
            .redirect(Policy::none());
        let building = match through {
            Through::Https => building.https_only(true),
            Through::Loopback(_) => building.no_proxy(),
        };

        let client = building.build().map_err(|source| Error::NoClient {
            source: Box::new(source),
        })?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|source| Error::NoRuntime { source })?;

        Ok(Self {
            runtime: Some(runtime),
            client,
            through,
        })
    }

    fn door_to(&self, address: &Address) -> String {
        match self.through {
            Through::Https => address.as_str().to_owned(),

            Through::Loopback(port) => {
                let within = address.as_str().trim_start_matches(SECURE);

                format!(
                    "http://127.0.0.1:{port}/{}",
                    within.trim_start_matches("://")
                )
            }
        }
    }

    async fn answered(&self, address: &Address, stop: &Stop) -> Result<(Address, Response)> {
        let mut address = address.clone();

        for _ in 0..=MOST_TIMES_SENT_ON {
            let host = address.host().to_owned();
            let asked = self.client.get(self.door_to(&address)).send();

            let answer = while_wanted(&host, stop, asked).await?;
            let status = answer.status();

            if status.is_redirection() {
                let location = answer
                    .headers()
                    .get(LOCATION)
                    .and_then(|location| location.to_str().ok())
                    .ok_or(Error::SentOnToNowhere { host })?;

                address = address.sent_on_to(location)?;
            } else if status == StatusCode::TOO_MANY_REQUESTS {
                return Err(Error::AskedTooOften { host });
            } else if status.is_success() {
                return Ok((address, answer));
            } else {
                return Err(Error::Refused {
                    host,
                    status: status.as_u16(),
                });
            }
        }

        Err(Error::SentOnWithoutEnd {
            host: address.host().to_owned(),
        })
    }

    pub(crate) fn reads(
        &self,
        address: &Address,
        most: u64,
        stop: &Stop,
        mut takes: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        let Some(runtime) = &self.runtime else {
            return Err(Error::GivenUp);
        };

        runtime.block_on(async {
            let (address, mut answer) = self.answered(address, stop).await?;
            let host = address.host();
            let too_large = || Error::TooLarge {
                host: host.to_owned(),
                most,
            };
            let mut came = 0;

            if answer.content_length().is_some_and(|bytes| bytes > most) {
                return Err(too_large());
            }

            while let Some(piece) = while_wanted(host, stop, answer.chunk()).await? {
                came += piece.len() as u64;

                if came > most {
                    return Err(too_large());
                }

                takes(&piece)?;
            }

            Ok(())
        })
    }

    pub fn bytes(&self, address: &Address, most: u64, stop: &Stop) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();

        self.reads(address, most, stop, |piece| {
            bytes.extend_from_slice(piece);

            Ok(())
        })?;

        Ok(bytes)
    }
}

impl Drop for Reach {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Address;

    const HOSTS: &[&str] = &["api.example.org", "files.example.org"];

    #[test]
    fn an_address_is_of_the_librarys_own_hosts_over_https_and_carries_nobody() {
        assert!(Address::within(HOSTS, "https://api.example.org/a?b=c").is_ok());

        for elsewhere in [
            "http://api.example.org/a",
            "https://example.org/a",
            "https://api.example.org.evil.net/a",
            "https://api.example.org@evil.net/a",
            "https://person:word@api.example.org/a",
            "https://person@api.example.org/a",
            "https://api.example.org:8443/a",
            "https://127.0.0.1/a",
            "file:///etc/passwd",
            "/a",
            "",
        ] {
            assert!(Address::within(HOSTS, elsewhere).is_err(), "{elsewhere}");
        }
    }

    #[test]
    fn what_is_sent_on_stays_with_the_library() {
        let from = Address::within(HOSTS, "https://api.example.org/get?file=a.zip")
            .expect("an address of the library");

        assert_eq!(
            from.sent_on_to("https://files.example.org/a.zip")
                .expect("another host of its own")
                .host(),
            "files.example.org"
        );
        assert_eq!(
            from.sent_on_to("/b.zip")
                .expect("another path of its host")
                .as_str(),
            "https://api.example.org/b.zip"
        );

        for elsewhere in [
            "http://files.example.org/a.zip",
            "//evil.net/a.zip",
            "https://evil.net/",
        ] {
            assert!(from.sent_on_to(elsewhere).is_err(), "{elsewhere}");
        }
    }
}
