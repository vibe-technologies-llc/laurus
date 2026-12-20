#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hook {
    Begins,
    ComesBack,
    EachFrame,
    EachStep,
    Touches,
    LetsGo,
    Told,
    Joins,
    Leaves,
}

impl Hook {
    pub const ALL: [Self; 9] = [
        Self::Begins,
        Self::ComesBack,
        Self::EachFrame,
        Self::EachStep,
        Self::Touches,
        Self::LetsGo,
        Self::Told,
        Self::Joins,
        Self::Leaves,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Begins => "begins",
            Self::ComesBack => "comes_back",
            Self::EachFrame => "each_frame",
            Self::EachStep => "each_step",
            Self::Touches => "touches",
            Self::LetsGo => "lets_go",
            Self::Told => "told",
            Self::Joins => "joins",
            Self::Leaves => "leaves",
        }
    }

    pub const fn takes(self) -> &'static [&'static str] {
        match self {
            Self::Begins | Self::ComesBack => &[],
            Self::EachFrame | Self::EachStep => &["seconds"],
            Self::Touches | Self::LetsGo => &["other"],
            Self::Told => &["what", "with_it"],
            Self::Joins | Self::Leaves => &["player"],
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|hook| hook.name() == name)
    }
}
