use std::path::{Path, PathBuf};

use laurus_runtime::{Language, WordTables};

use crate::{
    asked::Told,
    error::{Error, Result},
    told::{document_told, prose_is_left_out},
};

pub struct Translating {
    pub language: Option<Language>,
    pub from: Option<PathBuf>,
    pub into: Option<PathBuf>,
    pub json: Option<Told>,
}

fn brought_in(at: &Path, from: &Path, language: Option<Language>) -> Result<()> {
    let mut refused_keys = 0;

    for brought in WordTables::of(at)?.brought_in(from, language)? {
        let from = brought.from.display();

        if brought.keys.is_empty() {
            println!("{from} says nothing the tables do not");
        }

        for (file, keys) in &brought.keys {
            println!("{file}: {keys} of its keys brought in from {from}");
        }

        if !brought.unsure.is_empty() {
            println!(
                "{from}: {} marked fuzzy and left out until somebody has looked at them",
                brought.unsure.len()
            );
        }

        for (key, refused) in &brought.refused {
            eprintln!("{from}: `{key}` {refused}");
        }

        refused_keys += brought.refused.len();
    }

    if refused_keys > 0 {
        return Err(Error::NotAllBroughtIn { keys: refused_keys });
    }

    Ok(())
}

fn taken_out(at: &Path, into: &Path, language: Option<Language>) -> Result<()> {
    for taken in WordTables::of(at)?.taken_out(into, language)? {
        let unsure = match taken.unsure {
            0 => String::new(),
            unsure => format!(", {unsure} of them marked fuzzy since what they say changed"),
        };

        println!(
            "{}: {} of {} keys said in `{}`{unsure}",
            taken.into.display(),
            taken.translated,
            taken.keys,
            taken.language
        );
    }

    Ok(())
}

fn looked_through(at: &Path, json: Option<&Told>) -> Result<()> {
    let tables = WordTables::of(at)?;
    let lacking = tables.lacking();
    let elsewhere = tables.heard_only_elsewhere();
    let is_quiet = prose_is_left_out(json);

    if !is_quiet {
        for lacking in &lacking {
            println!("{}: {}", lacking.file, lacking.what);
        }

        for file in &elsewhere {
            println!(
                "{file} was not looked at: only the scenes beside its folder hear it, so name one of them"
            );
        }
    }

    document_told(json, || tables.document(&lacking, &elsewhere))?;

    if lacking.is_empty() {
        if !is_quiet {
            println!("nothing is lacking in {}", tables.languages().join(", "));
        }

        return Ok(());
    }

    Err(Error::WordsLacking {
        count: lacking.len(),
    })
}

pub fn worded(at: &Path, asked: &Translating) -> Result<()> {
    if let Some(from) = &asked.from {
        brought_in(at, from, asked.language)?;
    }

    if let Some(into) = &asked.into {
        taken_out(at, into, asked.language)?;
    }

    if asked.from.is_none() && asked.into.is_none() {
        looked_through(at, asked.json.as_ref())?;
    }

    Ok(())
}
