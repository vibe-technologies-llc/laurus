use egui::{Rect, Ui};
use laurus_git::Lock;

use crate::{
    bench::Ask,
    glyph::Icon,
    look,
    versions::{Locks, Versions},
};

const LETTERS_OF_A_DAY: usize = 10;
pub const LOCKS: &str = "Locks";
pub const ASKS_FOR_THEM: &str = "Ask the host";
pub const LOCKED: &str = "Lock";
pub const UNLOCKED: &str = "Unlock";
pub const TAKES_IT: &str = "Take the lock from";

pub fn since(lock: &Lock) -> String {
    lock.since
        .as_deref()
        .and_then(|since| since.get(..LETTERS_OF_A_DAY))
        .map(|day| format!(" since {day}"))
        .unwrap_or_default()
}

pub fn whose(lock: &Lock) -> String {
    if lock.is_ours {
        format!("Locked by you{}", since(lock))
    } else {
        format!("Locked by {}{}", lock.owner, since(lock))
    }
}

pub fn mark(ui: &Ui, within: Rect, lock: &Lock) {
    let colour = if lock.is_ours {
        look::QUIET
    } else {
        look::WARNING
    };

    Icon::Locked.paint(ui.painter(), within.center(), colour);
}

pub fn of_a_file(ui: &mut Ui, versions: &Versions, file: &str, asks: &mut Vec<Ask>) {
    if !versions.may_lock() {
        return;
    }

    let (does, hint, ask) = match versions.locks.of(file) {
        None => (
            LOCKED.to_owned(),
            "Tell everyone that you are working on it, so that nobody else changes it",
            Ask::Lock(file.to_owned()),
        ),

        Some(lock) if lock.is_ours => (
            UNLOCKED.to_owned(),
            "Let others change it",
            Ask::Unlock(Box::new(lock.clone())),
        ),

        Some(lock) => (
            format!("{TAKES_IT} {}…", lock.owner),
            "Asks once more before anything is done",
            Ask::Unlock(Box::new(lock.clone())),
        ),
    };

    let is_free = versions.going.is_none();

    if ui
        .add_enabled(is_free, egui::Button::new((Icon::Locked.atom(), does)))
        .on_hover_text(hint)
        .clicked()
    {
        asks.push(ask);
    }
}

fn row(ui: &mut Ui, lock: &Lock, is_free: bool, asks: &mut Vec<Ask>) {
    let (does, tone) = if lock.is_ours {
        (UNLOCKED.to_owned(), look::QUIET)
    } else {
        (format!("{TAKES_IT} {}…", lock.owner), look::WARNING)
    };

    let shown = egui::Button::new((Icon::Locked.toned(tone), lock.file.as_str()))
        .right_text(egui::RichText::new(&does).small().color(look::DIM));

    if ui
        .add_enabled(is_free, shown)
        .on_hover_text(whose(lock))
        .clicked()
    {
        asks.push(Ask::Unlock(Box::new(lock.clone())));
    }
}

pub fn all(ui: &mut Ui, versions: &Versions, asks: &mut Vec<Ask>) {
    let is_free = versions.going.is_none();

    ui.menu_button(LOCKS, |ui| {
        let nothing = match &versions.locks {
            Locks::Unasked => Some("The host has not been asked yet"),
            Locks::NotKept => Some("The host of this repository keeps no locks"),
            Locks::Kept(locks) if locks.is_empty() => Some("No file is locked"),
            Locks::Kept(_) => None,
        };

        if let Some(nothing) = nothing {
            ui.label(egui::RichText::new(nothing).small().color(look::QUIET));
        }

        if let Locks::Kept(locks) = &versions.locks
            && !locks.is_empty()
        {
            look::long_menu(ui, |ui| {
                for lock in locks.values() {
                    row(ui, lock, is_free, asks);
                }
            });
        }

        ui.separator();

        if ui
            .add_enabled(
                is_free,
                egui::Button::new((Icon::Refresh.atom(), ASKS_FOR_THEM)),
            )
            .on_hover_text("Ask the repository's host which files are locked, and by whom")
            .clicked()
        {
            asks.push(Ask::SeekLocks);
        }
    })
    .response
    .on_hover_text("Files somebody is working on, which nobody else should change meanwhile");
}
