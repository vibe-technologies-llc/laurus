use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use crate::error::{Error, Op, Result};

pub const ON_PATH: &str = "slangc";

pub const FOR_VULKAN: [&str; 6] = [
    "-target",
    "spirv",
    "-fvk-use-entrypoint-name",
    "-fvk-use-scalar-layout",
    "-matrix-layout-column-major",
    "-default-image-format-unknown",
];
pub const REFUSING_WARNINGS: [&str; 2] = ["-warnings-as-errors", "all"];

pub struct Compiled {
    pub spirv: PathBuf,
    pub reflection: PathBuf,
    pub read: Vec<PathBuf>,
}

struct Written {
    spirv: PathBuf,
    reflection: PathBuf,
    depfile: PathBuf,
}

impl Written {
    fn of(stem: &str, out: &Path) -> Self {
        Self {
            spirv: out.join(format!("{stem}.spv")),
            reflection: out.join(format!("{stem}.json")),
            depfile: out.join(format!("{stem}.d")),
        }
    }

    fn compiled(self) -> Result<Compiled> {
        let listed =
            fs::read_to_string(&self.depfile).map_err(Op::Reading.failed_on(&self.depfile))?;

        Ok(Compiled {
            spirv: self.spirv,
            reflection: self.reflection,
            read: dependencies(&listed),
        })
    }
}

impl Compiled {
    pub fn found_in(out: &Path, stem: &str) -> Result<Self> {
        Written::of(stem, out).compiled()
    }
}

pub fn dependencies(depfile: &str) -> Vec<PathBuf> {
    let joined = depfile.replace("\\\n", " ");
    let listed = joined.split_once(": ").map_or("", |(_, listed)| listed);

    let mut paths = Vec::new();
    let mut path = String::new();
    let mut letters = listed.chars().peekable();

    while let Some(letter) = letters.next() {
        match letter {
            '\\' if letters.peek() == Some(&' ') => {
                path.push(' ');
                letters.next();
            }

            letter if letter.is_whitespace() => {
                if !path.is_empty() {
                    paths.push(PathBuf::from(std::mem::take(&mut path)));
                }
            }

            letter => path.push(letter),
        }
    }

    if !path.is_empty() {
        paths.push(PathBuf::from(path));
    }

    paths
}

pub fn compile(
    compiler: &Path,
    program: &Path,
    stem: &str,
    imported_from: &[&Path],
    out: &Path,
) -> Result<Compiled> {
    let written = Written::of(stem, out);

    let status = Command::new(compiler)
        .arg(program)
        .args(FOR_VULKAN)
        .args(REFUSING_WARNINGS)
        .args(
            imported_from
                .iter()
                .flat_map(|folder| [OsStr::new("-I"), folder.as_os_str()]),
        )
        .arg("-o")
        .arg(&written.spirv)
        .arg("-reflection-json")
        .arg(&written.reflection)
        .arg("-depfile")
        .arg(&written.depfile)
        .status()
        .map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => Error::CompilerMissing,
            _ => Error::Spawn { source },
        })?;

    if !status.success() {
        return Err(Error::DoesNotCompile {
            program: program.to_owned(),
            code: status.code(),
        });
    }

    written.compiled()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::dependencies;

    #[test]
    fn a_depfile_lists_every_source_after_its_target() {
        assert_eq!(
            dependencies("out/a.spv: /src/a.slang /src/shared/b.slang\n"),
            [
                PathBuf::from("/src/a.slang"),
                PathBuf::from("/src/shared/b.slang")
            ]
        );
    }

    #[test]
    fn a_space_in_a_path_is_escaped_and_a_line_may_continue() {
        assert_eq!(
            dependencies("out/a.spv: /my\\ src/a.slang \\\n /src/b.slang\n"),
            [
                PathBuf::from("/my src/a.slang"),
                PathBuf::from("/src/b.slang")
            ]
        );
    }

    #[test]
    fn a_depfile_with_no_sources_lists_none() {
        assert!(dependencies("").is_empty());
        assert!(dependencies("out/a.spv:\n").is_empty());
    }
}
