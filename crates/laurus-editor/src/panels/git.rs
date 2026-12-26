use std::{
    borrow::Cow,
    collections::BTreeSet,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use egui::{
    Align, Button, Color32, ComboBox, Label, Layout, RichText, ScrollArea, Sense, TextEdit, Ui,
    UiBuilder, vec2,
};
use laurus_git::{
    Aside, Change, Commit, Diff, Head, Heavy, Id, Kind, Large, Line, Lock, Look, Merging, Side,
    Sort, Tracks,
};
use laurus_scene::{Merge, Registry, Whose};

use crate::{
    bench::{Ask, Bench},
    dialog::ago,
    document::Document,
    glyph::Icon,
    look::{self, Blank, Marked, ROW},
    panels::{
        conflicts::{self, Conflicts, Showing as Seen},
        difference::{Around, Differences},
        free::sized,
        locks,
    },
    versions::{Deed, Locks, Of, Reconciled, Versions, may_be_a_scene, pattern_said, side_named},
};

const LETTER: f32 = 14.0;
const SHARE_OF_THE_LIST: f32 = 0.42;
const NARROWEST_LIST: f32 = 200.0;
const WIDEST_LIST: f32 = 420.0;
const ROWS_OF_A_MESSAGE: usize = 2;
const MESSAGE: f32 = 96.0;
const COMMIT: f32 = 40.0;
const ASIDES: f32 = 230.0;
const CHANGED: f32 = 0.1;
const SECONDS_A_DAY: i64 = 86_400;
const SIDES: f32 = 190.0;
const IN_CONFLICT: (&str, Color32) = ("C", look::WRONG);
pub const MAKES_A_REPOSITORY: &str = "Make a repository";
pub const COMMITS: &str = "Commit";
pub const MERGES: &str = "Merge";
pub const FINISHES: &str = "Finish the merge";
pub const ABORTS: &str = "Abort the merge";
pub const FETCHES: &str = "Fetch them";
pub const STOPS: &str = "Stop";
pub const LARGE_FILES: &str = "Large files";
pub const FREES_LARGE_FILES: &str = "Free those no longer needed…";
pub const MORE: &str = "More";
pub const ASIDE: &str = "Aside";
pub const THROWS_ITS_CHANGES: &str = "Throw away its changes…";
pub const PUTS_IT_ASIDE: &str = "Put it aside";
pub const MENDS_THE_LAST: &str = "Mend the last commit…";
pub const MENDS_IT: &str = "Mend…";
pub const TAKES_BACK: &str = "Take back";
pub const MANAGES_BRANCHES: &str = "Rename or remove…";
const BYTES_WORTH_OFFERING: u64 = 1 << 20;
const ALWAYS_OFFERED: [&str; 7] = ["glb", "fbx", "bin", "png", "jpg", "ktx2", "wav"];
const READ_AS_LINES: [&str; 6] = ["toml", "rhai", "slang", "md", "txt", "gitignore"];
const FILES_NAMED: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Showing {
    #[default]
    Changes,
    History,
    Aside,
}

#[derive(Default)]
pub struct Git {
    showing: Showing,
    left_out: BTreeSet<String>,
    pub message: String,
    chosen: Option<String>,
    commit: Option<Id>,
    in_the_commit: Option<String>,
    conflicts: Conflicts,
    differences: Differences,
    pub is_shown: bool,
}

pub const fn letter_of(kind: Kind) -> (&'static str, Color32, &'static str) {
    match kind {
        Kind::Added => ("A", look::SUCCESS, "Added since the last commit"),
        Kind::Modified => ("M", look::WARNING, "Changed since the last commit"),
        Kind::Deleted => ("D", look::WRONG, "Deleted since the last commit"),
        Kind::Untracked => ("U", look::QUIET, "Not in git yet"),
    }
}

pub fn letter(ui: &Ui, within: egui::Rect, kind: Kind) {
    let (said, colour, _) = letter_of(kind);

    ui.painter_at(within).text(
        within.center(),
        egui::Align2::CENTER_CENTER,
        said,
        egui::FontId::new(look::SMALL_TYPE, look::medium()),
        colour,
    );
}

pub fn name_of(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

pub fn track_of(files: &[Heavy]) -> Vec<Tracks> {
    let mut tracks = Vec::new();

    for Heavy { file, .. } in files {
        let of = laurus_git::extension_of(file).map_or_else(
            || Tracks::File(file.clone()),
            |extension| Tracks::Extension(extension.to_owned()),
        );

        if !tracks.contains(&of) {
            tracks.push(of);
        }
    }

    tracks
}

fn offered(large: &Large) -> Vec<Sort> {
    let mut offered: Vec<Sort> = large
        .sorts
        .iter()
        .filter(|sort| {
            sort.is_tracked
                || sort.bytes >= BYTES_WORTH_OFFERING
                    && !READ_AS_LINES.contains(&sort.extension.as_str())
                || ALWAYS_OFFERED.contains(&sort.extension.as_str())
        })
        .cloned()
        .collect();

    offered.sort_by(|one, other| {
        other
            .bytes
            .cmp(&one.bytes)
            .then_with(|| one.extension.cmp(&other.extension))
    });

    let not_there_yet = ALWAYS_OFFERED
        .iter()
        .filter(|extension| offered.iter().all(|sort| sort.extension != **extension))
        .map(|extension| Sort {
            extension: (*extension).to_owned(),
            files: 0,
            bytes: 0,
            is_tracked: false,
        })
        .collect::<Vec<_>>();

    offered.extend(not_there_yet);
    offered
}

fn left_out(large: &Large) -> String {
    let bytes = large.left_out.iter().map(|missing| missing.bytes).sum();

    match large.left_out.len() {
        1 => format!("1 is not fetched, as Git LFS is told, {}", sized(bytes)),
        count => format!(
            "{count} are not fetched, as Git LFS is told, {}",
            sized(bytes)
        ),
    }
}

fn kinds(ui: &mut Ui, large: &Large, is_free: bool, asks: &mut Vec<Ask>) {
    ui.menu_button(LARGE_FILES, |ui| {
        ui.label(
            RichText::new("Kinds kept by Git LFS, beside the history")
                .small()
                .color(look::QUIET),
        );
        look::long_menu(ui, |ui| {
            for sort in offered(large) {
                let tracks = Tracks::Extension(sort.extension.clone());
                let mut is_tracked = sort.is_tracked;
                let said = match sort.files {
                    0 => pattern_said(&tracks),
                    1 => format!("{}   1 file, {}", pattern_said(&tracks), sized(sort.bytes)),

                    files => format!(
                        "{}   {files} files, {}",
                        pattern_said(&tracks),
                        sized(sort.bytes)
                    ),
                };

                let changed = ui
                    .add_enabled_ui(is_free && !sort.is_tracked, |ui| {
                        look::checkbox(ui, &mut is_tracked, &said).changed()
                    })
                    .inner;

                if changed {
                    asks.push(Ask::Track(vec![tracks]));
                }
            }
        });

        if !large.left_out.is_empty() {
            ui.separator();
            ui.label(RichText::new(left_out(large)).small().color(look::QUIET))
                .on_hover_text(names_of(
                    large.left_out.iter().map(|missing| missing.file.as_str()),
                ));
        }

        ui.separator();

        if ui
            .add_enabled(is_free, egui::Button::new(FREES_LARGE_FILES))
            .on_hover_text(
                "Looks for old versions of large files that nothing recent needs, and asks before \
                 any of them goes",
            )
            .clicked()
        {
            asks.push(Ask::SeekSpareLargeFiles);
        }
    })
    .response
    .on_hover_text("Choose which kinds of files are kept by Git LFS");
}

struct Telling {
    said: String,
    hint: String,
    does: Option<(String, Ask)>,
}

fn told_row(ui: &mut Ui, telling: &Telling, is_free: bool, asks: &mut Vec<Ask>) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let mut words = rect.shrink2(vec2(look::PAD, 0.0));

    ui.painter().rect_filled(rect, 0.0, look::WINDOW);
    response.on_hover_text(&telling.hint);

    if let Some((does, ask)) = &telling.does {
        let button = ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(words)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| ui.add_enabled(is_free, egui::Button::new(does).small()),
            )
            .inner;

        words.max.x = button.rect.left() - look::GAP;

        if button.clicked() {
            asks.push(ask.clone());
        }
    }

    look::name(ui, words, &telling.said, look::WARNING);
}

fn names_of<'a>(files: impl ExactSizeIterator<Item = &'a str>) -> String {
    let more = files.len().saturating_sub(FILES_NAMED);
    let mut said: Vec<String> = files.take(FILES_NAMED).map(str::to_owned).collect();

    if more > 0 {
        said.push(format!("and {more} more"));
    }

    said.join("\n")
}

fn large_files_to_tell(large: &Large) -> Vec<Telling> {
    let mut tellings = Vec::new();

    if !large.missing.is_empty() {
        let bytes = large.missing.iter().map(|missing| missing.bytes).sum();

        tellings.push(Telling {
            said: match large.missing.len() {
                1 => format!("1 large file is not here, {}", sized(bytes)),
                count => format!("{count} large files are not here, {}", sized(bytes)),
            },
            hint: names_of(large.missing.iter().map(|missing| missing.file.as_str())),
            does: Some((FETCHES.to_owned(), Ask::FetchLargeFiles)),
        });
    }

    if !large.broken.is_empty() {
        tellings.push(Telling {
            said: match large.broken.as_slice() {
                [one] => format!("{} is a broken pointer to a large file", name_of(one)),
                many => format!("{} files are broken pointers to large files", many.len()),
            },
            hint: names_of(large.broken.iter().map(String::as_str)),
            does: None,
        });
    }

    tellings
}

fn locked_files_to_tell(changes: &[Change], locks: &Locks) -> Option<Telling> {
    let locked: Vec<&Lock> = changes
        .iter()
        .filter_map(|change| locks.of(&change.file))
        .filter(|lock| !lock.is_ours)
        .collect();

    let said = match locked.as_slice() {
        [] => return None,
        [one] => format!("{} is locked by {}", name_of(&one.file), one.owner),
        many => format!("{} changed files are locked by others", many.len()),
    };

    Some(Telling {
        said,
        hint: format!(
            "Pushing a change of them is refused:\n{}",
            names_of(locked.iter().map(|lock| lock.file.as_str()))
        ),
        does: None,
    })
}

fn heavy_files_to_tell(heavy: &[Heavy]) -> Option<Telling> {
    let bytes = heavy.iter().map(|heavy| heavy.bytes).sum();
    let tracks = track_of(heavy);

    Some(Telling {
        said: match heavy {
            [] => return None,

            [one] => format!(
                "{} is {} and not in Git LFS",
                name_of(&one.file),
                sized(bytes)
            ),

            many => format!("{} files, {}, are not in Git LFS", many.len(), sized(bytes)),
        },
        hint: names_of(heavy.iter().map(|heavy| heavy.file.as_str())),
        does: Some((
            match tracks.as_slice() {
                [Tracks::Extension(extension)] => format!("Track *.{extension}"),
                _ => "Track them".to_owned(),
            },
            Ask::Track(tracks),
        )),
    })
}

fn weighed(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "nothing".to_owned(), sized)
}

fn civil(seconds: i64) -> (i64, u32, u32, u32, u32) {
    let days = seconds.div_euclid(SECONDS_A_DAY);
    let of_the_day = seconds.rem_euclid(SECONDS_A_DAY);

    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_the_era = shifted.rem_euclid(146_097);
    let year_of_the_era =
        (of_the_era - of_the_era / 1460 + of_the_era / 36_524 - of_the_era / 146_096) / 365;

    let day_of_the_year =
        of_the_era - (365 * year_of_the_era + year_of_the_era / 4 - year_of_the_era / 100);
    let month_from_march = (5 * day_of_the_year + 2) / 153;

    let day = day_of_the_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_the_era + era * 400 + i64::from(month <= 2);

    (
        year,
        month as u32,
        day as u32,
        (of_the_day / 3600) as u32,
        (of_the_day % 3600 / 60) as u32,
    )
}

pub fn when(commit: &Commit) -> String {
    let (year, month, day, hour, minute) = civil(commit.seconds + i64::from(commit.offset));
    let (sign, offset) = if commit.offset < 0 {
        ('-', -commit.offset)
    } else {
        ('+', commit.offset)
    };

    format!(
        "{year}-{month:02}-{day:02} {hour:02}:{minute:02} {sign}{:02}{:02}",
        offset / 3600,
        offset % 3600 / 60
    )
}

pub fn how_long_ago(commit: &Commit) -> String {
    how_long_since(commit.seconds)
}

fn how_long_since(seconds: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |now| now.as_secs());
    let then = u64::try_from(seconds).unwrap_or(0);

    format!("{} ago", ago(Duration::from_secs(now.saturating_sub(then))))
}

fn diff_lines(diff: &Diff) -> Vec<(String, Color32)> {
    match diff {
        Diff::Binary { before, after } => vec![(
            format!("Not text: {before} bytes before, {after} after"),
            look::DIM,
        )],

        Diff::Large {
            before,
            after,
            is_here,
        } => {
            let sizes = format!(
                "Kept by Git LFS: {} before, {} after",
                weighed(*before),
                weighed(*after)
            );
            let missing = (!is_here).then(|| ("Not fetched yet".to_owned(), look::WARNING));

            std::iter::once((sizes, look::DIM)).chain(missing).collect()
        }

        Diff::Text(hunks) if hunks.is_empty() => vec![("No change".to_owned(), look::DIM)],

        Diff::Text(hunks) => hunks
            .iter()
            .flat_map(|hunk| {
                let head = (
                    format!("@@ line {} before, {} after @@", hunk.before, hunk.after),
                    look::DIM,
                );

                std::iter::once(head).chain(hunk.lines.iter().map(|line| match line {
                    Line::Kept(text) => (format!("  {text}"), look::QUIET),
                    Line::TakenOut(text) => (format!("- {text}"), look::WRONG),
                    Line::PutIn(text) => (format!("+ {text}"), look::SUCCESS),
                }))
            })
            .collect(),
    }
}

fn registry_of(document: Option<&Document>) -> Cow<'_, Registry> {
    document.map_or_else(
        || Cow::Owned(Registry::default()),
        |document| Cow::Borrowed(document.registry()),
    )
}

fn shows_a_diff(ui: &mut Ui, diff: Option<&Diff>, salt: &str) {
    let Some(diff) = diff else {
        look::nothing(
            ui,
            Icon::Folder,
            "Choose a file to see what changed in it",
            "",
        );
        return;
    };

    let lines = diff_lines(diff);

    ScrollArea::both()
        .id_salt(salt)
        .auto_shrink(false)
        .show_rows(ui, ROW, lines.len(), |ui, rows| {
            for (text, colour) in &lines[rows] {
                if [look::SUCCESS, look::WRONG].contains(colour) {
                    let line = egui::Rect::from_min_size(
                        ui.next_widget_position(),
                        vec2(ui.clip_rect().width(), ROW),
                    );

                    ui.painter().rect_filled(
                        line.with_max_x(ui.clip_rect().right()),
                        0.0,
                        colour.gamma_multiply(CHANGED),
                    );
                }

                ui.horizontal(|ui| {
                    ui.set_height(ROW);
                    ui.add_space(look::SPACE);
                    ui.add(Label::new(RichText::new(text).monospace().color(*colour)).extend());
                });
            }
        });
}

fn side_hint(side: Side, file: &str) -> String {
    match side {
        Side::Ours => format!("Keep {file} as this branch has it"),
        Side::Theirs => format!("Take {file} as the branch merged in has it"),
        Side::AsEdited => format!("Take {file} as it is now on disk, edited by hand"),
    }
}

fn conflict_row(ui: &mut Ui, file: &str, marked: Marked, is_free: bool) -> (bool, Option<Side>) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
    let (said, colour) = IN_CONFLICT;

    look::named(ui, &response, &format!("{file}, in conflict"));
    look::band(ui, &response, marked);

    let mark = egui::Rect::from_min_size(
        egui::pos2(rect.left() + look::PAD, rect.top()),
        vec2(LETTER, ROW),
    );
    let sides = rect
        .with_min_x((rect.right() - SIDES).max(mark.right()))
        .with_max_x(rect.right() - look::PAD);

    let mut words = rect
        .with_min_x(mark.right() + look::GAP)
        .with_max_x(sides.left() - look::GAP);

    ui.painter_at(mark).text(
        mark.center(),
        egui::Align2::CENTER_CENTER,
        said,
        egui::FontId::new(look::SMALL_TYPE, look::medium()),
        colour,
    );

    if !folder.is_empty() && words.width() > NARROWEST_LIST * 0.5 {
        let mut path = words;

        words.max.x = words.left() + words.width() * 0.6;
        path.min.x = words.right() + look::GAP;
        look::name(ui, path, folder, look::DIM);
    }

    look::name(ui, words, name, look::TEXT);

    let mut settled = None;

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(sides)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            for side in [Side::AsEdited, Side::Theirs, Side::Ours] {
                if ui
                    .add_enabled(is_free, egui::Button::new(side_named(side)).small())
                    .on_hover_text(side_hint(side, file))
                    .clicked()
                {
                    settled = Some(side);
                }
            }
        },
    );

    let clicked = response
        .on_hover_text(format!(
            "{file}\nIn conflict: settle it by one side or as edited"
        ))
        .clicked();

    (clicked, settled)
}

fn file_row(
    ui: &mut Ui,
    change: &Change,
    lock: Option<&Lock>,
    marked: Marked,
    ticked: Option<&mut bool>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let (folder, name) = change.file.rsplit_once('/').unwrap_or(("", &change.file));
    let (_, _, said) = letter_of(change.kind);
    let locked = lock.map(locks::whose);

    let told = [Some(change.file.as_str()), Some(said), locked.as_deref()];

    look::named(
        ui,
        &response,
        &told.into_iter().flatten().collect::<Vec<_>>().join(", "),
    );
    look::band(ui, &response, marked);

    let mut left = rect.left() + look::SPACE;

    if let Some(ticked) = ticked {
        let tick = egui::Rect::from_min_size(egui::pos2(left, rect.top()), vec2(look::BOX, ROW));

        ui.scope_builder(UiBuilder::new().max_rect(tick), |ui| {
            look::tick(ui, ticked, &change.file);
        });
        left = tick.right() + look::GAP;
    }

    let mark = rect
        .with_max_x(rect.right() - look::PAD)
        .with_min_x(rect.right() - look::PAD - LETTER);
    let mut words = rect.with_min_x(left).with_max_x(mark.left() - look::GAP);

    letter(ui, mark, change.kind);

    if let Some(lock) = lock {
        let sign = egui::Rect::from_center_size(
            mark.left_center() - vec2(look::GAP + look::ICON * 0.5, 0.0),
            vec2(look::ICON, look::ICON),
        );

        locks::mark(ui, sign, lock);
        words.max.x = sign.left() - look::GAP;
    }

    let width = words.width();

    if !folder.is_empty() && width > NARROWEST_LIST * 0.5 {
        let mut path = words;

        words.max.x = words.left() + width * 0.6;
        path.min.x = words.right() + look::GAP;
        look::name(ui, path, folder, look::DIM);
    }

    look::name(ui, words, name, look::TEXT);

    response.on_hover_text(told.into_iter().flatten().collect::<Vec<_>>().join("\n"))
}

fn counted(does: &str, count: usize) -> String {
    match count {
        1 => format!("{does} 1 file"),
        count => format!("{does} {count} files"),
    }
}

fn of_a_change(ui: &mut Ui, file: &str, asks: &mut Vec<Ask>) {
    if ui.button(PUTS_IT_ASIDE).clicked() {
        asks.push(Ask::PutAside(Some(vec![file.to_owned()])));
        ui.close();
    }

    if ui.button(THROWS_ITS_CHANGES).clicked() {
        asks.push(Ask::ThrowAway(Some(vec![file.to_owned()])));
        ui.close();
    }
}

fn more(ui: &mut Ui, ticked: usize, has_a_commit: bool, asks: &mut Vec<Ask>) {
    ui.menu_button(MORE, |ui| {
        let can_put_aside = ticked > 0 && has_a_commit;

        if ui
            .add_enabled(can_put_aside, Button::new(counted("Put aside", ticked)))
            .on_hover_text(
                "Keep the changes of what is ticked for later, under the message typed, and leave \
                 each file as the last commit has it",
            )
            .clicked()
        {
            asks.push(Ask::PutAside(None));
            ui.close();
        }

        let throws = format!("{}…", counted("Throw away", ticked));

        if ui
            .add_enabled(ticked > 0, Button::new(throws))
            .on_hover_text("Put what is ticked back as the last commit has it, asking first")
            .clicked()
        {
            asks.push(Ask::ThrowAway(None));
            ui.close();
        }

        if ui
            .add_enabled(has_a_commit, Button::new(MENDS_THE_LAST))
            .on_hover_text("Give the last commit what is ticked, another message, or both")
            .clicked()
        {
            asks.push(Ask::Mend);
            ui.close();
        }
    })
    .response
    .on_hover_text("Put aside or throw away what is ticked, or mend the last commit");
}

fn aside_row(ui: &mut Ui, aside: &Aside, is_free: bool, asks: &mut Vec<Ask>) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), COMMIT), Sense::click());
    let whence = match &aside.branch {
        Some(branch) => format!("on {branch}, {}", how_long_since(aside.seconds)),
        None => how_long_since(aside.seconds),
    };
    let told = format!("{}, {whence}", aside.message);

    look::named(ui, &response, &told);
    look::band(ui, &response, Marked::Not);

    let inside = rect.shrink2(vec2(look::SPACE, look::SMALL));
    let buttons = inside.with_min_x((inside.right() - ASIDES).max(inside.center().x));

    let words = inside.with_max_x(buttons.left() - look::GAP);
    let (message, under) = words.split_top_bottom_at_fraction(0.5);

    look::named_in(ui, message, &aside.message, look::TEXT, look::medium());
    look::said_in(
        ui,
        under,
        &whence,
        look::QUIET,
        egui::FontId::proportional(look::SMALL_TYPE),
    );
    response.on_hover_text(told);

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(buttons)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            let forgets = ui
                .add_enabled(is_free, Button::new("Throw away…").small())
                .on_hover_text("Lose what was put aside, asking first");

            look::named(ui, &forgets, &format!("Throw away {}", aside.message));

            let takes = ui
                .add_enabled(is_free, Button::new(TAKES_BACK).small())
                .on_hover_text("Write it back into the files, and drop it from this list");

            look::named(ui, &takes, &format!("{TAKES_BACK} {}", aside.message));

            if forgets.clicked() {
                asks.push(Ask::ForgetAside(aside.id));
            }

            if takes.clicked() {
                asks.push(Ask::TakeBack(aside.id));
            }
        },
    );
}

fn put_aside(ui: &mut Ui, versions: &Versions, asks: &mut Vec<Ask>) {
    let look = versions.look.as_ref();
    let aside = look.map_or(&[][..], |look| look.aside.as_slice());
    let is_free = versions.going.is_none() && look.is_some_and(|look| look.merging.is_none());

    if aside.is_empty() {
        look::nothing(
            ui,
            Icon::Folder,
            "Nothing is put aside",
            "What is put aside from the changes is listed here, to be taken back",
        );
        return;
    }

    ScrollArea::vertical()
        .id_salt("aside")
        .auto_shrink(false)
        .show_rows(ui, COMMIT, aside.len(), |ui, rows| {
            for aside in &aside[rows] {
                aside_row(ui, aside, is_free, asks);
            }
        });
}

fn above_a_message(ui: &Ui) -> (egui::Rect, egui::Rect) {
    let room = ui.available_rect_before_wrap();

    room.split_top_bottom_at_y((room.bottom() - MESSAGE).max(room.top() + ROW))
}

impl Git {
    pub fn files_to_commit(&self, look: &Look) -> Vec<String> {
        look.changes
            .iter()
            .filter(|change| !self.left_out.contains(&change.file))
            .map(|change| change.file.clone())
            .collect()
    }

    pub fn heavy_to_commit(&self, look: &Look) -> Vec<Heavy> {
        look.large
            .heavy
            .iter()
            .filter(|heavy| !self.left_out.contains(&heavy.file))
            .cloned()
            .collect()
    }

    pub fn committed(&mut self) {
        self.message.clear();
        self.left_out.clear();
        self.chosen = None;
    }

    pub fn mended(&mut self) {
        self.committed();
        self.commit = None;
        self.in_the_commit = None;
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) {
        self.is_shown = true;
        ui.spacing_mut().item_spacing.y = 0.0;

        let versions = &mut bench.versions;

        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            let aside = versions.look.as_ref().map_or(0, |look| look.aside.len());
            let said_aside = match aside {
                0 => ASIDE.to_owned(),
                count => format!("{ASIDE} {count}"),
            };

            look::segments(ui, |ui| {
                look::choice(ui, &mut self.showing, Showing::Changes, "Changes");
                look::choice(ui, &mut self.showing, Showing::History, "History");
                look::choice(ui, &mut self.showing, Showing::Aside, &said_aside);
            });
            ui.add_space(look::SMALL);

            if let Some(look) = &versions.look {
                branches(ui, look, &mut bench.asks);
                merges(ui, look, versions.going.is_none(), &mut bench.asks);
                kinds(ui, &look.large, versions.going.is_none(), &mut bench.asks);

                if look.tracking.is_some() {
                    locks::all(ui, versions, &mut bench.asks);
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if look::icon_button(ui, crate::glyph::Icon::Refresh, "Look again")
                    .on_hover_text("Look for changes again")
                    .clicked()
                {
                    versions.looks_again();
                }

                if versions.going.is_some_and(Deed::can_be_stopped) {
                    if ui
                        .button(STOPS)
                        .on_hover_text("Stop, and leave the files as they are")
                        .clicked()
                    {
                        bench.asks.push(Ask::StopGit);
                    }
                } else if let Some(look) = &versions.look {
                    remotes(ui, look, versions.going.is_none(), &mut bench.asks);
                }
            });
        });
        look::rule(ui);

        if !versions.is_known {
            look::nothing(ui, Icon::Branch, "Looking for a git repository", "");
            return;
        }

        if !versions.is_a_repository() {
            let told = Blank {
                icon: Some(Icon::Branch),
                title: "This project is in no git repository",
                line: "A repository keeps every version of the project, so nothing done to it is lost",
            };

            look::blank(ui, told, |ui| {
                if look::primary(
                    ui,
                    versions.going.is_none(),
                    egui::Button::new(MAKES_A_REPOSITORY),
                )
                .on_hover_text("Make the project's folder a git repository")
                .clicked()
                {
                    bench.asks.push(Ask::MakeARepository);
                }
            });

            return;
        }

        if self.showing == Showing::Aside {
            put_aside(ui, versions, &mut bench.asks);
            return;
        }

        let whole = ui.available_rect_before_wrap();
        let list_width = (whole.width() * SHARE_OF_THE_LIST)
            .clamp(NARROWEST_LIST.min(whole.width()), WIDEST_LIST);

        let list = whole.with_max_x(whole.left() + list_width);
        let beside = whole.with_min_x(list.right() + look::hair(ui.ctx()));

        ui.painter().rect_filled(
            whole.with_min_x(list.right()).with_max_x(beside.left()),
            0.0,
            look::LINE,
        );

        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            if self.showing == Showing::History {
                self.history(ui, &mut bench.versions);
            } else {
                self.changes(ui, bench);
            }
        });

        ui.scope_builder(UiBuilder::new().max_rect(beside), |ui| {
            if self.showing == Showing::History {
                self.of_a_commit(ui, bench);
            } else {
                self.beside_the_changes(ui, bench);
            }
        });

        ui.allocate_rect(whole, Sense::hover());
    }

    pub fn answers_to(&mut self, file: &str, merge: &Merge) -> Option<Vec<Whose>> {
        self.conflicts.answers_to(file, merge)
    }

    fn beside_the_changes(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let Bench {
            versions,
            document,
            asks,
            ..
        } = bench;

        if let Some(document) = document
            && let Some(file) = &self.chosen
            && let Some((of, reconciled)) = &versions.reconciled
            && of == file
        {
            match &**reconciled {
                Reconciled::NoScene => {}
                Reconciled::AsAWhole(why) => conflicts::why_it_is_whole(ui, &why.said_whole()),

                Reconciled::ByEntity(merge) => {
                    self.conflicts
                        .head(ui, file, merge, versions.going.is_none(), asks);

                    if self.conflicts.showing != Seen::Text {
                        self.conflicts.show(ui, file, merge, document.registry());

                        return;
                    }
                }
            }
        }

        if let Some((Of::Conflicted(_), _)) = &versions.diff {
            sides_named(ui);
        }

        let of = self
            .chosen
            .as_ref()
            .and(bench.versions.diff.as_ref())
            .map(|(of, _)| of.clone());

        self.shows_what_changed(ui, bench, of, "changed");
    }

    fn shows_what_changed(&mut self, ui: &mut Ui, bench: &mut Bench, of: Option<Of>, salt: &str) {
        let shown = bench
            .versions
            .diff
            .as_ref()
            .filter(|(shown, _)| of.as_ref() == Some(shown));

        if let Some((of, _)) = shown
            && let Some(scenes) = self.differences.head(ui, &bench.versions.as_scene)
        {
            let document = bench.document.as_ref();
            let file = match of {
                Of::Working(file) | Of::InCommit(_, file) | Of::Conflicted(file) => file,
            };
            let is_open = document
                .and_then(|document| bench.versions.file_of(document.path()))
                .is_some_and(|open| open == *file);

            let around = Around {
                document,
                is_open,
                display: &bench.display,
            };
            let diffed = (of, bench.versions.times_diffed);

            if let Some(id) = self.differences.lists(ui, diffed, scenes, around) {
                bench.chooses_and_scrolls_to(&id);
            }

            return;
        }

        shows_a_diff(ui, shown.map(|(_, diff)| diff), salt);
    }

    fn changes(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let versions = &mut bench.versions;

        let Some(look) = versions.look.clone() else {
            look::nothing(ui, Icon::Branch, "Looking for changes", "");
            return;
        };

        let is_free = versions.going.is_none();

        let mut tellings = large_files_to_tell(&look.large);

        self.conflicts
            .are_of(look.merging.as_ref().map(|merging| merging.theirs));

        if let Some(merging) = &look.merging {
            self.merge(ui, bench, merging, &tellings);
            return;
        }

        let files = self.files_to_commit(&look);

        tellings.extend(locked_files_to_tell(&look.changes, &versions.locks));
        tellings.extend(heavy_files_to_tell(&self.heavy_to_commit(&look)));

        let (listed, below) = above_a_message(ui);
        let is_clean = look.changes.is_empty();

        let room_for_rows = if is_clean {
            ui.available_height()
        } else {
            listed.height()
        };

        if is_clean {
            for telling in &tellings {
                told_row(ui, telling, is_free, &mut bench.asks);
            }

            look::nothing(
                ui,
                Icon::Check,
                "Nothing changed since the last commit",
                "What is changed and saved is listed here to be committed",
            );
        } else {
            ScrollArea::vertical()
                .id_salt("changes")
                .max_height(room_for_rows.max(ROW))
                .min_scrolled_height(ROW)
                .auto_shrink([false, true])
                .show_rows(ui, ROW, tellings.len() + look.changes.len(), |ui, rows| {
                    for row in rows {
                        if let Some(telling) = tellings.get(row) {
                            told_row(ui, telling, is_free, &mut bench.asks);
                            continue;
                        }

                        let change = &look.changes[row - tellings.len()];
                        let mut ticked = !self.left_out.contains(&change.file);
                        let marked = if self.chosen.as_ref() == Some(&change.file) {
                            Marked::Foremost
                        } else {
                            Marked::Not
                        };

                        let lock = versions.locks.of(&change.file);
                        let response = file_row(ui, change, lock, marked, Some(&mut ticked));

                        response.context_menu(|ui| {
                            of_a_change(ui, &change.file, &mut bench.asks);

                            if versions.may_lock() {
                                ui.separator();
                                locks::of_a_file(ui, versions, &change.file, &mut bench.asks);
                            }
                        });

                        if response.has_focus() {
                            bench.changes_worked_in = vec![change.file.clone()];
                        }

                        if response.clicked() {
                            response.request_focus();
                            self.chosen = Some(change.file.clone());

                            let registry = registry_of(bench.document.as_ref());

                            versions.shows(Of::Working(change.file.clone()), &registry);
                        }

                        if ticked {
                            self.left_out.remove(&change.file);
                        } else {
                            self.left_out.insert(change.file.clone());
                        }
                    }
                });
        }

        if is_clean {
            return;
        }

        let can = versions.going.is_none() && !files.is_empty() && !self.message.trim().is_empty();
        let said = match files.len() {
            1 => format!("{COMMITS} 1 file"),
            count => format!("{COMMITS} {count} files"),
        };
        let hint = match look.head.branch() {
            Some(branch) => format!("Commit what is ticked onto {branch}"),
            None => "Commit what is ticked".to_owned(),
        };

        let has_a_commit = !versions.history.is_empty();
        let ticked = files.len();

        self.says(ui, below, "Message of the commit", |ui| {
            ui.add_enabled_ui(is_free, |ui| {
                more(ui, ticked, has_a_commit, &mut bench.asks);
            });

            let button = egui::Button::new(said).min_size(ui.available_size());

            if look::primary(ui, can, button).on_hover_text(hint).clicked() {
                bench.asks.push(Ask::Commit);
            }
        });
    }

    fn says(&mut self, ui: &mut Ui, below: egui::Rect, hint: &str, does: impl FnOnce(&mut Ui)) {
        ui.scope_builder(UiBuilder::new().max_rect(below), |ui| {
            look::rule(ui);

            let within = below.shrink(look::PAD);
            let (typed, pressed) = within.split_top_bottom_at_y(within.bottom() - look::CONTROL);

            ui.put(
                typed.with_max_y(typed.bottom() - look::PAD),
                TextEdit::multiline(&mut self.message)
                    .hint_text(hint)
                    .desired_rows(ROWS_OF_A_MESSAGE),
            );
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(pressed)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = look::GAP;
                    does(ui);
                },
            );
        });
    }

    fn merge(&mut self, ui: &mut Ui, bench: &mut Bench, merging: &Merging, tellings: &[Telling]) {
        let versions = &mut bench.versions;
        let is_free = versions.going.is_none();

        look::head(ui, |ui| {
            ui.label(
                RichText::new(format!("Merging {}", merging.theirs.short())).color(look::TEXT),
            );
            ui.add(Label::new(RichText::new(&merging.message).color(look::DIM)).truncate());
        });
        look::rule(ui);

        let (listed, below) = above_a_message(ui);

        if merging.conflicts.is_empty() {
            for telling in tellings {
                told_row(ui, telling, is_free, &mut bench.asks);
            }

            ui.scope_builder(UiBuilder::new().max_rect(listed), |ui| {
                look::nothing(
                    ui,
                    Icon::Check,
                    "Every conflict is settled",
                    "Finish the merge to commit it",
                );
            });
        } else {
            ScrollArea::vertical()
                .id_salt("conflicts")
                .max_height(listed.height().max(ROW))
                .min_scrolled_height(ROW)
                .auto_shrink([false, true])
                .show_rows(
                    ui,
                    ROW,
                    tellings.len() + merging.conflicts.len(),
                    |ui, rows| {
                        for row in rows {
                            if let Some(telling) = tellings.get(row) {
                                told_row(ui, telling, is_free, &mut bench.asks);
                                continue;
                            }

                            let file = &merging.conflicts[row - tellings.len()];
                            let marked = if self.chosen.as_ref() == Some(file) {
                                Marked::Foremost
                            } else {
                                Marked::Not
                            };

                            let (clicked, settled) = conflict_row(ui, file, marked, is_free);

                            if clicked {
                                self.chosen = Some(file.clone());

                                let registry = registry_of(bench.document.as_ref());

                                versions.shows(Of::Conflicted(file.clone()), &registry);

                                if may_be_a_scene(file)
                                    && let Some(document) = &bench.document
                                {
                                    versions.reconciles(file, document.registry());
                                }
                            }

                            if let Some(side) = settled {
                                bench.asks.push(Ask::Settle(file.clone(), side));
                            }
                        }
                    },
                );
        }

        let can = is_free && merging.conflicts.is_empty();

        self.says(ui, below, &merging.message, |ui| {
            if look::primary(ui, can, egui::Button::new(FINISHES))
                .on_hover_text("Commit the merge, with both branches as its parents")
                .clicked()
            {
                bench.asks.push(Ask::FinishMerge);
            }

            if ui
                .add_enabled(is_free, egui::Button::new(ABORTS))
                .on_hover_text("Put back the files as they were before the merge")
                .clicked()
            {
                bench.asks.push(Ask::AbortMerge);
            }
        });
    }

    fn history(&mut self, ui: &mut Ui, versions: &mut Versions) {
        if versions.history.is_empty() {
            look::nothing(
                ui,
                Icon::Branch,
                "No commit yet",
                "The first commit begins the history of the project",
            );
            return;
        }

        let history = &versions.history;
        let mut chosen = None;

        ScrollArea::vertical()
            .id_salt("history")
            .auto_shrink(false)
            .show_rows(ui, COMMIT, history.len(), |ui, rows| {
                for commit in &history[rows] {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), COMMIT), Sense::click());
                    let marked = if self.commit == Some(commit.id) {
                        Marked::Foremost
                    } else {
                        Marked::Not
                    };

                    look::named(
                        ui,
                        &response,
                        &format!(
                            "{}, {}, {}",
                            commit.summary,
                            commit.author.name,
                            how_long_ago(commit)
                        ),
                    );
                    look::band(ui, &response, marked);

                    let inside = rect.shrink2(vec2(look::SPACE, look::SMALL));
                    let (summary, whose) = inside.split_top_bottom_at_fraction(0.5);

                    look::named_in(ui, summary, &commit.summary, look::TEXT, look::medium());
                    look::said_in(
                        ui,
                        whose,
                        &format!("{}, {}", commit.author.name, how_long_ago(commit)),
                        look::QUIET,
                        egui::FontId::proportional(look::SMALL_TYPE),
                    );

                    let response = response.on_hover_text(format!(
                        "{}\n{} <{}>\n{}, {}\n{}",
                        commit.message,
                        commit.author.name,
                        commit.author.email,
                        when(commit),
                        how_long_ago(commit),
                        commit.id
                    ));

                    if response.clicked() {
                        chosen = Some(commit.id);
                    }
                }
            });

        if let Some(id) = chosen {
            self.commit = Some(id);
            self.in_the_commit = None;
            versions.shows_the_changes_of(id);
        }
    }

    fn of_a_commit(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let Bench {
            versions,
            document,
            asks,
            ..
        } = bench;
        let Some(id) = self.commit else {
            look::nothing(
                ui,
                Icon::Branch,
                "Choose a commit to see what it changed",
                "",
            );
            return;
        };

        let commit = versions
            .history
            .iter()
            .find(|commit| commit.id == id)
            .cloned();
        let changes = versions
            .changed_by
            .as_ref()
            .filter(|(of, _)| *of == id)
            .map(|(_, changes)| changes.clone());

        let is_newest = versions.history.first().is_some_and(|last| last.id == id);
        let can_mend = versions.going.is_none()
            && versions
                .look
                .as_ref()
                .is_some_and(|look| look.merging.is_none());

        if let Some(commit) = &commit {
            look::head(ui, |ui| {
                ui.label(RichText::new(id.short()).monospace().color(look::DIM));
                ui.add(Label::new(RichText::new(&commit.summary).color(look::TEXT)).truncate())
                    .on_hover_text(&commit.message);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if is_newest
                        && ui
                            .add_enabled(can_mend, Button::new(MENDS_IT).small())
                            .on_hover_text(
                                "Give this commit what is ticked, another message, or both",
                            )
                            .clicked()
                    {
                        asks.push(Ask::Mend);
                    }

                    ui.label(RichText::new(how_long_ago(commit)).color(look::DIM))
                        .on_hover_text(when(commit));
                    ui.add(
                        Label::new(RichText::new(&commit.author.name).color(look::QUIET))
                            .truncate(),
                    )
                    .on_hover_text(&commit.author.email);
                });
            });
            look::rule(ui);
        }

        let Some(changes) = changes else {
            look::nothing(ui, Icon::Branch, "Reading what it changed", "");
            return;
        };

        let rows = changes.len().min(6);
        let mut chosen = None;

        ScrollArea::vertical()
            .id_salt("of a commit")
            .max_height(ROW * rows as f32)
            .auto_shrink([false, true])
            .show_rows(ui, ROW, changes.len(), |ui, rows| {
                for change in &changes[rows] {
                    let marked = if self.in_the_commit.as_ref() == Some(&change.file) {
                        Marked::Foremost
                    } else {
                        Marked::Not
                    };

                    if file_row(ui, change, None, marked, None).clicked() {
                        chosen = Some(change.file.clone());
                    }
                }
            });

        if let Some(file) = chosen {
            self.in_the_commit = Some(file.clone());
            versions.shows(Of::InCommit(id, file), &registry_of(document.as_ref()));
        }

        look::rule(ui);

        let of = self
            .in_the_commit
            .clone()
            .map(|file| Of::InCommit(id, file));

        self.shows_what_changed(ui, bench, of, "of a commit diff");
    }
}

fn branches(ui: &mut Ui, look: &Look, asks: &mut Vec<Ask>) {
    let shown = match &look.head {
        Head::Branch(name) | Head::Unborn(name) => name.clone(),
        Head::Detached(id) => format!("Detached at {}", id.short()),
    };

    let response = ComboBox::from_id_salt("branch")
        .icon(look::chevron)
        .selected_text((Icon::Branch.toned(look::QUIET), shown))
        .show_ui(ui, |ui| {
            for branch in &look.branches {
                let is_on = look.head.branch() == Some(branch.as_str());

                if look::toggle(ui, is_on, branch.as_str()).clicked() && !is_on {
                    asks.push(Ask::SwitchTo(branch.clone()));
                    ui.close();
                }
            }

            ui.separator();

            if ui.button("New branch…").clicked() {
                asks.push(Ask::NewBranch);
                ui.close();
            }

            if ui.button(MANAGES_BRANCHES).clicked() {
                asks.push(Ask::ManageBranches);
                ui.close();
            }
        })
        .response
        .on_hover_text("The branch the project is on");

    look::named_as(
        ui,
        &response,
        egui::Role::ComboBox,
        "Branch the project is on",
    );
}

fn sides_named(ui: &mut Ui) {
    look::head(ui, |ui| {
        ui.label(RichText::new("- ours").monospace().color(look::WRONG));
        ui.label(RichText::new("+ theirs").monospace().color(look::SUCCESS));
    });
    look::rule(ui);
}

fn merges(ui: &mut Ui, look: &Look, is_free: bool, asks: &mut Vec<Ask>) {
    let Some(current) = look.head.branch() else {
        return;
    };

    let others: Vec<&String> = look
        .branches
        .iter()
        .filter(|branch| branch.as_str() != current)
        .collect();
    let can = is_free && look.merging.is_none() && !others.is_empty();

    ui.add_enabled_ui(can, |ui| {
        ui.menu_button(MERGES, |ui| {
            for branch in others {
                if ui
                    .button(branch.as_str())
                    .on_hover_text(format!("Merge {branch} into {current}"))
                    .clicked()
                {
                    asks.push(Ask::Merge(branch.clone()));
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(format!("Merge another branch into {current}"));
    });
}

fn remotes(ui: &mut Ui, look: &Look, is_free: bool, asks: &mut Vec<Ask>) {
    let Some(tracking) = &look.tracking else {
        ui.label(RichText::new("No remote").color(look::DIM))
            .on_hover_text("The repository has no remote to pull from or push to");
        return;
    };

    let counted = |does: &str, count: usize| {
        if count == 0 {
            does.to_owned()
        } else {
            format!("{does} {count}")
        }
    };

    if ui
        .add_enabled(is_free, egui::Button::new(counted("Push", tracking.ahead)))
        .on_hover_text(format!(
            "Send the commits of this branch to {}\n{} not sent yet",
            tracking.remote, tracking.ahead
        ))
        .clicked()
    {
        asks.push(Ask::Push);
    }

    if ui
        .add_enabled(is_free, egui::Button::new(counted("Pull", tracking.behind)))
        .on_hover_text(format!(
            "Take the commits {} has for this branch, merged where both have moved",
            tracking.remote
        ))
        .clicked()
    {
        asks.push(Ask::Pull);
    }
}
