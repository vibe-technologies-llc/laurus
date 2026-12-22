use std::{cmp::Ordering, collections::BTreeSet};

use egui::{Rect, Response, Role, ScrollArea, Sense, Ui, WidgetInfo, pos2, vec2};

use crate::{
    files::Found,
    glyph::Icon,
    look::{self, INDENT, Marked, ROW},
};

pub const THE_FOLDERS: &str = "Folders";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Folder {
    whole: String,
    depth: usize,
    has_folders: bool,
}

#[derive(Default)]
pub struct Folders {
    all: Vec<Folder>,
    of_revision: Option<u64>,
    open: BTreeSet<String>,
}

pub enum Did {
    Nothing,
    Opened(Option<String>),
}

pub struct Row<'a> {
    pub folder: Option<&'a str>,
    pub rect: Rect,
}

fn in_order(one: &str, other: &str) -> Ordering {
    let words =
        |folder: &str| -> Vec<String> { folder.split('/').map(str::to_lowercase).collect() };

    words(one).cmp(&words(other)).then_with(|| one.cmp(other))
}

fn folders_of<'a>(found: impl Iterator<Item = &'a Found>) -> Vec<Folder> {
    let mut named = BTreeSet::new();

    for found in found {
        let mut rest = found.file.as_str();

        while let Some((folder, _)) = rest.rsplit_once('/') {
            if !named.insert(folder.to_owned()) {
                break;
            }

            rest = folder;
        }
    }

    let mut named: Vec<String> = named.into_iter().collect();

    named.sort_by(|one, other| in_order(one, other));

    let folders = named.iter().enumerate().map(|(at, whole)| Folder {
        whole: whole.clone(),
        depth: whole.matches('/').count() + 1,
        has_folders: named
            .get(at + 1)
            .and_then(|next| next.strip_prefix(whole.as_str()))
            .is_some_and(|rest| rest.starts_with('/')),
    });

    folders.collect()
}

fn holds(folder: &str, inner: &str) -> bool {
    inner
        .strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

impl Folders {
    pub fn are_of<'a>(&mut self, revision: u64, found: impl Iterator<Item = &'a Found>) {
        if self.of_revision != Some(revision) {
            self.all = folders_of(found);
            self.of_revision = Some(revision);
        }
    }

    pub fn opens_down_to(&mut self, folder: &str) {
        let mut rest = folder;

        while let Some((above, _)) = rest.rsplit_once('/') {
            self.open.insert(above.to_owned());
            rest = above;
        }
    }

    pub fn named(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|folder| folder.whole.as_str())
    }

    fn seen(&self) -> Vec<&Folder> {
        let mut seen: Vec<&Folder> = Vec::new();
        let mut shut: Option<&str> = None;

        for folder in &self.all {
            if shut.is_some_and(|shut| holds(shut, &folder.whole)) {
                continue;
            }

            shut = (!self.open.contains(&folder.whole)).then_some(folder.whole.as_str());
            seen.push(folder);
        }

        seen
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        top: &str,
        within: Option<&str>,
        mut over: impl FnMut(&Ui, Row<'_>),
    ) -> Did {
        let mut did = Did::Nothing;
        let mut turned = None;
        let seen = self.seen();

        ScrollArea::vertical()
            .id_salt(THE_FOLDERS)
            .auto_shrink(false)
            .show_rows(ui, ROW, seen.len() + 1, |ui, rows| {
                for at in rows {
                    let folder = at.checked_sub(1).map(|at| seen[at]);
                    let whole = folder.map(|folder| folder.whole.as_str());
                    let turn = folder
                        .filter(|folder| folder.has_folders)
                        .map(|folder| self.open.contains(&folder.whole));

                    let branch = Branch {
                        depth: folder.map_or(0, |folder| folder.depth),
                        turn,
                        name: whole.map_or(top, |whole| whole.rsplit('/').next().unwrap_or(whole)),
                        is_here: whole == within,
                    };
                    let (row, turn) = branch.show(ui);

                    if turn.is_some_and(|turn| turn.clicked()) {
                        turned = whole.map(str::to_owned);
                    } else if row.clicked() {
                        did = Did::Opened(whole.map(str::to_owned));
                    }

                    over(
                        ui,
                        Row {
                            folder: whole,
                            rect: row.rect,
                        },
                    );
                }
            });

        if let Some(turned) = turned
            && !self.open.remove(&turned)
        {
            self.open.insert(turned);
        }

        did
    }
}

struct Branch<'a> {
    depth: usize,
    turn: Option<bool>,
    name: &'a str,
    is_here: bool,
}

impl Branch<'_> {
    fn show(&self, ui: &mut Ui) -> (Response, Option<Response>) {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        let depth = self.depth.saturating_sub(1) as f32;

        let turn_at = pos2(
            rect.left() + look::SMALL + INDENT * (depth + 0.5),
            rect.center().y,
        );
        let icon_at = pos2(
            if self.depth == 0 {
                rect.left() + look::PAD + look::ICON * 0.5
            } else {
                turn_at.x + INDENT
            },
            rect.center().y,
        );
        let marked = if self.is_here {
            Marked::Foremost
        } else {
            Marked::Not
        };
        let words = if self.is_here {
            look::BRIGHT
        } else {
            look::TEXT
        };

        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), self.is_here, self.name)
        });
        look::band(ui, &response, marked);
        Icon::Folder.paint(ui.painter(), icon_at, look::QUIET);

        let is_cut_short = look::name(
            ui,
            rect.with_min_x(icon_at.x + look::ICON * 0.5 + look::GAP)
                .with_max_x(rect.right() - look::PAD),
            self.name,
            words,
        );
        let turn = self.turn.map(|is_open| {
            let turn = ui.interact(
                Rect::from_center_size(turn_at, vec2(INDENT, ROW)),
                response.id.with("turn"),
                Sense::click(),
            );
            let icon = if is_open { Icon::Open } else { Icon::Closed };
            let colour = if turn.hovered() {
                look::TEXT
            } else {
                look::DIM
            };

            icon.paint(ui.painter(), turn_at, colour);
            look::named(ui, &turn, if is_open { "Fold" } else { "Unfold" });

            turn
        });

        let response = if is_cut_short {
            response.on_hover_text(self.name)
        } else {
            response
        };

        (response, turn)
    }
}

#[cfg(test)]
mod tests {
    use super::Folders;
    use crate::files::{Found, Kind};

    #[test]
    fn folders_stand_under_the_one_that_holds_them_and_are_seen_once_it_is_open() {
        let found = [
            "a b/x.glb",
            "a/deep/er/y.glb",
            "Z/q.glb",
            "a/w.glb",
            "top.glb",
        ]
        .map(|file| Found {
            kind: Kind::Model,
            file: file.to_owned(),
        });
        let mut folders = Folders::default();
        let seen = |folders: &Folders| -> Vec<(String, usize, bool)> {
            folders
                .seen()
                .into_iter()
                .map(|folder| (folder.whole.clone(), folder.depth, folder.has_folders))
                .collect()
        };

        folders.are_of(1, found.iter());

        assert_eq!(
            seen(&folders),
            [
                ("a".to_owned(), 1, true),
                ("a b".to_owned(), 1, false),
                ("Z".to_owned(), 1, false),
            ]
        );

        folders.opens_down_to("a/deep/er");

        assert_eq!(
            seen(&folders)
                .into_iter()
                .map(|(whole, ..)| whole)
                .collect::<Vec<_>>(),
            ["a", "a/deep", "a/deep/er", "a b", "Z"]
        );
    }
}
