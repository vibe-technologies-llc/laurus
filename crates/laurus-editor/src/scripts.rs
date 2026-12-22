pub mod checking;
pub mod heard;
pub mod offered;
pub mod outline;
pub mod reach;
pub mod reading;
pub mod shelf;
pub mod tab;
pub mod told;

#[cfg(test)]
mod fuzzed;
#[cfg(test)]
mod tests;

use std::{
    collections::BTreeSet,
    path::{self, Path, PathBuf},
    sync::Arc,
};

use laurus_runtime::Roots;
use laurus_scene::ecs::world::World;
use laurus_script::Scripting;

use crate::{
    error::Result,
    scripts::{
        checking::Checking,
        heard::Hearing,
        outline::function_of,
        reach::Reached,
        shelf::{Shelf, Sought},
        tab::Tab,
        told::Entry,
    },
};

pub const LARGE: usize = 16 * 1024;

#[derive(PartialEq, Eq)]
struct ReachedWhen {
    front: Option<(u64, u64)>,
    tabs: Vec<(u64, u64)>,
    shelf: u64,
}

#[derive(Default)]
pub struct Scripts {
    pub tabs: Vec<Tab>,
    pub front: usize,
    serials: u64,
    checking: Checking,
    shelf: Shelf,
    hearing: Hearing,
    is_heard: bool,
    pub reached: Arc<Reached>,
    reached_when: Option<ReachedWhen>,
    pub scripting: Option<Arc<Scripting>>,
    pub is_open: bool,
    pub is_typed_in: bool,
    pub shows_the_reference: bool,
    pub shows: Option<Entry>,
}

pub fn whole(path: &Path) -> PathBuf {
    path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

impl Scripts {
    pub fn opens(&mut self, path: &Path) -> Result<()> {
        let path = whole(path);

        if let Some(at) = self.tabs.iter().position(|tab| tab.path == path) {
            self.front = at;

            return Ok(());
        }

        self.serials += 1;

        let mut tab = Tab::read(&path, self.serials)?;

        tab.hears_the_game(&self.hearing.heard);
        self.tabs.push(tab);
        self.front = self.tabs.len() - 1;

        Ok(())
    }

    pub fn front(&self) -> Option<&Tab> {
        self.tabs.get(self.front)
    }

    pub fn front_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.front)
    }

    pub fn of(&self, path: &Path) -> Option<&Tab> {
        let path = whole(path);

        self.tabs.iter().find(|tab| tab.path == path)
    }

    pub fn unsaved(&self) -> Vec<PathBuf> {
        self.tabs
            .iter()
            .filter(|tab| tab.is_unsaved())
            .map(|tab| tab.path.clone())
            .collect()
    }

    pub fn saves(&mut self, path: &Path) -> Result<()> {
        let path = whole(path);

        match self.tabs.iter_mut().find(|tab| tab.path == path) {
            Some(tab) => tab.writes()?,
            None => return Ok(()),
        }

        self.hearing.heard.retain(|heard| heard.path != path);

        Ok(())
    }

    pub fn goes_into(&mut self, path: &Path, name: &str, takes: usize) -> Result<()> {
        self.opens(path)?;

        if let Some(tab) = self.front_mut() {
            let defined = laurus_script::defined_in(&tab.text);

            tab.selects = Some(
                function_of(&defined, name, takes).map_or(0..0, |function| function.span.clone()),
            );
        }

        Ok(())
    }

    pub fn gathers(&mut self, roots: Option<Roots>, now: f64) {
        for found in self.shelf.answers() {
            let Sought::At(path) = &found.sought else {
                continue;
            };
            let text = found.held.as_ref().map(|held| held.text.as_str());

            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.path == *path)
                && tab.hears_of_its_file(text, found.looked_at, now)
            {
                self.hearing.heard.retain(|heard| heard.path != *path);
            }
        }

        for tab in &mut self.tabs {
            tab.outlines(now);
        }

        let when = ReachedWhen {
            front: self.front().map(Tab::outlined),
            tabs: self.tabs.iter().map(Tab::outlined).collect(),
            shelf: self.shelf.revision(),
        };

        if self.reached_when.as_ref() != Some(&when) {
            self.reached = Arc::new(
                self.front()
                    .map(|front| Reached::from(front, &self.tabs, &self.shelf))
                    .unwrap_or_default(),
            );
            self.reached_when = Some(when);
        }

        let named = self.reached.named.iter().cloned().map(Sought::Named);
        let open = self.tabs.iter().map(|tab| Sought::At(tab.path.clone()));

        self.shelf
            .wants(roots, named.chain(open).collect::<BTreeSet<_>>());
    }

    pub fn hears_the_game(&mut self, world: Option<&World>, roots: Option<&Roots>) {
        let begins = world.is_some() && !self.is_heard;

        self.is_heard = world.is_some();

        if begins {
            self.hearing.heard.clear();
        }

        if self.hearing.listens(world, roots) || begins {
            for tab in &mut self.tabs {
                tab.hears_the_game(&self.hearing.heard);
            }
        }
    }

    pub fn closes(&mut self, path: &Path) {
        let path = whole(path);

        if let Some(at) = self.tabs.iter().position(|tab| tab.path == path) {
            self.tabs.remove(at);

            if self.front > at || self.front >= self.tabs.len() {
                self.front = self.front.saturating_sub(1);
            }

            self.is_open &= !self.tabs.is_empty();
        }
    }

    pub fn closes_all(&mut self) {
        self.tabs.clear();
        self.front = 0;
        self.is_open = false;
    }

    pub fn checks(&mut self, now: f64) {
        for checked in self.checking.answers() {
            if let Some(tab) = self
                .tabs
                .iter_mut()
                .find(|tab| tab.serial == checked.serial)
            {
                tab.takes(checked);
            }
        }

        for at in 0..self.tabs.len() {
            let Some(asked) = self.tabs[at].wants_a_check(now) else {
                continue;
            };

            let answered = if asked.text.len() < LARGE {
                Some(checking::Checked {
                    serial: asked.serial,
                    revision: asked.revision,
                    faults: laurus_script::faults_of(&asked.text),
                })
            } else {
                self.checking.asks(asked)
            };

            if let Some(answered) = answered {
                self.tabs[at].takes(answered);
            }
        }
    }

    #[cfg(test)]
    pub fn waits_for_its_checks(&mut self) {
        while self
            .tabs
            .iter()
            .any(|tab| !tab.is_checked() && tab.text.len() >= LARGE)
        {
            self.checks(f64::INFINITY);
            std::thread::yield_now();
        }
    }
}
