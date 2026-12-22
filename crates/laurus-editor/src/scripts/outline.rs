use laurus_script::{Defined, Defines, Used, defined_in, used_in};

#[derive(Debug, Default)]
pub struct Outline {
    pub defined: Vec<Defined>,
    pub uses: Vec<Used>,
}

pub fn taken_by(defined: &[Defined], function: &Defined) -> Vec<String> {
    let Defines::Function { body, .. } = &function.what else {
        return Vec::new();
    };

    defined
        .iter()
        .filter(|one| {
            one.what == Defines::Variable
                && one.span.start >= function.span.end
                && one.span.end <= body.start
        })
        .map(|one| one.name.clone())
        .collect()
}

pub fn function_of<'a>(defined: &'a [Defined], name: &str, takes: usize) -> Option<&'a Defined> {
    let named = |one: &&Defined| one.name == name && one.what != Defines::Variable;
    let takes_as_many =
        |one: &&Defined| matches!(one.what, Defines::Function { takes: held, .. } if held == takes);

    defined
        .iter()
        .filter(named)
        .find(takes_as_many)
        .or_else(|| defined.iter().find(named))
}

impl Outline {
    pub fn of(text: &str) -> Self {
        Self {
            defined: defined_in(text),
            uses: used_in(text),
        }
    }

    pub fn functions(&self) -> impl Iterator<Item = &Defined> {
        self.defined
            .iter()
            .filter(|defined| defined.what != Defines::Variable)
    }
}
