use std::fmt::Write as _;

use laurus_scene::Registered;

use crate::{
    handle::Handle,
    hook::Hook,
    own_tools::a_tool_begun,
    scripting::{Scripting, hook_written, part_example},
    verb::Verb,
};

const TITLE: &str = "What a script can reach";
const OPENING: &str = "Everything a script of this laurus is called with, can call and can hold, written from the engine's own declarations by laurus scripting --reference. A script is the part script of an entity: me is that entity, the variables declared at the top with let are its own from call to call, and use \"other.rhai\"; takes the functions of another file.";
const REFUSING: &str = "A verb refuses what is given of another kind than it takes, and everything at the top of a file, where nothing is played yet. A refusal is an error a script can catch with try and catch; one that is not caught switches the script off until its file is written again.";
const OF_TESTS: &str = "A test is a script under tests in the project's folder, run by laurus test. Each of its functions that takes nothing and is not private is a case, played in the scene the variable scene names, or in the one the project opens with. A test looks at the game and changes it with all of the above, and has these beside. A script of the game that asks for one of them is refused.";
pub const OF_TOOLS: &str = "A tool is a script under tools in the project's folder, run in the editor by a person or an agent and never by a game. Its function tool() gives a table of its name, what it says, an optional key chord (such as \"Ctrl+Alt+R\") and the rows it takes, each a table of name, kind (number, whole, text, flag, colour, one_of, entity or chosen), says, first, and least and most or of; its function runs(given) does it, given a table of what each row was set to. It reaches the scene as it is written by these, by the ids of entities, and by nothing else above but vectors, random(), table_of and print. One run is one deed: a change that is refused ends it, and then all is as it was.";
const SECTIONS: [(&str, &str); 6] = [
    ("hooks", "What a script is called with"),
    ("verbs", "What a script can call"),
    ("tests", "What a test can call"),
    ("tools", "What a tool of the editor can call"),
    ("handles", "What a script holds"),
    ("parts", "The parts of an entity"),
];

enum Block {
    Heading {
        level: u8,
        anchor: String,
        text: String,
    },
    Words(String),
    Signature(String),
    Code(String),
    Rows(Vec<(String, String)>),
    Links(Vec<(String, String)>),
}

fn heading(level: u8, anchor: &str, text: &str) -> Block {
    Block::Heading {
        level,
        anchor: anchor.to_owned(),
        text: text.to_owned(),
    }
}

fn verb_blocks(blocks: &mut Vec<Block>, name: &str, forms: &[&Verb]) {
    blocks.push(heading(3, &format!("verb-{name}"), name));

    for verb in forms {
        blocks.push(Block::Signature(verb.signature().to_string()));
        blocks.push(Block::Words(verb.says.to_owned()));

        if !verb.refuses.is_empty() {
            let refused: Vec<String> = verb.refuses.iter().map(ToString::to_string).collect();

            blocks.push(Block::Words(format!("Refused {}.", refused.join("; "))));
        }

        blocks.push(Block::Code(verb.example.to_owned()));
    }
}

fn handle_blocks(blocks: &mut Vec<Block>, handle: &Handle) {
    blocks.push(heading(3, &format!("handle-{}", handle.name), handle.name));
    blocks.push(Block::Words(handle.says.to_owned()));

    for member in handle.members {
        blocks.push(Block::Signature(member.written_of(handle)));
        blocks.push(Block::Words(member.says.to_owned()));
        blocks.push(Block::Code(member.example.to_owned()));
    }
}

fn hook_blocks(blocks: &mut Vec<Block>, hook: Hook) {
    blocks.push(heading(3, &format!("hook-{}", hook.name()), hook.name()));
    blocks.extend(hook_written(hook).into_iter().map(Block::Signature));
    blocks.push(Block::Words(hook.says().to_owned()));
    blocks.push(Block::Code(hook.example().to_owned()));
}

fn part_blocks(blocks: &mut Vec<Block>, part: &Registered) {
    blocks.push(heading(3, &format!("part-{}", part.name), part.name));
    blocks.push(Block::Words(part.says.to_owned()));
    blocks.push(Block::Rows(
        part.fields
            .iter()
            .map(|field| {
                let nothing = if field.may_be_nothing { ", or ()" } else { "" };

                (
                    field.name.to_owned(),
                    format!("{} {}{nothing}.", field.says, field.kind),
                )
            })
            .collect(),
    ));
    blocks.push(Block::Code(part_example(part)));
}

fn blocks_named(scripting: &Scripting, name: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let forms: Vec<&Verb> = scripting.verbs_named(name).collect();

    if let Some(hook) = scripting.hook_named(name) {
        hook_blocks(&mut blocks, hook);
    }

    if !forms.is_empty() {
        verb_blocks(&mut blocks, name, &forms);
    }

    for verb in scripting.of_tests.iter().filter(|verb| verb.name == name) {
        verb_blocks(&mut blocks, name, &[verb]);
    }

    if forms.is_empty() {
        for verb in scripting.of_tools.iter().filter(|verb| verb.name == name) {
            verb_blocks(&mut blocks, name, &[verb]);
        }
    }

    if let Some(handle) = scripting.handle_named(name) {
        handle_blocks(&mut blocks, handle);
    }

    if let Some(part) = scripting.part_named(name) {
        part_blocks(&mut blocks, part);
    }

    blocks
}

fn blocks_of(scripting: &Scripting) -> Vec<Block> {
    let mut blocks = vec![
        heading(1, "top", TITLE),
        Block::Words(OPENING.to_owned()),
        Block::Words(REFUSING.to_owned()),
        Block::Links(
            SECTIONS
                .iter()
                .map(|(anchor, text)| ((*anchor).to_owned(), (*text).to_owned()))
                .collect(),
        ),
    ];

    let [hooks, verbs, tests, tools, handles, parts] = SECTIONS;

    blocks.push(heading(2, hooks.0, hooks.1));

    for hook in &scripting.hooks {
        hook_blocks(&mut blocks, *hook);
    }

    blocks.push(heading(2, verbs.0, verbs.1));
    blocks.push(Block::Links(
        scripting
            .verb_names()
            .into_iter()
            .map(|name| (format!("verb-{name}"), name.to_owned()))
            .collect(),
    ));

    for name in scripting.verb_names() {
        let forms: Vec<&Verb> = scripting.verbs_named(name).collect();

        verb_blocks(&mut blocks, name, &forms);
    }

    blocks.push(heading(2, tests.0, tests.1));
    blocks.push(Block::Words(OF_TESTS.to_owned()));

    for verb in &scripting.of_tests {
        verb_blocks(&mut blocks, verb.name, &[verb]);
    }

    blocks.push(heading(2, tools.0, tools.1));
    blocks.push(Block::Words(OF_TOOLS.to_owned()));
    blocks.push(Block::Code(a_tool_begun("Ring")));

    for verb in &scripting.of_tools {
        verb_blocks(&mut blocks, verb.name, &[verb]);
    }

    blocks.push(heading(2, handles.0, handles.1));

    for handle in &scripting.handles {
        handle_blocks(&mut blocks, handle);
    }

    blocks.push(heading(2, parts.0, parts.1));
    blocks.push(Block::Links(
        scripting
            .parts
            .iter()
            .map(|part| (format!("part-{}", part.name), part.name.to_owned()))
            .collect(),
    ));

    for part in &scripting.parts {
        part_blocks(&mut blocks, part);
    }

    blocks
}

fn in_markdown(blocks: Vec<Block>) -> String {
    let mut text = String::new();

    for block in blocks {
        match block {
            Block::Heading {
                level,
                anchor,
                text: heading,
            } => {
                writeln!(
                    text,
                    "<a id=\"{anchor}\"></a>\n{} {heading}\n",
                    "#".repeat(usize::from(level))
                )
                .ok();
            }

            Block::Words(words) => {
                writeln!(text, "{}\n", with_no_tags(&words)).ok();
            }

            Block::Signature(signature) => {
                writeln!(text, "`{signature}`\n").ok();
            }

            Block::Code(code) => {
                writeln!(text, "```rhai\n{code}\n```\n").ok();
            }

            Block::Rows(rows) => {
                for (name, words) in rows {
                    writeln!(text, "- `{name}`: {}", with_no_tags(&words)).ok();
                }

                text.push('\n');
            }

            Block::Links(links) => {
                let links: Vec<String> = links
                    .iter()
                    .map(|(anchor, words)| format!("[{words}](#{anchor})"))
                    .collect();

                writeln!(text, "{}\n", links.join(" · ")).ok();
            }
        }
    }

    text.truncate(text.trim_end().len());
    text.push('\n');
    text
}

fn with_no_tags(words: &str) -> String {
    words.replace('<', "\\<")
}

fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for letter in text.chars() {
        match letter {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            letter => escaped.push(letter),
        }
    }

    escaped
}

const STYLE: &str = "body{font-family:sans-serif;max-width:52rem;margin:2rem auto;padding:0 1rem;line-height:1.5}\
code,pre{font-family:monospace}pre{background:#f4f4f4;padding:.75rem;overflow-x:auto}\
p.signature code{font-weight:bold}h3{margin-top:2rem;border-top:1px solid #ddd;padding-top:1rem}";

fn in_html(scripting: &Scripting) -> String {
    let mut page = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{TITLE}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n"
    );

    for block in blocks_of(scripting) {
        match block {
            Block::Heading {
                level,
                anchor,
                text,
            } => {
                writeln!(
                    page,
                    "<h{level} id=\"{}\">{}</h{level}>",
                    escaped(&anchor),
                    escaped(&text)
                )
                .ok();
            }

            Block::Words(words) => {
                writeln!(page, "<p>{}</p>", escaped(&words)).ok();
            }

            Block::Signature(signature) => {
                writeln!(
                    page,
                    "<p class=\"signature\"><code>{}</code></p>",
                    escaped(&signature)
                )
                .ok();
            }

            Block::Code(code) => {
                writeln!(
                    page,
                    "<pre><code class=\"language-rhai\">{}</code></pre>",
                    escaped(&code)
                )
                .ok();
            }

            Block::Rows(rows) => {
                page.push_str("<ul>\n");

                for (name, words) in rows {
                    writeln!(
                        page,
                        "<li><code>{}</code>: {}</li>",
                        escaped(&name),
                        escaped(&words)
                    )
                    .ok();
                }

                page.push_str("</ul>\n");
            }

            Block::Links(links) => {
                let links: Vec<String> = links
                    .iter()
                    .map(|(anchor, words)| {
                        format!("<a href=\"#{}\">{}</a>", escaped(anchor), escaped(words))
                    })
                    .collect();

                writeln!(page, "<p>{}</p>", links.join(" · ")).ok();
            }
        }
    }

    page.push_str("</body>\n</html>\n");
    page
}

impl Scripting {
    pub fn reference_in_markdown(&self) -> String {
        in_markdown(blocks_of(self))
    }

    pub fn reference_of(&self, name: &str) -> Option<String> {
        let blocks = blocks_named(self, name);

        (!blocks.is_empty()).then(|| in_markdown(blocks))
    }

    pub fn reference_in_html(&self) -> String {
        in_html(self)
    }
}
