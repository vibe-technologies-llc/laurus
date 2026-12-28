use std::{ops::Range, sync::Arc};

use laurus_script::{Sort, Token, is_a_letter_of_a_name};

use super::{KEYWORDS, tokens_in};

const MOST_KEPT: usize = 4096;
const MOST_DEEP: usize = 64;
const MOST_LOOKED: usize = 512;
const MOST_LOOKED_FOR_AN_ANGLE: usize = 64;

const STRUCT: &str = "struct";
const TYPEDEF: &str = "typedef";
const TYPEALIAS: &str = "typealias";
const FUNC: &str = "func";
const STATIC: &str = "static";
const CONST: &str = "const";
const VOID: &str = "void";

const BLOCKS_LEFT_OUT: [&str; 5] = ["enum", "extension", "interface", "namespace", "cbuffer"];
const BEFORE_A_TYPE: [&str; 17] = [
    "static",
    "const",
    "public",
    "private",
    "internal",
    "export",
    "extern",
    "inline",
    "uniform",
    "volatile",
    "precise",
    "groupshared",
    "in",
    "out",
    "inout",
    "override",
    "__exported",
];
const BEGIN_NO_DECLARATION: [&str; 13] = [
    "return", "else", "case", "break", "continue", "discard", "throw", "do", "if", "for", "while",
    "switch", "default",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub span: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    pub named: Named,
    pub of: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub named: Named,
    pub takes: Vec<String>,
    pub gives: Option<String>,
    pub parameters: Vec<Variable>,
    pub body: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Structure {
    pub named: Named,
    pub fields: Vec<Named>,
    pub methods: Vec<Function>,
    pub body: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outline {
    pub functions: Vec<Function>,
    pub structures: Vec<Structure>,
    pub constants: Vec<Named>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Surface {
    pub text: Arc<str>,
    pub outline: Outline,
}

#[derive(Clone)]
pub struct Piece<'a> {
    pub said: &'a str,
    pub span: Range<usize>,
    pub is_a_word: bool,
    past: Option<usize>,
}

#[derive(Clone, Copy)]
enum Within {
    TheText,
    AStructure,
}

struct Reader<'r, 'a> {
    text: &'a str,
    pieces: &'r [Piece<'a>],
    left: usize,
}

pub fn pieces<'a>(text: &'a str, tokens: &[Token]) -> Vec<Piece<'a>> {
    let mut pieces = Vec::new();
    let mut directive_ends = 0;

    for token in tokens {
        let said = &text[token.span.clone()];

        if token.span.start < directive_ends || token.sort == Sort::Remark {
            continue;
        }

        if said.starts_with('#') {
            directive_ends = end_of_the_directive(text, token.span.end);

            continue;
        }

        pieces.push(Piece {
            said,
            span: token.span.clone(),
            is_a_word: !matches!(token.sort, Sort::Text | Sort::Number)
                && said.starts_with(is_a_letter_of_a_name),
            past: None,
        });
    }

    pairs_the_brackets(&mut pieces);
    pieces
}

fn pairs_the_brackets(pieces: &mut [Piece<'_>]) {
    let mut braces = Vec::new();
    let mut brackets: Vec<usize> = Vec::new();

    for at in 0..pieces.len() {
        let said = pieces[at].said;

        match said {
            "(" | "[" => brackets.push(at),

            ")" | "]" => {
                if let Some(opens) = brackets.pop()
                    && closing_of(pieces[opens].said) == said
                {
                    pieces[opens].past = Some(at + 1);
                }
            }

            "{" => {
                brackets.clear();
                braces.push(at);
            }

            "}" => {
                brackets.clear();

                if let Some(opens) = braces.pop() {
                    pieces[opens].past = Some(at + 1);
                }
            }

            ";" => brackets.clear(),
            _ => {}
        }
    }
}

fn end_of_the_directive(text: &str, from: usize) -> usize {
    let mut at = from;

    for line in text[from..].split_inclusive('\n') {
        at += line.len();

        if !line.trim_end().ends_with('\\') {
            break;
        }
    }

    at
}

impl Piece<'_> {
    pub fn is_a_name(&self) -> bool {
        self.is_a_word && !KEYWORDS.contains(&self.said)
    }

    fn named(&self) -> Named {
        Named {
            name: self.said.to_owned(),
            span: self.span.clone(),
        }
    }
}

fn closing_of(opens: &str) -> &'static str {
    match opens {
        "(" => ")",
        _ => "]",
    }
}

fn past_the_bracket(pieces: &[Piece<'_>], opens: usize) -> Option<usize> {
    pieces[opens].past.filter(|past| *past <= pieces.len())
}

fn past_the_angle(pieces: &[Piece<'_>], opens: usize) -> Option<usize> {
    let mut deep = 0_usize;

    for (at, piece) in pieces
        .iter()
        .enumerate()
        .skip(opens)
        .take(MOST_LOOKED_FOR_AN_ANGLE)
    {
        match piece.said {
            "<" => deep += 1,

            ">" => {
                deep = deep.saturating_sub(1);

                if deep == 0 {
                    return Some(at + 1);
                }
            }

            "{" | "}" | ";" => return None,
            _ => {}
        }
    }

    None
}

fn parted<'p, 'a>(pieces: &'p [Piece<'a>]) -> Vec<&'p [Piece<'a>]> {
    let mut parts = Vec::new();
    let mut begins = 0;
    let mut deep = 0_usize;
    let mut is_past_the_name = false;

    for (at, piece) in pieces.iter().enumerate() {
        match piece.said {
            "(" | "[" | "{" => deep += 1,
            ")" | "]" | "}" => deep = deep.saturating_sub(1),
            "<" if !is_past_the_name => deep += 1,
            ">" if !is_past_the_name => deep = deep.saturating_sub(1),
            "=" if deep == 0 => is_past_the_name = true,

            "," if deep == 0 => {
                parts.push(&pieces[begins..at]);
                begins = at + 1;
                is_past_the_name = false;
            }

            _ => {}
        }
    }

    parts.push(&pieces[begins..]);
    parts
}

fn declared<'p, 'a>(part: &'p [Piece<'a>]) -> Option<&'p Piece<'a>> {
    let ends = part
        .iter()
        .position(|piece| matches!(piece.said, "=" | "[" | ":"))
        .unwrap_or(part.len());

    part[..ends].iter().rev().find(|piece| piece.is_a_name())
}

fn skips_what_is_before_a_type(pieces: &[Piece<'_>]) -> usize {
    let mut at = 0;

    while let Some(piece) = pieces.get(at) {
        if piece.said == "[" {
            at = past_the_bracket(pieces, at).unwrap_or(at + 1);
        } else if BEFORE_A_TYPE.contains(&piece.said) {
            at += 1;
        } else {
            break;
        }
    }

    at
}

impl<'a> Reader<'_, 'a> {
    fn keeps(&mut self) -> bool {
        let is_kept = self.left > 0;

        self.left = self.left.saturating_sub(1);
        is_kept
    }

    fn written(&self, pieces: &[Piece<'a>]) -> String {
        let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
            return String::new();
        };

        self.text[first.span.start..last.span.end]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn items(&mut self, range: Range<usize>, within: Within, outline: &mut Outline) {
        let mut at = range.start;

        while at < range.end {
            at = self.item(at..range.end, within, outline).max(at + 1);
        }
    }

    fn item(&mut self, range: Range<usize>, within: Within, outline: &mut Outline) -> usize {
        let pieces = &self.pieces[..range.end];
        let begins = range.start;

        match pieces[begins].said {
            "[" => return past_the_bracket(pieces, begins).unwrap_or(begins + 1),
            "}" | ";" => return begins + 1,
            _ => {}
        }

        let Some(stops) = (begins..range.end)
            .find(|at| matches!(pieces[*at].said, "(" | "=" | ";" | "{" | "}" | STRUCT))
        else {
            return range.end;
        };
        let head = &pieces[begins..stops];

        if head
            .iter()
            .any(|piece| BLOCKS_LEFT_OUT.contains(&piece.said))
        {
            return self.past_a_block(begins..range.end);
        }

        match pieces[stops].said {
            STRUCT => self.structure(stops..range.end, within, outline),
            "(" => self.function(begins..range.end, stops, outline),
            "=" | ";" => self.declaration(begins..range.end, stops, within, outline),
            "{" => past_the_bracket(pieces, stops).unwrap_or(range.end),
            _ => stops + 1,
        }
    }

    fn past_a_block(&self, range: Range<usize>) -> usize {
        let pieces = &self.pieces[..range.end];

        match range
            .clone()
            .find(|at| matches!(pieces[*at].said, "{" | ";"))
        {
            Some(at) if pieces[at].said == "{" => past_the_bracket(pieces, at).unwrap_or(range.end),
            Some(at) => at + 1,
            None => range.end,
        }
    }

    fn structure(&mut self, range: Range<usize>, within: Within, outline: &mut Outline) -> usize {
        let pieces = &self.pieces[..range.end];
        let stops = range.start;
        let opens = range
            .clone()
            .skip(1)
            .take(MOST_LOOKED)
            .find(|at| matches!(pieces[*at].said, "{" | ";" | STRUCT));

        let Some(opens) = opens else {
            return stops + 1;
        };

        match pieces[opens].said {
            ";" => return opens + 1,
            STRUCT => return opens,
            _ => {}
        }

        let past = past_the_bracket(pieces, opens);
        let ends = past.unwrap_or(range.end);
        let name = pieces[stops + 1..opens]
            .first()
            .filter(|piece| piece.is_a_name());

        if let (Within::TheText, Some(name)) = (within, name)
            && self.keeps()
        {
            let mut members = Outline::default();
            let within_the_braces = opens + 1..past.map_or(ends, |past| past - 1);
            let body = pieces[opens].span.start
                ..past.map_or(self.text.len(), |past| pieces[past - 1].span.end);

            self.items(within_the_braces, Within::AStructure, &mut members);

            outline.structures.push(Structure {
                named: name.named(),
                fields: members.constants,
                methods: members.functions,
                body,
            });
        }

        ends
    }

    fn function(&mut self, range: Range<usize>, opens: usize, outline: &mut Outline) -> usize {
        let pieces = &self.pieces[..range.end];
        let begins = range.start;

        let Some(past) = past_the_bracket(pieces, opens) else {
            return opens + 1;
        };

        let head = &pieces[begins..opens];
        let type_begins = skips_what_is_before_a_type(head);

        let is_written_as_func = head
            .get(type_begins)
            .is_some_and(|piece| piece.said == FUNC);
        let mut name_at = head.len();

        if head.last().is_some_and(|piece| piece.said == ">") {
            name_at = head
                .iter()
                .rposition(|piece| piece.said == "<")
                .unwrap_or(0);
        }

        let name = name_at
            .checked_sub(1)
            .filter(|at| *at > type_begins)
            .map(|at| (at, &head[at]))
            .filter(|(at, name)| {
                let before = &head[at - 1];

                name.is_a_name() && (before.is_a_word || matches!(before.said, ">" | "]"))
            });

        let Some((name_at, name)) = name else {
            return opens + 1;
        };

        let after = (past..range.end)
            .take(MOST_LOOKED)
            .find(|at| matches!(pieces[*at].said, "{" | ";" | "}" | "("));
        let (body_opens, ends) = match after {
            Some(at) if pieces[at].said == "{" => {
                (Some(at), past_the_bracket(pieces, at).unwrap_or(range.end))
            }

            Some(at) if pieces[at].said == ";" => (None, at + 1),
            Some(at) => (None, at),
            None => (None, past),
        };

        if !self.keeps() {
            return ends;
        }

        let gives = if is_written_as_func {
            let until = after.unwrap_or(range.end);

            pieces[past..until]
                .windows(2)
                .position(|pair| pair[0].said == "-" && pair[1].said == ">")
                .map(|at| self.written(&pieces[past + at + 2..until]))
        } else {
            Some(self.written(&head[type_begins..name_at]))
        };

        let within_the_brackets = &pieces[opens + 1..past - 1];
        let takes: Vec<&[Piece<'a>]> = parted(within_the_brackets)
            .into_iter()
            .filter(|part| !part.is_empty() && !matches!(part, [only] if only.said == VOID))
            .collect();
        let parameters = takes
            .iter()
            .filter_map(|part| {
                let type_begins = skips_what_is_before_a_type(part);
                let name = declared(part)?;
                let of = part.get(type_begins)?;

                let of = if is_written_as_func {
                    part.iter()
                        .position(|piece| piece.said == ":")
                        .and_then(|at| part.get(at + 1))
                        .unwrap_or(of)
                } else {
                    of
                };

                Some(Variable {
                    named: name.named(),
                    of: of.said.to_owned(),
                })
            })
            .take(MOST_DEEP)
            .collect();

        let body = body_opens.map_or(0..0, |at| {
            let closes = past_the_bracket(pieces, at)
                .map_or(self.text.len(), |past| pieces[past - 1].span.end);

            pieces[at].span.start..closes
        });

        outline.functions.push(Function {
            named: name.named(),
            takes: takes.iter().map(|part| self.written(part)).collect(),
            gives: gives.filter(|gives| !gives.is_empty() && gives != VOID),
            parameters,
            body,
        });

        ends
    }

    fn declaration(
        &mut self,
        range: Range<usize>,
        stops: usize,
        within: Within,
        outline: &mut Outline,
    ) -> usize {
        let pieces = &self.pieces[..range.end];
        let begins = range.start;
        let mut deep = 0_usize;
        let mut ends = range.end;

        for at in stops..range.end {
            match pieces[at].said {
                "{" if deep == 0 && at > 0 && pieces[at - 1].said == ")" => {
                    ends = at;
                    break;
                }

                "(" | "[" | "{" => deep += 1,
                ")" | "]" => deep = deep.saturating_sub(1),

                "}" if deep == 0 => {
                    ends = at;
                    break;
                }

                "}" => deep -= 1,

                ";" if deep == 0 => {
                    ends = at;
                    break;
                }

                _ => {}
            }
        }

        let whole = &pieces[begins..ends];
        let head = &pieces[begins..stops];
        let says = |word: &str| head.iter().any(|piece| piece.said == word);

        let names: Vec<&Piece<'a>> = if says(TYPEDEF) {
            declared(whole).into_iter().collect()
        } else if says(TYPEALIAS) {
            head.iter()
                .skip_while(|piece| piece.said != TYPEALIAS)
                .nth(1)
                .filter(|piece| piece.is_a_name())
                .into_iter()
                .collect()
        } else if matches!(within, Within::AStructure) || says(STATIC) && says(CONST) {
            parted(whole)
                .into_iter()
                .enumerate()
                .filter(|(at, part)| {
                    *at > 0 || part.iter().filter(|piece| piece.is_a_word).count() > 1
                })
                .filter_map(|(_, part)| declared(part))
                .collect()
        } else {
            Vec::new()
        };

        for name in names {
            if self.keeps() {
                outline.constants.push(name.named());
            }
        }

        match pieces.get(ends) {
            Some(piece) if piece.said == ";" => ends + 1,
            _ => ends,
        }
    }
}

impl Outline {
    pub fn of_pieces(text: &str, pieces: &[Piece<'_>]) -> Self {
        let mut outline = Self::default();
        let mut reader = Reader {
            text,
            pieces,
            left: MOST_KEPT,
        };

        reader.items(0..pieces.len(), Within::TheText, &mut outline);
        outline
    }
}

impl Surface {
    pub fn of(text: &str) -> Arc<Self> {
        let pieces = pieces(text, &tokens_in(text));

        Arc::new(Self {
            outline: Outline::of_pieces(text, &pieces),
            text: text.into(),
        })
    }
}

fn declared_local<'p, 'a>(
    pieces: &'p [Piece<'a>],
    at: usize,
) -> Option<(&'p Piece<'a>, &'p Piece<'a>)> {
    let begins_a_statement = at.checked_sub(1).is_none_or(|before| {
        matches!(pieces[before].said, "{" | "}" | ";" | "(" | ")" | "]" | ":")
    });

    if !begins_a_statement {
        return None;
    }

    let mut type_at = at;

    while pieces
        .get(type_at)
        .is_some_and(|piece| BEFORE_A_TYPE.contains(&piece.said))
    {
        type_at += 1;
    }

    let of = pieces
        .get(type_at)
        .filter(|of| of.is_a_word && !BEGIN_NO_DECLARATION.contains(&of.said))?;
    let mut name_at = type_at + 1;

    if pieces.get(name_at).is_some_and(|piece| piece.said == "<") {
        name_at = past_the_angle(pieces, name_at)?;
    }

    if pieces.get(name_at).is_some_and(|piece| piece.said == "[") {
        name_at = past_the_bracket(pieces, name_at)?;
    }

    let name = pieces.get(name_at).filter(|name| name.is_a_name())?;

    pieces
        .get(name_at + 1)
        .is_some_and(|next| matches!(next.said, "=" | ";" | "," | "[" | ":"))
        .then_some((of, name))
}

struct Declaring<'a> {
    of: &'a str,
    deep: usize,
}

pub fn locals_at(pieces: &[Piece<'_>], body: &Range<usize>, offset: usize) -> Vec<Variable> {
    let from = pieces.partition_point(|piece| piece.span.start < body.start);
    let mut locals: Vec<Variable> = Vec::new();
    let mut scopes: Vec<usize> = Vec::new();
    let mut deeper = 0_usize;
    let mut declaring: Option<Declaring<'_>> = None;

    for (at, piece) in pieces.iter().enumerate().skip(from) {
        if piece.span.start > offset || piece.span.start >= body.end {
            break;
        }

        let is_of_a_value =
            piece.said == "{" && at > 0 && matches!(pieces[at - 1].said, "=" | "{" | ",");
        let is_in_brackets = declaring
            .as_ref()
            .is_some_and(|declaring| declaring.deep > 0);

        match piece.said {
            "(" | "[" => {
                if let Some(declaring) = &mut declaring {
                    declaring.deep += 1;
                }
            }

            "{" if is_of_a_value || is_in_brackets => {
                if let Some(declaring) = &mut declaring {
                    declaring.deep += 1;
                }
            }

            ")" | "]" | "}" if is_in_brackets => {
                if let Some(declaring) = &mut declaring {
                    declaring.deep -= 1;
                }
            }

            "{" => {
                declaring = None;

                if scopes.len() < MOST_DEEP {
                    scopes.push(locals.len());
                } else {
                    deeper += 1;
                }
            }

            "}" => {
                declaring = None;

                if deeper > 0 {
                    deeper -= 1;
                } else {
                    locals.truncate(scopes.pop().unwrap_or(0));
                }
            }

            ")" | ";" => declaring = None,

            "," => {
                if let Some(declaring) = declaring.as_ref().filter(|declaring| declaring.deep == 0)
                    && let (Some(name), Some(next)) = (pieces.get(at + 1), pieces.get(at + 2))
                    && name.is_a_name()
                    && matches!(next.said, "=" | ";" | "," | "[")
                    && name.span.start <= offset
                    && locals.len() < MOST_KEPT
                {
                    locals.push(Variable {
                        named: name.named(),
                        of: declaring.of.to_owned(),
                    });
                }
            }

            _ => {}
        }

        if let Some((of, name)) = declared_local(pieces, at)
            && name.span.start <= offset
            && locals.len() < MOST_KEPT
        {
            locals.push(Variable {
                named: name.named(),
                of: of.said.to_owned(),
            });
            declaring = Some(Declaring {
                of: of.said,
                deep: 0,
            });
        }
    }

    locals
}
