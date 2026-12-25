use std::{collections::BTreeSet, ops::Range, path::PathBuf};

use laurus_scene::{Field, Kind, Registered};

use crate::{
    defined::{Defined, Defines, defined_in},
    handle::{Handle, Member, Way},
    outline::{THIS, of_what_they_are_called_on, taken_by},
    scripting::Scripting,
    token::{ME, Sort, Token, is_a_letter_of_a_name},
    verb::{Gives, Takes, Verb},
};

const DEEPEST: usize = 8;
const ENTITY: &str = "entity";
const VECTOR: &str = "vector";
const DOTS: [&str; 2] = [".", "?."];
const OPENS: [&str; 2] = ["{", "${"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Entity,
    Vector,
    Part(&'static str),
    List(Gives),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shared {
    pub file: String,
    pub path: PathBuf,
    pub name: String,
    pub takes: Vec<String>,
    pub is_of_what_it_is_called_on: bool,
}

pub enum Reached<'a> {
    Member(&'a Handle, &'a Member),
    Part(&'a Registered),
    Field(&'a Registered, &'a Field),
}

pub struct Lexed {
    pub all: Vec<Token>,
    pub code: Vec<Token>,
    pub defined: Vec<Defined>,
    called_on: BTreeSet<usize>,
}

pub struct Read<'a> {
    pub scripting: &'a Scripting,
    pub source: &'a str,
    pub all: &'a [Token],
    pub code: &'a [Token],
    pub defined: &'a [Defined],
    called_on: &'a BTreeSet<usize>,
    pub shared: &'a [Shared],
}

pub struct Function<'a> {
    pub name: &'a str,
    pub takes: Vec<String>,
    pub is_of_what_it_is_called_on: bool,
    pub written: Written<'a>,
}

pub enum Written<'a> {
    Here(&'a Range<usize>),
    In(&'a Shared),
}

impl Function<'_> {
    pub fn home(&self) -> String {
        match &self.written {
            Written::Here(_) => "this file".to_owned(),
            Written::In(shared) => shared.file.clone(),
        }
    }
}

pub const fn of_gives(gives: Gives) -> Option<Of> {
    match gives {
        Gives::Entity => Some(Of::Entity),
        Gives::Vector => Some(Of::Vector),
        Gives::OrNothing(gives) => of_gives(*gives),
        Gives::List(each) => Some(Of::List(*each)),
        _ => None,
    }
}

const fn of_takes(takes: Takes) -> Option<Of> {
    match takes {
        Takes::Entity | Takes::EntityOrNothing => Some(Of::Entity),
        Takes::Vector => Some(Of::Vector),
        _ => None,
    }
}

const fn of_kind(kind: Kind) -> Option<Of> {
    match kind {
        Kind::Place | Kind::Turn | Kind::Size | Kind::Colour | Kind::Channels { .. } => {
            Some(Of::Vector)
        }

        _ => None,
    }
}

pub fn word_before(source: &str, caret: usize) -> usize {
    source[..caret]
        .char_indices()
        .rev()
        .take_while(|(_, letter)| is_a_letter_of_a_name(*letter))
        .last()
        .map_or(caret, |(at, _)| at)
}

impl Lexed {
    pub fn of(scripting: &Scripting, source: &str) -> Self {
        let all = scripting.tokens_of(source);
        let defined = defined_in(source);
        let code: Vec<Token> = all
            .iter()
            .filter(|token| token.sort != Sort::Remark)
            .cloned()
            .collect();

        Self {
            called_on: of_what_they_are_called_on(source, &code, &defined),
            all,
            code,
            defined,
        }
    }
}

impl Lexed {
    pub const fn of_tokens(all: Vec<Token>) -> Self {
        Self {
            all,
            code: Vec::new(),
            defined: Vec::new(),
            called_on: BTreeSet::new(),
        }
    }
}

impl<'a> Read<'a> {
    pub const fn of(
        scripting: &'a Scripting,
        source: &'a str,
        lexed: &'a Lexed,
        shared: &'a [Shared],
    ) -> Self {
        Self {
            scripting,
            source,
            all: lexed.all.as_slice(),
            code: lexed.code.as_slice(),
            defined: lexed.defined.as_slice(),
            called_on: &lexed.called_on,
            shared,
        }
    }

    pub fn said(&self, at: usize) -> &'a str {
        self.code
            .get(at)
            .map_or("", |token| &self.source[token.span.clone()])
    }

    pub fn sort(&self, at: usize) -> Option<Sort> {
        self.code.get(at).map(|token| token.sort)
    }

    pub fn is_a_name(&self, at: usize) -> bool {
        matches!(
            self.sort(at),
            Some(Sort::Name | Sort::Verb | Sort::Handle | Sort::Part | Sort::Hook)
        )
    }

    pub fn is_a_dot(&self, at: usize) -> bool {
        self.sort(at) == Some(Sort::Operator) && DOTS.contains(&self.said(at))
    }

    pub fn index_at(&self, offset: usize) -> Option<usize> {
        self.code
            .iter()
            .position(|token| token.span.contains(&offset))
    }

    pub fn index_ending_at(&self, offset: usize) -> Option<usize> {
        self.code
            .iter()
            .position(|token| token.span.start < offset && offset <= token.span.end)
    }

    pub fn last_before(&self, offset: usize) -> Option<usize> {
        self.code.iter().rposition(|token| token.span.end <= offset)
    }

    pub fn is_in_words(&self, offset: usize) -> bool {
        self.all.iter().any(|token| {
            let reaches_the_end =
                token.sort == Sort::Remark && self.source[token.span.clone()].starts_with("//");
            let within = token.span.start < offset
                && (offset < token.span.end || reaches_the_end && offset == token.span.end);

            within && matches!(token.sort, Sort::Text | Sort::Remark)
        })
    }

    pub fn depth_at(&self, offset: usize) -> usize {
        self.code
            .iter()
            .take_while(|token| token.span.end <= offset)
            .filter(|token| token.sort == Sort::Punctuation)
            .fold(0, |deep: usize, token| {
                let said = &self.source[token.span.clone()];

                if OPENS.contains(&said) {
                    deep + 1
                } else if said == "}" {
                    deep.saturating_sub(1)
                } else {
                    deep
                }
            })
    }

    pub fn opening_of(&self, closes: usize) -> Option<usize> {
        let (opens, shuts) = match self.said(closes) {
            ")" => ("(", ")"),
            "]" => ("[", "]"),
            "}" => ("{", "}"),
            _ => return None,
        };
        let mut deep = 0_usize;

        for at in (0..=closes).rev() {
            if self.sort(at) != Some(Sort::Punctuation) {
                continue;
            }

            let said = self.said(at);

            if said == shuts {
                deep += 1;
            } else if said == opens || opens == "{" && said == "${" {
                deep -= 1;

                if deep == 0 {
                    return Some(at);
                }
            }
        }

        None
    }

    pub fn functions(&self) -> impl Iterator<Item = (&Defined, usize, &Range<usize>)> {
        self.defined
            .iter()
            .filter_map(|defined| match &defined.what {
                Defines::Function { takes, body } => Some((defined, *takes, body)),
                Defines::Variable => None,
            })
    }

    pub fn functions_reached(&self) -> impl Iterator<Item = Function<'a>> {
        let (defined, called_on) = (self.defined, self.called_on);
        let own = defined
            .iter()
            .filter(|defined| defined.what != Defines::Variable);
        let has_its_own = move |shared: &Shared| {
            defined.iter().any(|defined| {
                defined.name == shared.name
                    && matches!(defined.what, Defines::Function { takes, .. } if takes == shared.takes.len())
            })
        };

        own.map(move |function| Function {
            name: &function.name,
            takes: taken_by(defined, function),
            is_of_what_it_is_called_on: called_on.contains(&function.span.start),
            written: Written::Here(&function.span),
        })
        .chain(
            self.shared
                .iter()
                .filter(move |shared| !has_its_own(shared))
                .map(|shared| Function {
                    name: &shared.name,
                    takes: shared.takes.clone(),
                    is_of_what_it_is_called_on: shared.is_of_what_it_is_called_on,
                    written: Written::In(shared),
                }),
        )
    }

    pub fn given_at(&self, called: usize) -> Option<usize> {
        if self.said(called + 1) != "(" {
            return None;
        }

        let mut deep = 0_usize;
        let mut given = 0;
        let mut is_begun = false;

        for at in called + 2..self.code.len() {
            match self.said(at) {
                ")" if deep == 0 => break,
                ";" if deep == 0 => return None,
                "," if deep == 0 => is_begun = false,

                said => {
                    given += usize::from(!is_begun);
                    is_begun = true;

                    match said {
                        "(" | "[" | "{" | "${" => deep += 1,
                        ")" | "]" | "}" => deep = deep.saturating_sub(1),
                        _ => {}
                    }
                }
            }
        }

        Some(given)
    }

    pub fn function_called(&self, at: usize) -> Option<Function<'a>> {
        let name = self.said(at);
        let given = self.given_at(at);
        let mut named: Vec<Function<'a>> = self
            .functions_reached()
            .filter(|function| function.name == name)
            .collect();

        let place = named
            .iter()
            .position(|function| Some(function.takes.len()) == given)
            .unwrap_or(0);

        (place < named.len()).then(|| named.swap_remove(place))
    }

    pub fn function_called_on_what_is_before(&self, at: usize) -> Option<Function<'a>> {
        let dot = at.checked_sub(1).filter(|dot| self.is_a_dot(*dot))?;
        let given = self.given_at(at)?;
        let function = self.function_called(at)?;

        let takes_as_many = function.takes.len() == given;
        let is_a_member = || {
            self.of_what_is_before(dot)
                .is_some_and(|of| self.reached(of, self.said(at)).is_some())
        };
        let is_a_verb = || {
            self.verbs_called_on_what_is_before(at)
                .iter()
                .any(|verb| verb.takes.len() == given + 1)
        };

        (takes_as_many || !is_a_member() && !is_a_verb()).then_some(function)
    }

    pub fn verbs_by_a_dot(&self, of: Option<Of>, name: &str) -> Vec<&'a Verb> {
        let of = of.unwrap_or(Of::Entity);
        let is_a_method = matches!(
            self.reached(of, name),
            Some(Reached::Member(_, member)) if member.way == Way::Called
        );

        if is_a_method {
            return Vec::new();
        }

        let taken_by_scripts: Vec<usize> = self
            .functions_reached()
            .filter(|function| function.name == name)
            .map(|function| function.takes.len())
            .collect();

        self.scripting
            .verbs
            .iter()
            .filter(|verb| verb.name == name)
            .filter(|verb| {
                verb.takes.split_first().is_some_and(|((_, first), rest)| {
                    of_takes(*first) == Some(of) && !taken_by_scripts.contains(&rest.len())
                })
            })
            .collect()
    }

    pub fn verbs_called_on_what_is_before(&self, at: usize) -> Vec<&'a Verb> {
        let Some(dot) = at.checked_sub(1).filter(|dot| self.is_a_dot(*dot)) else {
            return Vec::new();
        };
        let of = self.of_what_is_before(dot);
        let name = self.said(at);
        let is_read =
            || self.said(at + 1) != "(" && of.is_some_and(|of| self.reached(of, name).is_some());

        if is_read() {
            return Vec::new();
        }

        self.verbs_by_a_dot(of, name)
    }

    pub fn function_around(&self, offset: usize) -> Option<&Defined> {
        self.functions()
            .find(|(defined, _, body)| (defined.span.start..body.end).contains(&offset))
            .map(|(defined, _, _)| defined)
    }

    pub fn function_named(&self, name: &str) -> Option<&Defined> {
        self.functions()
            .find(|(defined, _, _)| defined.name == name)
            .map(|(defined, _, _)| defined)
    }

    fn is_seen_from(&self, defined: &Defined, offset: usize) -> bool {
        let around = self.function_around(offset).map(|around| &around.span);
        let home = self
            .function_around(defined.span.start)
            .map(|home| &home.span);

        defined.span.start < offset && (home.is_none() || home == around)
    }

    pub fn variables_seen_from(&self, offset: usize) -> impl Iterator<Item = &Defined> {
        self.defined.iter().filter(move |defined| {
            defined.what == Defines::Variable && self.is_seen_from(defined, offset)
        })
    }

    pub fn variable_named(&self, name: &str, offset: usize) -> Option<&Defined> {
        self.variables_seen_from(offset)
            .filter(|defined| defined.name == name)
            .last()
    }

    fn taken_by_a_hook(&self, variable: &Defined) -> Option<Takes> {
        let around = self.function_around(variable.span.start)?;
        let Defines::Function { body, .. } = &around.what else {
            return None;
        };

        if variable.span.start >= body.start {
            return None;
        }

        let hook = self.scripting.hook_named(&around.name)?;
        let index = self
            .defined
            .iter()
            .filter(|defined| {
                defined.what == Defines::Variable
                    && defined.span.start > around.span.start
                    && defined.span.start < variable.span.start
            })
            .count();

        hook.takes().get(index).map(|(_, takes)| *takes)
    }

    fn first_value_of(&self, variable: &Defined, deep: usize) -> Option<Of> {
        let named = self
            .code
            .iter()
            .position(|token| token.span == variable.span)?;

        if self.said(named + 1) != "=" {
            return None;
        }

        let mut within = 0_usize;
        let mut end = self.code.len();

        for at in named + 2..self.code.len() {
            match self.said(at) {
                "(" | "[" | "{" | "${" => within += 1,

                ")" | "]" | "}" if within == 0 => {
                    end = at;
                    break;
                }

                ")" | "]" | "}" => within -= 1,

                ";" if within == 0 => {
                    end = at;
                    break;
                }

                _ => {}
            }
        }

        self.of_end(end.checked_sub(1)?, deep)
    }

    fn handle(&self, name: &str) -> Option<&'a Handle> {
        self.scripting.handle_named(name)
    }

    pub fn reached(&self, of: Of, name: &str) -> Option<Reached<'a>> {
        let member_of = |handle: &str| {
            let handle = self.handle(handle)?;
            let member = handle.members.iter().find(|member| {
                member.name == name
                    && matches!(member.way, Way::Read | Way::ReadAndSet | Way::Called)
            })?;

            Some(Reached::Member(handle, member))
        };

        match of {
            Of::Entity => self
                .scripting
                .part_named(name)
                .map(Reached::Part)
                .or_else(|| member_of(ENTITY)),
            Of::Vector => member_of(VECTOR),
            Of::List(_) => None,

            Of::Part(part) => {
                let part = self.scripting.part_named(part)?;
                let field = part.fields.iter().find(|field| field.name == name)?;

                Some(Reached::Field(part, field))
            }
        }
    }

    fn of_reached(reached: &Reached<'_>) -> Option<Of> {
        match reached {
            Reached::Member(_, member) => of_gives(member.gives),
            Reached::Part(part) => Some(Of::Part(part.name)),
            Reached::Field(_, field) => of_kind(field.kind),
        }
    }

    pub fn made_named(&self, name: &str) -> Option<(&'a Handle, &'a Member)> {
        self.scripting.handles.iter().find_map(|handle| {
            handle
                .members
                .iter()
                .find(|member| member.way == Way::Made && member.name == name)
                .map(|member| (handle, member))
        })
    }

    pub fn of_end(&self, at: usize, deep: usize) -> Option<Of> {
        let deep = deep.checked_sub(1)?;
        let said = self.said(at);

        if said == ME || said == THIS {
            return Some(Of::Entity);
        }

        if said == ")" {
            let opens = self.opening_of(at)?;
            let called = opens.checked_sub(1)?;
            let name = self.said(called);

            if called > 0 && self.is_a_dot(called - 1) {
                let object = self.of_end(called.checked_sub(2)?, deep);

                return match object.and_then(|object| self.reached(object, name)) {
                    Some(reached) => Self::of_reached(&reached),
                    None => of_gives(self.verbs_by_a_dot(object, name).first()?.gives),
                };
            }

            return match self.made_named(name) {
                Some((_, made)) => of_gives(made.gives),
                None => of_gives(self.scripting.verbs_named(name).next()?.gives),
            };
        }

        if said == "]" {
            let opens = self.opening_of(at)?;

            return match self.of_end(opens.checked_sub(1)?, deep)? {
                Of::List(each) => of_gives(each),
                _ => None,
            };
        }

        if !self.is_a_name(at) {
            return None;
        }

        if at > 0 && self.is_a_dot(at - 1) {
            let object = self.of_end(at.checked_sub(2)?, deep)?;

            return self
                .reached(object, said)
                .and_then(|reached| Self::of_reached(&reached));
        }

        let offset = self.code.get(at)?.span.start;
        let variable = self.variable_named(said, offset)?;

        match self.taken_by_a_hook(variable) {
            Some(takes) => of_takes(takes),
            None => self.first_value_of(variable, deep),
        }
    }

    pub fn of_what_is_before(&self, dot: usize) -> Option<Of> {
        self.of_end(dot.checked_sub(1)?, DEEPEST)
    }
}
