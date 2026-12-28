pub mod across;
pub mod brackets;
pub mod checking;
pub mod elsewhere;
pub mod every_mark;
pub mod finding;
pub mod heard;
pub mod lines;
pub mod marks;
pub mod reach;
pub mod shelf;
pub mod slang;
pub mod stood;
pub mod tab;
pub mod told;
pub mod tongue;

#[cfg(test)]
mod fuzzed;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::{self, Path, PathBuf},
    sync::Arc,
};

use laurus_runtime::{Roots, SharedValues, Stage};
use laurus_scene::ecs::world::World;
use laurus_script::{Halt, Scripting, Standstill, outline::function_of};

use crate::{
    error::Result,
    scripts::{
        checking::{As, AtADesk, Checking, Desk},
        elsewhere::Elsewhere,
        every_mark::Listing,
        heard::Hearing,
        marks::{Mark, Marks},
        reach::Reached,
        shelf::{Shelf, Sought},
        stood::Stood,
        tab::Tab,
        told::Entry,
        tongue::Tongue,
    },
};

pub const LARGE: usize = 16 * 1024;

#[derive(PartialEq, Eq)]
struct ReachedWhen {
    front: Option<(u64, u64)>,
    tabs: Vec<(u64, u64)>,
    shelf: u64,
}

struct NamedAs {
    roots: Roots,
    is_played: bool,
    each: BTreeMap<PathBuf, BTreeSet<String>>,
}

#[derive(Default)]
pub struct Scripts {
    pub tabs: Vec<Tab>,
    pub front: usize,
    serials: u64,
    checking: Checking,
    compiling: Checking,
    desk: Option<Desk>,
    surfaces_checked_when: (Vec<(u64, u64)>, SharedValues),
    shelf: Shelf,
    hearing: Hearing,
    is_heard: bool,
    pub reached: Arc<Reached>,
    reached_when: Option<ReachedWhen>,
    pub scripting: Option<Arc<Scripting>>,
    of_folders: Vec<(PathBuf, Arc<Scripting>)>,
    pub is_open: bool,
    pub is_typed_in: bool,
    pub shows_the_reference: bool,
    pub shows: Option<Entry>,
    marks_of_those_closed: BTreeMap<PathBuf, Vec<Mark>>,
    named_as: Option<NamedAs>,
    pub marks_here: Option<Marks>,
    pub is_to_search_all: bool,
    pub times_rewritten: u64,
    pub is_asked_what_first: bool,
    pub is_typed_anew: bool,
    pub marks_are_worked_in: bool,
    pub stood: Option<Stood>,
    pub listing: Listing,
    pub elsewhere: Elsewhere,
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

        if let Some(marks) = self.marks_of_those_closed.remove(&path) {
            tab.is_marked_with(marks);
        }

        self.tabs.push(tab);
        self.front = self.tabs.len() - 1;

        Ok(())
    }

    pub fn has_tests_and_tools_in(&mut self, folders: Option<[PathBuf; 2]>, scripting: &Scripting) {
        let more = [&scripting.of_tests, &scripting.of_tools];

        self.of_folders = folders
            .into_iter()
            .flatten()
            .zip(more)
            .map(|(folder, more)| {
                let mut there = scripting.clone();

                for verb in more {
                    if there.verbs.iter().all(|known| known.name != verb.name) {
                        there.verbs.push(*verb);
                    }
                }

                (whole(&folder), Arc::new(there))
            })
            .collect();
    }

    pub fn scripting_for(&self, path: Option<&Path>) -> Option<Arc<Scripting>> {
        self.of_folders
            .iter()
            .find(|(folder, _)| path.is_some_and(|path| path.starts_with(folder)))
            .map(|(_, there)| Arc::clone(there))
            .or_else(|| self.scripting.clone())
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

    pub fn goes_to(&mut self, path: &Path, span: Range<usize>) -> Result<()> {
        self.opens(path)?;

        if let Some(tab) = self.front_mut() {
            let is_there = tab.text.get(span.clone()).is_some();

            tab.selects = Some(if is_there { span } else { 0..0 });
        }

        Ok(())
    }

    pub fn gathers(&mut self, roots: Option<Roots>, now: f64) {
        for found in self.shelf.answers() {
            let Sought::At(path) = &found.sought else {
                continue;
            };
            let text = found.held.as_ref().map(|held| held.text.as_str());

            self.listing.hears_of(path, found.held.clone());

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
                    .map(|front| Reached::from(front, &self.tabs, &self.shelf, roots.as_ref()))
                    .unwrap_or_default(),
            );
            self.reached_when = Some(when);
        }

        let named = self.reached.named.iter().cloned().map(Sought::Named);
        let marked = self.marked_and_closed();

        self.listing.texts.retain(|path, _| {
            marked.contains(path) || self.tabs.iter().any(|tab| tab.path == *path)
        });

        let open = self
            .tabs
            .iter()
            .map(|tab| Sought::At(tab.path.clone()))
            .chain(marked.into_iter().map(Sought::At));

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

    pub fn holds(&self, path: &Path) -> bool {
        let path = whole(path);

        self.tabs.iter().any(|tab| tab.path == path)
    }

    pub fn closes(&mut self, path: &Path) {
        let path = whole(path);

        if let Some(at) = self.tabs.iter().position(|tab| tab.path == path) {
            let tab = self.tabs.remove(at);

            self.keeps_the_marks_of(tab);

            if self.front > at || self.front >= self.tabs.len() {
                self.front = self.front.saturating_sub(1);
            }

            self.is_open &= !self.tabs.is_empty();
        }
    }

    pub fn closes_all(&mut self) {
        for tab in std::mem::take(&mut self.tabs) {
            self.keeps_the_marks_of(tab);
        }

        self.front = 0;
        self.is_open = false;
    }

    fn keeps_the_marks_of(&mut self, mut tab: Tab) {
        let marks = tab.marks_as_saved();

        if !marks.is_empty() {
            self.marks_of_those_closed.insert(tab.path, marks);
        }
    }

    pub fn is_marked_with(&mut self, marks: impl IntoIterator<Item = (PathBuf, Mark)>) {
        for (path, mark) in marks {
            self.marks_of_those_closed
                .entry(path)
                .or_default()
                .push(mark);
        }
    }

    pub fn marks_as_saved(&mut self) -> Vec<(PathBuf, Mark)> {
        let open = self
            .tabs
            .iter_mut()
            .map(|tab| (tab.path.clone(), tab.marks_as_saved()));
        let closed = self
            .marks_of_those_closed
            .iter()
            .map(|(path, marks)| (path.clone(), marks.clone()));

        open.chain(closed)
            .flat_map(|(path, marks)| marks.into_iter().map(move |mark| (path.clone(), mark)))
            .collect()
    }

    fn marked(&self) -> BTreeSet<&PathBuf> {
        self.tabs
            .iter()
            .filter(|tab| !tab.marked().is_empty())
            .map(|tab| &tab.path)
            .chain(self.marks_of_those_closed.keys())
            .collect()
    }

    fn finds_how_scripts_name(&mut self, roots: &Roots, is_played: bool) {
        let marked = self.marked();
        let is_known = self.named_as.as_ref().is_some_and(|named| {
            named.roots == *roots
                && named.is_played == is_played
                && marked.iter().copied().eq(named.each.keys())
        });

        if !is_known {
            let each = marked
                .into_iter()
                .map(|path| (path.clone(), roots.names_of(path)))
                .collect();

            self.named_as = Some(NamedAs {
                roots: roots.clone(),
                is_played,
                each,
            });
        }
    }

    pub fn stops_the_game_where_marked(
        &mut self,
        (stage, in_vain_elsewhere): (&mut Stage, Vec<(Halt, String)>),
        roots: Option<&Roots>,
        is_played: bool,
    ) {
        let Some(roots) = roots.filter(|_| !self.marked().is_empty()) else {
            stage.halts_at(Vec::new());

            return;
        };

        self.finds_how_scripts_name(roots, is_played);

        let Some(NamedAs { each, .. }) = &self.named_as else {
            return;
        };
        let halts_of = |path: &PathBuf, mark: &Mark, line: usize| {
            let only_if = mark.only_if().map(str::to_owned);

            each.get(path)
                .into_iter()
                .flatten()
                .map(move |file| Halt {
                    file: file.clone(),
                    line,
                    only_if: only_if.clone(),
                })
                .collect::<Vec<_>>()
        };

        let mut halts: Vec<Halt> = self
            .marks_of_those_closed
            .iter()
            .flat_map(|(path, marks)| marks.iter().map(move |mark| (path, mark)))
            .flat_map(|(path, mark)| halts_of(path, mark, mark.line))
            .collect();
        let mut in_vain = stage.halts_in_vain();

        in_vain.extend(in_vain_elsewhere);

        for tab in &mut self.tabs {
            tab.is_played_as(
                each.get(&tab.path)
                    .into_iter()
                    .flatten()
                    .find_map(|file| stage.text_played_of(file)),
            );

            for (mark, line) in tab.marks_in_the_game() {
                let asked = line.map_or_else(Vec::new, |line| halts_of(&tab.path, &mark, line));
                let why = in_vain
                    .iter()
                    .find(|(halt, _)| asked.contains(halt))
                    .map(|(_, why)| why.clone());

                if is_played && let Some(mark) = tab.mark_at_mut(mark.line) {
                    mark.is_heard_in_vain(why);
                }

                halts.extend(asked);
            }
        }

        stage.halts_at(halts);
    }

    pub fn stands_where(
        &mut self,
        still: Option<&Standstill>,
        of_whom: Option<String>,
        roots: Option<&Roots>,
    ) -> Result<bool> {
        let Some(still) = still else {
            self.stood = None;

            return Ok(false);
        };

        if let Some(stood) = self
            .stood
            .as_mut()
            .filter(|stood| stood.is_where(still) && stood.in_the_game_of == of_whom)
        {
            stood.still.clone_from(still);

            return Ok(false);
        }

        let mut stood = Stood::of(still.clone(), roots);

        stood.in_the_game_of = of_whom;
        self.stood = Some(stood);
        self.goes_to_the_call(0)?;

        Ok(true)
    }

    pub fn goes_to_the_call(&mut self, level: usize) -> Result<()> {
        let Some(stood) = &mut self.stood else {
            return Ok(());
        };

        stood.level = level;

        let Some((path, line)) = stood
            .place()
            .map(Path::to_owned)
            .zip(stood.looked_at().map(|level| level.line))
        else {
            return Ok(());
        };

        self.opens(&path)?;

        if let Some(tab) = self.front_mut()
            && let Some(line) = tab.line_out_of_the_game(line)
        {
            tab.shows = Some(tab.begins_at(line));
        }

        Ok(())
    }

    pub fn surfaces_are_worked_out_at(&mut self, desk: Option<Desk>) {
        self.desk = desk;
    }

    pub fn shared(&self) -> SharedValues {
        self.desk
            .as_ref()
            .map(|desk| desk.shared.clone())
            .unwrap_or_default()
    }

    fn surfaces(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.iter().filter(|tab| tab.tongue == Tongue::Slang)
    }

    fn checks_surfaces_again_as_one_of_them_changes(&mut self, now: f64) {
        let when = (self.surfaces().map(Tab::revised).collect(), self.shared());

        if when == self.surfaces_checked_when || !self.surfaces().all(|tab| tab.is_quiet(now)) {
            return;
        }

        self.surfaces_checked_when = when;

        for tab in &mut self.tabs {
            if tab.tongue == Tongue::Slang {
                tab.is_to_be_checked_again();
            }
        }
    }

    fn at_a_desk(&self, path: &Path) -> Option<AtADesk> {
        let desk = self.desk.clone()?;
        let named = |path: &Path| desk.roots.names_of(path).into_iter().next();

        let drafts = self
            .surfaces()
            .filter(|tab| tab.is_unsaved())
            .filter_map(|tab| Some((named(&tab.path)?, tab.text.clone())))
            .collect();

        Some(AtADesk {
            file: named(path)?,
            drafts,
            desk,
        })
    }

    pub fn checks(&mut self, now: f64) {
        self.checks_surfaces_again_as_one_of_them_changes(now);

        for checked in self
            .checking
            .answers()
            .into_iter()
            .chain(self.compiling.answers())
        {
            if let Some(tab) = self
                .tabs
                .iter_mut()
                .find(|tab| tab.serial == checked.serial)
            {
                tab.takes(checked);
            }
        }

        for at in 0..self.tabs.len() {
            let Some(mut asked) = self.tabs[at].wants_a_check(now) else {
                continue;
            };

            let answered = match self.tabs[at].tongue {
                Tongue::Rhai if asked.text.len() < LARGE => Some(asked.answered()),
                Tongue::Rhai => self.checking.asks(asked),

                Tongue::Slang => match self.at_a_desk(&self.tabs[at].path) {
                    Some(desk) => {
                        asked.read_as = As::ASurface(Box::new(desk));

                        self.compiling.asks(asked)
                    }

                    None => Some(asked.is_vouched_for_by_nothing()),
                },
            };

            if let Some(answered) = answered {
                self.tabs[at].takes(answered);
            }
        }
    }

    #[cfg(test)]
    pub fn hears_no_faults(&self) -> bool {
        self.hearing.heard.is_empty()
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
