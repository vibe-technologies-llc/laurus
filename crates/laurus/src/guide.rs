pub struct Page {
    pub file: &'static str,
    pub project: Option<(&'static str, &'static str)>,
    pub text: &'static str,
}

macro_rules! page {
    ($file:literal, $project:expr) => {
        Page {
            file: $file,
            project: $project,
            text: include_str!(concat!("../../../docs/guide/", $file)),
        }
    };
}

pub const PAGES: [Page; 7] = [
    page!("README.md", None),
    page!("first-scene-3d.md", Some(("first", "walk"))),
    page!("first-scene-2d.md", Some(("coins", "flat"))),
    page!("first-script.md", Some(("first", "walk"))),
    page!("playing-together.md", Some(("pair", "several"))),
    page!("a-plugin.md", Some(("game", "plugin"))),
    page!("exporting.md", Some(("first", "walk"))),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does<'a> {
    Commands,
    Adds(&'a str),
    Makes(&'a str),
    Quotes(&'a str),
}

#[derive(Debug)]
pub struct Block<'a> {
    pub does: Does<'a>,
    pub text: String,
}

fn does(info: &str) -> Option<Does<'_>> {
    if info == "sh" {
        return Some(Does::Commands);
    }

    let (language, told) = info.split_once(' ')?;
    let (way, file) = told.split_once('=')?;

    match (language, way) {
        ("toml" | "rhai", "add") => Some(Does::Adds(file)),
        ("toml" | "rhai", "new") => Some(Does::Makes(file)),
        ("toml" | "rhai" | "rust", "from") => Some(Does::Quotes(file)),
        _ => None,
    }
}

pub fn blocks(page: &str) -> Result<Vec<Block<'_>>, &str> {
    let mut lines = page.lines();
    let mut blocks = Vec::new();

    while let Some(line) = lines.next() {
        let Some(info) = line.strip_prefix("```") else {
            continue;
        };
        let does = does(info).ok_or(info)?;
        let text = lines
            .by_ref()
            .take_while(|line| *line != "```")
            .flat_map(|line| [line, "\n"])
            .collect();

        blocks.push(Block { does, text });
    }

    Ok(blocks)
}
