pub mod checking;
pub mod offered;
pub mod reading;
pub mod tab;
pub mod told;

#[cfg(test)]
mod fuzzed;
#[cfg(test)]
mod tests;

use std::{
    path::{self, Path, PathBuf},
    sync::Arc,
};

use laurus_script::Scripting;

use crate::{
    error::Result,
    scripts::{checking::Checking, tab::Tab, told::Entry},
};

pub const LARGE: usize = 16 * 1024;

#[derive(Default)]
pub struct Scripts {
    pub tabs: Vec<Tab>,
    pub front: usize,
    serials: u64,
    checking: Checking,
    pub scripting: Option<Arc<Scripting>>,
    pub is_open: bool,
    pub is_typed_in: bool,
    pub shows_the_reference: bool,
    pub shows: Option<Entry>,
}

fn whole(path: &Path) -> PathBuf {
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
        self.tabs.push(Tab::read(&path, self.serials)?);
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
            Some(tab) => tab.writes(),
            None => Ok(()),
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
