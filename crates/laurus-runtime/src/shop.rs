use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_scene::Project;

use crate::{
    entry::{id_of, is_an_id_of_a_game},
    error::{Error, Result},
};

const KIND_OF_METAINFO: &str = ".metainfo.xml";
const LICENCE_OF_THE_METAINFO: &str = "FSFAP";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wanted {
    Name,
    Summary,
    Description,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ForAShop {
    pub(crate) written: Option<PathBuf>,
    pub(crate) lacks: Vec<Wanted>,
}

impl Wanted {
    pub const fn said(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Summary => "summary",
            Self::Description => "description",
        }
    }
}

fn is_of_xml(letter: char) -> bool {
    matches!(letter, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

fn as_xml(text: &str) -> String {
    let mut said = String::with_capacity(text.len());

    for letter in text.chars().filter(|letter| is_of_xml(*letter)) {
        match letter {
            '&' => said.push_str("&amp;"),
            '<' => said.push_str("&lt;"),
            '>' => said.push_str("&gt;"),
            '"' => said.push_str("&quot;"),
            '\'' => said.push_str("&apos;"),
            other => said.push(other),
        }
    }

    said
}

fn paragraphs_of(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();

    lines
        .split(|line| line.is_empty())
        .filter(|paragraph| !paragraph.is_empty())
        .map(|paragraph| paragraph.join(" "))
        .collect()
}

fn element(said: &mut String, open: &str, text: &str, close: &str) {
    writeln!(said, "  <{open}>{}</{close}>", as_xml(text)).ok();
}

fn metainfo_of(project: &Project, id: &str, summary: &str, description: &str) -> String {
    let mut said = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<component type=\"desktop-application\">\n",
    );

    element(&mut said, "id", id, "id");
    element(
        &mut said,
        "metadata_license",
        LICENCE_OF_THE_METAINFO,
        "metadata_license",
    );

    if let Some(licence) = &project.licence {
        element(&mut said, "project_license", licence, "project_license");
    }

    element(&mut said, "name", &project.name, "name");
    element(&mut said, "summary", summary, "summary");

    said.push_str("  <description>\n");

    for paragraph in paragraphs_of(description) {
        writeln!(said, "    <p>{}</p>", as_xml(&paragraph)).ok();
    }

    said.push_str("  </description>\n");

    if let Some(made_by) = &project.made_by {
        writeln!(
            said,
            "  <developer>\n    <name>{}</name>\n  </developer>",
            as_xml(made_by)
        )
        .ok();
    }

    if let Some(homepage) = &project.homepage {
        element(&mut said, "url type=\"homepage\"", homepage, "url");
    }

    element(
        &mut said,
        "launchable type=\"desktop-id\"",
        &format!("{id}.desktop"),
        "launchable",
    );
    said.push_str("</component>\n");

    said
}

fn others_removed(folder: &Path, kept: Option<&Path>) -> Result<()> {
    let reading = |source| Error::ReadingAFolder {
        path: folder.to_owned(),
        source,
    };

    for entry in fs::read_dir(folder).map_err(reading)? {
        let path = entry.map_err(reading)?.path();
        let is_one_of_ours = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| is_an_id_of_a_game(name) && name.ends_with(KIND_OF_METAINFO));

        if is_one_of_ours && kept != Some(&path) {
            fs::remove_file(&path).map_err(|source| Error::RemovingWhatIsStale { path, source })?;
        }
    }

    Ok(())
}

pub(crate) fn metainfo_written(project: &Project, into: &Path) -> Result<ForAShop> {
    let is_anything_said = [
        &project.summary,
        &project.description,
        &project.made_by,
        &project.homepage,
        &project.licence,
    ]
    .iter()
    .any(|said| said.is_some());

    let mut lacks = Vec::new();

    if is_anything_said {
        for (wanted, is_lacking) in [
            (Wanted::Name, project.name.trim().is_empty()),
            (Wanted::Summary, project.summary.is_none()),
            (Wanted::Description, project.description.is_none()),
        ] {
            if is_lacking {
                lacks.push(wanted);
            }
        }
    }

    let written = match (&project.summary, &project.description) {
        (Some(summary), Some(description)) if lacks.is_empty() => {
            let id = id_of(&project.name);
            let path = into.join(format!("{id}{KIND_OF_METAINFO}"));
            let text = metainfo_of(project, &id, summary, description);

            write_whole(&path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })?;

            Some(path)
        }

        _ => None,
    };

    others_removed(into, written.as_deref())?;

    Ok(ForAShop { written, lacks })
}
