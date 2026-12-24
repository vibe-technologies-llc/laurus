use std::{cell::RefCell, env};

use laurus_runtime::{Gpu, Validation, without_a_window};

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";

thread_local! {
    static TEST_GPU: RefCell<Option<Gpu>> = const { RefCell::new(None) };
}

pub fn a_device() -> Option<Gpu> {
    if env::var(GPU).as_deref() == Ok(SKIPPED) {
        return None;
    }

    Some(TEST_GPU.with(|cell| {
        let mut slot = cell.borrow_mut();

        slot.get_or_insert_with(|| {
            without_a_window(Validation::Off)
                .expect("a device")
                .compiling_once_used()
        })
        .clone()
    }))
}
