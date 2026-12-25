use std::{collections::BTreeMap, rc::Rc};

use super::text::Fragment;
use crate::{
    id::Id,
    nodes::{Carries, Wire},
};

type Scalar = fn(u8) -> Ty;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ty {
    Float(u8),
    Int(u8),
    Uint(u8),
    Bool(u8),
    Half(u8),
    Matrix,
    Spot,
    Sides,
    Picture,
    Surface,
    Place,
    Properties,
    Struct(Rc<str>),
    Unknown,
}

impl Ty {
    pub fn named(name: &str) -> Self {
        let wide = |rest: &str| match rest {
            "" => Some(1),
            "2" => Some(2),
            "3" => Some(3),
            "4" => Some(4),
            _ => None,
        };
        let scalars: [(&str, Scalar); 5] = [
            ("float", Self::Float),
            ("int", Self::Int),
            ("uint", Self::Uint),
            ("bool", Self::Bool),
            ("half", Self::Half),
        ];

        for (scalar, of) in scalars {
            if let Some(rest) = name.strip_prefix(scalar) {
                if rest.contains('x') {
                    return Self::Matrix;
                }

                if let Some(width) = wide(rest) {
                    return of(width);
                }
            }
        }

        match name {
            "Spot" => Self::Spot,
            "Sides" => Self::Sides,
            "Picture" => Self::Picture,
            "Surface" => Self::Surface,
            "Place" => Self::Place,
            "Properties" => Self::Properties,
            other => Self::Struct(Rc::from(other)),
        }
    }

    pub const fn carries(&self) -> Option<Carries> {
        match self {
            Self::Float(1) => Some(Carries::Number),
            Self::Float(2) => Some(Carries::Two),
            Self::Float(3) => Some(Carries::Three),
            Self::Bool(1) => Some(Carries::Switch),
            Self::Spot => Some(Carries::Spot),
            Self::Sides => Some(Carries::Sides),
            Self::Surface => Some(Carries::Surface),
            Self::Picture => Some(Carries::Picture),
            _ => None,
        }
    }

    pub const fn width(&self) -> Option<u8> {
        match self {
            Self::Float(width)
            | Self::Int(width)
            | Self::Uint(width)
            | Self::Bool(width)
            | Self::Half(width) => Some(*width),
            _ => None,
        }
    }

    pub fn spelt(&self) -> String {
        let wide = |scalar: &str, width: u8| {
            if width == 1 {
                scalar.to_owned()
            } else {
                format!("{scalar}{width}")
            }
        };

        match self {
            Self::Float(width) => wide("float", *width),
            Self::Int(width) => wide("int", *width),
            Self::Uint(width) => wide("uint", *width),
            Self::Bool(width) => wide("bool", *width),
            Self::Half(width) => wide("half", *width),
            Self::Matrix => "matrix".to_owned(),
            Self::Spot => "Spot".to_owned(),
            Self::Sides => "Sides".to_owned(),
            Self::Picture => "Picture".to_owned(),
            Self::Surface => "Surface".to_owned(),
            Self::Place => "Place".to_owned(),
            Self::Properties => "Properties".to_owned(),
            Self::Struct(name) => name.to_string(),
            Self::Unknown => "what is not known".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Usual {
    Spot,
    Own,
    Normal,
    Across,
    World,
    Varied,
    OwnNormal,
    Chance,
    Seconds,
}

impl Usual {
    pub const fn ty(self) -> Ty {
        match self {
            Self::Spot => Ty::Spot,
            Self::Own | Self::Normal | Self::World | Self::Varied | Self::OwnNormal => Ty::Float(3),
            Self::Across | Self::Chance | Self::Seconds => Ty::Float(1),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    Is(Vec<f32>, Ty),
    Wire(Wire, Ty),
    Usual(Usual),
    Built(Rc<str>, BTreeMap<Rc<str>, Term>),
    Surface(Box<Worn>),
    Picture(Rc<str>),
    Read(Id),
    Tint(Id),
    Faced(Id),
    Cells(Id),
    Kept(Rc<Fragment>),
    Unset(Ty),
    Place,
    Properties,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worn {
    pub base: Option<Wire>,
    pub set: BTreeMap<&'static str, Term>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sign {
    pub is_nonzero: bool,
    pub is_not_below: bool,
}

impl Sign {
    pub const fn is_above_nothing(self) -> bool {
        self.is_nonzero && self.is_not_below
    }

    pub fn of_numbers(numbers: &[f32]) -> Self {
        Self {
            is_nonzero: numbers.iter().all(|number| *number != 0.0),
            is_not_below: numbers.iter().all(|number| *number >= 0.0),
        }
    }
}

impl Term {
    pub fn number(number: f32) -> Self {
        Self::Is(vec![number], Ty::Float(1))
    }

    pub fn ty(&self) -> Ty {
        match self {
            Self::Is(_, ty) | Self::Wire(_, ty) | Self::Unset(ty) => ty.clone(),
            Self::Usual(usual) => usual.ty(),
            Self::Built(name, _) => Ty::Struct(Rc::clone(name)),
            Self::Surface(_) => Ty::Surface,
            Self::Picture(_) => Ty::Picture,
            Self::Read(_) | Self::Tint(_) => Ty::Float(4),
            Self::Faced(_) => Ty::Float(2),
            Self::Cells(_) => Ty::Float(3),
            Self::Kept(fragment) => fragment.ty.clone(),
            Self::Place => Ty::Place,
            Self::Properties => Ty::Properties,
        }
    }

    pub fn constant(&self) -> Option<&[f32]> {
        match self {
            Self::Is(numbers, _) => Some(numbers),
            _ => None,
        }
    }
}
