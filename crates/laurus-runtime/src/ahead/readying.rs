use std::{
    panic,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, channel},
    },
    thread::{Builder, JoinHandle, sleep},
    time::{Duration, Instant},
};

use laurus_asset::Wanted;
use laurus_render::Room;

use super::HowReady;
use crate::{
    error::{Error, Result},
    waiting::{Progress, Tidings, Waiting},
};

const MAKES_READY: &str = "laurus-ready";
const LETS_GO: &str = "laurus-lets-go";
const SHARE_LEFT_FOR_THE_ONE_PLAYED: u64 = 16;
const WAITS_FOR_ROOM: Duration = Duration::from_secs(10);
const LOOKS_FOR_ROOM_EVERY: Duration = Duration::from_millis(5);

const fn leaves_room_for_the_one_played(Room { most, used }: Room) -> bool {
    most.saturating_sub(used) >= most / SHARE_LEFT_FOR_THE_ONE_PLAYED
}

pub fn waits_for_room(
    has_to: impl Fn() -> bool,
    room: impl Fn() -> Room,
    within: Duration,
) -> Result<()> {
    let since = Instant::now();

    while has_to() && !leaves_room_for_the_one_played(room()) {
        if since.elapsed() >= within {
            return Err(Error::NoRoomToMakeReady);
        }

        sleep(LOOKS_FOR_ROOM_EVERY);
    }

    Ok(())
}

#[derive(Clone, Debug)]
pub struct GivesWay {
    wanted: Wanted,
    is_gone_over_to: Arc<AtomicBool>,
}

impl GivesWay {
    fn while_wanted(wanted: Wanted) -> Self {
        Self {
            wanted,
            is_gone_over_to: Arc::default(),
        }
    }

    fn has_to(&self) -> bool {
        !self.wanted.is_given_up() && !self.is_gone_over_to.load(Ordering::Relaxed)
    }

    fn no_longer(&self) {
        self.is_gone_over_to.store(true, Ordering::Relaxed);
    }

    pub fn waits_for_room(&self, room: impl Fn() -> Room) -> Result<()> {
        waits_for_room(|| self.has_to(), room, WAITS_FOR_ROOM)
    }
}

#[derive(Default)]
pub struct LettingGo(Vec<JoinHandle<()>>);

impl LettingGo {
    pub fn lets_go<T: Send + 'static>(&mut self, of: T) {
        self.does(move || drop(of));
    }

    pub fn does(&mut self, lets_go: impl FnOnce() + Send + 'static) {
        self.0.retain(|going| !going.is_finished());

        match Builder::new().name(LETS_GO.to_owned()).spawn(lets_go) {
            Ok(going) => self.0.push(going),

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what is let go was let go on the frame"
            ),
        }
    }

    pub fn taken(&mut self) -> Self {
        std::mem::take(self)
    }

    pub fn waits(self) {
        for going in self.0 {
            going.join().ok();
        }
    }
}

pub struct Coming<T> {
    pub opens: JoinHandle<Result<T>>,
    pub wanted: Wanted,
    pub progress: Progress,
    pub told: Receiver<Waiting>,
    pub share: f32,
    gives_way: GivesWay,
}

enum Stands<T> {
    Coming(Coming<T>),
    Here(Box<T>),
}

pub enum Taken<T> {
    Coming(Coming<T>),
    Here(Box<T>),
}

pub struct Readying<T> {
    scene: PathBuf,
    stands: Stands<T>,
}

impl<T: Send + 'static> Readying<T> {
    pub fn begins(
        scene: &Path,
        after: LettingGo,
        opens: impl FnOnce(&Wanted, &Tidings) -> Result<T> + Send + 'static,
    ) -> Result<Self> {
        let wanted = Wanted::default();
        let heeded = wanted.clone();
        let progress = Progress::default();
        let gives_way = GivesWay::while_wanted(wanted.clone());
        let (tells, told) = channel();

        let tidings = Tidings {
            progress: progress.clone(),
            waiting: Some(tells),
            gives_way: Some(gives_way.clone()),
        };

        let opens = Builder::new()
            .name(MAKES_READY.to_owned())
            .spawn(move || {
                after.waits();
                opens(&heeded, &tidings)
            })
            .map_err(|source| Error::NoThreadToReadOn { source })?;

        Ok(Self {
            scene: scene.to_owned(),
            stands: Stands::Coming(Coming {
                opens,
                wanted,
                progress,
                told,
                share: 0.0,
                gives_way,
            }),
        })
    }

    pub fn scene(&self) -> &Path {
        &self.scene
    }

    pub fn waits_for_nobodys_room(&self) {
        if let Stands::Coming(coming) = &self.stands {
            coming.gives_way.no_longer();
        }
    }

    pub fn is_of(&self, scene: &Path) -> bool {
        self.scene == scene
    }

    pub fn follows(self) -> Result<(Self, HowReady)> {
        let Self { scene, stands } = self;

        let (stands, how) = match stands {
            Stands::Here(it) => (Stands::Here(it), HowReady::Ready),

            Stands::Coming(coming) if coming.opens.is_finished() => {
                let it = coming
                    .opens
                    .join()
                    .unwrap_or_else(|why| panic::resume_unwind(why))?;

                (Stands::Here(Box::new(it)), HowReady::Ready)
            }

            Stands::Coming(mut coming) => {
                coming.share = coming.share.max(coming.progress.share(false));

                let share = coming.share;

                (Stands::Coming(coming), HowReady::Coming { share })
            }
        };

        Ok((Self { scene, stands }, how))
    }

    pub fn taken(self) -> Taken<T> {
        match self.stands {
            Stands::Coming(coming) => {
                coming.gives_way.no_longer();

                Taken::Coming(coming)
            }

            Stands::Here(it) => Taken::Here(it),
        }
    }

    pub fn lets_go(self, letting_go: &mut LettingGo) {
        match self.stands {
            Stands::Here(it) => letting_go.lets_go(it),

            Stands::Coming(Coming { opens, wanted, .. }) => {
                wanted.give_up();
                letting_go.does(move || drop(opens.join()));
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MakesDo {
    pub levels_coarser: u32,
    pub regions_shut_out: usize,
}

impl MakesDo {
    pub const fn is_worse_than(self, before: Self) -> bool {
        self.levels_coarser > before.levels_coarser
            || self.regions_shut_out > before.regions_shut_out
    }
}
