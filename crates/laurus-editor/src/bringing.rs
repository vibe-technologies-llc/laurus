mod copying;

use std::{
    collections::BTreeSet,
    mem,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{Builder, JoinHandle},
};

use egui::{Pos2, Rect, Ui};
use glam::Vec3;
use laurus_core::span;
use laurus_runtime::Opened;
use laurus_scene::{Id, Standing};
use parking_lot::Mutex;

pub use self::copying::{Brought, Copying, Missing, NotTaken, Roots};
use self::copying::{Hands, brought, kept};
use crate::{
    bench::SpotOfAStory,
    document::Among,
    dragging::Refused,
    error::{Error, Result},
    files::Found,
};

const BRINGER: &str = "laurus-bringer";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    pub at: Pos2,
    pub files: Vec<PathBuf>,
}

#[derive(Debug, Default)]
pub struct Carried {
    pub over: Option<Pos2>,
    pub named: Vec<PathBuf>,
    pub dropped: Option<Dropped>,
    pub refused: Option<Refused>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beneath {
    pub id: Id,
    pub facing: Vec3,
    pub stands: Option<Standing>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Landing {
    pub at: [f64; 3],
    pub under: Option<Beneath>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Goes {
    IntoTheView(Landing),
    IntoAField {
        of: BTreeSet<Id>,
        part: String,
        field: String,
    },
    AmongFiles {
        of: BTreeSet<Id>,
        part: String,
        field: String,
        at: usize,
    },
    IntoAMaterial {
        file: String,
        field: String,
    },
    IntoAValue {
        file: String,
        name: String,
    },
    IntoANode {
        file: String,
        within: Vec<Id>,
        id: Id,
    },
    IntoAStory {
        file: String,
        spot: SpotOfAStory,
    },
    AmongTheNodes {
        file: String,
        within: Vec<Id>,
        at: [f32; 2],
    },
    IsWorn {
        by: BTreeSet<Id>,
        slot: Option<String>,
    },
    ToTheTree {
        under: Option<Id>,
        among: Among,
    },
    ToAFolder {
        folder: Option<String>,
    },
}

#[derive(Debug)]
pub struct Coming {
    pub ticket: Ticket,
    pub goes: Goes,
    waits_for: usize,
    found: Vec<Found>,
}

enum Wanted {
    File {
        ticket: Ticket,
        file: PathBuf,
        into: Option<String>,
        roots: Arc<Roots>,
    },
    Pack {
        project: Box<Opened>,
        pack: PathBuf,
    },
}

enum Came {
    File {
        ticket: Ticket,
        file: PathBuf,
        brought: std::result::Result<Brought, NotTaken>,
    },
    Pack {
        pack: PathBuf,
        kept: laurus_runtime::Result<String>,
    },
}

struct Bringer {
    wants: Option<Sender<Wanted>>,
    came: Receiver<Came>,
    hands: Hands,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
pub struct Bringing {
    pub carried: Carried,
    roots: Option<Arc<Roots>>,
    coming: Vec<Coming>,
    packs: Vec<PathBuf>,
    kept: Vec<Result<String>>,
    bringer: Option<Bringer>,
    tickets: u64,
}

pub fn refused(file: PathBuf, why: NotTaken) -> Error {
    Error::Bringing {
        file,
        source: Box::new(why),
    }
}

impl Wanted {
    fn done(self, hands: &Hands) -> Came {
        let came = match self {
            Self::File {
                ticket,
                file,
                into,
                roots,
            } => {
                let _bringing = span("bring a file in");

                Came::File {
                    ticket,
                    brought: brought(&file, &roots, into.as_deref(), hands),
                    file,
                }
            }

            Self::Pack { project, pack } => {
                let _bringing = span("bring a pack in");

                Came::Pack {
                    kept: kept(&project, &pack, hands),
                    pack,
                }
            }
        };

        *hands.copying.lock() = None;

        came
    }
}

impl Bringer {
    fn begun() -> std::result::Result<Self, NotTaken> {
        let (wants, wanted) = channel::<Wanted>();
        let (says, came) = channel();
        let hands = Hands {
            give_up: Arc::new(AtomicBool::new(false)),
            copying: Arc::new(Mutex::new(None)),
        };
        let its_own = hands.clone();

        let thread = Builder::new()
            .name(BRINGER.to_owned())
            .spawn(move || {
                for wanted in wanted {
                    if says.send(wanted.done(&its_own)).is_err() {
                        return;
                    }
                }
            })
            .map_err(|source| NotTaken::NoThread { source })?;

        Ok(Self {
            wants: Some(wants),
            came,
            hands,
            thread: Some(thread),
        })
    }
}

impl Drop for Bringer {
    fn drop(&mut self) {
        self.hands.give_up.store(true, Ordering::Relaxed);
        self.wants = None;

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

pub fn is_under(ui: &Ui, rect: Rect, at: Pos2) -> bool {
    let layer = ui.layer_id();
    let is_on_top = ui
        .ctx()
        .layer_id_at(at)
        .is_none_or(|on_top| on_top == layer);

    rect.intersect(ui.clip_rect()).contains(at)
        && is_on_top
        && ui.memory(|memory| memory.allows_interaction(layer))
}

impl Bringing {
    pub fn within(roots: Roots) -> Self {
        Self {
            roots: Some(Arc::new(roots)),
            ..Self::default()
        }
    }

    fn asks_for(&mut self, wanted: impl IntoIterator<Item = Wanted>, first: &Path) -> Result<()> {
        let bringer = match &self.bringer {
            Some(bringer) => bringer,

            None => {
                let begun = Bringer::begun().map_err(|why| refused(first.to_owned(), why))?;

                self.bringer.insert(begun)
            }
        };

        if let Some(wants) = &bringer.wants {
            for wanted in wanted {
                wants.send(wanted).ok();
            }
        }

        Ok(())
    }

    pub fn begins_a_pack(&mut self, project: Opened, pack: PathBuf) -> Result<()> {
        if self.brings_the_pack(&pack) {
            return Ok(());
        }

        let wanted = Wanted::Pack {
            project: Box::new(project),
            pack: pack.clone(),
        };

        self.asks_for([wanted], &pack)?;
        self.packs.push(pack);

        Ok(())
    }

    pub fn brings_the_pack(&self, pack: &Path) -> bool {
        self.packs.iter().any(|coming| coming == pack)
    }

    pub fn take_the_packs_kept(&mut self) -> Vec<Result<String>> {
        mem::take(&mut self.kept)
    }

    pub fn begins(&mut self, files: Vec<PathBuf>, goes: Goes) -> Result<Ticket> {
        self.tickets += 1;

        let ticket = Ticket(self.tickets);

        let Some(roots) = self.roots.clone() else {
            return Ok(ticket);
        };
        let waits_for = files.len();
        let into = match &goes {
            Goes::ToAFolder { folder } => folder.clone(),
            _ => None,
        };
        let first = files.first().cloned().unwrap_or_default();

        let wanted = files.into_iter().map(|file| Wanted::File {
            ticket,
            file,
            into: into.clone(),
            roots: Arc::clone(&roots),
        });

        self.asks_for(wanted, &first)?;
        self.coming.push(Coming {
            ticket,
            goes,
            waits_for,
            found: Vec::new(),
        });

        Ok(ticket)
    }

    pub fn is_seen_to_stand(&mut self, ticket: Ticket, at: &Landing) {
        for coming in &mut self.coming {
            if coming.ticket == ticket
                && let Goes::IntoTheView(spot) = &mut coming.goes
            {
                spot.clone_from(at);
            }
        }
    }

    pub fn is_seen_to_be_worn(
        &mut self,
        ticket: Ticket,
        (wearer, on): (Option<&Id>, Option<&str>),
    ) {
        for coming in &mut self.coming {
            if coming.ticket == ticket
                && let Goes::IsWorn { by, slot } = &mut coming.goes
            {
                *by = wearer.into_iter().cloned().collect();
                *slot = on.map(str::to_owned);
            }
        }
    }

    pub fn goes_on_past_the_last(&mut self, ticket: Ticket) {
        for coming in &mut self.coming {
            if coming.ticket == ticket
                && let Goes::AmongFiles { at, .. } = &mut coming.goes
            {
                *at = usize::MAX;
            }
        }
    }

    pub fn goes_on_after(&mut self, ticket: Ticket, placed: &Id) {
        for coming in &mut self.coming {
            if coming.ticket == ticket
                && let Goes::ToTheTree {
                    among: Among::After(before),
                    ..
                } = &mut coming.goes
            {
                before.clone_from(placed);
            }
        }
    }

    pub fn hears_what_came(&mut self) -> Vec<Result<Brought>> {
        let Some(bringer) = &self.bringer else {
            return Vec::new();
        };
        let mut heard = Vec::new();

        for came in bringer.came.try_iter() {
            let (ticket, file, brought) = match came {
                Came::File {
                    ticket,
                    file,
                    brought,
                } => (ticket, file, brought),

                Came::Pack { pack, kept } => {
                    self.packs.retain(|coming| *coming != pack);
                    self.kept.push(kept.map_err(|source| Error::Runtime {
                        source: Box::new(source),
                    }));

                    continue;
                }
            };

            if let Some(coming) = self.coming.iter_mut().find(|one| one.ticket == ticket) {
                coming.waits_for = coming.waits_for.saturating_sub(1);
                coming
                    .found
                    .extend(brought.as_ref().ok().map(|brought| brought.found.clone()));
            }

            heard.push(brought.map_err(|why| refused(file, why)));
        }

        heard
    }

    pub fn coming(&self) -> &[Coming] {
        &self.coming
    }

    pub fn take_what_is_ready(
        &mut self,
        is_still_learned: impl Fn(Ticket) -> bool,
    ) -> Vec<(Ticket, Goes, Vec<Found>)> {
        let ready = self
            .coming
            .iter_mut()
            .filter(|coming| !coming.found.is_empty() && !is_still_learned(coming.ticket))
            .map(|coming| {
                (
                    coming.ticket,
                    coming.goes.clone(),
                    mem::take(&mut coming.found),
                )
            })
            .collect();

        self.coming
            .retain(|coming| coming.waits_for > 0 || !coming.found.is_empty());

        ready
    }

    #[cfg(test)]
    pub fn is_seen_to_copy(&mut self, copying: Copying) {
        let begun = Bringer::begun().expect("a thread to copy by");

        *begun.hands.copying.lock() = Some(copying);
        self.bringer = Some(begun);
    }

    pub fn copying(&self) -> Option<Copying> {
        self.bringer.as_ref()?.hands.copying.lock().clone()
    }
}

pub fn name_of(file: &Path) -> String {
    file.file_name()
        .unwrap_or(file.as_os_str())
        .to_string_lossy()
        .into_owned()
}
