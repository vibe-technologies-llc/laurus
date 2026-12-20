use std::fs;

use laurus_fuzz::{Fuzzer, Scratch, Verdict};

use crate::compiled::{
    fitting,
    tests::{compiled_by, device},
    written_around,
};

const BYTES_AROUND: usize = 16 + 32;

#[test]
fn pipelines_stored_as_any_bytes_are_what_was_written_or_compiled_again() {
    let scratch = Scratch::made();
    let path = scratch.path("stored.compiled");
    let device = device();

    Fuzzer::of_bytes([written_around(&compiled_by(&device))])
        .sealed_by(|bytes| written_around(bytes.get(BYTES_AROUND..).unwrap_or_default()))
        .each(|bytes| {
            fs::write(&path, bytes).expect("a scratch file");

            let compiled = fitting(&path, &device);

            if compiled.is_empty() {
                return Verdict::REFUSED;
            }

            assert_eq!(written_around(&compiled), bytes);

            Verdict::Taken
        });
}
