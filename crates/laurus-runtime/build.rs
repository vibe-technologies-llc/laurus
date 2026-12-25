use std::{env, path::PathBuf};

const OUT_DIR: &str = "OUT_DIR";
const FOLDERS_FROM_WHAT_IS_BUILT_TO_THE_PROFILE: usize = 3;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");

    let profile = env::var_os(OUT_DIR)
        .map(PathBuf::from)
        .and_then(|out| {
            out.ancestors()
                .nth(FOLDERS_FROM_WHAT_IS_BUILT_TO_THE_PROFILE)
                .and_then(|folder| folder.file_name()?.to_str().map(str::to_owned))
        })
        .unwrap_or_default();

    println!("cargo::rustc-env=PROFILE_IT_IS_BUILT_WITH={profile}");
}
