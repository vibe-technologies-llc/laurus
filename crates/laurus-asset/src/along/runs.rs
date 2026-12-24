use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joined {
    UntilThereAre(u32),
    Never,
}

pub fn runs_of(lengths: &[f64], unit: f64, joined: Joined) -> Vec<Range<usize>> {
    let fewest = match joined {
        Joined::UntilThereAre(fewest) => f64::from(fewest) * unit,
        Joined::Never => return (0..lengths.len()).map(|one| one..one + 1).collect(),
    };

    let mut runs: Vec<Range<usize>> = Vec::new();
    let mut waits = 0..0;
    let mut metres = 0.0;

    for (stretch, length) in lengths.iter().enumerate() {
        if *length >= fewest {
            let starts = match runs.last_mut() {
                Some(last) => {
                    last.end = stretch;
                    stretch
                }

                None => waits.start,
            };

            runs.push(starts..stretch + 1);
            waits = stretch + 1..stretch + 1;
            metres = 0.0;
        } else {
            waits.end = stretch + 1;
            metres += length;

            if metres >= fewest {
                runs.push(waits.clone());
                waits = stretch + 1..stretch + 1;
                metres = 0.0;
            }
        }
    }

    if !waits.is_empty() {
        match runs.last_mut() {
            Some(last) => last.end = waits.end,
            None => runs.push(waits),
        }
    }

    runs
}

pub fn whole_units(metres: f64, unit: f64) -> f64 {
    (metres / unit).round().max(1.0)
}
