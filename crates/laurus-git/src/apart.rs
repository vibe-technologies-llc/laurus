use std::{
    path::Path,
    sync::mpsc::{RecvTimeoutError, channel},
    thread::Builder,
    time::Duration,
};

use crate::{
    Repository,
    error::{Doing, Done, Error, Result},
    large::LOOKS_WHETHER_IT_IS_WANTED_EVERY,
    progress::Progress,
    surroundings::Surroundings,
};

const REACHES_THE_REMOTE: &str = "laurus-git-remote";
const LONGEST_FAREWELL: Duration = Duration::from_millis(200);

impl Repository {
    fn again(root: &Path, within: String, surroundings: Surroundings) -> Result<Self> {
        let git = gix::open(root).doing(Doing::Opening)?;

        Self::around(git, root.to_owned(), within, surroundings)
    }

    pub(crate) fn unless_it_hangs<T: Send + 'static>(
        &self,
        progress: &Progress,
        does: impl FnOnce(&Self, &Progress) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (tells, told) = channel();
        let (root, within) = (self.root.clone(), self.within.clone());
        let surroundings = self.surroundings;
        let going = progress.apart();
        let stopping = going.clone();

        let thread = Builder::new()
            .name(REACHES_THE_REMOTE.to_owned())
            .spawn(move || {
                let done = Self::again(&root, within, surroundings)
                    .and_then(|repository| does(&repository, &going));

                tells.send(done).ok();
            })
            .map_err(|source| Error::NoThread { source })?;

        let ended = loop {
            match told.recv_timeout(LOOKS_WHETHER_IT_IS_WANTED_EVERY) {
                Err(RecvTimeoutError::Timeout) if progress.is_stopped() => {
                    stopping.stops();

                    break told.recv_timeout(LONGEST_FAREWELL);
                }

                Err(RecvTimeoutError::Timeout) => {}
                ended => break ended,
            }
        };

        match ended {
            Ok(done) => done,

            Err(RecvTimeoutError::Timeout) => {
                progress.lets_go_of_its_steps();

                Err(Error::Stopped)
            }

            Err(RecvTimeoutError::Disconnected) => match thread.join() {
                Ok(()) => Err(Error::Stopped),
                Err(panic) => std::panic::resume_unwind(panic),
            },
        }
    }
}
