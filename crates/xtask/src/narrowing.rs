use std::path::Path;

use xtask::{
    Result,
    changes::{self, Graph, Reach, Scope},
};

pub fn reach(root: &Path) -> Result<Option<Reach>> {
    let changes = changes::since_base(root)?;

    if changes.files.is_empty() {
        println!("nothing changed since {}; nothing to run", changes.base);
        return Ok(None);
    }

    let reach = changes::reached(&changes.files, &Graph::read(root)?);

    println!(
        "{} files changed since {}; lint and test reach {}; advisories {}",
        changes.files.len(),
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
            "{} crates ({})",
            names.len(),
            names
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
