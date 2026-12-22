use std::{fs, io::ErrorKind, path::Path};

use gix::{
    ObjectId,
    bstr::ByteSlice,
    diff::blob::{self as imara, Algorithm, InternedInput, diff_with_slider_heuristics},
};

use crate::{
    Id, Repository,
    error::{Doing, Done, Error, Result},
};

const AROUND: u32 = 3;
const MOST_BYTES_READ_AS_TEXT: usize = 8 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Kept(String),
    TakenOut(String),
    PutIn(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub before: u32,
    pub after: u32,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Diff {
    Text(Vec<Hunk>),
    Binary {
        before: usize,
        after: usize,
    },
    Large {
        before: Option<u64>,
        after: Option<u64>,
        is_here: bool,
    },
}

fn is_text(bytes: &[u8]) -> bool {
    bytes.len() <= MOST_BYTES_READ_AS_TEXT && !bytes.contains(&0) && bytes.to_str().is_ok()
}

fn lines_of(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

fn said(line: &str) -> String {
    line.trim_end_matches(['\n', '\r']).to_owned()
}

impl Diff {
    pub fn between(before: &[u8], after: &[u8]) -> Self {
        let (Ok(old), Ok(new)) = (before.to_str(), after.to_str()) else {
            return Self::Binary {
                before: before.len(),
                after: after.len(),
            };
        };

        if !is_text(before) || !is_text(after) {
            return Self::Binary {
                before: before.len(),
                after: after.len(),
            };
        }

        let input = InternedInput::new(old, new);
        let diff = diff_with_slider_heuristics(Algorithm::Histogram, &input);
        let (old, new) = (lines_of(old), lines_of(new));
        let changes: Vec<_> = diff.hunks().collect();

        let mut groups: Vec<&[imara::Hunk]> = Vec::new();
        let mut rest = changes.as_slice();

        while !rest.is_empty() {
            let together = rest
                .windows(2)
                .take_while(|pair| pair[1].before.start - pair[0].before.end <= 2 * AROUND)
                .count()
                + 1;
            let (group, after) = rest.split_at(together);

            groups.push(group);
            rest = after;
        }

        let kept = |from: u32, to: u32| {
            old[from as usize..to as usize]
                .iter()
                .map(|line| Line::Kept(said(line)))
        };

        let hunks = groups
            .into_iter()
            .map(|group| {
                let first = &group[0];
                let lead = first.before.start.saturating_sub(AROUND);

                let mut lines: Vec<Line> = kept(lead, first.before.start).collect();

                for (at, change) in group.iter().enumerate() {
                    lines.extend(
                        old[change.before.start as usize..change.before.end as usize]
                            .iter()
                            .map(|line| Line::TakenOut(said(line))),
                    );
                    lines.extend(
                        new[change.after.start as usize..change.after.end as usize]
                            .iter()
                            .map(|line| Line::PutIn(said(line))),
                    );

                    let up_to = group.get(at + 1).map_or_else(
                        || (change.before.end + AROUND).min(old.len() as u32),
                        |next| next.before.start,
                    );

                    lines.extend(kept(change.before.end, up_to));
                }

                Hunk {
                    before: lead + 1,
                    after: first.after.start - (first.before.start - lead) + 1,
                    lines,
                }
            })
            .collect();

        Self::Text(hunks)
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Text(hunks) => hunks.is_empty(),
            Self::Binary { .. } | Self::Large { .. } => false,
        }
    }
}

impl Repository {
    pub fn diff(&self, file: &str) -> Result<Diff> {
        let before = match self.head_commit()? {
            Some(_) => self.blob_in(self.head_tree()?, file)?,
            None => Vec::new(),
        };

        if let Some(diff) = self.compared_on_disk(file, &before)? {
            return Ok(diff);
        }

        let path = self.path_of(file);
        let after = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(source) => return Err(Error::Read { path, source }),
        };

        Ok(Diff::between(&before, &after))
    }

    pub fn diff_in(&self, commit: Id, file: &str) -> Result<Diff> {
        let (tree, parent) = self.trees_of(commit)?;

        let before = match parent {
            Some(parent) => self.blob_in(parent, file)?,
            None => Vec::new(),
        };
        let after = self.blob_in(tree, file)?;

        Ok(self.compared(&before, &after))
    }

    pub(crate) fn blob_in(&self, tree: ObjectId, file: &str) -> Result<Vec<u8>> {
        let tree = self.git.find_tree(tree).doing(Doing::ReadingATree)?;

        let Some(entry) = tree
            .lookup_entry_by_path(Path::new(file))
            .doing(Doing::ReadingATree)?
        else {
            return Ok(Vec::new());
        };

        if !entry.mode().is_blob_or_symlink() {
            return Ok(Vec::new());
        }

        let blob = self
            .git
            .find_blob(entry.object_id())
            .doing(Doing::ReadingABlob)?;

        Ok(blob.detach().data)
    }
}
