use std::{collections::BTreeSet, path::Path};

use laurus_scene::Id;

use super::{Finding, Found, Is, Looking, Reads, Resolved, SCRIPT, Sorted, Where};
use crate::uses::placed::EntitiesSeen;

const MADE_BY_THE_ENGINE: &str = "made-";

fn last_word(id: &str) -> &str {
    id.rsplit_once('/').map_or(id, |(_, last)| last)
}

fn are_all_ids_foreseen(looking: &Looking<'_>, reads: &Reads) -> bool {
    let has_a_program = looking
        .opened
        .is_some_and(|opened| opened.project.program.is_some());
    let does_every_scene_read = reads
        .values()
        .all(|read| read.is != Is::Scene || read.wrong.is_empty());

    !has_a_program
        && does_every_scene_read
        && reads.iter().all(|(file, read)| {
            let by = looking.folder.join(file);

            !read.entities.are_made_unforeseen
                && read
                    .entities
                    .brought
                    .iter()
                    .all(|brought| matches!(looking.resolved(&by, brought), Resolved::Within(_)))
        })
}

fn is_worn(reads: &Reads, sorted: &Sorted, script: &str) -> bool {
    Path::new(script)
        .extension()
        .is_some_and(|extension| extension == SCRIPT)
        && sorted.named_by.get(script).is_some_and(|namers| {
            namers.iter().any(|namer| {
                reads
                    .get(&namer.at.file)
                    .is_some_and(|read| read.is == Is::Scene)
            })
        })
}

pub fn what_scripts_seek(
    looking: &Looking<'_>,
    reads: &Reads,
    sorted: &Sorted,
    seen: &EntitiesSeen,
) -> Vec<Found> {
    if !seen.are_all_known || !are_all_ids_foreseen(looking, reads) {
        return Vec::new();
    }

    let called: BTreeSet<&str> = seen
        .called
        .iter()
        .chain(reads.values().flat_map(|read| &read.entities.made))
        .map(|id| last_word(id))
        .collect();

    reads
        .iter()
        .filter(|(file, _)| is_worn(reads, sorted, file))
        .flat_map(|(file, read)| {
            read.entities
                .sought
                .iter()
                .filter(|(id, _)| {
                    Id::new(id).is_some()
                        && !id.starts_with(MADE_BY_THE_ENGINE)
                        && !called.contains(last_word(id))
                })
                .map(|(id, line)| Found {
                    at: Where {
                        line: Some(*line),
                        ..Where::of(file)
                    },
                    is: Finding::NoEntitySeemsSought { id: id.clone() },
                })
        })
        .collect()
}
