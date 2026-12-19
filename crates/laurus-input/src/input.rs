use std::{borrow::Cow, collections::BTreeMap};

pub type Word = Cow<'static, str>;

pub fn is_a_word(action: &str) -> bool {
    !action.is_empty()
        && action
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub held: bool,
    pub pressed: bool,
    pub released: bool,
    pub by: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    actions: BTreeMap<Word, Now>,
}

impl Input {
    #[must_use]
    pub fn with(mut self, action: impl Into<Word>, now: Now) -> Self {
        self.actions.insert(action.into(), now);
        self
    }

    pub(crate) fn knows(&self, action: &str) -> bool {
        self.actions.contains_key(action)
    }

    pub fn now(&self, action: &str) -> Now {
        self.actions.get(action).copied().unwrap_or_default()
    }

    pub fn held(&self, action: &str) -> bool {
        self.now(action).held
    }

    pub fn pressed(&self, action: &str) -> bool {
        self.now(action).pressed
    }

    pub fn released(&self, action: &str) -> bool {
        self.now(action).released
    }

    pub fn along(&self, action: &str) -> f32 {
        self.now(action).by[0]
    }

    pub fn toward(&self, action: &str) -> [f32; 2] {
        self.now(action).by
    }
}
