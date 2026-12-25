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
}

impl Nodes {
    pub fn untold(texts: &[Written<'_>], values: &Values) -> Result<ReadAsNodes, NotUntold> {
        made::untold(texts, values)
    }
}
