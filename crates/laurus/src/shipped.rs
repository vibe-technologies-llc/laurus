use std::fmt::Write as _;

use laurus_runtime::{Exported, Wanted, settings::name_of_a_language};

const LARGEST_SAID: usize = 10;

fn listed(wanted: &[Wanted]) -> String {
    let said: Vec<&str> = wanted.iter().map(|wanted| wanted.said()).collect();

    said.join(" and no ")
}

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

    if let Some(one_file) = &exported.one_file {
        writeln!(
            said,
            "one file of it: {}, {} bytes, with its sum in {}",
            one_file.path.display(),
            one_file.bytes,
            one_file.sum.display()
        )
        .ok();
    }

    if let Some(processors) = &exported.runs_on {
        writeln!(said, "its program {}", processors.said()).ok();
    }

    if !exported.shop_lacks.is_empty() {
        writeln!(
            said,
            "nothing was written for a shop: the project says no {}",
            listed(&exported.shop_lacks)
        )
        .ok();
    }

    if let Some(program) = &exported.puts_itself_in_the_menu {
        writeln!(
            said,
            "whoever has it puts it in their menu by running {} --install-entry",
            program.file_name().unwrap_or_default().display()
        )
        .ok();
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
