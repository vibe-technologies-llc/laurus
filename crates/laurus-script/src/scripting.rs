use std::fmt::{self, Write as _};

use laurus_scene::{Field, Kind, Registered, Registry};

use crate::{
    handle::{HANDLES, Handle, Member, Way},
    hook::Hook,
    own_tools::VERBS_OF_TOOLS,
    tongue::reached,
    trials::VERBS_OF_TESTS,
    verb::{Gives, Takes, Verb},
};

#[derive(Clone)]
pub struct Scripting {
    pub hooks: Vec<Hook>,
    pub verbs: Vec<Verb>,
    pub of_tests: Vec<Verb>,
    pub of_tools: Vec<Verb>,
    pub handles: Vec<Handle>,
    pub parts: Vec<Registered>,
}

pub struct Signature<'a> {
    pub name: &'a str,
    pub takes: &'a [(&'static str, Takes)],
    pub gives: Gives,
}

impl Scripting {
    pub fn of(registry: &Registry, verbs: &[Verb]) -> Self {
        Self {
            hooks: Hook::ALL.to_vec(),
            verbs: verbs.to_vec(),
            of_tests: VERBS_OF_TESTS.to_vec(),
            of_tools: VERBS_OF_TOOLS.to_vec(),
            handles: HANDLES.to_vec(),
            parts: registry.parts().copied().collect(),
        }
    }

    pub fn verbs_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Verb> {
        self.verbs.iter().filter(move |verb| verb.name == name)
    }

    pub fn verb_names(&self) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = Vec::new();

        for verb in &self.verbs {
            if !names.contains(&verb.name) {
                names.push(verb.name);
            }
        }

        names
    }

    pub fn hook_named(&self, name: &str) -> Option<Hook> {
        self.hooks.iter().copied().find(|hook| hook.name() == name)
    }

    pub fn handle_named(&self, name: &str) -> Option<&Handle> {
        self.handles.iter().find(|handle| handle.name == name)
    }

    pub fn part_named(&self, name: &str) -> Option<&Registered> {
        self.parts.iter().find(|part| part.name == name)
    }
}

impl Verb {
    pub const fn signature(&self) -> Signature<'_> {
        Signature {
            name: self.name,
            takes: self.takes,
            gives: self.gives,
        }
    }
}

impl Member {
    pub fn written_of(&self, handle: &Handle) -> String {
        let takes = |takes: &[(&str, Takes)]| {
            takes
                .iter()
                .map(|(name, takes)| format!("{name}: {takes}"))
                .collect::<Vec<_>>()
                .join(", ")
        };

        match self.way {
            Way::Made => format!("{}({}) gives {}", self.name, takes(self.takes), self.gives),
            Way::Read => format!("{}.{} gives {}", handle.name, self.name, self.gives),

            Way::ReadAndSet => format!(
                "{}.{} gives {}, and is set to {}",
                handle.name,
                self.name,
                self.gives,
                self.takes
                    .iter()
                    .map(|(_, takes)| takes.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),

            Way::Called => format!(
                "{}.{}({}) gives {}",
                handle.name,
                self.name,
                takes(self.takes),
                self.gives
            ),

            Way::Operator => match self.takes {
                [] => format!("{}{} gives {}", self.name, handle.name, self.gives),

                takes => format!(
                    "{} {} {} gives {}",
                    handle.name,
                    self.name,
                    takes
                        .iter()
                        .map(|(name, _)| *name)
                        .collect::<Vec<_>>()
                        .join(", "),
                    self.gives
                ),
            },
        }
    }
}

impl fmt::Display for Signature<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}(", self.name)?;

        for (index, (name, takes)) in self.takes.iter().enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }

            write!(formatter, "{name}: {takes}")?;
        }

        write!(formatter, ") gives {}", self.gives)
    }
}

pub fn hook_written(hook: Hook) -> Vec<String> {
    hook.shapes()
        .into_iter()
        .map(|shape| {
            let takes = shape
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", ");

            match hook.gives() {
                Gives::Nothing => format!("fn {}({takes})", hook.name()),
                gives => format!("fn {}({takes}) gives {gives}", hook.name()),
            }
        })
        .collect()
}

fn sample_of(field: &Field) -> String {
    match field.kind {
        Kind::Flag => "true".to_owned(),
        Kind::Number { least, most, .. } => number(1.0_f64.clamp(least, most)),
        Kind::Place => "vec(0, 1, 0)".to_owned(),
        Kind::Turn => "vec(90, 0, 0)".to_owned(),
        Kind::Size | Kind::Colour | Kind::Channels { .. } => "vec(1, 1, 1)".to_owned(),
        Kind::Text | Kind::Entity | Kind::Entities | Kind::Keys | Kind::Files => "\"\"".to_owned(),

        Kind::OneOf(choices) | Kind::Group(choices) => {
            format!("\"{}\"", choices.first().copied().unwrap_or_default())
        }

        Kind::Names => "[\"first\"]".to_owned(),
    }
}

fn number(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{number:.1}")
    } else {
        number.to_string()
    }
}

pub fn part_example(part: &Registered) -> String {
    let of = reached("one", part.name);
    let mut example = format!("let one = make();\n\n{of} = #{{}};\n");

    if let Some(field) = part.fields.first() {
        let field_of = reached(&of, field.name);

        writeln!(
            example,
            "{field_of} = {};\nprint({field_of});",
            sample_of(field)
        )
        .ok();
    }

    example.push_str("\nremove(one);");
    example
}

impl fmt::Display for Scripting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "a script is called with")?;

        for hook in &self.hooks {
            for written in hook_written(*hook) {
                writeln!(formatter, "  {written}")?;
            }

            writeln!(formatter, "      {}", hook.says())?;
        }

        writeln!(formatter, "\nand can call")?;

        for verb in &self.verbs {
            writeln!(formatter, "  {}\n      {}", verb.signature(), verb.says)?;
        }

        writeln!(formatter, "\nand in a test of the game alone")?;

        for verb in &self.of_tests {
            writeln!(formatter, "  {}\n      {}", verb.signature(), verb.says)?;
        }

        writeln!(formatter, "\nand in a tool of the editor alone")?;

        for verb in &self.of_tools {
            writeln!(formatter, "  {}\n      {}", verb.signature(), verb.says)?;
        }

        for handle in &self.handles {
            writeln!(
                formatter,
                "\na {} is a handle: {}",
                handle.name, handle.says
            )?;

            for member in handle.members {
                writeln!(formatter, "  {}", member.written_of(handle))?;
            }
        }

        writeln!(formatter, "\nan entity has the parts")?;

        for part in &self.parts {
            writeln!(formatter, "  {}", part.name)?;

            for field in part.fields {
                writeln!(formatter, "    {field}")?;
            }
        }

        Ok(())
    }
}
