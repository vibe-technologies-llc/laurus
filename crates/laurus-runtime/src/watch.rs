use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread::Builder,
    time::{Duration, Instant, SystemTime},
};

use laurus_asset::files;

use crate::roots::Roots;

const LOOKS_EVERY: Duration = Duration::from_millis(250);
const WATCHES: &str = "laurus-watch";

type Stamp = Vec<(PathBuf, Option<u64>, Option<SystemTime>)>;

enum Ask {
    On {
        eye: u64,
        file: String,
        links: Option<Vec<PathBuf>>,
        tells: Sender<String>,
    },

    Forget {
        eye: u64,
    },
}

struct Watched {
    links: Vec<PathBuf>,
    known: Stamp,
    seen: Stamp,
    tells: Sender<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Watcher {
    asks: Option<Sender<Ask>>,
    eyes: Arc<AtomicU64>,
}

#[derive(Debug)]
struct Looking {
    eye: u64,
    asks: Sender<Ask>,
    tells: Sender<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Eye(Option<Arc<Looking>>);

fn stamp_of(roots: &Roots, file: &str, links: &[PathBuf]) -> Stamp {
    let itself = if Path::new(file).is_absolute() {
        Some(PathBuf::from(file))
    } else {
        roots.found(file).ok()
    };

    itself
        .into_iter()
        .chain(links.iter().cloned())
        .map(|path| {
            let bytes = files::bytes_of(&path).ok();
            let written = files::when_written(&path);

            (path, bytes, written)
        })
        .collect()
}

impl Watched {
    fn looks_again(&mut self, roots: &Roots, file: &str) {
        let now = stamp_of(roots, file, &self.links);
        let has_settled = now == self.seen;

        if has_settled && now != self.known {
            self.known.clone_from(&now);
            self.tells.send(file.to_owned()).ok();
        }

        self.seen = now;
    }
}

fn watches(roots: &Roots, asked: &Receiver<Ask>) {
    let mut watched: BTreeMap<(u64, String), Watched> = BTreeMap::new();
    let mut looks_at = Instant::now() + LOOKS_EVERY;

    loop {
        match asked.recv_timeout(looks_at.saturating_duration_since(Instant::now())) {
            Ok(Ask::On {
                eye,
                file,
                links,
                tells,
            }) => {
                let before = watched.remove(&(eye, file.clone()));
                let links = links
                    .or_else(|| Some(before.as_ref()?.links.clone()))
                    .unwrap_or_default();

                let goes_on = before.filter(|before| before.links == links);
                let watched_now = goes_on.unwrap_or_else(|| {
                    let known = stamp_of(roots, &file, &links);

                    Watched {
                        links,
                        seen: known.clone(),
                        known,
                        tells,
                    }
                });

                watched.insert((eye, file), watched_now);
            }

            Ok(Ask::Forget { eye }) => watched.retain(|(of, _), _| *of != eye),

            Err(RecvTimeoutError::Timeout) => {
                for ((_, file), watched) in &mut watched {
                    watched.looks_again(roots, file);
                }

                looks_at = Instant::now() + LOOKS_EVERY;
            }

            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

impl Watcher {
    pub fn within(roots: Roots) -> Self {
        let nothing_changes = roots.are_packed();
        let eyes = Arc::default();

        if nothing_changes {
            return Self { asks: None, eyes };
        }

        let (asks, asked) = channel();

        let started = Builder::new()
            .name(WATCHES.to_owned())
            .spawn(move || watches(&roots, &asked));

        if let Err(error) = &started {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "files written again will not be read again"
            );
        }

        Self {
            asks: started.is_ok().then_some(asks),
            eyes,
        }
    }

    pub fn eye(&self) -> (Eye, Receiver<String>) {
        let (tells, told) = channel();

        let looking = self.asks.clone().map(|asks| {
            Arc::new(Looking {
                eye: self.eyes.fetch_add(1, Ordering::Relaxed),
                asks,
                tells,
            })
        });

        (Eye(looking), told)
    }
}

impl Eye {
    fn asks_for(&self, file: &str, links: Option<Vec<PathBuf>>) {
        if let Some(looking) = &self.0 {
            let ask = Ask::On {
                eye: looking.eye,
                file: file.to_owned(),
                links,
                tells: looking.tells.clone(),
            };

            looking.asks.send(ask).ok();
        }
    }

    pub fn on(&self, file: &str) {
        self.asks_for(file, None);
    }

    pub fn on_what_it_links_to(&self, file: &str, links: Vec<PathBuf>) {
        self.asks_for(file, Some(links));
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.asks.send(Ask::Forget { eye: self.eye }).ok();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::PathBuf,
        process,
        sync::mpsc::{Receiver, TryRecvError},
        time::Duration,
    };

    use super::{LOOKS_EVERY, Watcher};
    use crate::roots::Roots;

    const LONG_ENOUGH: Duration = Duration::from_secs(10);

    fn scratch(named: &str) -> (PathBuf, Roots) {
        let folder = env::temp_dir().join(format!("laurus-watch-{named}-{}", process::id()));

        fs::create_dir_all(folder.join("sources")).expect("a folder");

        let roots = Roots::of(&folder.join("scene.toml"), None, &folder.join("sources"));

        (folder, roots)
    }

    fn hears_nothing(told: &Receiver<String>) -> bool {
        std::thread::sleep(LOOKS_EVERY * 4);

        told.try_recv() == Err(TryRecvError::Empty)
    }

    #[test]
    fn a_file_is_told_of_when_it_or_what_it_links_to_is_written_again() {
        let (folder, roots) = scratch("links");
        let linked = folder.join("linked.bin");

        fs::write(folder.join("model"), "one").expect("a file");
        fs::write(&linked, "one").expect("a file");

        let watcher = Watcher::within(roots);
        let (eye, told) = watcher.eye();

        eye.on("model");
        eye.on_what_it_links_to("model", vec![linked.clone()]);
        eye.on("model");

        assert!(hears_nothing(&told));

        fs::write(&linked, "another").expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("model"));
        assert!(hears_nothing(&told));

        fs::write(folder.join("model"), "another").expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("model"));

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_that_was_not_there_is_told_of_as_it_comes_and_one_that_is_nearer_too() {
        let (folder, roots) = scratch("missing");
        let watcher = Watcher::within(roots);
        let (eye, told) = watcher.eye();

        eye.on("sound");

        assert!(hears_nothing(&told));

        fs::write(folder.join("sources/sound"), "one").expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("sound"));

        fs::write(folder.join("sound"), "one").expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("sound"));

        fs::remove_dir_all(&folder).ok();
    }
}
