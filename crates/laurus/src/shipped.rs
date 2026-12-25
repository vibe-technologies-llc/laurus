use std::fmt::Write as _;

use laurus_runtime::{Exported, settings::name_of_a_language};

const LARGEST_SAID: usize = 10;

pub fn told_of_an_export(exported: &Exported) -> String {
    let mut said = String::new();

    writeln!(
        said,
        "{}: {} files in {} MB",
        exported.folder.display(),
        exported.files,
        exported.bytes >> 20
    )
    .ok();

    if let Some(since) = exported.sizes.since() {
        writeln!(said, "{}", since.said()).ok();
    }

    for file in &exported.missing {
        writeln!(said, "{file} is asked for and was not found").ok();
    }

    for (language, files) in &exported.voices_lacking {
        for file in files {
            writeln!(
                said,
                "{file} has no voice in {}",
                name_of_a_language(language)
            )
            .ok();
        }
    }

    if exported.left_to_play > 0 {
        writeln!(
            said,
            "{} laid over the ground are left to the machine that plays them",
            exported.left_to_play
        )
        .ok();
    }

    writeln!(said, "{} bytes in all, of which", exported.sizes.whole()).ok();

    for (kind, bytes) in exported.sizes.by_kind() {
        writeln!(said, "  {bytes:>12}  {}", kind.name()).ok();
    }

    writeln!(said, "the largest").ok();

    for file in exported.sizes.largest(LARGEST_SAID) {
        writeln!(said, "  {:>12}  {}", file.bytes, file.said()).ok();
    }

    said
}
