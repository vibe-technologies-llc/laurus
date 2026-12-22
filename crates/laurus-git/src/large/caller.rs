use std::sync::Arc;

use gix::{
    Remote, Url,
    credentials::{helper::Action, protocol::Outcome},
};
use reqwest::{
    StatusCode,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use tokio::runtime::{Builder, Runtime};

use crate::{
    Repository,
    error::{Error, Result},
    large::{
        batch::Bound,
        door::{Door, Person, Web, addressed},
        reach::{Errand, Line, authorized_by, basic, hidden, host_of},
        store::Store,
    },
    progress::Progress,
    web::Settings,
};

const SPOKEN: HeaderValue = HeaderValue::from_static("application/vnd.git-lfs+json");

pub(crate) struct Caller<'repository> {
    repository: &'repository Repository,
    bound: Bound,
    pub line: Arc<Line>,
    settings: Arc<Settings>,
    person: Person,
    over_ssh: Option<Url>,
    asked: Option<Outcome>,
    is_let_in_again: bool,
    progress: &'repository Progress,
    runtime: Option<Runtime>,
}

pub(crate) enum Reached<'repository> {
    Folder(Store),
    Web(Box<Caller<'repository>>),
}

impl Drop for Caller<'_> {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

pub(crate) fn spoken() -> HeaderMap {
    [(ACCEPT, SPOKEN), (CONTENT_TYPE, SPOKEN)]
        .into_iter()
        .collect()
}

impl<'repository> Caller<'repository> {
    fn of(
        repository: &'repository Repository,
        web: Web,
        remote: &Remote<'_>,
        bound: Bound,
        progress: &'repository Progress,
    ) -> Result<Self> {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|source| Error::NoRuntime { source })?;
        let mut headers = web.headers;

        if let Person {
            user,
            password: Some(password),
        } = &web.person
            && let Some(authorized) = hidden(&basic(user.as_deref().unwrap_or_default(), password))
        {
            headers.insert(AUTHORIZATION, authorized);
        }

        let settings = Arc::new(repository.settings_for(remote));
        let line = Line::to(
            web.address,
            web.takes_plain,
            headers,
            progress.stopping(),
            Arc::clone(&settings),
        );

        Ok(Self {
            repository,
            bound,
            line: Arc::new(line),
            settings,
            person: web.person,
            over_ssh: web.over_ssh,
            asked: None,
            is_let_in_again: false,
            progress,
            runtime: Some(runtime),
        })
    }

    pub(crate) fn waits_for<T>(&self, going: impl Future<Output = Result<T>>) -> Result<T> {
        match &self.runtime {
            Some(runtime) => runtime.block_on(going),
            None => Err(Error::Stopped),
        }
    }

    pub(crate) const fn asks_anew(&mut self) {
        self.is_let_in_again = false;
    }

    pub(crate) fn is_known_now(&mut self, host: &str) -> Result<bool> {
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
            self.opens(web);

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
        self.is_authorized_by(authorized);

        Ok(true)
    }

    pub(crate) fn is_served(&mut self) -> Result<()> {
        if let Some(asked) = self.asked.take() {
            self.answers()?(asked.next.store()).ok();
        }

        Ok(())
    }

    fn is_authorized_by(&mut self, authorized: HeaderValue) {
        let mut headers = self.line.headers.clone();

        headers.insert(AUTHORIZATION, authorized);
        self.opens(Web {
            address: self.line.home().clone(),
            person: self.person.clone(),
            headers,
            takes_plain: self.line.takes_plain(),
            over_ssh: None,
        });
    }

    fn opens(&mut self, web: Web) {
        self.line = Arc::new(Line::to(
            web.address,
            web.takes_plain,
            web.headers,
            self.progress.stopping(),
            Arc::clone(&self.settings),
        ));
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

    pub(crate) fn says(
        &mut self,
        errand: impl Fn(&Line) -> Result<Errand>,
        most: u64,
    ) -> Result<(StatusCode, Vec<u8>)> {
        self.asks_anew();

        loop {
            let line = Arc::clone(&self.line);
            let errand = errand(&line)?;

            match self.waits_for(line.says(&errand, most)) {
                Err(Error::Unknown { host }) => {
                    if !self.is_known_now(&host)? {
                        return Err(Error::Unknown { host });
                    }
                }

                said => return said,
            }
        }
    }
}

pub(crate) fn beside(line: &Line, path: &str) -> Result<reqwest::Url> {
    let address = format!("{}/{path}", line.home().as_str().trim_end_matches('/'));

    addressed(&address, line.takes_plain())
}

impl Repository {
    pub(crate) fn reaches<'repository>(
        &'repository self,
        remote: &Remote<'_>,
        bound: Bound,
        progress: &'repository Progress,
    ) -> Result<Reached<'repository>> {
        Ok(match self.door(remote, bound, progress)? {
            Door::Folder(folder) => Reached::Folder(Store::of(&folder)),

            Door::Web(web) => {
                Reached::Web(Box::new(Caller::of(self, *web, remote, bound, progress)?))
            }
        })
    }
}
