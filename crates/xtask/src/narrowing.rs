use std::path::Path;

use xtask::{
    Result,
    changes::{self, Graph, Reach, Scope},
    inclusions,
};

pub fn reach(root: &Path) -> Result<Option<Reach>> {
    let changes = changes::since_base(root)?;

    if changes.files.is_empty() {
        println!("nothing changed since {}; nothing to run", changes.base);
        return Ok(None);
    }

    let graph = Graph::read(root)?;
    let reach = changes::reached(
        &changes.files,
        &graph,
        &changes.lock_difference(root, &graph),
        &inclusions::read(root, &graph)?,
    );

    println!(
        "{} changed since {}; lint and test reach {}; advisories {}",
        counted(changes.files.len(), "file"),
        changes.base,
        scope_in_words(&reach.scope),
        if reach.audit {
            "are checked"
        } else {
            "are not"
        },
    );

    Ok(Some(reach))
}

fn scope_in_words(scope: &Scope) -> String {
    match scope {
        Scope::Nothing => "no crate".to_owned(),
        Scope::Everything => "every crate".to_owned(),
        Scope::Crates(names) => format!(
            "{} ({})",
            counted(names.len(), "crate"),
            names
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn counted(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}
