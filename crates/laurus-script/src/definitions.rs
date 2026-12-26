#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use laurus_scene::{Field, Kind, Registered};
use rhai::Engine;

use crate::{
    handle::{Handle, Member, Way},
    hook::Hook,
    own_tools::is_of_a_tool,
    scripting::{Scripting, part_example},
    tongue::is_reached_by_a_dot,
    trials::is_of_a_test,
    verb::{Gives, Takes, Verb},
};

pub const DEFINITIONS: &str = "laurus.d.rhai";

const OPENING: &str = "What a laurus script is called with, can call and can hold, for an editor's language server.\nWritten by laurus scripting --definitions from the engine's own declarations: write it again rather than change it.";
const HOOKS: &str = "hooks";
const IN_A_TEST_ALONE: &str = "There in a test of the game alone.";
const IN_A_TOOL_ALONE: &str = "There in a tool of the editor alone.";
const ME: &str = "The entity the script is the part of.";

fn taken(takes: Takes) -> &'static str {
    match takes {
        Takes::Flag => "bool",
        Takes::Number => "float | int",
        Takes::Text => "String",
        Takes::Vector => "vector",
        Takes::Entity => "entity",
        Takes::EntityOrNothing => "entity | ()",
        Takes::VectorOrEntity => "vector | entity",
        Takes::Passed => "String | [entity | String]",
        Takes::Table => "Map",
        Takes::Ids => "String | [String]",
        Takes::Anything => "?",
    }
}

fn given(gives: Gives) -> String {
    match gives {
        Gives::Nothing => "()".to_owned(),
        Gives::Flag => "bool".to_owned(),
        Gives::Number => "float".to_owned(),
        Gives::Count => "int".to_owned(),
        Gives::Text => "String".to_owned(),
        Gives::Vector => "vector".to_owned(),
        Gives::Entity => "entity".to_owned(),
        Gives::Anything => "?".to_owned(),
        Gives::OrNothing(gives) => format!("{} | ()", given(*gives)),
        Gives::List(each) => format!("[{}]", given(*each)),

        Gives::Table(fields) => format!(
            "#{{ {} }}",
            fields
                .iter()
                .map(|(name, gives)| format!("{name}: {}", given(*gives)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn held(field: &Field) -> &'static str {
    match field.kind {
        Kind::Flag => "bool",
        Kind::Number { .. } => "float",
        Kind::Place | Kind::Turn | Kind::Size | Kind::Colour | Kind::Channels { .. } => "vector",

        Kind::Text
        | Kind::Entity
        | Kind::Entities
        | Kind::Keys
        | Kind::Files
        | Kind::OneOf(_)
        | Kind::Group(_) => "String",

        Kind::Names => "[String]",
    }
}

fn set_to(field: &Field) -> &'static str {
    match field.kind {
        Kind::Number { .. } => "float | int",
        _ => held(field),
    }
}

fn parameters(takes: &[(&str, Takes)]) -> String {
    takes
        .iter()
        .map(|(name, takes)| format!("{name}: {}", taken(*takes)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn doc(text: &mut String, indent: &str, says: &str, example: Option<&str>) {
    let said = |text: &mut String, line: &str| {
        if line.is_empty() {
            writeln!(text, "{indent}///").ok();
        } else {
            writeln!(text, "{indent}/// {line}").ok();
        }
    };

    for line in says.lines() {
        said(text, line);
    }

    if let Some(example) = example {
        writeln!(
            text,
            "{indent}///\n{indent}/// # Example\n{indent}///\n{indent}/// ```rhai"
        )
        .ok();

        for line in example.lines() {
            said(text, line);
        }

        writeln!(text, "{indent}/// ```").ok();
    }
}

fn is_a_function_name(name: &str) -> bool {
    Engine::new_raw()
        .compile(format!("fn {name}() {{}}"))
        .is_ok()
}

fn type_of_part(part: &Registered) -> String {
    part.name
        .split('_')
        .map(|word| {
            let mut letters = word.chars();

            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect()
}

fn verb_written(text: &mut String, verb: &Verb) {
    let mut says = verb.says.to_owned();

    if is_of_a_test(verb) {
        write!(says, "\n{IN_A_TEST_ALONE}").ok();
    }

    if is_of_a_tool(verb) {
        write!(says, "\n{IN_A_TOOL_ALONE}").ok();
    }

    for refuses in verb.refuses {
        write!(says, "\nRefused {refuses}.").ok();
    }

    doc(text, "", &says, Some(verb.example));
    writeln!(
        text,
        "fn {}({}) -> {};\n",
        verb.name,
        parameters(verb.takes),
        given(verb.gives)
    )
    .ok();
}

fn member_written(text: &mut String, handle: &Handle, member: &Member) {
    doc(text, "", member.says, Some(member.example));

    let this = format!("{0}: {0}", handle.name);
    let returned = given(member.gives);

    match member.way {
        Way::Made => {
            writeln!(
                text,
                "fn {}({}) -> {returned};",
                member.name,
                parameters(member.takes)
            )
            .ok();
        }

        Way::Read => {
            writeln!(text, "fn get {}({this}) -> {returned};", member.name).ok();
        }

        Way::ReadAndSet => {
            writeln!(text, "fn get {}({this}) -> {returned};", member.name).ok();
            writeln!(
                text,
                "fn set {}({this}, {});",
                member.name,
                parameters(member.takes)
            )
            .ok();
        }

        Way::Called => {
            let takes = parameters(member.takes);
            let takes = if takes.is_empty() {
                this
            } else {
                format!("{this}, {takes}")
            };

            writeln!(text, "fn {}({takes}) -> {returned};", member.name).ok();
        }

        Way::Operator => {
            let operands: Vec<&str> = [handle.name]
                .into_iter()
                .chain(member.takes.iter().map(|(_, takes)| taken(*takes)))
                .collect();

            writeln!(
                text,
                "op {}({}) -> {returned};",
                member.name,
                operands.join(", ")
            )
            .ok();
        }
    }

    text.push('\n');
}

fn part_written(text: &mut String, part: &Registered) {
    if !is_reached_by_a_dot(part.name) {
        return;
    }

    let kind = type_of_part(part);
    let fields: Vec<String> = part
        .fields
        .iter()
        .map(|field| format!("{field}. {}", field.says))
        .collect();

    doc(
        text,
        "",
        &format!(
            "The part {} of an entity. {}\n\n{}",
            part.name,
            part.says,
            fields.join("\n")
        ),
        Some(&part_example(part)),
    );
    writeln!(text, "type {kind} = ...;\n").ok();
    doc(
        text,
        "",
        &format!("The {} of the entity, or () where it has none.", part.name),
        None,
    );
    writeln!(text, "fn get {}(entity: entity) -> {kind} | ();", part.name).ok();
    writeln!(
        text,
        "fn set {}(entity: entity, to: {kind} | Map | ());\n",
        part.name
    )
    .ok();

    for field in part
        .fields
        .iter()
        .filter(|field| is_reached_by_a_dot(field.name))
    {
        let nothing = if field.may_be_nothing { " | ()" } else { "" };

        doc(text, "", &format!("{}\n\n{}", field.says, field), None);
        writeln!(
            text,
            "fn get {}(part: {kind}) -> {}{nothing};",
            field.name,
            held(field)
        )
        .ok();
        writeln!(
            text,
            "fn set {}(part: {kind}, to: {}{nothing});\n",
            field.name,
            set_to(field)
        )
        .ok();
    }
}

fn hook_declared(text: &mut String, hook: Hook) {
    let gives = match hook.gives() {
        Gives::Nothing => String::new(),
        gives => format!(" -> {}", given(gives)),
    };

    for shape in hook.shapes() {
        doc(text, "    ", hook.says(), Some(hook.example()));
        writeln!(
            text,
            "    fn {}({}){gives};\n",
            hook.name(),
            parameters(shape)
        )
        .ok();
    }
}

fn definitions_of(scripting: &Scripting) -> String {
    let mut text = String::new();

    doc(&mut text, "", OPENING, None);
    text.push_str("module static;\n\n");

    for handle in &scripting.handles {
        doc(&mut text, "", handle.says, None);
        writeln!(text, "type {} = ...;\n", handle.name).ok();
    }

    doc(&mut text, "", ME, None);
    text.push_str("let me: entity;\n\n");

    for verb in scripting
        .verbs
        .iter()
        .filter(|verb| is_a_function_name(verb.name))
    {
        verb_written(&mut text, verb);
    }

    for verb in &scripting.of_tests {
        verb_written(&mut text, verb);
    }

    for verb in scripting
        .of_tools
        .iter()
        .filter(|verb| scripting.verbs.iter().all(|other| other.name != verb.name))
    {
        verb_written(&mut text, verb);
    }

    for handle in &scripting.handles {
        for member in handle.members {
            member_written(&mut text, handle, member);
        }
    }

    for part in &scripting.parts {
        part_written(&mut text, part);
    }

    doc(
        &mut text,
        "",
        "The functions a script writes for the engine to call; none is called by the script itself.",
        None,
    );
    writeln!(text, "module {HOOKS} {{").ok();

    for hook in &scripting.hooks {
        hook_declared(&mut text, *hook);
    }

    text.truncate(text.trim_end().len());
    text.push_str("\n}\n");
    text
}

impl Scripting {
    pub fn definitions(&self) -> String {
        definitions_of(self)
    }
}
