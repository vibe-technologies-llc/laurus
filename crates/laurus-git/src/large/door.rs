use std::{collections::BTreeMap, io::Read, path::PathBuf, process::Stdio, thread};

use gix::{
    Remote, Url,
    bstr::ByteSlice,
    config::{File as Config, file::Metadata},
    protocol::transport::client::blocking_io::ssh::ProgramKind,
    remote::Direction,
    url::Scheme,
};
use reqwest::{
    Url as Address,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use serde::Deserialize;

use crate::{
    Repository,
    error::{Doing, Done, Error, Result},
    large::batch::Bound,
    progress::Progress,
    pulling::remote_name,
};

const SECURE: &str = "https";
const PLAIN: &str = "http";
const LEADS_TO_LARGE_FILES: &str = "/info/lfs";
const ENDS_A_REPOSITORY: &str = ".git";
const SAID_BY_THE_PROJECT: &str = ".lfsconfig";
const ASKS_OVER_SSH: &str = "git-lfs-authenticate";
const MOST_BYTES_OF_A_CONFIGURATION: u64 = 1 << 16;
const MOST_BYTES_SAID_OVER_SSH: u64 = 1 << 16;
const MOST_LETTERS_OF_AN_ADDRESS: usize = 1 << 13;
const LETTERS_SHOWN_OF_AN_ADDRESS: usize = 200;
const MADE_BY_THE_CLIENT: [&str; 5] = [
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "cookie",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Person {
    pub user: Option<String>,
    pub password: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Web {
    pub address: Address,
    pub person: Person,
    pub headers: HeaderMap,
    pub takes_plain: bool,
    pub over_ssh: Option<Url>,
}

#[derive(Clone, Debug)]
pub(crate) enum Door {
    Folder(PathBuf),
    Web(Box<Web>),
}

#[derive(Deserialize)]
struct LetIn {
    #[serde(default)]
    href: String,
    #[serde(default)]
    header: Option<BTreeMap<String, String>>,
}

pub(crate) fn elsewhere(address: &str) -> Error {
    Error::LeadsElsewhere {
        address: address.chars().take(LETTERS_SHOWN_OF_AN_ADDRESS).collect(),
    }
}

pub(crate) fn is_this_machine(address: &Address) -> bool {
    address
        .host_str()
        .is_some_and(|host| host == "127.0.0.1" || host == "[::1]")
}

pub(crate) fn addressed(text: &str, takes_plain: bool) -> Result<Address> {
    if text.len() > MOST_LETTERS_OF_AN_ADDRESS {
        return Err(elsewhere(text));
    }

    let address = Address::parse(text).map_err(|_| elsewhere(text))?;

    held_to(address, takes_plain)
}

pub(crate) fn held_to(address: Address, takes_plain: bool) -> Result<Address> {
    let is_trusted = address.scheme() == SECURE || takes_plain && address.scheme() == PLAIN;
    let is_of_nobody = address.username().is_empty() && address.password().is_none();

    if is_trusted && is_of_nobody && address.has_host() {
        Ok(address)
    } else {
        Err(elsewhere(address.as_str()))
    }
}

pub(crate) fn headed(said: Option<&BTreeMap<String, String>>) -> Result<HeaderMap> {
    said.into_iter()
        .flatten()
        .filter(|(name, _)| {
            !MADE_BY_THE_CLIENT
                .iter()
                .any(|made| name.eq_ignore_ascii_case(made))
        })
        .map(|(name, value)| {
            let refused = || Error::NotAHeader { name: name.clone() };

            let mut value = HeaderValue::from_str(value).map_err(|_| refused())?;

            value.set_sensitive(true);

            Ok((
                HeaderName::try_from(name.as_str()).map_err(|_| refused())?,
                value,
            ))
        })
        .collect()
}

pub(crate) fn beside_the_repository(address: &str) -> String {
    let address = address.trim_end_matches('/');

    if address.ends_with(ENDS_A_REPOSITORY) {
        format!("{address}{LEADS_TO_LARGE_FILES}")
    } else {
        format!("{address}{ENDS_A_REPOSITORY}{LEADS_TO_LARGE_FILES}")
    }
}

pub(crate) fn said_by_the_project(bytes: &[u8]) -> Result<Config> {
    Config::from_bytes_no_includes(bytes, Metadata::api(), Default::default())
        .doing(Doing::ReadingTheConfiguration)
}

pub(crate) fn let_in(said: &[u8], takes_plain: bool) -> Result<Option<(Address, HeaderMap)>> {
    let said: LetIn = serde_json::from_slice(said).map_err(|source| Error::UnreadableAnswer {
        source: Box::new(source),
    })?;

    if said.href.is_empty() {
        return Ok(None);
    }

    Ok(Some((
        addressed(said.href.trim_end_matches('/'), takes_plain)?,
        headed(said.header.as_ref())?,
    )))
}

fn apart(url: &Url) -> (String, Person) {
    let mut url = url.clone();

    let person = Person {
        password: url.set_password(None),
        user: url.set_user(None),
    };

    (url.to_bstring().to_str_lossy().into_owned(), person)
}

fn is_on_this_machine(url: &Url) -> bool {
    url.host_unbracketed()
        .is_some_and(|host| host == "127.0.0.1" || host == "::1" || host == "localhost")
}

fn keys(remote: &str, bound: Bound) -> Vec<String> {
    let pushing = match bound {
        Bound::Here => Vec::new(),
        Bound::There => vec![
            "lfs.pushurl".to_owned(),
            format!("remote.{remote}.lfspushurl"),
        ],
    };

    pushing
        .into_iter()
        .chain(["lfs.url".to_owned(), format!("remote.{remote}.lfsurl")])
        .collect()
}

impl Repository {
    pub(crate) fn door(
        &self,
        remote: &Remote<'_>,
        bound: Bound,
        progress: &Progress,
    ) -> Result<Door> {
        let direction = match bound {
            Bound::Here => Direction::Fetch,
            Bound::There => Direction::Push,
        };
        let url = remote.url(direction).ok_or(Error::NoRemote)?;
        let is_plain = url.scheme == Scheme::Http;
        let keys = keys(&remote_name(remote), bound);

        let config = self.git.config_snapshot();
        let by_the_person = keys.iter().find_map(|key| config.string(key.as_str()));

        if let Some(said) = by_the_person {
            return self.door_said_to_be(&said.to_str_lossy(), true, progress, bound);
        }

        if let Some(project) = self.configured_by_the_project()?
            && let Some(said) = keys.iter().find_map(|key| project.string(key.as_str()))
        {
            return self.door_said_to_be(&said.to_str_lossy(), is_plain, progress, bound);
        }

        match url.scheme {
            Scheme::File => {
                let (url, _) = remote
                    .sanitized_url_and_version(direction)
                    .doing(Doing::Connecting)?;

                Ok(Door::Folder(
                    gix::path::from_bstr(url.path.as_bstr())
                        .doing(Doing::Connecting)?
                        .into_owned(),
                ))
            }

            Scheme::Http | Scheme::Https => {
                let (address, person) = apart(url);

                Ok(Door::Web(Box::new(Web {
                    address: addressed(&beside_the_repository(&address), is_plain)?,
                    person,
                    headers: HeaderMap::new(),
                    takes_plain: is_plain,
                    over_ssh: None,
                })))
            }

            Scheme::Ssh => self
                .let_in_over_ssh(url, bound, progress)
                .map(Box::new)
                .map(Door::Web),

            _ => Err(Error::UnreachableScheme {
                url: url.to_bstring().to_str_lossy().into_owned(),
                scheme: url.scheme.as_str().to_owned(),
            }),
        }
    }

    fn door_said_to_be(
        &self,
        said: &str,
        takes_plain: bool,
        progress: &Progress,
        bound: Bound,
    ) -> Result<Door> {
        let url = gix::url::parse(said).map_err(|_| elsewhere(said))?;

        if url.scheme == Scheme::Ssh {
            return self
                .let_in_over_ssh(&url, bound, progress)
                .map(Box::new)
                .map(Door::Web);
        }

        let (address, person) = apart(&url);
        let address = addressed(address.trim_end_matches('/'), takes_plain)?;

        Ok(Door::Web(Box::new(Web {
            takes_plain: address.scheme() == PLAIN,
            address,
            person,
            headers: HeaderMap::new(),
            over_ssh: None,
        })))
    }

    pub(crate) fn configured_by_the_project(&self) -> Result<Option<Config>> {
        let path = self.root().join(SAID_BY_THE_PROJECT);
        let is_short = std::fs::symlink_metadata(&path).is_ok_and(|metadata| {
            metadata.is_file() && metadata.len() <= MOST_BYTES_OF_A_CONFIGURATION
        });

        if !is_short {
            return Ok(None);
        }

        let bytes = std::fs::read(&path).map_err(|source| Error::Read { path, source })?;

        said_by_the_project(&bytes).map(Some)
    }

    pub(crate) fn let_in_over_ssh(
        &self,
        url: &Url,
        bound: Bound,
        progress: &Progress,
    ) -> Result<Web> {
        let host = url.host().unwrap_or_default().to_owned();
        let takes_plain = is_on_this_machine(url);
        let silent = || Error::NoLargeFilesOverSsh { host: host.clone() };

        let said = self.asked_over_ssh(url, bound, progress, &host)?;
        let (address, headers) = let_in(&said, takes_plain)?.ok_or_else(silent)?;

        Ok(Web {
            address,
            person: Person::default(),
            headers,
            takes_plain,
            over_ssh: Some(url.clone()),
        })
    }

    fn asked_over_ssh(
        &self,
        url: &Url,
        bound: Bound,
        progress: &Progress,
        host: &str,
    ) -> Result<Vec<u8>> {
        let options = self.git.ssh_connect_options().doing(Doing::Connecting)?;
        let program = options.ssh_command();

        let kind = options.kind.unwrap_or_else(|| ProgramKind::from(program));

        let named = url.host_argument_safe().ok_or_else(|| elsewhere(host))?;
        let whom = match url.user() {
            Some(_) => {
                let user = url.user_argument_safe().ok_or_else(|| elsewhere(host))?;

                format!("{user}@{named}")
            }

            None => named.to_owned(),
        };
        let path = gix::quote::single(gix::url::expand_path::for_shell(url.path.clone()).as_ref());
        let asks = format!("{ASKS_OVER_SSH} {path} {}", bound.operation());

        let mut preparing = gix::command::prepare(program).command_may_be_shell_script();

        if options.disallow_shell {
            preparing.use_shell = false;
        }

        if let Some(port) = url.port {
            let flag = match kind {
                ProgramKind::Ssh | ProgramKind::Simple => "-p",
                ProgramKind::Plink | ProgramKind::Putty | ProgramKind::TortoisePlink => "-P",
            };

            preparing = preparing.args([flag.to_owned(), port.to_string()]);
        }

        let started = |source| Error::NoSsh { source };
        let mut child = preparing
            .args([whom, asks])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(started)?;

        let hearing = child.stdout.take().map(|out| {
            thread::spawn(move || {
                let mut said = Vec::new();

                out.take(MOST_BYTES_SAID_OVER_SSH)
                    .read_to_end(&mut said)
                    .map(|_| said)
            })
        });

        let ended = loop {
            if progress.is_stopped() {
                child.kill().ok();
                child.wait().ok();

                return Err(Error::Stopped);
            }

            match child.try_wait().map_err(started)? {
                Some(ended) => break ended,
                None => thread::sleep(super::LOOKS_WHETHER_IT_IS_WANTED_EVERY),
            }
        };

        let said = hearing
            .and_then(|hearing| hearing.join().ok())
            .transpose()
            .map_err(started)?;

        match said {
            Some(said) if ended.success() => Ok(said),
            _ => Err(Error::NoLargeFilesOverSsh {
                host: host.to_owned(),
            }),
        }
    }
}
