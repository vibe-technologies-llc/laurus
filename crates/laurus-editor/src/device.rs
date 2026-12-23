use std::env;

use laurus_runtime::{Gpu, Validation, without_a_window};

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";

pub fn a_device() -> Option<Gpu> {
    if env::var(GPU).as_deref() == Ok(SKIPPED) {
        return None;
    }

    Some(
        without_a_window(Validation::of_this_build())
            .expect("a device")
            .compiling_once_used(),
    )
}
