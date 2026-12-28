use std::{ops::Range, path::PathBuf};

use laurus_scene::Registered;
use laurus_script::{
    Gives, Hook, ME, Member, Sort, Takes, Verb, hook_written, part_example,
    reading::{Function, Reached, Read, Written},
};

const ENTITY: &str = "entity";
const FN: &str = "fn";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub written: Vec<String>,
    pub says: String,
    pub takes: Vec<String>,
    pub gives: Option<String>,
    pub example: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Hook(Hook),
    Verb(&'static str),
    Handle(&'static str),
    Part(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goes {
    Within(Range<usize>),
    Into {
        path: PathBuf,
        name: String,
        takes: usize,
    },
    At {
        path: PathBuf,
        span: Range<usize>,
    },
    To(Entry),
}

fn takes_of(takes: &[(&str, Takes)]) -> Vec<String> {
    takes
        .iter()
        .map(|(name, takes)| format!("{name}: {takes}"))
        .collect()
}

pub fn of_a_hook(hook: Hook) -> Told {
    Told {
        written: hook_written(hook),
        says: hook.says().to_owned(),
        takes: takes_of(hook.takes()),
        gives: match hook.gives() {
            Gives::Nothing => None,
            gives => Some(gives.to_string()),
        },
        example: hook.example().to_owned(),
    }
}

pub fn of_verbs(verbs: &[&Verb]) -> Option<Told> {
    let first = verbs.first()?;

    Some(Told {
        written: verbs
            .iter()
            .map(|verb| verb.signature().to_string())
            .collect(),
        says: first.says.to_owned(),
        takes: takes_of(first.takes),
        gives: Some(first.gives.to_string()),
        example: first.example.to_owned(),
    })
}

pub fn of_a_member(handle: &laurus_script::Handle, member: &Member) -> Told {
    Told {
        written: vec![member.written_of(handle)],
        says: member.says.to_owned(),
        takes: takes_of(member.takes),
        gives: Some(member.gives.to_string()),
        example: member.example.to_owned(),
    }
}

pub fn of_a_handle(handle: &laurus_script::Handle) -> Told {
    Told {
        written: vec![format!("a {} is a handle", handle.name)],
        says: handle.says.to_owned(),
        takes: Vec::new(),
        gives: None,
        example: handle
            .members
            .first()
            .map_or_else(String::new, |member| member.example.to_owned()),
    }
}

pub fn of_a_part(part: &Registered) -> Told {
    Told {
        written: vec![format!("the part {}", part.name)],
        says: format!(
            "A part an entity may have, read and set by its fields: {}.",
            part.fields
                .iter()
                .map(|field| field.name)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        takes: part.fields.iter().map(ToString::to_string).collect(),
        gives: None,
        example: part_example(part),
    }
}

fn of_a_function(function: &Function<'_>) -> Told {
    Told {
        written: vec![format!(
            "fn {}({})",
            function.name,
            function.takes.join(", ")
        )],
        says: format!("A function of {}.", function.home()),
        takes: Vec::new(),
        gives: None,
        example: String::new(),
    }
}

fn of_reached(reached: &Reached<'_>) -> Told {
    match reached {
        Reached::Member(handle, member) => of_a_member(handle, member),
        Reached::Part(part) => of_a_part(part),

        Reached::Field(part, field) => Told {
            written: vec![format!("{}.{}", part.name, field.name)],
            says: format!("A field of the part {}.", part.name),
            takes: vec![field.to_string()],
            gives: Some(field.kind.to_string()),
            example: part_example(part),
        },
    }
}

fn reached_at<'a>(read: &Read<'a>, at: usize) -> Option<Reached<'a>> {
    if at == 0 || !read.is_a_dot(at - 1) {
        return None;
    }

    let object = read.of_what_is_before(at - 1)?;

    read.reached(object, read.said(at))
}

pub fn told_at(read: &Read<'_>, offset: usize) -> Option<(Range<usize>, Told)> {
    let scripting = read.scripting;
    let at = read.index_at(offset)?;

    let span = read.code[at].span.clone();
    let said = read.said(at);

    if !read.is_a_name(at) {
        return None;
    }

    if let Some(function) = read.function_called_on_what_is_before(at) {
        return Some((span, of_a_function(&function)));
    }

    if let Some(told) = of_verbs(&read.verbs_called_on_what_is_before(at)) {
        return Some((span, told));
    }

    if let Some(reached) = reached_at(read, at) {
        return Some((span, of_reached(&reached)));
    }

    if at > 0 && read.is_a_dot(at - 1) {
        return None;
    }

    let after_fn = at > 0 && read.sort(at - 1) == Some(Sort::Keyword) && read.said(at - 1) == FN;

    if after_fn {
        return scripting
            .hook_named(said)
            .map(|hook| (span, of_a_hook(hook)));
    }

    let is_called = read.said(at + 1) == "(";

    if !is_called && read.variable_named(said, span.start).is_some() {
        return None;
    }

    if let Some(function) = read.function_called(at) {
        return Some((span, of_a_function(&function)));
    }

    if read.variable_named(said, span.start).is_some() {
        return None;
    }

    if said == ME {
        return scripting
            .handle_named(ENTITY)
            .map(|handle| (span, of_a_handle(handle)));
    }

    if let Some((handle, made)) = read.made_named(said) {
        return Some((span, of_a_member(handle, made)));
    }

    let verbs: Vec<_> = scripting.verbs_named(said).collect();

    of_verbs(&verbs).map(|told| (span, told))
}

fn to_a_function(function: &Function<'_>) -> Goes {
    match function.written {
        Written::Here(span) => Goes::Within(span.clone()),

        Written::In(shared) => Goes::Into {
            path: shared.path.clone(),
            name: shared.name.clone(),
            takes: shared.takes.len(),
        },
    }
}

pub fn goes_from(read: &Read<'_>, offset: usize) -> Option<Goes> {
    let scripting = read.scripting;
    let at = read
        .index_at(offset)
        .filter(|at| read.is_a_name(*at))
        .or_else(|| read.index_ending_at(offset))
        .filter(|at| read.is_a_name(*at))?;

    let said = read.said(at);
    let span = read.code[at].span.clone();

    if let Some(function) = read.function_called_on_what_is_before(at) {
        return Some(to_a_function(&function));
    }

    if let Some(verb) = read.verbs_called_on_what_is_before(at).first() {
        return Some(Goes::To(Entry::Verb(verb.name)));
    }

    if let Some(reached) = reached_at(read, at) {
        return Some(Goes::To(match reached {
            Reached::Member(handle, _) => Entry::Handle(handle.name),
            Reached::Part(part) | Reached::Field(part, _) => Entry::Part(part.name),
        }));
    }

    if at > 0 && read.is_a_dot(at - 1) {
        return None;
    }

    let after_fn = at > 0 && read.sort(at - 1) == Some(Sort::Keyword) && read.said(at - 1) == FN;

    if after_fn {
        return scripting
            .hook_named(said)
            .map(|hook| Goes::To(Entry::Hook(hook)));
    }

    let is_called = read.said(at + 1) == "(";

    if let Some(variable) = read.variable_named(said, span.start).filter(|_| !is_called) {
        return Some(Goes::Within(variable.span.clone()));
    }

    if let Some(function) = read.function_called(at) {
        return Some(to_a_function(&function));
    }

    if said == ME {
        return Some(Goes::To(Entry::Handle(ENTITY)));
    }

    if let Some((handle, _)) = read.made_named(said) {
        return Some(Goes::To(Entry::Handle(handle.name)));
    }

    scripting
        .verbs_named(said)
        .next()
        .map(|verb| Goes::To(Entry::Verb(verb.name)))
}
