mod build;
mod desk;
mod error;
#[cfg(test)]
mod fuzzed;
mod gathered;
mod kept;
mod mirror;
mod names;
mod program;
mod property;
mod reflection;
mod slangc;
mod spirv;

pub use crate::{
    build::{Built, Request, build},
    desk::{At, Desk, Message, Severity, Vocabulary, WorkedOut, version_of, worked_out},
    error::{Error, Op, Result, Unmirrored},
    gathered::{BroughtIn, Sources, Spelling, brought_in_by},
    program::{Binding, Count, Entry, Field, Kind, Program, Scalar, Shape, Stage, Struct},
    property::Unheld,
};
