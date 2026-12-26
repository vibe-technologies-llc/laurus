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

use laurus_asset::{Around, Tailored, files};

use crate::roots::Roots;

const LOOKS_EVERY: Duration = Duration::from_millis(250);
const WATCHES: &str = "laurus-watch";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stamp {
    path: PathBuf,
    bytes: Option<u64>,
    written: Option<SystemTime>,
    asks: Tailored,
}

#[derive(Clone, Debug, PartialEq)]
struct Stamps {
    itself: Option<Stamp>,
    links: Vec<Stamp>,
}

enum Ask {
    On {
        eye: u64,
        file: String,
        links: Option<Vec<PathBuf>>,
        as_asked: Box<Stamps>,
        tells: Sender<String>,
    },

    Forget {
        eye: u64,
    },
}

struct Watched {
    links: Vec<PathBuf>,
    known: Stamps,
    seen: Stamps,
    tells: Sender<String>,
}

#[derive(Clone, Debug)]
struct Asking {
    roots: Roots,
    asks: Sender<Ask>,
}

#[derive(Clone, Debug, Default)]
pub struct Watcher {
    asking: Option<Asking>,
    eyes: Arc<AtomicU64>,
}

#[derive(Debug)]
struct Looking {
    eye: u64,
    asking: Asking,
    tells: Sender<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Eye(Option<Arc<Looking>>);

impl Stamp {
    pub(crate) fn of(path: PathBuf) -> Self {
        Self {
            bytes: files::bytes_of(&path).ok(),
            written: files::when_written(&path),
            asks: Tailored::default(),
            path,
        }
    }

    fn as_brought_in(path: PathBuf, around: &mut Around) -> Self {
        Self {
            asks: around.tailored(&path),
            ..Self::of(path)
        }
    }
}

impl Stamps {
    fn of(roots: &Roots, (file, links): (&str, &[PathBuf]), around: &mut Around) -> Self {
        let itself = if Path::new(file).is_absolute() {
            Some(PathBuf::from(file))
        } else {
            roots.found(file).ok()
        };

        Self {
            itself: itself.map(|path| Stamp::as_brought_in(path, around)),
            links: links
                .iter()
                .map(|path| Stamp::as_brought_in(path.clone(), around))
                .collect(),
        }
    }

    fn where_not_known_before(self, before: &Self) -> Self {
        let known_before = |link: Stamp| {
            before
                .links
                .iter()
                .find(|known| known.path == link.path)
                .cloned()
                .unwrap_or(link)
        };

        Self {
            itself: before.itself.clone(),
            links: self.links.into_iter().map(known_before).collect(),
        }
    }
}

impl Watched {
    fn looks_again(&mut self, roots: &Roots, file: &str, around: &mut Around) {
        let now = Stamps::of(roots, (file, &self.links), around);
        let has_settled = now == self.seen;

        if has_settled && now != self.known {
            self.known.clone_from(&now);
            self.tells.send(file.to_owned()).ok();
        }

        self.seen = now;
    }
}

fn watches(roots: &Roots, asked: &Receiver<Ask>, looks_every: Duration) {
    let mut watched: BTreeMap<(u64, String), Watched> = BTreeMap::new();
    let mut looks_at = Instant::now() + looks_every;

    loop {
        match asked.recv_timeout(looks_at.saturating_duration_since(Instant::now())) {
            Ok(Ask::On {
                eye,
                file,
                links,
                as_asked,
                tells,
            }) => {
                let watched_now = match (watched.remove(&(eye, file.clone())), links) {
                    (Some(before), None) => before,
                    (Some(before), Some(links)) if before.links == links => before,

                    (before, links) => {
                        let known = match &before {
                            Some(before) => as_asked.where_not_known_before(&before.known),
                            None => *as_asked,
                        };

                        Watched {
                            links: links.unwrap_or_default(),
                            seen: known.clone(),
                            known,
                            tells,
                        }
                    }
                };

                watched.insert((eye, file), watched_now);
            }

            Ok(Ask::Forget { eye }) => watched.retain(|(of, _), _| *of != eye),

            Err(RecvTimeoutError::Timeout) => {
                let mut around = Around::default();

                for ((_, file), watched) in &mut watched {
                    watched.looks_again(roots, file, &mut around);
                }

                looks_at = Instant::now() + looks_every;
            }

            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

impl Watcher {
    pub fn of_nothing() -> Self {
        Self {
            asking: None,
            eyes: Arc::default(),
        }
    }

    pub fn within(roots: Roots) -> Self {
        Self::within_every(roots, LOOKS_EVERY)
    }

    pub(crate) fn within_every(roots: Roots, looks_every: Duration) -> Self {
        let nothing_changes = roots.are_packed();
        let eyes = Arc::default();

        if nothing_changes {
            return Self { asking: None, eyes };
        }

        let (asks, asked) = channel();
        let asking = Asking {
            roots: roots.clone(),
            asks,
        };

        let started = Builder::new()
            .name(WATCHES.to_owned())
            .spawn(move || watches(&roots, &asked, looks_every));

        if let Err(error) = &started {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "files written again will not be read again"
            );
        }

        Self {
            asking: started.is_ok().then_some(asking),
            eyes,
        }
    }

    pub fn eye(&self) -> (Eye, Receiver<String>) {
        let (tells, told) = channel();

        let looking = self.asking.clone().map(|asking| {
            Arc::new(Looking {
                eye: self.eyes.fetch_add(1, Ordering::Relaxed),
                asking,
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
                as_asked: Box::new(Stamps::of(
                    &looking.asking.roots,
                    (file, links.as_deref().unwrap_or_default()),
                    &mut Around::default(),
                )),
                links,
                tells: looking.tells.clone(),
            };

            looking.asking.asks.send(ask).ok();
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
        self.asking.asks.send(Ask::Forget { eye: self.eye }).ok();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeSet,
        env, fs,
        path::PathBuf,
        process,
        sync::mpsc::{Receiver, TryRecvError},
        time::Duration,
    };

    use super::Watcher;
    use crate::roots::Roots;

    const LONG_ENOUGH: Duration = Duration::from_secs(10);
    const TEST_LOOKS_EVERY: Duration = Duration::from_millis(20);

    fn scratch(named: &str) -> (PathBuf, Roots) {
        let folder = env::temp_dir().join(format!("laurus-watch-{named}-{}", process::id()));

        fs::create_dir_all(folder.join("sources")).expect("a folder");

        let roots = Roots::of(&folder.join("scene.toml"), None, &folder.join("sources"));

        (folder, roots)
    }

    fn watcher(roots: Roots) -> Watcher {
        Watcher::within_every(roots, TEST_LOOKS_EVERY)
    }

    fn hears_nothing(told: &Receiver<String>) -> bool {
        std::thread::sleep(TEST_LOOKS_EVERY * 4);

        told.try_recv() == Err(TryRecvError::Empty)
    }

    #[test]
    fn a_file_is_told_of_when_it_or_what_it_links_to_is_written_again() {
        let (folder, roots) = scratch("links");
        let linked = folder.join("linked.bin");

        fs::write(folder.join("model"), "one").expect("a file");
        fs::write(&linked, "one").expect("a file");

        let watcher = watcher(roots);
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
    fn a_file_is_told_of_when_what_is_asked_of_it_changes_and_others_are_not() {
        let asks = |of: &str| {
            format!("laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"{of}\"\nmono = true\n")
        };
        let (folder, roots) = scratch("asked");

        for file in ["wind.wav", "rain.wav", "model"] {
            fs::write(folder.join(file), "one").expect("a file");
        }

        fs::write(folder.join("linked.png"), "one").expect("a file");

        let watcher = watcher(roots);
        let (eye, told) = watcher.eye();

        eye.on("wind.wav");
        eye.on("rain.wav");
        eye.on_what_it_links_to("model", vec![folder.join("linked.png")]);

        fs::write(folder.join("brought.toml"), asks("wind.wav")).expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("wind.wav"));
        assert!(hears_nothing(&told));

        fs::write(
            folder.join("brought.toml"),
            asks("wind.wav") + "[[files]]\nnamed = \"*.png\"\nmost_across = 8\n",
        )
        .expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("model"));
        assert!(hears_nothing(&told));

        fs::write(
            folder.join("brought.toml"),
            asks("wind.wav")
                + "[[files]]\nnamed = \"*.png\"\nmost_across = 8\nturns_green = true\n",
        )
        .expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("model"));
        assert!(hears_nothing(&told));

        fs::write(folder.join("hero.glb"), "one").expect("a model");
        eye.on("hero.glb");

        fs::write(
            folder.join("brought.toml"),
            asks("wind.wav")
                + "[[files]]\nnamed = \"*.png\"\nmost_across = 8\nturns_green = true\n\
                   [[files]]\nnamed = \"hero.glb\"\nscale = 2.0\n",
        )
        .expect("a file");

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("hero.glb"));
        assert!(hears_nothing(&told));

        fs::remove_file(folder.join("brought.toml")).expect("it goes");

        let gone: BTreeSet<String> = (0..3)
            .map_while(|_| told.recv_timeout(LONG_ENOUGH).ok())
            .collect();

        assert_eq!(
            gone,
            ["hero.glb", "model", "wind.wav"].map(str::to_owned).into()
        );

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_written_right_after_it_is_asked_for_is_told_of() {
        const FILES: usize = 200;

        let (folder, roots) = scratch("at-once");
        let names: BTreeSet<String> = (0..FILES).map(|at| format!("file-{at}")).collect();

        for name in &names {
            fs::write(folder.join(name), "one").expect("a file");
        }

        let watcher = watcher(roots);
        let (eye, told) = watcher.eye();

        for name in &names {
            eye.on(name);
            fs::write(folder.join(name), "another").expect("a file");
        }

        let heard: BTreeSet<String> = (0..FILES)
            .map_while(|_| told.recv_timeout(LONG_ENOUGH).ok())
            .collect();

        assert_eq!(heard, names);

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_written_before_what_it_links_to_is_known_is_told_of() {
        let (folder, roots) = scratch("before-its-links");
        let linked = folder.join("linked.bin");

        fs::write(folder.join("model"), "one").expect("a file");
        fs::write(&linked, "one").expect("a file");

        let watcher = watcher(roots);
        let (eye, told) = watcher.eye();

        eye.on("model");
        fs::write(folder.join("model"), "another").expect("a file");
        eye.on_what_it_links_to("model", vec![linked]);

        assert_eq!(told.recv_timeout(LONG_ENOUGH).as_deref(), Ok("model"));
        assert!(hears_nothing(&told));

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_that_was_not_there_is_told_of_as_it_comes_and_one_that_is_nearer_too() {
        let (folder, roots) = scratch("missing");
        let watcher = watcher(roots);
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
