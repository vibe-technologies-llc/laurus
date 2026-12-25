use std::{
    fmt::{self, Display, Formatter},
    path::Path,
    time::Duration,
};

use laurus_runtime::{
    CookedAhead, CookedFiles, Folders, OneCooked, Swept, Why, cooked_ahead, library_swept,
    stale_in_the_library,
};

use crate::{
    asked::Told,
    error::{Error, Result},
    print_causes,
    told::{document_told, prose_is_left_out},
};

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
const TIMES_THE_UNIT_BELOW: f64 = 1024.0;

struct Weight(u64);

impl Display for Weight {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let mut weight = self.0 as f64;
        let mut unit = 0;

        while weight >= TIMES_THE_UNIT_BELOW && unit + 1 < UNITS.len() {
            weight /= TIMES_THE_UNIT_BELOW;
            unit += 1;
        }

        let digits = usize::from(unit > 0);

        formatter.pad(&format!("{weight:.digits$} {}", UNITS[unit]))
    }
}

fn print_one(one: OneCooked<'_>, is_quiet: bool) {
    match one {
        OneCooked::Made { .. } if is_quiet => {}

        OneCooked::Made { file, bytes, took } => {
            println!("{:>10} {:6.1} s  {file}", Weight(bytes), took.as_secs_f32());
        }

        OneCooked::Failed { file, error } => {
            eprintln!("{file} could not be cooked: {error}");
            print_causes(error);
        }
    }
}

pub fn cooked(project: &Path, json: Option<&Told>) -> Result<()> {
    let is_quiet = prose_is_left_out(json);
    let files = CookedFiles::default();

    let ahead = cooked_ahead(project, &Folders::of_this_person()?, |one| {
        files.notes(&one);
        print_one(one, is_quiet);
    })?;

    if !is_quiet {
        print_totals(&ahead);
    }

    document_told(json, || files.document(&ahead))?;

    if ahead.failed > 0 {
        return Err(Error::NotAllCooked {
            failed: ahead.failed,
        });
    }

    Ok(())
}

fn print_totals(ahead: &CookedAhead) {
    let CookedAhead {
        made,
        there_before,
        failed: _,
        bytes,
        took,
        missing,
        left_to_play,
    } = ahead;

    for file in missing {
        println!("{file} is asked for and was not found");
    }

    println!(
        "{made} made and {there_before} there before, in {:.1} s; they weigh {}",
        took.as_secs_f32(),
        Weight(*bytes)
    );

    if *left_to_play > 0 {
        println!("{left_to_play} laid over the ground are left to the machine that plays them");
    }
}

fn print_reasons(swept: &Swept) {
    for why in Why::ALL {
        let of_these = || swept.stale.iter().filter(|stale| stale.why == why);
        let files = of_these().count();

        if files > 0 {
            let bytes = of_these().map(|stale| stale.bytes).sum();

            println!("{:>10} {files:>6} files  {}", Weight(bytes), why.said());
        }
    }
}

pub fn swept(unused_for: Duration, removes: bool) -> Result<()> {
    let folders = Folders::of_this_person()?;
    let swept = if removes {
        library_swept(&folders, unused_for)?
    } else {
        stale_in_the_library(&folders, unused_for)?
    };

    print_reasons(&swept);

    println!(
        "{}: {} in {} files {}, {} in {} stays",
        folders.library.display(),
        Weight(swept.bytes()),
        swept.stale.len(),
        if removes { "removed" } else { "can go" },
        Weight(swept.bytes_kept),
        swept.files_kept
    );

    if !removes && !swept.stale.is_empty() {
        println!("nothing was removed; laurus sweep --remove does it");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Weight;

    #[test]
    fn a_weight_is_said_in_the_unit_it_is_read_in() {
        assert_eq!(Weight(0).to_string(), "0 B");
        assert_eq!(Weight(1023).to_string(), "1023 B");
        assert_eq!(Weight(1536).to_string(), "1.5 KB");
        assert_eq!(Weight(16 << 30).to_string(), "16.0 GB");
        assert_eq!(format!("{:>8}", Weight(2 << 20)), "  2.0 MB");
    }
}
