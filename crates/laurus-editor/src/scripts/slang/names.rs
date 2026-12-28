use std::{ops::Range, path::PathBuf, sync::Arc};

use laurus_script::{Sort, Token, offered::Hint};

use super::{
    Belongs, Word,
    outline::{Function, Outline, Piece, Surface, Variable, locals_at, pieces},
    words,
};
use crate::scripts::told::Goes;

const PROPERTIES: &str = "Properties";
const MOST_ARGUMENTS_LOOKED_THROUGH: usize = 512;
const OF_THIS_FILE: &str = "A function of this file";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub path: PathBuf,
    pub file: String,
    pub surface: Arc<Surface>,
}

struct Source<'a> {
    of: Option<&'a Imported>,
    outline: &'a Outline,
}

struct Reading<'a> {
    pieces: Vec<Piece<'a>>,
    outline: Outline,
    imported: &'a [Imported],
}

struct Call {
    callee: usize,
    argument: usize,
}

struct Signature {
    takes: Vec<String>,
    gives: Option<String>,
    says: String,
}

impl<'a> Reading<'a> {
    fn of(text: &'a str, tokens: &[Token], imported: &'a [Imported]) -> Self {
        let pieces = pieces(text, tokens);
        let outline = Outline::of_pieces(text, &pieces);

        Self {
            pieces,
            outline,
            imported,
        }
    }

    fn said(&self, at: usize) -> &'a str {
        self.pieces.get(at).map_or("", |piece| piece.said)
    }

    fn sources(&self) -> impl Iterator<Item = Source<'_>> {
        let here = Source {
            of: None,
            outline: &self.outline,
        };
        let there = self.imported.iter().map(|imported| Source {
            of: Some(imported),
            outline: &imported.surface.outline,
        });

        [here].into_iter().chain(there)
    }

    fn functions(&self) -> impl Iterator<Item = &Function> {
        let of_structures = self
            .outline
            .structures
            .iter()
            .flat_map(|structure| &structure.methods);

        self.outline.functions.iter().chain(of_structures)
    }

    fn function_around(&self, offset: usize) -> Option<&Function> {
        self.functions().find(|function| {
            let ends = function
                .parameters
                .last()
                .map_or(0, |last| last.named.span.end)
                .max(function.body.end);

            (function.named.span.start..=ends).contains(&offset)
        })
    }

    fn variable(&self, name: &str, offset: usize) -> Option<Variable> {
        let function = self.function_around(offset)?;

        locals_at(&self.pieces, &function.body, offset)
            .into_iter()
            .rev()
            .chain(function.parameters.iter().rev().cloned())
            .find(|variable| variable.named.name == name)
    }

    fn structure_around(&self, offset: usize) -> Option<&super::outline::Structure> {
        self.outline
            .structures
            .iter()
            .find(|structure| structure.body.contains(&offset))
    }

    fn of_the_properties(&self, at: usize) -> Option<(Source<'_>, &super::outline::Structure)> {
        let object = at.checked_sub(2)?;

        if self.said(at - 1) != "." || object > 0 && self.said(object - 1) == "." {
            return None;
        }

        let offset = self.pieces[object].span.start;
        let is_of_the_properties = self
            .variable(self.said(object), offset)
            .is_some_and(|variable| variable.of == PROPERTIES);

        if !is_of_the_properties {
            return None;
        }

        self.sources().find_map(|source| {
            let outline = source.outline;

            outline
                .structures
                .iter()
                .find(|structure| structure.named.name == PROPERTIES)
                .map(|structure| (source, structure))
        })
    }

    fn call_around(&self, caret: usize) -> Option<Call> {
        let before = self
            .pieces
            .partition_point(|piece| piece.span.start < caret);
        let mut deep = 0_usize;
        let mut argument = 0;

        for at in (0..before).rev() {
            match self.said(at) {
                ")" | "]" | "}" => deep += 1,
                "(" | "[" | "{" if deep > 0 => deep -= 1,

                "(" => {
                    let callee = at.checked_sub(1)?;

                    return self.pieces[callee]
                        .is_a_name()
                        .then_some(Call { callee, argument });
                }

                "," if deep == 0 => argument += 1,
                "[" | "{" | ";" if deep == 0 => return None,
                _ => {}
            }
        }

        None
    }

    fn given_to(&self, callee: usize) -> usize {
        let opens = callee + 1;
        let mut deep = 0_usize;
        let mut commas = 0;

        if self.said(opens + 1) == ")" {
            return 0;
        }

        for at in (opens + 1..self.pieces.len()).take(MOST_ARGUMENTS_LOOKED_THROUGH) {
            match self.said(at) {
                "(" | "[" | "{" => deep += 1,
                ")" | "]" | "}" | ";" if deep == 0 => break,
                ")" | "]" | "}" => deep -= 1,
                "," if deep == 0 => commas += 1,
                _ => {}
            }
        }

        commas + 1
    }

    fn signatures(&self, call: &Call) -> Vec<Signature> {
        let name = self.said(call.callee);
        let offset = self.pieces[call.callee].span.start;
        let is_a_member = call.callee > 0 && self.said(call.callee - 1) == ".";
        let is_a_mark = call.callee > 0 && self.said(call.callee - 1) == "[";

        let of_the_file = |functions: &[Function], says: &str| -> Vec<Signature> {
            functions
                .iter()
                .filter(|function| function.named.name == name)
                .map(|function| Signature {
                    takes: function.takes.clone(),
                    gives: function.gives.clone(),
                    says: says.to_owned(),
                })
                .collect()
        };

        let found = if is_a_member {
            self.of_the_properties(call.callee)
                .map(|(_, structure)| of_the_file(&structure.methods, "A method of Properties"))
        } else {
            let of_the_structure = self
                .structure_around(offset)
                .map(|structure| of_the_file(&structure.methods, "A method of this struct"))
                .filter(|found| !found.is_empty());

            of_the_structure.or_else(|| {
                self.sources()
                    .map(|source| {
                        let says = source.of.map_or_else(
                            || OF_THIS_FILE.to_owned(),
                            |imported| format!("A function of {}", imported.file),
                        );

                        of_the_file(&source.outline.functions, &says)
                    })
                    .find(|found| !found.is_empty())
            })
        };

        if let Some(found) = found.filter(|found| !found.is_empty()) {
            return found;
        }

        words()
            .filter(|word| word.name == name)
            .filter(|word| match word.belongs {
                Belongs::To(_) => is_a_member,
                Belongs::AsAMark => is_a_mark,
                Belongs::Alone => !is_a_member && !is_a_mark,
            })
            .filter_map(signature_of)
            .collect()
    }

    fn declares_at(&self, span: &Range<usize>) -> bool {
        let is_it = |function: &Function| function.named.span == *span;

        self.outline.functions.iter().any(is_it)
            || self
                .outline
                .constants
                .iter()
                .any(|named| named.span == *span)
            || self.outline.structures.iter().any(|structure| {
                structure.named.span == *span
                    || structure.methods.iter().any(is_it)
                    || structure.fields.iter().any(|named| named.span == *span)
            })
    }

    fn name_at(&self, offset: usize) -> Option<usize> {
        let holds = |piece: &Piece<'_>| piece.is_a_name() && piece.span.contains(&offset);
        let ends = |piece: &Piece<'_>| piece.is_a_name() && piece.span.end == offset;

        self.pieces
            .iter()
            .position(holds)
            .or_else(|| self.pieces.iter().position(ends))
    }

    fn overload<'f>(
        &self,
        functions: &'f [Function],
        name: &str,
        given: usize,
    ) -> Option<&'f Function> {
        let named = || {
            functions
                .iter()
                .filter(|function| function.named.name == name)
        };

        named()
            .find(|function| function.takes.len() == given)
            .or_else(|| named().find(|function| function.takes.len() > given))
            .or_else(|| named().next())
    }
}

fn to(source: &Source<'_>, span: &Range<usize>) -> Goes {
    match source.of {
        None => Goes::Within(span.clone()),

        Some(imported) => Goes::At {
            path: imported.path.clone(),
            span: span.clone(),
        },
    }
}

fn signature_of(word: &Word) -> Option<Signature> {
    let opened = format!("{}(", word.name);
    let at = word.written.find(&opened)?;
    let prefix = word.written[..at].trim();

    if prefix.contains(char::is_whitespace) {
        return None;
    }

    let mut deep = 0_usize;
    let mut takes = Vec::new();
    let mut begins = at + opened.len();

    for (letter_at, letter) in word.written.char_indices().skip(begins) {
        match letter {
            '(' | '[' => deep += 1,
            ']' => deep = deep.saturating_sub(1),
            ')' if deep > 0 => deep -= 1,

            ',' | ')' if deep == 0 => {
                let taken = word.written[begins..letter_at].trim();

                if !taken.is_empty() {
                    takes.push(taken.to_owned());
                }

                begins = letter_at + 1;

                if letter == ')' {
                    break;
                }
            }

            _ => {}
        }
    }

    Some(Signature {
        takes,
        gives: (!matches!(prefix, "" | "[")).then(|| prefix.to_owned()),
        says: word.says.to_owned(),
    })
}

fn is_in_words(text: &str, tokens: &[Token], caret: usize) -> bool {
    tokens.iter().any(|token| {
        let said = &text[token.span.clone()];
        let is_left_open = match token.sort {
            Sort::Remark => said.starts_with("//") || !said.ends_with("*/"),
            Sort::Text => said.len() < 2 || !said.ends_with('"'),
            _ => return false,
        };

        token.span.start < caret
            && (caret < token.span.end || is_left_open && caret == token.span.end)
    })
}

pub fn hint_at(text: &str, tokens: &[Token], caret: usize, imported: &[Imported]) -> Option<Hint> {
    let caret = text.floor_char_boundary(caret);

    if is_in_words(text, tokens, caret) {
        return None;
    }

    let reading = Reading::of(text, tokens, imported);
    let call = reading.call_around(caret)?;

    if reading.declares_at(&reading.pieces[call.callee].span) {
        return None;
    }

    let mut signatures = reading.signatures(&call);

    let chosen = signatures
        .iter()
        .position(|signature| signature.takes.len() > call.argument)
        .or_else(|| {
            signatures
                .iter()
                .position(|signature| signature.takes.is_empty() && call.argument == 0)
        })
        .unwrap_or(0);

    if signatures.is_empty() {
        return None;
    }

    let signature = signatures.swap_remove(chosen);

    Some(Hint {
        name: reading.said(call.callee).to_owned(),
        takes: signature.takes,
        gives: signature.gives,
        argument: call.argument,
        says: signature.says,
    })
}

pub fn goes_from(
    text: &str,
    tokens: &[Token],
    offset: usize,
    imported: &[Imported],
) -> Option<Goes> {
    let reading = Reading::of(text, tokens, imported);
    let at = reading.name_at(offset)?;

    let name = reading.said(at);
    let span = reading.pieces[at].span.clone();
    let is_called = reading.said(at + 1) == "(";
    let given = if is_called { reading.given_to(at) } else { 0 };

    if reading.declares_at(&span) {
        return Some(Goes::Within(span));
    }

    if at > 0 && reading.said(at - 1) == "." {
        let (source, structure) = reading.of_the_properties(at)?;

        if let Some(method) = reading.overload(&structure.methods, name, given) {
            return Some(to(&source, &method.named.span));
        }

        let field = structure.fields.iter().find(|field| field.name == name)?;

        return Some(to(&source, &field.span));
    }

    let around = reading.structure_around(span.start);

    if is_called {
        if let Some(method) =
            around.and_then(|structure| reading.overload(&structure.methods, name, given))
        {
            return Some(Goes::Within(method.named.span.clone()));
        }
    } else {
        if let Some(variable) = reading.variable(name, span.start) {
            return Some(Goes::Within(variable.named.span));
        }

        if let Some(field) =
            around.and_then(|structure| structure.fields.iter().find(|field| field.name == name))
        {
            return Some(Goes::Within(field.span.clone()));
        }
    }

    reading.sources().find_map(|source| {
        let outline = source.outline;

        let function = reading
            .overload(&outline.functions, name, given)
            .map(|function| &function.named.span);
        let structure = outline
            .structures
            .iter()
            .find(|structure| structure.named.name == name)
            .map(|structure| &structure.named.span);
        let constant = outline
            .constants
            .iter()
            .find(|constant| constant.name == name)
            .map(|constant| &constant.span);

        let found = if is_called {
            function.or(structure)
        } else {
            constant.or(structure).or(function)
        };

        found.map(|span| to(&source, span))
    })
}

#[cfg(test)]
mod tests;
