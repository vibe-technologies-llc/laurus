use std::{collections::BTreeSet, fmt, mem};

use crate::worn::Wearer;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Amiss {
    NoneMeansIt { choice: Wearer, chosen: String },
    SeveralMeanIt { choice: Wearer, chosen: String },
    OpensNothing { option: Wearer, opens: String },
}

#[derive(Debug, Default)]
pub struct SaidAmiss {
    said: BTreeSet<Amiss>,
    newly: Vec<Amiss>,
}

impl fmt::Display for Amiss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoneMeansIt { choice, chosen } => write!(
                formatter,
                "{choice} says `{chosen}` is chosen, which none of its options means"
            ),

            Self::SeveralMeanIt { choice, chosen } => write!(
                formatter,
                "{choice} has several options that mean `{chosen}`, and the first of them is chosen"
            ),

            Self::OpensNothing { option, opens } => write!(
                formatter,
                "{option} opens `{opens}`, which is no panel that is there"
            ),
        }
    }
}

impl SaidAmiss {
    pub fn knows(&mut self, amiss: BTreeSet<Amiss>) {
        self.newly.extend(amiss.difference(&self.said).cloned());
        self.said = amiss;
    }

    pub fn take_what_is_new(&mut self) -> Vec<Amiss> {
        mem::take(&mut self.newly)
    }
}
