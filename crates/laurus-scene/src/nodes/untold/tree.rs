use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub is: Of,
    pub span: Span,
    pub deep: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Number {
        value: f64,
        is_whole: bool,
        is_unsigned: bool,
        is_half: bool,
    },
    Flag(bool),
    Name(Rc<str>),
    Member(Box<Expr>, Rc<str>),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Many {
        of: Rc<str>,
        each: Vec<Expr>,
    },
    Unary(Rc<str>, Box<Expr>),
    Cast(Rc<str>, Box<Expr>),
    Binary(Rc<str>, Box<Expr>, Box<Expr>),
    Choice(Box<Expr>, Box<Expr>, Box<Expr>),
    Assigns(Rc<str>, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    pub name: Rc<str>,
    pub begins: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub is: Does,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Declares {
        of: Rc<str>,
        each: Vec<Declared>,
    },
    Assigns {
        way: Rc<str>,
        into: Expr,
        value: Expr,
    },
    Evaluates(Expr),
    Returns(Option<Expr>),
    If {
        when: Expr,
        then: Vec<Stmt>,
        otherwise: Vec<Stmt>,
    },
    Block(Vec<Stmt>),
    Loops {
        begins: Vec<Stmt>,
        while_: Option<Expr>,
        steps: Vec<Stmt>,
        body: Vec<Stmt>,
        checks_after: bool,
    },
    Jumps(Rc<str>),
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub name: Rc<str>,
    pub says: Vec<Said>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Number { digits: Rc<str>, is_negative: bool },
    Words(Rc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub of: Rc<str>,
    pub name: Rc<str>,
    pub attributes: Vec<Attribute>,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Struct {
    pub name: Rc<str>,
    pub fields: Vec<Field>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    pub of: Rc<str>,
    pub name: Rc<str>,
    pub is_written: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub gives: Rc<str>,
    pub name: Rc<str>,
    pub takes: Vec<Parameter>,
    pub body: Vec<Stmt>,
    pub span: Span,
    pub inside: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Constant {
    pub of: Rc<str>,
    pub name: Rc<str>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    pub imports: Vec<Rc<str>>,
    pub structs: Vec<Struct>,
    pub constants: Vec<Constant>,
    pub functions: Vec<Function>,
    pub directives: Vec<Span>,
}
