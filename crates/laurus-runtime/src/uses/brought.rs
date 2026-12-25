use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use laurus_asset::{
    AmissInRules, Around, BROUGHT, Cells, Library, Rule, Rules, SoundKept, Tailored, files,
    size_of_a_picture,
};

use super::{
    Looking, Reads, Sorted,
    finding::{Finding, Found, Where},
    folder_above,
    lines::Lines,
    read::Is,
};
use crate::{
    gathered::{Gathered, named_within},
    tailored::asked_of_a_sound,
    voices::voices_of_films,
};

const RULES: &str = "files";

struct Asked<'a> {
    file: &'a str,
    is: Is,
    says: Tailored,
}

fn is_brought(file: &str) -> bool {
    Path::new(file)
        .file_name()
        .is_some_and(|name| name == BROUGHT)
}

fn within<'a>(folder: &str, file: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(file);
    }

    file.strip_prefix(folder)?.strip_prefix('/')
}

const fn rule_of(amiss: &AmissInRules) -> Option<usize> {
    match amiss {
        AmissInRules::Unnamed { rule }
        | AmissInRules::LeadsOut { rule, .. }
        | AmissInRules::TooLong { rule }
        | AmissInRules::UnknownOfARule { rule, .. }
        | AmissInRules::OutOfRange { rule, .. }
        | AmissInRules::SaysNothing { rule } => Some(*rule),

        AmissInRules::Unknown { .. }
        | AmissInRules::NotRules
        | AmissInRules::TooManyRules { .. } => None,
    }
}

fn means_nothing(rule: &Rule, files: &[&str]) -> Vec<Finding> {
    let Some(named) = &rule.named else {
        return Vec::new();
    };
    let are_named: Vec<&Path> = files
        .iter()
        .filter(|file| rule.names(file))
        .map(Path::new)
        .collect();

    if are_named.is_empty() {
        return vec![Finding::ARuleNamesNothing {
            named: named.to_string(),
        }];
    }

    rule.says
        .fields()
        .filter(|field| !are_named.iter().any(|file| field.suits(file)))
        .map(|field| Finding::ARuleMeansNothing {
            named: named.to_string(),
            field,
        })
        .collect()
}

fn amiss_in(file: &str, rules: &Rules, (text, reads): (&str, &Reads)) -> Vec<Found> {
    let lines = Lines::of(text);
    let folder = folder_above(file);
    let files: Vec<&str> = reads
        .keys()
        .filter(|other| !is_brought(other))
        .filter_map(|other| within(folder, other))
        .collect();

    let at = |rule: Option<usize>| Where {
        line: rule.and_then(|rule| lines.of_one_of(RULES, rule - 1)),
        ..Where::of(file)
    };
    let of_the_text = rules.amiss().into_iter().map(|amiss| Found {
        at: at(rule_of(&amiss)),
        is: Finding::AmissInARule { amiss },
    });
    let of_what_is_named = rules.rules.iter().enumerate().flat_map(|(rule, said)| {
        means_nothing(said, &files)
            .into_iter()
            .map(move |is| (rule + 1, is))
    });

    of_the_text
        .chain(of_what_is_named.map(|(rule, is)| Found {
            at: at(Some(rule)),
            is,
        }))
        .collect()
}

fn asked_of<'a>(folder: &Path, reads: &'a Reads) -> Vec<Asked<'a>> {
    let mut around = Around::default();

    reads
        .iter()
        .filter(|(_, read)| matches!(read.is, Is::Sound | Is::Picture))
        .map(|(file, read)| Asked {
            file,
            is: read.is,
            says: around.tailored(&folder.join(file)),
        })
        .filter(|asked| !asked.says.says_nothing())
        .collect()
}

fn in_step_with_films(asked: &[Asked<'_>], reads: &Reads) -> Vec<Found> {
    let names: BTreeSet<String> = reads.keys().cloned().collect();
    let of_films = voices_of_films(&names);

    asked
        .iter()
        .filter(|asked| asked_of_a_sound(asked.says).is_some())
        .filter(|asked| of_films.contains(asked.file))
        .map(|asked| Found {
            at: Where::of(asked.file),
            is: Finding::KeptInStepWithItsFilm,
        })
        .collect()
}

fn quiet_all_through(folder: &Path, asked: &[Asked<'_>], library: &Library) -> Vec<Found> {
    let is_all_quiet = |file: &str, says: Tailored| {
        let path = library.path_of_a_sound(&folder.join(file), says).ok()?;
        let cut = SoundKept::at(&path).ok()?.cut?;

        cut.is_all_quiet.then_some(())
    };

    asked
        .iter()
        .filter(|asked| asked.is == Is::Sound)
        .filter_map(|asked| {
            let under = asked.says.silence_under?;

            is_all_quiet(asked.file, asked.says)?;

            Some(Found {
                at: Where::of(asked.file),
                is: Finding::QuietAllThrough { under },
            })
        })
        .collect()
}

fn across_of(path: &Path) -> Option<u32> {
    size_of_a_picture(&files::read(path).ok()?)
        .ok()?
        .into_iter()
        .max()
}

fn not_held(looking: &Looking<'_>, asked: &[Asked<'_>], sorted: &Sorted) -> Vec<Found> {
    let wider: BTreeMap<&str, (u32, u32)> = asked
        .iter()
        .filter(|asked| {
            !sorted.linked.contains(asked.file) && sorted.named_by.contains_key(asked.file)
        })
        .filter_map(|asked| {
            let most = asked.says.most_across?;
            let across = across_of(&looking.folder.join(asked.file))?;

            (across > most).then_some((asked.file, (across, most)))
        })
        .collect();

    let Some(opened) = looking.opened.filter(|_| !wider.is_empty()) else {
        return Vec::new();
    };
    let Ok(gathered) = Gathered::of(opened, looking.sources, None) else {
        return Vec::new();
    };

    let of_surfaces = gathered
        .codes
        .values()
        .flat_map(|code| &code.pictures)
        .map(|(_, path)| path);
    let held: BTreeSet<String> = gathered
        .pictures
        .keys()
        .filter(|picture| picture.read_as.cells == Cells::Whole)
        .map(|picture| &picture.file)
        .chain(of_surfaces)
        .filter_map(|path| named_within(looking.folder, path))
        .collect();

    wider
        .into_iter()
        .filter(|(file, _)| !held.contains(*file))
        .map(|(file, (across, most))| Found {
            at: Where::of(file),
            is: Finding::NotHeldTo { across, most },
        })
        .collect()
}

pub fn what_rules_are_amiss(looking: &Looking<'_>, reads: &Reads, sorted: &Sorted) -> Vec<Found> {
    let texts = reads
        .keys()
        .filter(|file| is_brought(file))
        .filter_map(|file| {
            let text = files::read_to_string(&looking.folder.join(file)).ok()?;
            let rules = Rules::read(&text).ok()?;

            Some((file, text, rules))
        });
    let amiss: Vec<Found> = texts
        .flat_map(|(file, text, rules)| amiss_in(file, &rules, (&text, reads)))
        .collect();
    let asked = asked_of(looking.folder, reads);

    [
        amiss,
        in_step_with_films(&asked, reads),
        quiet_all_through(looking.folder, &asked, looking.library),
        not_held(looking, &asked, sorted),
    ]
    .concat()
}
