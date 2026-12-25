use std::rc::Rc;

use super::{
    NotUntold,
    tree::{
        Attribute, Constant, Declared, Does, Expr, Field, Function, Of, Parameter, Said, Span,
        Stmt, Struct, Tree,
    },
    words::{Kind, Word, Words},
};

pub const DEEPEST_NESTED: u32 = 96;

pub const MODIFIERS: [&str; 8] = [
    "public", "internal", "private", "static", "const", "export", "inline", "precise",
];
const STATEMENT_WORDS: [&str; 6] = ["if", "for", "while", "do", "return", "switch"];
const JUMPS: [&str; 3] = ["break", "continue", "discard"];
const ASSIGNS: [&str; 11] = [
    "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=",
];
const BINDS: [&[&str]; 10] = [
    &["||"],
    &["&&"],
    &["|"],
    &["^"],
    &["&"],
    &["==", "!="],
    &["<", ">", "<=", ">="],
    &["<<", ">>"],
    &["+", "-"],
    &["*", "/", "%"],
];

#[derive(Clone, Copy, Debug)]
enum Halt {
    Unknown,
    Refused(NotUntold),
}

type Read<T> = Result<T, Halt>;

struct Reader<'a> {
    words: &'a [Word],
    at: usize,
    nested: u32,
}

pub fn is_type_name(name: &str) -> bool {
    let scalar = [
        "float",
        "int",
        "uint",
        "bool",
        "half",
        "double",
        "min16float",
        "float16_t",
    ]
    .iter()
    .any(|scalar| {
        name.strip_prefix(scalar).is_some_and(|rest| {
            matches!(
                rest,
                "" | "2" | "3" | "4" | "2x2" | "3x3" | "4x4" | "3x4" | "4x3"
            )
        })
    });

    scalar
        || matches!(
            name,
            "Spot" | "Sides" | "Picture" | "Surface" | "Place" | "Properties" | "void"
        )
}

impl<'a> Reader<'a> {
    fn peek(&self) -> Option<&'a Word> {
        self.words.get(self.at)
    }

    fn line(&self) -> u32 {
        self.peek()
            .or_else(|| self.words.last())
            .map_or(1, |word| word.line)
    }

    fn says(&self, sign: &str) -> bool {
        self.peek().is_some_and(|word| &*word.says == sign)
    }

    fn later(&self, ahead: usize) -> Option<&'a str> {
        self.words.get(self.at + ahead).map(|word| &*word.says)
    }

    fn takes(&mut self, sign: &str) -> bool {
        let is_it = self.says(sign);

        if is_it {
            self.at += 1;
        }

        is_it
    }

    fn expects(&mut self, sign: &str) -> Read<()> {
        if self.takes(sign) {
            Ok(())
        } else {
            Err(Halt::Unknown)
        }
    }

    fn name(&mut self) -> Read<Rc<str>> {
        let word = self
            .peek()
            .filter(|word| word.kind == Kind::Name)
            .ok_or(Halt::Unknown)?;

        self.at += 1;

        Ok(Rc::clone(&word.says))
    }

    fn goes_within(&mut self) -> Read<()> {
        self.nested += 1;

        if self.nested > DEEPEST_NESTED {
            return Err(Halt::Refused(NotUntold::GoesTooDeep { line: self.line() }));
        }

        Ok(())
    }

    fn built(&self, is: Of, from: usize, deep: u32) -> Read<Expr> {
        if deep > DEEPEST_NESTED {
            return Err(Halt::Refused(NotUntold::GoesTooDeep { line: self.line() }));
        }

        Ok(Expr {
            is,
            span: Span { from, to: self.at },
            deep,
        })
    }

    fn skips_balanced(&mut self) -> Read<()> {
        let mut open = 0_u32;

        while let Some(word) = self.peek() {
            self.at += 1;

            match &*word.says {
                "(" | "[" | "{" => open += 1,

                ")" | "]" | "}" => {
                    open = open.checked_sub(1).ok_or(Halt::Unknown)?;

                    if open == 0 {
                        return Ok(());
                    }
                }

                _ => {}
            }
        }

        Err(Halt::Refused(NotUntold::IsNotClosed { line: self.line() }))
    }

    fn skips_a_statement(&mut self) -> Read<()> {
        let mut open = 0_u32;
        let mut is_first = true;

        while let Some(word) = self.peek() {
            match &*word.says {
                "(" | "[" | "{" => open += 1,
                ")" | "]" => open = open.saturating_sub(1),

                "}" => {
                    if open == 0 {
                        break;
                    }

                    open -= 1;

                    if open == 0 {
                        self.at += 1;

                        if self.takes(";") || !self.says("else") && !self.says("while") {
                            return Ok(());
                        }

                        continue;
                    }
                }

                ";" if open == 0 => {
                    self.at += 1;
                    return Ok(());
                }

                _ => {}
            }

            self.at += 1;
            is_first = false;
        }

        if is_first {
            return Err(Halt::Refused(NotUntold::StopsAt { line: self.line() }));
        }

        Ok(())
    }

    fn number(&mut self) -> Read<Expr> {
        let from = self.at;
        let word = self.peek().ok_or(Halt::Unknown)?;
        let said = word.says.replace('_', "");
        let is_hex = said.starts_with("0x") || said.starts_with("0X");

        let lowered = said.to_ascii_lowercase();
        let trimmed = lowered.trim_end_matches(|letter: char| {
            matches!(letter, 'u' | 'l') || !is_hex && matches!(letter, 'f' | 'h')
        });

        let suffix = &lowered[trimmed.len()..];
        let is_whole = is_hex || !trimmed.contains(['.', 'e']) && !suffix.contains(['f', 'h']);

        let value = if is_hex {
            u64::from_str_radix(&trimmed[2..], 16)
                .map(|value| value as f64)
                .map_err(|_| Halt::Unknown)?
        } else {
            trimmed.parse::<f64>().map_err(|_| Halt::Unknown)?
        };

        self.at += 1;

        self.built(
            Of::Number {
                value,
                is_whole,
                is_unsigned: suffix.contains('u'),
                is_half: suffix.contains('h'),
            },
            from,
            1,
        )
    }

    fn arguments(&mut self, close: &str) -> Read<(Vec<Expr>, u32)> {
        let mut each = Vec::new();
        let mut deep = 0;

        while !self.takes(close) {
            let argument = self.assigned()?;

            deep = deep.max(argument.deep);
            each.push(argument);

            if !self.takes(",") {
                self.expects(close)?;
                break;
            }
        }

        Ok((each, deep))
    }

    fn primary(&mut self) -> Read<Expr> {
        let from = self.at;
        let word = self.peek().ok_or(Halt::Unknown)?;

        match word.kind {
            Kind::Number => self.number(),

            Kind::Name => {
                self.at += 1;

                match &*word.says {
                    "true" => self.built(Of::Flag(true), from, 1),
                    "false" => self.built(Of::Flag(false), from, 1),

                    name if is_type_name(name) && self.says("[") => {
                        self.skips_balanced()?;
                        self.expects("(")?;

                        let (each, deep) = self.arguments(")")?;

                        self.built(
                            Of::Many {
                                of: Rc::clone(&word.says),
                                each,
                            },
                            from,
                            deep + 1,
                        )
                    }

                    _ => self.built(Of::Name(Rc::clone(&word.says)), from, 1),
                }
            }

            Kind::Sign if &*word.says == "(" => {
                self.at += 1;
                self.goes_within()?;

                let mut inner = self.assigned()?;

                self.nested -= 1;
                self.expects(")")?;
                inner.span = Span { from, to: self.at };

                Ok(inner)
            }

            Kind::Text | Kind::Sign => Err(Halt::Unknown),
        }
    }

    fn postfix(&mut self) -> Read<Expr> {
        let from = self.at;
        let mut found = self.primary()?;

        loop {
            let deep = found.deep + 1;

            if self.takes(".") {
                let name = self.name()?;

                found = self.built(Of::Member(Box::new(found), name), from, deep)?;
            } else if self.takes("(") {
                self.goes_within()?;

                let (each, inner) = self.arguments(")")?;

                self.nested -= 1;
                found = self.built(Of::Call(Box::new(found), each), from, deep.max(inner + 1))?;
            } else if self.takes("[") {
                let index = self.assigned()?;
                let deep = deep.max(index.deep + 1);

                self.expects("]")?;
                found = self.built(Of::Index(Box::new(found), Box::new(index)), from, deep)?;
            } else if self.says("++") || self.says("--") {
                let way = self
                    .peek()
                    .map(|word| Rc::clone(&word.says))
                    .ok_or(Halt::Unknown)?;

                self.at += 1;
                found = self.built(Of::Unary(way, Box::new(found)), from, deep)?;
            } else {
                return Ok(found);
            }
        }
    }

    fn cast(&self) -> Option<Rc<str>> {
        let word = self.words.get(self.at + 1)?;

        (self.says("(") && is_type_name(&word.says) && self.later(2) == Some(")"))
            .then(|| Rc::clone(&word.says))
    }

    fn unary(&mut self) -> Read<Expr> {
        let from = self.at;
        let way = self
            .peek()
            .filter(|word| matches!(&*word.says, "-" | "+" | "!" | "~" | "++" | "--"))
            .map(|word| Rc::clone(&word.says));

        if let Some(way) = way {
            self.at += 1;
            self.goes_within()?;

            let inner = self.unary()?;
            let deep = inner.deep + 1;

            self.nested -= 1;

            return self.built(Of::Unary(way, Box::new(inner)), from, deep);
        }

        if let Some(of) = self.cast() {
            self.at += 3;
            self.goes_within()?;

            let inner = self.unary()?;
            let deep = inner.deep + 1;

            self.nested -= 1;

            return self.built(Of::Cast(of, Box::new(inner)), from, deep);
        }

        self.postfix()
    }

    fn binary(&mut self, level: usize) -> Read<Expr> {
        let from = self.at;
        let Some(signs) = BINDS.get(level) else {
            return self.unary();
        };
        let mut left = self.binary(level + 1)?;

        while let Some(sign) = self
            .peek()
            .filter(|word| signs.contains(&&*word.says))
            .map(|word| Rc::clone(&word.says))
        {
            self.at += 1;

            let right = self.binary(level + 1)?;
            let deep = left.deep.max(right.deep) + 1;

            left = self.built(
                Of::Binary(sign, Box::new(left), Box::new(right)),
                from,
                deep,
            )?;
        }

        Ok(left)
    }

    fn choice(&mut self) -> Read<Expr> {
        let from = self.at;
        let when = self.binary(0)?;

        if !self.takes("?") {
            return Ok(when);
        }

        self.goes_within()?;

        let then = self.assigned()?;

        self.expects(":")?;

        let otherwise = self.assigned()?;
        let deep = when.deep.max(then.deep).max(otherwise.deep) + 1;

        self.nested -= 1;

        self.built(
            Of::Choice(Box::new(when), Box::new(then), Box::new(otherwise)),
            from,
            deep,
        )
    }

    fn assigned(&mut self) -> Read<Expr> {
        let from = self.at;
        let left = self.choice()?;
        let Some(way) = self
            .peek()
            .filter(|word| ASSIGNS.contains(&&*word.says))
            .map(|word| Rc::clone(&word.says))
        else {
            return Ok(left);
        };

        self.at += 1;
        self.goes_within()?;

        let right = self.assigned()?;
        let deep = left.deep.max(right.deep) + 1;

        self.nested -= 1;

        self.built(
            Of::Assigns(way, Box::new(left), Box::new(right)),
            from,
            deep,
        )
    }

    fn is_a_declaration(&self) -> bool {
        let mut ahead = 0;

        while self
            .later(ahead)
            .is_some_and(|word| MODIFIERS.contains(&word))
        {
            ahead += 1;
        }

        let is_named = |ahead: usize| {
            self.words
                .get(self.at + ahead)
                .is_some_and(|word| word.kind == Kind::Name)
        };

        is_named(ahead) && is_named(ahead + 1)
    }

    fn declaration(&mut self) -> Read<Does> {
        while self
            .peek()
            .is_some_and(|word| MODIFIERS.contains(&&*word.says))
        {
            self.at += 1;
        }

        let of = self.name()?;
        let mut each = Vec::new();

        loop {
            let name = self.name()?;
            let begins = if self.takes("=") {
                Some(self.assigned()?)
            } else {
                None
            };

            each.push(Declared { name, begins });

            if !self.takes(",") {
                break;
            }
        }

        self.expects(";")?;

        Ok(Does::Declares { of, each })
    }

    fn simple(&mut self) -> Read<Does> {
        if self.is_a_declaration() {
            return self.declaration();
        }

        let found = self.assigned()?;

        Ok(match found.is {
            Of::Assigns(way, into, value) => Does::Assigns {
                way,
                into: *into,
                value: *value,
            },
            _ => Does::Evaluates(found),
        })
    }

    fn body(&mut self) -> Read<Vec<Stmt>> {
        if self.says("{") {
            return self.block();
        }

        Ok(vec![self.statement()?])
    }

    fn block(&mut self) -> Read<Vec<Stmt>> {
        self.expects("{")?;
        self.goes_within()?;

        let mut each = Vec::new();

        while !self.takes("}") {
            if self.peek().is_none() {
                return Err(Halt::Refused(NotUntold::IsNotClosed { line: self.line() }));
            }

            each.push(self.statement()?);
        }

        self.nested -= 1;

        Ok(each)
    }

    fn known_statement(&mut self) -> Read<Does> {
        if self.says("{") {
            return Ok(Does::Block(self.block()?));
        }

        let word = self.peek().map(|word| &*word.says).unwrap_or_default();

        if self.says(";") {
            self.at += 1;
            return Ok(Does::Block(Vec::new()));
        }

        if JUMPS.contains(&word) {
            let jumps = self.name()?;

            self.expects(";")?;
            return Ok(Does::Jumps(jumps));
        }

        if !STATEMENT_WORDS.contains(&word) {
            let found = self.simple()?;

            if !matches!(found, Does::Declares { .. }) {
                self.expects(";")?;
            }

            return Ok(found);
        }

        self.at += 1;

        match word {
            "return" => {
                if self.takes(";") {
                    return Ok(Does::Returns(None));
                }

                let value = self.assigned()?;

                self.expects(";")?;
                Ok(Does::Returns(Some(value)))
            }

            "if" => {
                self.expects("(")?;

                let when = self.assigned()?;

                self.expects(")")?;
                self.goes_within()?;

                let then = self.body()?;
                let otherwise = if self.takes("else") {
                    self.body()?
                } else {
                    Vec::new()
                };

                self.nested -= 1;

                Ok(Does::If {
                    when,
                    then,
                    otherwise,
                })
            }

            "while" => {
                self.expects("(")?;

                let while_ = self.assigned()?;

                self.expects(")")?;
                self.goes_within()?;

                let body = self.body()?;

                self.nested -= 1;

                Ok(Does::Loops {
                    begins: Vec::new(),
                    while_: Some(while_),
                    steps: Vec::new(),
                    body,
                    checks_after: false,
                })
            }

            "do" => {
                self.goes_within()?;

                let body = self.body()?;

                self.nested -= 1;
                self.expects("while")?;
                self.expects("(")?;

                let while_ = self.assigned()?;

                self.expects(")")?;
                self.expects(";")?;

                Ok(Does::Loops {
                    begins: Vec::new(),
                    while_: Some(while_),
                    steps: Vec::new(),
                    body,
                    checks_after: true,
                })
            }

            "for" => {
                self.expects("(")?;

                let begins = if self.takes(";") {
                    Vec::new()
                } else {
                    let from = self.at;
                    let is = self.simple()?;

                    if !matches!(is, Does::Declares { .. }) {
                        self.expects(";")?;
                    }

                    vec![Stmt {
                        is,
                        span: Span { from, to: self.at },
                    }]
                };
                let while_ = if self.says(";") {
                    None
                } else {
                    Some(self.assigned()?)
                };

                self.expects(";")?;

                let steps = if self.says(")") {
                    Vec::new()
                } else {
                    let from = self.at;
                    let is = self.simple()?;

                    vec![Stmt {
                        is,
                        span: Span { from, to: self.at },
                    }]
                };

                self.expects(")")?;
                self.goes_within()?;

                let body = self.body()?;

                self.nested -= 1;

                Ok(Does::Loops {
                    begins,
                    while_,
                    steps,
                    body,
                    checks_after: false,
                })
            }

            _ => Err(Halt::Unknown),
        }
    }

    fn statement(&mut self) -> Read<Stmt> {
        let from = self.at;
        let nested = self.nested;

        while self.says("[") {
            self.skips_balanced()?;
        }

        match self.known_statement() {
            Ok(is) => Ok(Stmt {
                is,
                span: Span { from, to: self.at },
            }),

            Err(Halt::Refused(why)) => Err(Halt::Refused(why)),

            Err(Halt::Unknown) => {
                self.at = from;
                self.nested = nested;
                self.skips_a_statement()?;

                Ok(Stmt {
                    is: Does::Unknown,
                    span: Span { from, to: self.at },
                })
            }
        }
    }

    fn attributes(&mut self) -> Read<Vec<Attribute>> {
        let mut found = Vec::new();

        while self.takes("[") {
            loop {
                let name = self.name()?;
                let mut says = Vec::new();

                if self.takes("(") {
                    while !self.takes(")") {
                        let is_negative = self.takes("-");
                        let word = self.peek().ok_or(Halt::Unknown)?;

                        self.at += 1;
                        says.push(match word.kind {
                            Kind::Number => Said::Number {
                                digits: Rc::clone(&word.says),
                                is_negative,
                            },
                            Kind::Text => Said::Words(Rc::from(
                                &word.says[1..word.says.len().saturating_sub(1)],
                            )),
                            Kind::Name | Kind::Sign => return Err(Halt::Unknown),
                        });
                        self.takes(",");
                    }
                }

                found.push(Attribute { name, says });

                if !self.takes(",") {
                    break;
                }
            }

            self.expects("]")?;
        }

        Ok(found)
    }

    fn structure(&mut self, from: usize) -> Read<Struct> {
        let name = self.name()?;
        let mut fields = Vec::new();

        self.expects("{")?;

        while !self.takes("}") {
            let attributes = self.attributes()?;

            while self
                .peek()
                .is_some_and(|word| MODIFIERS.contains(&&*word.says))
            {
                self.at += 1;
            }

            let line = self.line();
            let of = self.name()?;

            loop {
                let name = self.name()?;

                fields.push(Field {
                    of: Rc::clone(&of),
                    name,
                    attributes: attributes.clone(),
                    line,
                });

                if !self.takes(",") {
                    break;
                }
            }

            self.expects(";")?;
        }

        self.takes(";");

        Ok(Struct {
            name,
            fields,
            span: Span { from, to: self.at },
        })
    }

    fn function(&mut self, from: usize, gives: Rc<str>, name: Rc<str>) -> Read<Function> {
        let mut takes = Vec::new();

        self.expects("(")?;

        while !self.takes(")") {
            let mut is_written = false;

            while self
                .peek()
                .is_some_and(|word| matches!(&*word.says, "in" | "out" | "inout" | "const"))
            {
                is_written |= !self.says("in") && !self.says("const");
                self.at += 1;
            }

            let of = self.name()?;
            let name = self.name()?;

            takes.push(Parameter {
                of,
                name,
                is_written,
            });

            if !self.takes(",") {
                self.expects(")")?;
                break;
            }
        }

        let opens = self.at;
        let body = self.block()?;

        Ok(Function {
            gives,
            name,
            takes,
            body,
            span: Span { from, to: self.at },
            inside: Span {
                from: opens + 1,
                to: self.at - 1,
            },
        })
    }

    fn item(&mut self, tree: &mut Tree) -> Read<()> {
        let from = self.at;

        if self.takes("#") {
            let line = self.words[from].line;

            while self.peek().is_some_and(|word| word.line == line) {
                self.at += 1;
            }

            tree.directives.push(Span { from, to: self.at });
            return Ok(());
        }

        if self.takes(";") {
            return Ok(());
        }

        if self.takes("import") || self.takes("__include") || self.takes("implementing") {
            let mut named = String::new();

            while let Some(word) = self.peek() {
                self.at += 1;

                if &*word.says == ";" {
                    break;
                }

                named.push_str(&word.says);
            }

            tree.imports.push(named.into());
            return Ok(());
        }

        if self.takes("module") {
            self.name()?;
            return self.expects(";");
        }

        self.attributes()?;

        let mut is_constant = false;

        while self
            .peek()
            .is_some_and(|word| MODIFIERS.contains(&&*word.says))
        {
            is_constant |= self.says("const");
            self.at += 1;
        }

        if self.takes("struct") {
            let found = self.structure(from)?;

            tree.structs.push(found);
            return Ok(());
        }

        let gives = self.name()?;
        let name = self.name()?;

        if self.says("(") {
            let found = self.function(from, gives, name)?;

            tree.functions.push(found);
            return Ok(());
        }

        if !is_constant {
            return Err(Halt::Unknown);
        }

        self.expects("=")?;

        let value = self.assigned()?;

        self.expects(";")?;
        tree.constants.push(Constant {
            of: gives,
            name,
            value,
            span: Span { from, to: self.at },
        });

        Ok(())
    }
}

pub fn tree_of(words: &Words) -> Result<Tree, NotUntold> {
    let mut reader = Reader {
        words: &words.each,
        at: 0,
        nested: 0,
    };
    let mut tree = Tree::default();

    while reader.peek().is_some() {
        let line = reader.line();

        reader.item(&mut tree).map_err(|halt| match halt {
            Halt::Unknown => NotUntold::StopsAt { line },
            Halt::Refused(why) => why,
        })?;
    }

    Ok(tree)
}
