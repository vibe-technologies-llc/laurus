use std::{
    collections::{BTreeSet, VecDeque},
    fmt,
    ops::Range,
    path::{Path, PathBuf},
};

use laurus_script::{Hook, MOST_TAKEN};

use crate::scripts::{
    outline::{Outline, taken_by},
    shelf::Shelf,
    tab::Tab,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shared {
    pub file: String,
    pub path: PathBuf,
    pub name: String,
    pub takes: Vec<String>,
    pub is_of_what_it_is_called_on: bool,
}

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

    pub fn from(front: &Tab, tabs: &[Tab], shelf: &Shelf) -> Self {
        let mut reached = Self::default();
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
