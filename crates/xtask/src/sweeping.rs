use std::{path::Path, time::SystemTime};

use xtask::{
    Result,
    sweep::{self, Bytes, DEFAULT_DAYS_UNTOUCHED, Removed, Target},
};

pub fn report(root: &Path, remove: bool, days: Option<u64>) -> Result<()> {
    let days = days.unwrap_or(DEFAULT_DAYS_UNTOUCHED);
    let now = SystemTime::now();
    let untouched_for = sweep::days(days);

    let mut size = Bytes::default();
    let mut stale = Bytes::default();
    let mut removed = Removed::default();

    for worktree in sweep::worktrees(root)? {
        match sweep::survey(&worktree, now, untouched_for)? {
            Target::Absent => println!("{}: no target folder", worktree.display()),

            Target::Linked => println!(
                "{}: target is a symbolic link, left alone",
                worktree.display()
            ),

            Target::Folder(survey) => {
                println!("{}: {}", worktree.display(), survey.describe());

                size = Bytes(size.0 + survey.bytes.0);
                stale = Bytes(stale.0 + survey.stale_bytes().0);

                if remove {
                    let gone = sweep::remove(&survey)?;

                    removed.items += gone.items;
                    removed.bytes = Bytes(removed.bytes.0 + gone.bytes.0);
                }
            }
        }
    }

    println!("all worktrees: {size}, stale {stale}");

    if remove {
        println!("removed {} items, {}", removed.items, removed.bytes);
    } else {
        println!(
            "nothing removed; `cargo xtask sweep --remove` removes what is stale: units a newer \
             build of the same crate supersedes, incremental folders and scratch folders under \
             `target/tmp`, untouched for {days} days (`--days <n>` changes it)"
        );
    }

    Ok(())
}
