use std::{env, path::PathBuf};

const OUT_DIR: &str = "OUT_DIR";
const WHAT_BUILD_SCRIPTS_MAKE: &str = "build";
const ARCHITECTURE_OF_THE_TARGET: &str = "CARGO_CFG_TARGET_ARCH";
const FEATURES_OF_THE_TARGET: &str = "CARGO_CFG_TARGET_FEATURE";
const WHOSE_FEATURES_ARE_SAID: &str = "x86_64";
const NO_FEATURE_OF_A_PROCESSOR: &str = "crt-static";

fn features_of_the_processor() -> String {
    if env::var(ARCHITECTURE_OF_THE_TARGET).as_deref() != Ok(WHOSE_FEATURES_ARE_SAID) {
        return String::new();
    }

    let features = env::var(FEATURES_OF_THE_TARGET).unwrap_or_default();
    let of_the_processor: Vec<&str> = features
        .split(',')
        .filter(|feature| *feature != NO_FEATURE_OF_A_PROCESSOR)
        .collect();

    of_the_processor.join(",")
}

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
    println!(
        "cargo::rustc-env=FEATURES_IT_IS_BUILT_WITH={}",
        features_of_the_processor()
    );
}
