use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use super::{
    Frame, Made, Stop, Teller,
    properties::node_name_of,
    values::{soft, surface_field, widest},
};
use crate::{
    id::Id,
    nodes::{
        Carries, GIVES, Node, Said, Sort, TAKES, TEXT, may_name_what_is_taken,
        told::called,
        untold::{
            report::{NotUntold, Why},
            shelf::Page,
            terms::{Term, Ty, Worn},
            text::{Fragment, Piece, Renames, dedented, is_after_a_dot, is_name, spliced},
            tree::{Expr, Of, Span},
        },
    },
};

const OWN: &str = "Own";
const MODIFIERS: [&str; 7] = [
    "public", "internal", "private", "static", "const", "export", "precise",
];

fn gives_of(ty: &Ty) -> Option<Carries> {
    ty.carries()
        .filter(|carries| !matches!(carries, Carries::Picture | Carries::Sides))
        .map(|carries| {
            if carries == Carries::Switch {
                Carries::Number
            } else {
                carries
            }
        })
}

impl Teller<'_> {
    pub fn kind_of(&self, frame: &Frame, expr: &Expr) -> Ty {
        match &expr.is {
            Of::Number {
                is_whole,
                is_unsigned,
                is_half,
                ..
            } => match (is_half, is_whole, is_unsigned) {
                (true, ..) => Ty::Half(1),
                (_, true, true) => Ty::Uint(1),
                (_, true, false) => Ty::Int(1),
                _ => Ty::Float(1),
            },

            Of::Flag(_) => Ty::Bool(1),

            Of::Name(name) => frame
                .local(name)
                .map(|local| local.ty.clone())
                .or_else(|| {
                    let at = self.shelf.constants.get(name)?;

                    Some(Ty::named(
                        &self.shelf.pages[at.page].tree.constants[at.nth].of,
                    ))
                })
                .unwrap_or(match &**name {
                    "place" => Ty::Place,
                    "my" => Ty::Properties,
                    _ => Ty::Unknown,
                }),

            Of::Member(of, part) => self.kind_of_a_part(frame, &self.kind_of(frame, of), part),

            Of::Index(of, _) => match self.kind_of(frame, of) {
                Ty::Float(width) if width > 1 => Ty::Float(1),
                Ty::Int(width) if width > 1 => Ty::Int(1),
                Ty::Uint(width) if width > 1 => Ty::Uint(1),
                _ => Ty::Unknown,
            },

            Of::Call(called, arguments) => self.kind_of_a_call(frame, called, arguments),
            Of::Many { of, .. } => Ty::named(of),

            Of::Unary(way, of) => {
                let ty = self.kind_of(frame, of);

                match (&**way, ty.width()) {
                    ("!", Some(width)) => Ty::Bool(width),
                    _ => ty,
                }
            }

            Of::Cast(of, _) => Ty::named(of),

            Of::Binary(way, left, right) => {
                let (a, b) = (self.kind_of(frame, left), self.kind_of(frame, right));

                let ty = widest(&a, &b).unwrap_or(Ty::Unknown);

                match (&**way, ty.width()) {
                    ("==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||", Some(width)) => {
                        Ty::Bool(width)
                    }

                    ("<<" | ">>", _) => a,
                    _ => ty,
                }
            }

            Of::Choice(_, then, otherwise) => {
                widest(&self.kind_of(frame, then), &self.kind_of(frame, otherwise))
                    .unwrap_or_else(|| self.kind_of(frame, then))
            }

            Of::Assigns(_, into, _) => self.kind_of(frame, into),
        }
    }

    fn kind_of_a_part(&self, frame: &Frame, of: &Ty, part: &str) -> Ty {
        match of {
            Ty::Float(_) => Ty::Float(part.len() as u8),
            Ty::Int(_) => Ty::Int(part.len() as u8),
            Ty::Uint(_) => Ty::Uint(part.len() as u8),
            Ty::Bool(_) => Ty::Bool(part.len() as u8),
            Ty::Half(_) => Ty::Half(part.len() as u8),
            Ty::Surface => surface_field(part).map_or_else(
                || {
                    if part == "grainAlong" {
                        Ty::Float(3)
                    } else {
                        Ty::Unknown
                    }
                },
                |(_, ty)| ty,
            ),
            Ty::Struct(name) => self
                .shelf
                .structure(name)
                .and_then(|found| found.fields.iter().find(|field| &*field.name == part))
                .map_or(Ty::Unknown, |field| Ty::named(&field.of)),
            Ty::Properties => frame.properties.get(part).map_or(Ty::Unknown, Term::ty),
            Ty::Place => match part {
                "spot" => Ty::Spot,
                "world" | "normal" | "tangent" | "bitangent" | "fromTheEye" => Ty::Float(3),
                "seconds" => Ty::Float(1),
                "thing" => Ty::Uint(1),
                _ => Ty::Unknown,
            },
            Ty::Spot => match part {
                "at" | "over" | "under" => Ty::Float(2),
                "level" => Ty::Float(1),
                _ => Ty::Unknown,
            },
            _ => Ty::Unknown,
        }
    }

    fn kind_of_a_call(&self, frame: &Frame, called: &Expr, arguments: &[Expr]) -> Ty {
        let widest_of = || {
            arguments
                .iter()
                .map(|argument| self.kind_of(frame, argument))
                .reduce(|one, other| widest(&one, &other).unwrap_or(one))
                .map_or(Ty::Unknown, |ty| match ty {
                    Ty::Int(width) | Ty::Uint(width) => Ty::Float(width),
                    ty => ty,
                })
        };

        match &called.is {
            Of::Name(name) => {
                let ty = Ty::named(name);

                if !matches!(ty, Ty::Struct(_)) {
                    return ty;
                }

                if let Some(at) = self.shelf.one_function(name) {
                    return Ty::named(&self.shelf.function(at).gives);
                }

                match &**name {
                    "scattered" | "noise" | "rough" | "grained" | "remapped" | "length" | "dot"
                    | "distance" | "determinant" => Ty::Float(1),
                    "cross" | "ramped" | "celled" => Ty::Float(3),
                    "any" | "all" => Ty::Bool(1),
                    "Surface" | "surfaced" | "layered" => Ty::Surface,
                    "abs" | "saturate" | "floor" | "ceil" | "frac" | "fract" | "sin" | "cos"
                    | "tan" | "asin" | "acos" | "atan" | "atan2" | "sqrt" | "rsqrt" | "exp"
                    | "exp2" | "log" | "log2" | "pow" | "min" | "max" | "clamp" | "lerp"
                    | "step" | "smoothstep" | "fmod" | "round" | "trunc" | "sign" | "radians"
                    | "degrees" | "normalize" | "reflect" | "divided" | "powered" | "remainder"
                    | "fwidth" => widest_of(),
                    "asuint" => Ty::Uint(1),
                    "asint" => Ty::Int(1),
                    "asfloat" => Ty::Float(1),
                    _ => Ty::Unknown,
                }
            }

            Of::Member(of, part) => {
                let base = self.kind_of(frame, of);

                match (base, &**part) {
                    (
                        Ty::Place,
                        "own" | "ownNormal" | "varied" | "raisedBy" | "leantAgainst" | "leaned"
                        | "alongTurned",
                    )
                    | (Ty::Sides, "leaned") => Ty::Float(3),
                    (Ty::Place, "chance" | "metresAcross") | (Ty::Spot, "width") => Ty::Float(1),
                    (Ty::Place, "set") | (Ty::Spot, "turned" | "scaled" | "moved") => Ty::Spot,
                    (Ty::Place, "tint")
                    | (Ty::Picture, "at" | "reliefAt")
                    | (Ty::Sides, "read") => Ty::Float(4),
                    (Ty::Place, "facedBy") => Ty::Float(2),
                    (Ty::Place, "ofTheWorld" | "ofItsOwn") => Ty::Sides,
                    (Ty::Place, "stepped") => Ty::Place,
                    (Ty::Picture, "isGiven") => Ty::Bool(1),
                    _ => Ty::Unknown,
                }
            }

            _ => Ty::Unknown,
        }
    }

    pub fn gathered(
        &mut self,
        frame: &mut Frame,
        span: Span,
        (declared, whole): (&BTreeSet<Rc<str>>, &BTreeSet<Rc<str>>),
    ) -> Made<Fragment> {
        self.works()?;

        let page = self.page(frame);
        let mut fragment = Fragment::new(Ty::Unknown);
        let mut renames = Renames::new();
        let mut word = span.from;

        while word < span.to {
            self.works()?;

            if !is_name(page, word) || is_after_a_dot(page, word) {
                word += 1;
                continue;
            }

            let name = Rc::clone(&page.words.each[word].says);
            let part = (page.said(word + 1) == "." && word + 2 < span.to)
                .then(|| Rc::clone(&page.words.each[word + 2].says));
            let is_called = page.said(word + 1) == "(";
            let mut taken = 1;

            if let Some(local) = frame.local(&name).filter(|_| !declared.contains(&name)) {
                let (term, ty) = (local.term.clone(), local.ty.clone());
                let is_whole = whole.contains(&name);

                if let Some((count, instead)) = self.refers(
                    frame,
                    &mut fragment,
                    (&name, &term, &ty),
                    (part.as_ref().filter(|_| !is_whole), page, word),
                )? {
                    taken = count;
                    renames.insert(word, (count, instead));
                }
            } else if &*name == "my" {
                if let Some(part) = &part {
                    let (count, instead) =
                        self.refers_to_a_property(frame, &mut fragment, part, page.line_of(word))?;

                    taken = count;
                    renames.insert(word, (count, instead));
                }
            } else if !declared.contains(&name)
                && (is_called && self.shelf.functions.contains_key(&name)
                    || self.shelf.constants.contains_key(&name)
                    || self.shelf.structs.contains_key(&name) && &*name != "Properties")
            {
                fragment.helpers.insert(Rc::clone(&name));
                renames.insert(word, (1, vec![Piece::Says(format!("{OWN}.{name}"))]));
            }

            word += taken;
        }

        fragment.main = spliced(page, span, &renames);

        Ok(fragment)
    }

    fn refers_to_a_property(
        &mut self,
        frame: &Frame,
        fragment: &mut Fragment,
        property: &Rc<str>,
        line: u32,
    ) -> Made<(usize, Vec<Piece>)> {
        let Some(term) = frame.properties.get(property).cloned() else {
            return soft(Why::IsNotUnderstood);
        };

        if matches!(term, Term::Picture(_)) {
            return Err(NotUntold::ReadsAPictureInLines { line }.into());
        }

        let at = fragment.takes(property, &term);

        Ok((3, vec![Piece::Takes(at)]))
    }

    fn refers(
        &mut self,
        frame: &mut Frame,
        fragment: &mut Fragment,
        (name, term, ty): (&Rc<str>, &Term, &Ty),
        (part, page, word): (Option<&Rc<str>>, &Page, usize),
    ) -> Made<Option<(usize, Vec<Piece>)>> {
        let taking = |fragment: &mut Fragment, like: &str, term: &Term| {
            let at = fragment.takes(like, term);

            vec![Piece::Takes(at)]
        };

        Ok(match term {
            Term::Is(..) | Term::Wire(..) => Some((1, taking(fragment, name, term))),

            Term::Usual(_) | Term::Cells(_) => {
                let wired = self.materialized(frame, term)?;

                Some((1, taking(fragment, name, &wired)))
            }

            Term::Built(of, fields) => {
                let field = part.and_then(|part| {
                    fields
                        .get(part)
                        .filter(|field| matches!(field, Term::Is(..) | Term::Wire(..)))
                        .map(|field| (part, field))
                });

                if let Some((part, field)) = field {
                    let like = format!("{name}{}", capitalised(part));

                    return Ok(Some((3, taking(fragment, &like, field))));
                }

                fragment.helpers.insert(Rc::clone(of));

                let mut line = vec![Piece::Says(format!("{OWN}.{of} {name};"))];

                for (field, term) in fields {
                    if matches!(term, Term::Unset(_)) {
                        continue;
                    }

                    let wired = self.materialized(frame, term)?;
                    let at = fragment.takes(&format!("{name}{}", capitalised(field)), &wired);

                    line.push(Piece::Says(format!("\n{name}.{field} = ")));
                    line.push(Piece::Takes(at));
                    line.push(Piece::Says(";".to_owned()));
                }

                declares(fragment, name, line);
                None
            }

            Term::Surface(worn) => {
                let field = part.and_then(|part| {
                    worn.set
                        .get(&**part)
                        .filter(|field| matches!(field, Term::Is(..) | Term::Wire(..)))
                        .filter(|_| !matches!(&**part, "glow" | "grainAlong"))
                        .map(|field| (part, field))
                });

                if let Some((part, field)) = field {
                    let like = format!("{name}{}", capitalised(part));

                    return Ok(Some((3, taking(fragment, &like, field))));
                }

                let wired = self.surface(frame, worn, &node_name_of(name))?;

                Some((1, taking(fragment, name, &wired)))
            }

            Term::Tint(_) => {
                let line = vec![Piece::Says(format!("float4 {name} = place.tint();"))];

                declares(fragment, name, line);
                None
            }

            Term::Faced(id) => {
                let facing = self.wired(frame, id, "facing", Ty::Float(1));
                let edge = self.wired(frame, id, "edge", Ty::Float(1));
                let x = fragment.takes(&format!("{name}Facing"), &facing);
                let y = fragment.takes(&format!("{name}Edge"), &edge);

                let line = vec![
                    Piece::Says(format!("float2 {name} = float2(")),
                    Piece::Takes(x),
                    Piece::Says(", ".to_owned()),
                    Piece::Takes(y),
                    Piece::Says(");".to_owned()),
                ];

                declares(fragment, name, line);
                None
            }

            Term::Kept(kept) => {
                kept.brings(fragment);
                None
            }

            Term::Unset(_) => {
                let line = vec![Piece::Says(format!("{} {name};", ty.spelt()))];

                declares(fragment, name, line);
                None
            }

            Term::Place => Some((1, vec![Piece::Says("place".to_owned())])),

            Term::Properties => {
                if page.said(word + 1) == "." {
                    let line = page.line_of(word);
                    let property = Rc::clone(&page.words.each[word + 2].says);

                    Some(self.refers_to_a_property(frame, fragment, &property, line)?)
                } else {
                    let properties: Vec<Rc<str>> = frame.properties.keys().cloned().collect();

                    fragment.reads_properties.extend(properties);
                    Some((1, vec![Piece::Says("my".to_owned())]))
                }
            }

            Term::Picture(_) | Term::Read(_) => {
                return Err(NotUntold::ReadsAPictureInLines {
                    line: page.line_of(word),
                }
                .into());
            }
        })
    }

    fn helpers_of(&self, fragment: &Fragment) -> (BTreeSet<Rc<str>>, BTreeSet<Rc<str>>) {
        let mut helpers = BTreeSet::new();
        let mut properties = fragment.reads_properties.clone();
        let mut left: Vec<Rc<str>> = fragment.helpers.iter().cloned().collect();

        while let Some(name) = left.pop() {
            if !helpers.insert(Rc::clone(&name)) {
                continue;
            }

            for (page, span) in self.spans_of(&name) {
                for word in span.from..span.to {
                    if !is_name(page, word) {
                        continue;
                    }

                    let said = &page.words.each[word].says;

                    if &**said == "my" && page.said(word + 1) == "." {
                        properties.insert(Rc::clone(&page.words.each[word + 2].says));
                    } else if !is_after_a_dot(page, word)
                        && &**said != "Properties"
                        && (self.shelf.functions.contains_key(said) && page.said(word + 1) == "("
                            || self.shelf.constants.contains_key(said)
                            || self.shelf.structs.contains_key(said))
                    {
                        left.push(Rc::clone(said));
                    }
                }
            }
        }

        (helpers, properties)
    }

    fn spans_of(&self, name: &str) -> Vec<(&Page, Span)> {
        let mut found = Vec::new();

        if let Some(at) = self.shelf.structs.get(name) {
            let page = &self.shelf.pages[at.page];

            found.push((page, page.tree.structs[at.nth].span));
        }

        if let Some(at) = self.shelf.constants.get(name) {
            let page = &self.shelf.pages[at.page];

            found.push((page, page.tree.constants[at.nth].span));
        }

        for at in self.shelf.functions.get(name).into_iter().flatten() {
            let page = &self.shelf.pages[at.page];

            found.push((page, page.tree.functions[at.nth].span));
        }

        found
    }

    fn own_text(&self, helpers: &BTreeSet<Rc<str>>, properties: &BTreeSet<Rc<str>>) -> String {
        let mut structs = Vec::new();
        let mut constants = Vec::new();
        let mut functions = Vec::new();

        let text_from = |page: &Page, span: Span| {
            let mut from = span.from;

            while from < span.to && (MODIFIERS.contains(&page.said(from)) || page.said(from) == "[")
            {
                from += 1;
            }

            let words = &page.words.each;
            let (Some(first), Some(last)) = (words.get(from), words.get(span.to - 1)) else {
                return String::new();
            };
            let line = page.says[..first.from]
                .rfind('\n')
                .map_or(0, |found| found + 1);
            let indent: String = page.says[line..]
                .chars()
                .take_while(|letter| *letter == ' ' || *letter == '\t')
                .collect();

            page.says[first.from..last.to]
                .lines()
                .map(|line| line.strip_prefix(&indent).unwrap_or(line))
                .collect::<Vec<_>>()
                .join("\n")
        };

        for name in helpers {
            if let Some(at) = self.shelf.structs.get(name) {
                let page = &self.shelf.pages[at.page];

                structs.push(text_from(page, page.tree.structs[at.nth].span));
            }

            if let Some(at) = self.shelf.constants.get(name) {
                let page = &self.shelf.pages[at.page];
                let text = text_from(page, page.tree.constants[at.nth].span);

                constants.push(format!("static const {text}"));
            }

            for at in self.shelf.functions.get(name).into_iter().flatten() {
                let page = &self.shelf.pages[at.page];
                let text = text_from(page, page.tree.functions[at.nth].span);

                functions.push(format!("static {text}"));
            }
        }

        if helpers.is_empty() && properties.is_empty() {
            return String::new();
        }

        if !properties.is_empty()
            && let Some(declared) = self.shelf.structure("Properties")
        {
            let fields: String = declared
                .fields
                .iter()
                .filter(|field| properties.contains(&field.name))
                .map(|field| format!("    {} {};\n", field.of, field.name))
                .collect();

            structs.insert(0, format!("struct Properties\n{{\n{fields}}};"));
        }

        let within: Vec<String> = structs
            .into_iter()
            .chain(constants)
            .chain(functions)
            .map(|text| {
                text.lines()
                    .map(|line| {
                        if line.trim().is_empty() {
                            String::new()
                        } else {
                            format!("    {line}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect();

        format!("struct {OWN}\n{{\n{}\n}};\n", within.join("\n\n"))
    }

    pub fn code_node(
        &mut self,
        frame: &mut Frame,
        like: &str,
        fragment: &Fragment,
        ty: &Ty,
    ) -> Made<Term> {
        let gives = gives_of(ty).ok_or(Stop::Soft(Why::IsOfAKindNoWireCarries(ty.spelt())))?;
        let mut fragment = fragment.clone();

        let (helpers, properties) = self.helpers_of(&fragment);

        if !fragment.reads_properties.is_empty() || !properties.is_empty() {
            let mut line = vec![Piece::Says(format!("{OWN}.Properties my;"))];

            for property in &properties {
                let Some(term) = frame.properties.get(property).cloned() else {
                    return soft(Why::IsNotUnderstood);
                };

                if matches!(term, Term::Picture(_)) {
                    return Err(NotUntold::ReadsAPictureInLines { line: 1 }.into());
                }

                let at = fragment.takes(property, &term);

                line.push(Piece::Says(format!("\nmy.{property} = ")));
                line.push(Piece::Takes(at));
                line.push(Piece::Says(";".to_owned()));
            }

            fragment.lines.insert(0, ("my".to_owned(), line));
        }

        let mut names: Vec<(String, String, Carries, Term, bool)> = Vec::new();

        for taken in &fragment.takes {
            let is_a_number_of_a_switch =
                taken.term.ty() == Ty::Bool(1) && self.as_a_number_of_switch(frame, &taken.term);
            let carries = if is_a_number_of_a_switch {
                Carries::Number
            } else {
                match taken.term.ty() {
                    Ty::Int(1) | Ty::Uint(1) if taken.term.constant().is_some() => Carries::Number,
                    ty => ty
                        .carries()
                        .filter(|carries| *carries != Carries::Picture)
                        .ok_or(Stop::Soft(Why::IsOfAKindNoWireCarries(ty.spelt())))?,
                }
            };
            let base = node_name_of(&taken.like);
            let mut id = base.clone();
            let mut number = 1;

            while !may_name_what_is_taken(&id) || names.iter().any(|(known, ..)| *known == id) {
                number += 1;
                id = format!("{base}-{number}");

                if number > 64 {
                    return Err(NotUntold::IsTooMuch.into());
                }
            }

            let name = Id::new(&id).map(|id| called(&id)).unwrap_or_default();

            names.push((
                id,
                name,
                carries,
                taken.term.clone(),
                is_a_number_of_a_switch,
            ));
        }

        let rendered = |pieces: &[Piece]| {
            pieces
                .iter()
                .map(|piece| match piece {
                    Piece::Says(says) => says.clone(),
                    Piece::Takes(at) => match names.get(*at) {
                        Some((_, name, _, _, true)) => format!("({name} > 0.5)"),
                        Some((_, name, ..)) => name.clone(),
                        None => String::new(),
                    },
                })
                .collect::<String>()
        };

        let mut text = self.own_text(&helpers, &properties);

        for (_, line) in &fragment.lines {
            text.push_str(&rendered(line));
            text.push('\n');
        }

        let main = rendered(&fragment.main);

        text.push_str(&dedented(main.trim_end()));

        let takes: Vec<(String, Carries)> = names
            .iter()
            .map(|(id, _, carries, ..)| (id.clone(), *carries))
            .collect();

        if takes.len() > crate::nodes::MOST_TAKEN {
            return Err(Stop::Soft(Why::Works(
                "handing more than lines of code take",
            )));
        }

        let mut node = Node::new(Sort::Code)
            .saying(TAKES, Said::Named(takes))
            .saying(GIVES, gives.name())
            .saying(TEXT, &*text);

        for (id, _, _, term, _) in &names {
            let term = match term {
                Term::Is(numbers, Ty::Int(_) | Ty::Uint(_)) => {
                    Term::Is(numbers.clone(), Ty::Float(1))
                }

                term => term.clone(),
            };

            self.sets_a_socket(frame, &mut node, (id, &term))?;
        }

        let id = self.node(frame, like, node)?;

        Ok(match ty {
            Ty::Surface => Term::Surface(Box::new(Worn {
                base: Some(crate::nodes::Wire::first_of(id)),
                set: BTreeMap::new(),
            })),
            ty => self.first_of(id, ty.clone()),
        })
    }

    pub fn in_lines(&mut self, frame: &mut Frame, expr: &Expr, why: Why) -> Made<Term> {
        let ty = self.kind_of(frame, expr);
        let is_worth_it = !matches!(expr.is, Of::Name(_) | Of::Number { .. } | Of::Flag(_));

        if gives_of(&ty).is_none() || !is_worth_it {
            return Err(Stop::Soft(why));
        }

        let mut fragment = self.gathered(frame, expr.span, (&BTreeSet::new(), &BTreeSet::new()))?;

        let said = std::mem::take(&mut fragment.main);

        if ty == Ty::Bool(1) {
            fragment.says("return (");
            fragment.main.extend(said);
            fragment.says(") ? 1.0 : 0.0;");
        } else {
            fragment.says("return ");
            fragment.main.extend(said);
            fragment.says(";");
        }

        let term = self.code_node(frame, "code", &fragment, &ty)?;

        self.keeps(frame, expr.span, why);

        Ok(term)
    }

    pub fn in_lines_of_surface(
        &mut self,
        frame: &mut Frame,
        base: &Term,
        field: &str,
    ) -> Made<Term> {
        let Some((field, ty)) = surface_field(field) else {
            return soft(Why::Calls(format!("a surface's {field}")));
        };
        let mut fragment = Fragment::new(ty.clone());

        let at = fragment.takes("under", base);

        fragment.says("return ");
        fragment.main.push(Piece::Takes(at));
        fragment.says(format!(".{field};"));

        self.code_node(frame, &node_name_of(field), &fragment, &ty)
    }

    pub fn surface_over(
        &mut self,
        frame: &mut Frame,
        base: &Term,
        worn: &Worn,
        like: &str,
    ) -> Made<Term> {
        let mut fragment = Fragment::new(Ty::Surface);

        let under = fragment.takes("under", base);

        fragment.says("Surface surface = ");
        fragment.main.push(Piece::Takes(under));
        fragment.says(";\n");

        for (field, term) in &worn.set {
            let term = self.materialized(frame, term)?;
            let at = fragment.takes(field, &term);

            match *field {
                "grainAlong" => {
                    fragment.says("\nsurface.grainAlong = place.alongTurned(");
                    fragment.main.push(Piece::Takes(at));
                    fragment.says(");");
                }

                "nits" => {
                    fragment.says("\nsurface.glow *= ");
                    fragment.main.push(Piece::Takes(at));
                    fragment.says(";");
                }

                field => {
                    fragment.says(format!("\nsurface.{field} = "));
                    fragment.main.push(Piece::Takes(at));
                    fragment.says(";");
                }
            }
        }

        fragment.says("\n\nreturn surface;");

        let like = if like == "under" { "surface" } else { like };

        self.code_node(frame, like, &fragment, &Ty::Surface)
    }

    pub fn two_of(&mut self, frame: &mut Frame, one: &Term, other: &Term) -> Made<Term> {
        let mut fragment = Fragment::new(Ty::Float(2));

        let x = fragment.takes("x", one);
        let y = fragment.takes("y", other);

        fragment.says("return float2(");
        fragment.main.push(Piece::Takes(x));
        fragment.says(", ");
        fragment.main.push(Piece::Takes(y));
        fragment.says(");");

        let term = self.code_node(frame, "code", &fragment, &Ty::Float(2))?;

        Ok(term)
    }
}

fn declares(fragment: &mut Fragment, name: &str, line: Vec<Piece>) {
    if fragment.lines.iter().all(|(known, _)| known != name) {
        fragment.lines.push((name.to_owned(), line));
    }
}

fn capitalised(name: &str) -> String {
    let mut letters = name.chars();

    letters.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + letters.as_str()
    })
}
