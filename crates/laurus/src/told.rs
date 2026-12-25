use std::io::{Write as _, stdout};

use laurus_runtime::Document;

use crate::{asked::Told, error::Result};

pub fn prose_is_left_out(json: Option<&Told>) -> bool {
    matches!(json, Some(Told::Printed))
}

pub fn document_told(
    json: Option<&Told>,
    document: impl FnOnce() -> laurus_runtime::Result<Document>,
) -> Result<()> {
    match json {
        Some(Told::Printed) => {
            writeln!(stdout().lock(), "{}", document()?.text()).ok();
        }

        Some(Told::Written(into)) => document()?.writes(into)?,
        None => {}
    }

    Ok(())
}
