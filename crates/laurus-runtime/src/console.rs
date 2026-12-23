mod lines;
#[cfg(test)]
mod tests;
mod typed;

pub use self::{
    lines::{Answer, Given, LineAsked, Lines, lines_are_run, what_helps},
    typed::{LONGEST_LINE, Typed},
};

pub const OPENS_THE_CONSOLE: &str = "open-the-console";
