use std::{
    any::Any,
    env, fs, iter,
    path::{Path, PathBuf},
    sync::Arc,
};

use gix::{
    Remote, Url,
    bstr::ByteSlice,
    config::{Boolean, File as Config, Source},
    credentials::helper::Action,
    protocol::transport::client::blocking_io::http::{Options, reqwest::Options as OfTheClient},
    sec::{Trust, identity::Credentials},
};
use parking_lot::Mutex;
use reqwest::{
    Certificate, Client, ClientBuilder, Identity, NoProxy, Proxy, Url as Address,
    blocking::ClientBuilder as BlockingBuilder,
    header::{HeaderMap, HeaderName, HeaderValue},
    redirect::Policy,
};

use crate::{
    Repository,
    error::{Doing, Done, Error, Result},
    large::is_this_machine,
    pulling::{remote_name, speaks_tls},
    pushing::answers_of,
};

const SAYS_IT_IS: &str = concat!("laurus/", env!("CARGO_PKG_VERSION"));
const SECTION: &str = "http";
const OF_THE_ENVIRONMENT: &str = "gitoxide.http.sslNoVerify";
const AT_HOME: &str = "~/";
const ENDS_A_SCHEME: &str = "://";
const PLAIN: &str = "http://";
const ANY: &str = "*";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Proxy,
    Roots,
    FolderOfRoots,
    Certificate,
    Private,
    Verifies,
    Header,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    scheme: String,
    host: String,
    port: Option<u16>,
    path: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Nearness {
    is_of_the_environment: bool,
    letters_of_the_host: usize,
    letters_of_the_path: usize,
}

#[derive(Clone, Debug)]
struct Said {
    of: Option<Place>,
    is_of_the_environment: bool,
    key: Key,
    value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Through {
    #[default]
    AsTheEnvironmentSays,
    Nothing,
    Proxy(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Heeded {
    through: Through,
    roots: Option<PathBuf>,
    folder_of_roots: Option<PathBuf>,
    certificate: Option<PathBuf>,
    private_key: Option<PathBuf>,
    verifies: bool,
    headers: Vec<String>,
}

#[derive(Clone)]
struct Dress {
    proxy: Option<Option<Proxy>>,
    roots: Option<Vec<Certificate>>,
    identity: Option<Identity>,
    verifies: bool,
}

#[derive(Default)]
pub(crate) struct Settings {
    said: Vec<Said>,
    of_the_remote: Option<String>,
    repository: Option<PathBuf>,
    clients: Mutex<Vec<(Heeded, Reach, Client)>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Reach {
    takes_plain: bool,
    is_this_machine: bool,
}

trait Building: Sized {
    fn worn(self, dress: Dress) -> Self;
}

macro_rules! builds {
    ($builder:ty) => {
        impl Building for $builder {
            fn worn(self, dress: Dress) -> Self {
                let mut builder = match dress.proxy {
                    None => self,
                    Some(None) => self.no_proxy(),
                    Some(Some(proxy)) => self.proxy(proxy),
                };

                if let Some(roots) = dress.roots {
                    builder = builder.tls_certs_only(roots);
                }

                if let Some(identity) = dress.identity {
                    builder = builder.identity(identity);
                }

                builder.tls_danger_accept_invalid_certs(!dress.verifies)
            }
        }
    };
}

builds!(ClientBuilder);
builds!(BlockingBuilder);

impl Key {
    const ALL: [(&str, Self); 7] = [
        ("proxy", Self::Proxy),
        ("sslCAInfo", Self::Roots),
        ("sslCAPath", Self::FolderOfRoots),
        ("sslCert", Self::Certificate),
        ("sslKey", Self::Private),
        ("sslVerify", Self::Verifies),
        ("extraHeader", Self::Header),
    ];
}

impl Place {
    fn read(said: &str) -> Option<Self> {
        let address = Address::parse(said).ok()?;

        if !address.username().is_empty() {
            return None;
        }

        Some(Self {
            scheme: address.scheme().to_owned(),
            host: address.host_str()?.to_owned(),
            port: address.port_or_known_default(),
            path: address.path().trim_end_matches('/').to_owned(),
        })
    }

    fn nearness_to(&self, address: &Address) -> Option<Nearness> {
        let host = address.host_str()?;
        let is_of_the_host = self.host.split('.').count() == host.split('.').count()
            && iter::zip(self.host.split('.'), host.split('.'))
                .all(|(said, asked)| said == ANY || said == asked);
        let is_within = address
            .path()
            .strip_prefix(&self.path)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));

        let is_near = self.scheme == address.scheme()
            && self.port == address.port_or_known_default()
            && is_of_the_host
            && is_within;

        is_near.then(|| Nearness {
            is_of_the_environment: false,
            letters_of_the_host: self.host.trim_start_matches(ANY).len(),
            letters_of_the_path: self.path.len(),
        })
    }
}

impl Said {
    fn nearness_to(&self, address: &Address) -> Option<Nearness> {
        let near = self
            .of
            .as_ref()
            .map_or_else(|| Some(Nearness::default()), |of| of.nearness_to(address))?;

        Some(Nearness {
            is_of_the_environment: self.is_of_the_environment,
            ..near
        })
    }
}

impl Through {
    fn said(value: &str) -> Self {
        let value = value.trim();

        if value.is_empty() {
            Self::Nothing
        } else if value.contains(ENDS_A_SCHEME) {
            Self::Proxy(value.to_owned())
        } else {
            Self::Proxy(format!("{PLAIN}{value}"))
        }
    }
}

fn said_in(config: &Config) -> Vec<Said> {
    let mut said = Vec::new();

    let sections = config
        .sections_by_name(SECTION)
        .into_iter()
        .flatten()
        .filter(|section| section.meta().trust == Trust::Full);

    for section in sections {
        let of = match section.header().subsection_name() {
            None => None,

            Some(name) => match Place::read(&name.to_str_lossy()) {
                Some(place) => Some(place),
                None => continue,
            },
        };

        for (name, key) in Key::ALL {
            said.extend(section.values(name).into_iter().map(|value| Said {
                of: of.clone(),
                is_of_the_environment: section.meta().source == Source::EnvOverride,
                key,
                value: value.to_str_lossy().into_owned(),
            }));
        }
    }

    said
}

fn path_said(value: &str) -> Option<PathBuf> {
    if value.is_empty() {
        return None;
    }

    match value.strip_prefix(AT_HOME) {
        Some(rest) => env::home_dir().map(|home| home.join(rest)),
        None => Some(PathBuf::from(value)),
    }
}

fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })
}

fn certificates_in(path: &Path) -> Result<Vec<Certificate>> {
    Certificate::from_pem_bundle(&read(path)?).map_err(|source| Error::NotACertificate {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

fn certificates_of_the_folder(folder: &Path) -> Result<Vec<Certificate>> {
    let entries = fs::read_dir(folder).map_err(|source| Error::Read {
        path: folder.to_owned(),
        source,
    })?;

    Ok(entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter_map(|path| certificates_in(&path).ok())
        .flatten()
        .collect())
}

impl Heeded {
    pub(crate) fn headers(&self) -> HeaderMap {
        self.headers
            .iter()
            .filter_map(|header| {
                let (name, value) = header.split_once(':')?;
                let mut value = HeaderValue::from_str(value.trim()).ok()?;

                value.set_sensitive(true);

                Some((HeaderName::try_from(name.trim()).ok()?, value))
            })
            .collect()
    }

    fn roots(&self) -> Result<Option<Vec<Certificate>>> {
        if self.roots.is_none() && self.folder_of_roots.is_none() {
            return Ok(None);
        }

        let mut roots = Vec::new();

        if let Some(path) = &self.roots {
            roots.extend(certificates_in(path)?);
        }

        if let Some(folder) = &self.folder_of_roots {
            roots.extend(certificates_of_the_folder(folder)?);
        }

        Ok(Some(roots))
    }

    fn identity(&self) -> Result<Option<Identity>> {
        let Some(certificate) = &self.certificate else {
            return Ok(None);
        };
        let mut both = read(certificate)?;

        if let Some(key) = &self.private_key {
            both.push(b'\n');
            both.extend(read(key)?);
        }

        Identity::from_pem(&both)
            .map(Some)
            .map_err(|source| Error::NotACertificate {
                path: certificate.clone(),
                source: Box::new(source),
            })
    }
}

impl Settings {
    fn heeded_at(&self, address: &Address) -> Heeded {
        let mut heeded = Heeded {
            through: Through::default(),
            roots: None,
            folder_of_roots: None,
            certificate: None,
            private_key: None,
            verifies: true,
            headers: Vec::new(),
        };
        let mut nearest = [Nearness::default(); Key::ALL.len()];

        for said in &self.said {
            let Some(near) = said.nearness_to(address) else {
                continue;
            };
            let nearest = &mut nearest[said.key as usize];

            if near < *nearest {
                continue;
            }

            *nearest = near;

            match said.key {
                Key::Proxy => heeded.through = Through::said(&said.value),
                Key::Roots => heeded.roots = path_said(&said.value),
                Key::FolderOfRoots => heeded.folder_of_roots = path_said(&said.value),
                Key::Certificate => heeded.certificate = path_said(&said.value),
                Key::Private => heeded.private_key = path_said(&said.value),

                Key::Verifies => {
                    heeded.verifies =
                        Boolean::try_from(said.value.as_str()).is_ok_and(|said| said.0);
                }

                Key::Header if said.value.is_empty() => heeded.headers.clear(),
                Key::Header => heeded.headers.push(said.value.clone()),
            }
        }

        if let Some(proxy) = &self.of_the_remote {
            heeded.through = Through::said(proxy);
        }

        heeded
    }

    pub(crate) fn headers_at(&self, address: &Address) -> HeaderMap {
        self.heeded_at(address).headers()
    }

    fn password_for(&self, proxy: &str) -> Option<(String, String)> {
        let url = gix::url::parse(proxy).ok()?;

        if url.user().is_none() || url.password().is_some() {
            return None;
        }

        let git = gix::open(self.repository.as_ref()?).ok()?;
        let asked = Action::get_for_url(url.to_bstring());

        let outcome = answers_of(&git, url).ok()?(asked).ok()??;

        match outcome.credentials {
            Credentials::UsernamePassword {
                username, password, ..
            } => Some((username, password)),
            Credentials::Encoded { .. } => None,
        }
    }

    fn proxy_of(&self, heeded: &Heeded, address: &Address) -> Result<Option<Option<Proxy>>> {
        let said = match &heeded.through {
            Through::AsTheEnvironmentSays => {
                return Ok(is_this_machine(address).then_some(None));
            }

            Through::Nothing => return Ok(Some(None)),
            Through::Proxy(said) => said,
        };

        let mut proxy = Proxy::all(said).map_err(|source| Error::NotAProxy {
            source: Box::new(source.without_url()),
        })?;

        if let Some((user, password)) = self.password_for(said) {
            proxy = proxy.basic_auth(&user, &password);
        }

        Ok(Some(Some(proxy.no_proxy(NoProxy::from_env()))))
    }

    fn dress_for(&self, heeded: &Heeded, address: &Address) -> Result<Dress> {
        Ok(Dress {
            proxy: self.proxy_of(heeded, address)?,
            roots: heeded.roots()?,
            identity: heeded.identity()?,
            verifies: heeded.verifies,
        })
    }

    pub(crate) fn client_for(&self, address: &Address, takes_plain: bool) -> Result<Client> {
        let heeded = self.heeded_at(address);
        let reach = Reach {
            takes_plain,
            is_this_machine: is_this_machine(address),
        };

        let known = self
            .clients
            .lock()
            .iter()
            .find(|(of, reaches, _)| *of == heeded && *reaches == reach)
            .map(|(.., client)| client.clone());

        if let Some(known) = known {
            return Ok(known);
        }

        speaks_tls();

        let client = Client::builder()
            .user_agent(SAYS_IT_IS)
            .referer(false)
            .redirect(Policy::none())
            .https_only(!takes_plain)
            .worn(self.dress_for(&heeded, address)?)
            .build()
            .map_err(|source| Error::NoClient {
                source: Box::new(source),
            })?;

        self.clients.lock().push((heeded, reach, client.clone()));

        Ok(client)
    }
}

impl Repository {
    pub(crate) fn settings_for(&self, remote: &Remote<'_>) -> Settings {
        let snapshot = self.git.config_snapshot();
        let config = snapshot.plumbing();
        let mut said = said_in(config);

        if snapshot.boolean(OF_THE_ENVIRONMENT) == Some(true) {
            said.push(Said {
                of: None,
                is_of_the_environment: true,
                key: Key::Verifies,
                value: String::new(),
            });
        }

        let of_the_remote = config
            .string_filter(
                format!("remote.{}.proxy", remote_name(remote)).as_str(),
                |meta| meta.trust == Trust::Full,
            )
            .map(|proxy| proxy.to_str_lossy().into_owned());

        Settings {
            said,
            of_the_remote,
            repository: Some(self.root().to_owned()),
            clients: Mutex::default(),
        }
    }

    #[expect(clippy::disallowed_types)]
    pub(crate) fn transport_options(
        &self,
        remote: &Remote<'_>,
        url: &Url,
    ) -> Result<Option<Box<dyn Any>>> {
        let written = url.to_bstring();
        let options = self
            .git
            .transport_options(written.as_bstr(), remote.name().map(|name| name.as_bstr()))
            .doing(Doing::ReadingTheConfiguration)?;

        let Some(mut options) = options else {
            return Ok(None);
        };

        if let Some(options) = options.downcast_mut::<Options>()
            && let Ok(address) = Address::parse(&written.to_str_lossy())
        {
            let settings = self.settings_for(remote);
            let heeded = settings.heeded_at(&address);

            let dress = settings.dress_for(&heeded, &address)?;

            options.extra_headers.clone_from(&heeded.headers);
            options.backend = Some(Arc::new(std::sync::Mutex::new(OfTheClient {
                configure_client: Some(Box::new(move |builder: BlockingBuilder| {
                    Ok(builder.worn(dress.clone()))
                })),
                configure_request: None,
            })));
        }

        Ok(Some(options))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gix::config::{File as Config, file::Metadata};
    use reqwest::{Url as Address, header::AUTHORIZATION};

    use super::{Heeded, Settings, Through, said_in};

    const CONFIGURED: &str = "
[http]
    proxy = everywhere.example:3128
    sslCAInfo = /etc/everywhere.pem
    extraHeader = X-One: 1
[http \"https://git.example.org/team\"]
    proxy =
    sslVerify = false
    extraHeader = Authorization: Bearer secret
[http \"https://*.example.org\"]
    proxy = https://inside.example.org
    sslCAInfo = /etc/inside.pem
[http \"https://someone@git.example.org\"]
    proxy = http://never.example.org
";

    fn heeded_at(of_the_remote: Option<&str>, address: &str) -> Heeded {
        let config = Config::from_bytes_no_includes(
            CONFIGURED.as_bytes(),
            Metadata::api(),
            Default::default(),
        )
        .expect("a configuration");

        Settings {
            said: said_in(&config),
            of_the_remote: of_the_remote.map(str::to_owned),
            ..Settings::default()
        }
        .heeded_at(&Address::parse(address).expect("an address"))
    }

    #[test]
    fn what_is_said_of_the_nearest_address_is_heeded_wherever_it_stands() {
        let far = heeded_at(None, "https://example.com/game.git");
        let within = heeded_at(None, "https://lfs.example.org/game.git");
        let nearest = heeded_at(None, "https://git.example.org/team/game.git");
        let beside = heeded_at(None, "https://git.example.org/teams/game.git");

        assert_eq!(
            far.through,
            Through::Proxy("http://everywhere.example:3128".to_owned())
        );
        assert_eq!(far.roots, Some(PathBuf::from("/etc/everywhere.pem")));
        assert!(far.verifies);

        for one in [&within, &beside] {
            assert_eq!(
                one.through,
                Through::Proxy("https://inside.example.org".to_owned())
            );
            assert_eq!(one.roots, Some(PathBuf::from("/etc/inside.pem")));
            assert!(one.verifies);
        }

        assert_eq!(nearest.through, Through::Nothing);
        assert_eq!(nearest.roots, Some(PathBuf::from("/etc/inside.pem")));
        assert!(!nearest.verifies);
    }

    #[test]
    fn a_header_goes_to_the_address_it_is_said_of_alone() {
        let nearest = heeded_at(None, "https://git.example.org/team/game.git").headers();
        let elsewhere = heeded_at(None, "https://objects.example.org/team/game.git").headers();
        let in_the_clear = heeded_at(None, "http://git.example.org/team/game.git").headers();

        assert_eq!(nearest[AUTHORIZATION], "Bearer secret");
        assert_eq!(nearest["x-one"], "1");
        assert_eq!(elsewhere.len(), 1);
        assert_eq!(in_the_clear.len(), 1);
    }

    #[test]
    fn the_proxy_of_the_remote_goes_before_any_other() {
        let nearest = "https://git.example.org/team/game.git";

        assert_eq!(
            heeded_at(Some("socks5://10.0.0.1"), nearest).through,
            Through::Proxy("socks5://10.0.0.1".to_owned())
        );
        assert_eq!(heeded_at(Some(""), nearest).through, Through::Nothing);
    }
}
