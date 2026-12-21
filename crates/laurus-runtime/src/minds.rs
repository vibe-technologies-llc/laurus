mod hearing;
mod parts;
mod thinking;
mod verbs;

pub use self::{
    parts::{Intent, Mind, Turn},
    thinking::{Minds, Turned, minds_are_heard, minds_think},
    verbs::VERBS,
};

#[cfg(test)]
mod tests;
