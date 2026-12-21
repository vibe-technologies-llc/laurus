mod definitions;
mod error;
#[cfg(test)]
mod fuzzed;
mod handle;
mod hook;
mod quoted;
mod reference;
mod running;
mod said;
mod script;
mod scripting;
mod tongue;
mod verb;
mod verbs;

pub use crate::{
    definitions::DEFINITIONS,
    error::{Error, Result, Where},
    handle::{HANDLES, Handle, Member, Way},
    hook::Hook,
    quoted::{Quoted, quoted_in},
    running::{
        Faults, Resumes, Scripts, files_used_by, running_file, script_keeps, script_keeps_the,
        scripts_answer, scripts_are_known, scripts_begin, scripts_each_frame, scripts_each_step,
        scripts_hear, scripts_keep, scripts_touch,
    },
    said::Said,
    script::Script,
    scripting::{Scripting, Signature, hook_written, part_example},
    verb::{Call, Gives, Refusal, Refuses, Takes, Verb},
    verbs::{Allowance, Dice, Later, MOST_MADE, Telling, Told, VERBS},
};
