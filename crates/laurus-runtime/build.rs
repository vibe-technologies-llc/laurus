use std::{env, path::PathBuf};

const OUT_DIR: &str = "OUT_DIR";
const WHAT_BUILD_SCRIPTS_MAKE: &str = "build";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");

    let profile = env::var_os(OUT_DIR)
        .map(PathBuf::from)
        .and_then(|out| {
            out.ancestors()
                .find(|folder| folder.ends_with(WHAT_BUILD_SCRIPTS_MAKE))
                .and_then(|folder| folder.parent()?.file_name()?.to_str().map(str::to_owned))
        })
        .unwrap_or_default();

    println!("cargo::rustc-env=PROFILE_IT_IS_BUILT_WITH={profile}");
}
