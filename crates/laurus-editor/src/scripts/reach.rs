use std::{
    collections::{BTreeSet, VecDeque},
    fmt,
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_runtime::{Roots, brought_in_by};
use laurus_script::{
    Hook, MOST_TAKEN,
    outline::{Outline, taken_by},
    reading::Shared,
};

use crate::scripts::{
    shelf::{Held, Shelf},
    slang::{names::Imported, outline::Surface},
    tab::Tab,
};

const MOST_IMPORTED: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lacks {
    NotThere { file: String },
    UsesWhatIsNotThere { file: String, used: String },
    TooMany,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lacking {
    pub span: Range<usize>,
    pub lacks: Lacks,
}

#[derive(Debug, Default)]
pub struct Reached {
    pub functions: Vec<Shared>,
    pub lacking: Vec<Lacking>,
    pub named: BTreeSet<String>,
    pub imported: Vec<Imported>,
}

struct Wanted<'a> {
    file: &'a str,
    by: Option<&'a str>,
    through: &'a Range<usize>,
}

impl fmt::Display for Lacks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotThere { file } => write!(formatter, "there is no script {file} to use"),

            Self::UsesWhatIsNotThere { file, used } => {
                write!(formatter, "{file} uses {used}, which is not there")
            }

            Self::TooMany => write!(
                formatter,
                "more than {MOST_TAKEN} files are used, one through another"
            ),
        }
    }
}

impl Reached {
    fn takes_in(&mut self, file: &str, path: &Path, outline: &Outline) {
        for function in outline.functions() {
            let takes = taken_by(&outline.defined, function);
            let is_had = self
                .functions
                .iter()
                .any(|had| had.name == function.name && had.takes.len() == takes.len());

            if !is_had && Hook::named(&function.name).is_none() {
                self.functions.push(Shared {
                    file: file.to_owned(),
                    path: path.to_owned(),
                    name: function.name.clone(),
                    takes,
                    is_of_what_it_is_called_on: outline.is_of_what_it_is_called_on(function),
                });
            }
        }
    }

    fn lacks(&mut self, through: &Range<usize>, lacks: Lacks) {
        if !self.lacking.iter().any(|had| had.span == *through) {
            self.lacking.push(Lacking {
                span: through.clone(),
                lacks,
            });
        }
    }

    fn takes_in_surfaces(
        &mut self,
        front: &Tab,
        surface: Arc<Surface>,
        tabs: &[Tab],
        shelf: &Shelf,
        roots: &Roots,
    ) {
        let Some(name) = roots.names_of(&front.path).into_iter().next() else {
            return;
        };

        let mut taken = BTreeSet::from([front.path.clone()]);
        let mut wanted = VecDeque::from([(name, surface)]);

        while let Some((name, surface)) = wanted.pop_front() {
            let Ok(brought) = brought_in_by(Path::new(&name), &surface.text) else {
                continue;
            };

            for brought_in in brought {
                if self.imported.len() == MOST_IMPORTED {
                    return;
                }

                let Some((file, held)) = self.found_among(&brought_in.may_be, shelf) else {
                    continue;
                };

                if !taken.insert(held.path.clone()) {
                    continue;
                }

                let read = read_of(held, tabs);

                self.imported.push(Imported {
                    path: held.path.clone(),
                    file: file.clone(),
                    surface: Arc::clone(&read),
                });
                wanted.push_back((file, read));
            }
        }
    }

    fn found_among<'s>(
        &mut self,
        may_be: &[PathBuf],
        shelf: &'s Shelf,
    ) -> Option<(String, &'s Held)> {
        for file in may_be.iter().filter_map(|path| path.to_str()) {
            self.named.insert(file.to_owned());

            match shelf.named(file) {
                Some(None) => {}
                Some(Some(held)) => return Some((file.to_owned(), held)),
                None => return None,
            }
        }

        None
    }

    pub fn from(front: &Tab, tabs: &[Tab], shelf: &Shelf, roots: Option<&Roots>) -> Self {
        let mut reached = Self::default();

        if let (Some(surface), Some(roots)) = (front.surface(), roots) {
            reached.takes_in_surfaces(front, Arc::clone(surface), tabs, shelf, roots);
        }

        let mut taken = BTreeSet::from([&front.path]);

        let mut wanted: VecDeque<Wanted<'_>> = front
            .outline()
            .uses
            .iter()
            .map(|used| Wanted {
                file: &used.file,
                by: None,
                through: &used.span,
            })
            .collect();

        while let Some(Wanted { file, by, through }) = wanted.pop_front() {
            reached.named.insert(file.to_owned());

            let held = match shelf.named(file) {
                None => continue,

                Some(None) => {
                    let lacks = match by {
                        None => Lacks::NotThere {
                            file: file.to_owned(),
                        },
                        Some(by) => Lacks::UsesWhatIsNotThere {
                            file: by.to_owned(),
                            used: file.to_owned(),
                        },
                    };

                    reached.lacks(through, lacks);

                    continue;
                }

                Some(Some(held)) => held,
            };

            if taken.contains(&held.path) {
                continue;
            }

            if taken.len() > MOST_TAKEN {
                reached.lacks(through, Lacks::TooMany);

                break;
            }

            let outline = tabs
                .iter()
                .find(|tab| tab.path == held.path)
                .map_or(&*held.outline, Tab::outline);

            taken.insert(&held.path);
            reached.takes_in(file, &held.path, outline);
            wanted.extend(outline.uses.iter().map(|used| Wanted {
                file: &used.file,
                by: Some(file),
                through,
            }));
        }

        reached
    }
}

fn read_of(held: &Held, tabs: &[Tab]) -> Arc<Surface> {
    let open = tabs.iter().find(|tab| tab.path == held.path);

    match open {
        Some(tab) => tab
            .surface()
            .map_or_else(|| Surface::of(&tab.text), Arc::clone),

        None => held
            .surface
            .as_ref()
            .map_or_else(|| Surface::of(&held.text), Arc::clone),
    }
}
