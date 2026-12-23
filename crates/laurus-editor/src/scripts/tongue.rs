use std::path::Path;

use laurus_script::outline::Outline;

const OF_A_SURFACE: &str = "slang";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tongue {
    #[default]
    Rhai,
    Slang,
}

impl Tongue {
    pub fn of(path: &Path) -> Self {
        if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(OF_A_SURFACE))
        {
            Self::Slang
        } else {
            Self::Rhai
        }
    }

    pub fn outlined(self, text: &str) -> Outline {
        match self {
            Self::Rhai => Outline::of(text),
            Self::Slang => Outline::default(),
        }
    }
}
