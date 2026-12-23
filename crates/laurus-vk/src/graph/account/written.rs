use std::{
    fmt::{self, Display, Formatter},
    time::Duration,
};

use super::{
    Account, Barrier, Dropped, Fate, LaidOut, Life, Lying, Named, Origin, Point, Spot, Thing, Told,
    Touched, What,
};

const BYTES_OF_A_KILOBYTE: u64 = 1 << 10;
const BYTES_OF_A_MEGABYTE: u64 = 1 << 20;
const BYTES_OF_A_GIGABYTE: u64 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weight(pub u64);

struct Listed<'a, T>(&'a [T]);

struct Milliseconds(Option<Duration>);

impl Display for Weight {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self(bytes) = *self;

        if bytes >= BYTES_OF_A_GIGABYTE {
            write!(
                formatter,
                "{:.2} GB",
                bytes as f64 / BYTES_OF_A_GIGABYTE as f64
            )
        } else if bytes >= BYTES_OF_A_MEGABYTE {
            write!(
                formatter,
                "{:.1} MB",
                bytes as f64 / BYTES_OF_A_MEGABYTE as f64
            )
        } else if bytes >= BYTES_OF_A_KILOBYTE {
            write!(
                formatter,
                "{:.1} KB",
                bytes as f64 / BYTES_OF_A_KILOBYTE as f64
            )
        } else {
            write!(formatter, "{bytes} B")
        }
    }
}

impl<T: Display> Display for Listed<'_, T> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for (index, one) in self.0.iter().enumerate() {
            let between = match index {
                0 => "",
                _ if index + 1 == self.0.len() => " and ",
                _ => ", ",
            };

            write!(formatter, "{between}{one}")?;
        }

        Ok(())
    }
}

impl Display for Milliseconds {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(took) => write!(formatter, "{:.3} ms", took.as_secs_f64() * 1e3),
            None => formatter.write_str("not timed"),
        }
    }
}

impl Display for Point {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Indirect => "reading draws",
            Self::Vertex => "vertex shading",
            Self::Depth => "depth testing",
            Self::Fragment => "fragment shading",
            Self::Drawing => "drawing",
            Self::Compute => "compute",
            Self::Launch => "launching",
            Self::Building => "building",
            Self::Copying => "copying",
            Self::Everything => "everything",
        })
    }
}

impl Display for LaidOut {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Undefined => "nothing",
            Self::General => "general",
            Self::Drawn => "drawn into",
            Self::DepthTested => "depth tested",
            Self::Sampled => "sampled",
            Self::CopiedFrom => "copied from",
            Self::Presented => "presented",
        })
    }
}

impl Display for Barrier {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            after,
            before,
            flushes,
            laid_out,
        } = self;

        if after.is_empty() {
            formatter.write_str("waits for nothing")?;
        } else {
            write!(formatter, "waits for {}", Listed(after))?;
        }

        if *flushes {
            formatter.write_str(" and what was written")?;
        }

        if !before.is_empty() {
            write!(formatter, " before {}", Listed(before))?;
        }

        match laid_out {
            Some((was, becomes)) if was != becomes => {
                write!(formatter, ", from {was} to {becomes}")
            }

            _ => Ok(()),
        }
    }
}

impl Display for Spot {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self { pass, nth, through } = self;

        match nth {
            0 => write!(formatter, "{pass}.{through}"),
            _ => write!(formatter, "{pass}#{}.{through}", nth + 1),
        }
    }
}

impl Display for Told {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.nth {
            0 => formatter.write_str(self.name),
            nth => write!(formatter, "{}#{}", self.name, nth + 1),
        }
    }
}

impl Display for Named {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frame => formatter.write_str("the frame"),
            Self::Written(spot) => spot.fmt(formatter),
            Self::LeftFor(spot) => write!(formatter, "left for {spot}"),
            Self::NeverTouched => formatter.write_str("never touched"),
        }
    }
}

impl Display for Lying {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "at {}", Weight(self.offset))?;

        match self.stretch {
            0 => Ok(()),
            stretch => write!(formatter, " of stretch {}", stretch + 1),
        }
    }
}

impl Display for What {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frame { size } => write!(formatter, "{}x{}", size.width, size.height),

            Self::Picture { format, size } => write!(
                formatter,
                "{} {}x{}",
                format.name(),
                size.width,
                size.height
            ),

            Self::Records { bytes } => write!(formatter, "records of {}", Weight(*bytes)),
            Self::Structure { most } => write!(formatter, "structure of {most}"),
            Self::Scratch => formatter.write_str("scratch to build in"),
            Self::Bent => formatter.write_str("bent bodies"),
        }
    }
}

impl Account {
    pub fn versions_of(&self, thing: usize) -> usize {
        self.passes
            .iter()
            .flat_map(Told::touches)
            .filter(|touched| touched.thing == thing)
            .map(|touched| touched.version)
            .max()
            .unwrap_or(0)
    }

    pub fn name_of(&self, touched: &Touched) -> String {
        let named = self.things[touched.thing].named;

        if self.versions_of(touched.thing) > 1 {
            format!("{named} v{}", touched.version)
        } else {
            named.to_string()
        }
    }

    pub fn why(&self, dropped: &Dropped) -> String {
        match dropped {
            Dropped::ReadByNobody => "nothing reads what it writes".to_owned(),

            Dropped::ReadOnlyByDropped { passes } => {
                let passes: Vec<&Told> = passes.iter().map(|pass| &self.passes[*pass]).collect();

                format!(
                    "only {} would read it, and {} dropped too",
                    Listed(&passes),
                    if passes.len() == 1 { "was" } else { "were" }
                )
            }
        }
    }
}

impl Thing {
    pub fn lasts(&self) -> String {
        let began = match self.origin {
            Origin::LeftByAnEarlierGraph | Origin::Staying => "an earlier frame".to_owned(),
            Origin::Made | Origin::Lent => self
                .lives
                .map_or_else(String::new, |life| format!("pass {}", life.first + 1)),
        };
        let after = match (self.origin, self.lives) {
            (_, None) => return "never made".to_owned(),
            (Origin::Lent, _) => "and is presented".to_owned(),

            (Origin::Staying, _) | (_, Some(Life { last: None, .. })) => {
                "and is kept for the next frame".to_owned()
            }

            (
                _,
                Some(Life {
                    last: Some(last), ..
                }),
            ) => format!("to pass {}", last + 1),
        };

        format!("from {began} {after}")
    }
}

fn touched(
    account: &Account,
    (side, touched): (&str, &Touched),
    wide: usize,
    formatter: &mut Formatter<'_>,
) -> fmt::Result {
    let name = account.name_of(touched);
    let through = touched.through;
    let upon = if touched.is_built_upon {
        "upon what is there, "
    } else {
        ""
    };

    write!(
        formatter,
        "       {side:<6} {name:<wide$}  as {through}, {upon}"
    )?;

    match &touched.barrier {
        Some(barrier) => writeln!(formatter, "{barrier}"),
        None => writeln!(formatter, "no barrier"),
    }
}

pub fn report(account: &Account, formatter: &mut Formatter<'_>) -> fmt::Result {
    let lives = |thing: &Thing| thing.lives.map_or(usize::MAX, |life| life.first);
    let mut things: Vec<(usize, &Thing)> = account
        .things
        .iter()
        .enumerate()
        .filter(|(_, thing)| thing.lives.is_some())
        .collect();
    let dropped = account.dropped().count();
    let names = |of: &Thing| of.named.to_string().len();

    let wide = things.iter().map(|(_, thing)| names(thing)).max();
    let wide = wide.unwrap_or_default() + " v2".len();

    things.sort_by_key(|(index, thing)| (lives(thing), *index));

    writeln!(
        formatter,
        "{} passes ran in {}, {dropped} were dropped\n{} pictures and buffers took {} together, {} of them laid over one another in {}\n",
        account.order.len(),
        Milliseconds((account.took() != Duration::ZERO).then(|| account.took())),
        things.len(),
        Weight(account.bytes()),
        things
            .iter()
            .filter(|(_, thing)| thing.laid.is_some())
            .count(),
        Weight(account.bytes_shared()),
    )?;

    writeln!(formatter, "passes in the order they ran")?;

    for (_, told) in account.ran() {
        let Fate::Ran { at, took } = told.fate else {
            continue;
        };

        writeln!(
            formatter,
            "\n{:>4}  {:<wide$} {:>11}",
            at + 1,
            told.to_string(),
            Milliseconds(took).to_string()
        )?;

        for read in &told.reads {
            touched(account, ("reads", read), wide, formatter)?;
        }

        for write in &told.writes {
            touched(account, ("writes", write), wide, formatter)?;
        }
    }

    if let Some(barrier) = &account.presented {
        writeln!(formatter, "\n      the frame is presented: {barrier}")?;
    }

    if dropped > 0 {
        writeln!(
            formatter,
            "\npasses dropped, since their work reaches neither a reading nor the frame\n"
        )?;

        for (told, why) in account.dropped() {
            writeln!(
                formatter,
                "      {:<wide$} {}",
                told.to_string(),
                account.why(why)
            )?;
        }
    }

    writeln!(
        formatter,
        "\npictures and buffers by when they are first used\n"
    )?;

    for (index, thing) in things {
        let weight = thing
            .bytes
            .map_or_else(String::new, |bytes| Weight(bytes).to_string());

        write!(
            formatter,
            "      {:<wide$} {:>10}  {:<28} {}",
            thing.named.to_string(),
            weight,
            thing.what.to_string(),
            thing.lasts()
        )?;

        if let Some(lying) = thing.laid {
            let others: Vec<&Named> = account
                .shares_with(index)
                .map(|other| &account.things[other].named)
                .collect();

            write!(formatter, ", {lying}")?;

            if !others.is_empty() {
                write!(formatter, " over {}", Listed(&others))?;
            }
        }

        writeln!(formatter)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Weight;

    #[test]
    fn a_weight_is_said_in_the_largest_unit_it_fills() {
        for (bytes, said) in [
            (1023, "1023 B"),
            (1536, "1.5 KB"),
            (3 << 20, "3.0 MB"),
            (5 << 29, "2.50 GB"),
        ] {
            assert_eq!(Weight(bytes).to_string(), said);
        }
    }
}
