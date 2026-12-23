use laurus_script::what_is_wrong_with_a_condition;

pub const MOST_KEPT: usize = 256;
pub const LONGEST_KEPT: usize = 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub line: usize,
    only_if: Option<String>,
    is_unread: Option<String>,
    is_in_vain: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marked {
    At(usize),
    NotAnyMore(usize),
    Nowhere(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marks {
    OrNot,
    AndAsks,
}

impl Mark {
    pub fn at(line: usize) -> Self {
        Self {
            line,
            ..Self::default()
        }
    }

    pub fn moved_to(self, line: usize) -> Self {
        Self { line, ..self }
    }

    pub fn asks(&mut self, condition: &str) {
        let condition = condition.trim();

        self.only_if = (!condition.is_empty()).then(|| condition.to_owned());
        self.is_unread = self
            .only_if
            .as_deref()
            .and_then(what_is_wrong_with_a_condition);
        self.is_in_vain = None;
    }

    pub fn asked(mut self, condition: Option<&str>) -> Self {
        self.asks(condition.unwrap_or_default());

        self
    }

    pub fn only_if(&self) -> Option<&str> {
        self.only_if.as_deref()
    }

    pub fn is_heard_in_vain(&mut self, why: Option<String>) {
        self.is_in_vain = why;
    }

    pub fn is_wrong(&self) -> Option<&str> {
        self.is_unread.as_deref().or(self.is_in_vain.as_deref())
    }

    pub fn told(&self) -> String {
        let asks = self
            .only_if
            .as_ref()
            .map_or_else(String::new, |condition| format!(", only if {condition}"));
        let wrong = self
            .is_wrong()
            .map_or_else(String::new, |wrong| format!(", which is wrong: {wrong}"));

        format!("Line {} is stopped at{asks}{wrong}", self.line)
    }
}
