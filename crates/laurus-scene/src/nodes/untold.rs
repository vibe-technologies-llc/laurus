mod made;
mod read;
mod report;
mod shelf;
mod terms;
mod text;
mod tree;
mod words;

#[cfg(test)]
mod tests;

pub use self::report::{Kept, Lines, NotUntold, Report, Why};
use super::Nodes;
use crate::material::Values;

pub const MOST_TEXTS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written<'a> {
    pub name: &'a str,
    pub says: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReadAsNodes {
    pub nodes: Nodes,
    pub values: Values,
    pub report: Report,
    #[cfg(test)]
    pub accounted: Accounted,
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub struct Accounted {
    pub told: std::collections::BTreeSet<(usize, usize)>,
    pub ran: std::collections::BTreeSet<(usize, usize)>,
}

impl Nodes {
    pub fn untold(texts: &[Written<'_>], values: &Values) -> Result<ReadAsNodes, NotUntold> {
        made::untold(texts, values)
    }
}
