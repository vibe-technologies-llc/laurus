use laurus_fuzz::{Fuzzer, Verdict};

use super::{
    Code, joined,
    tests::{
        AS_THE_HOOK_IS_CALLED, HOOK, Module, SEAM, going_round,
        running::{Turned, calling_from_a_loop, without_an_end},
    },
};

fn words_of(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect()
}

#[test]
fn code_of_any_words_is_refused_or_joins_into_a_whole() {
    let engine = Module::of_the_engine().written();
    let seeds = [
        Module::of_a_material(),
        going_round(),
        without_an_end(),
        calling_from_a_loop(20),
        Turned::EIGHT_TIMES.module(),
    ]
    .map(|module| {
        module
            .written()
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect::<Vec<u8>>()
    });

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = Code::read(&words_of(bytes), &SEAM);

        if let Ok(code) = &read {
            let joined = joined(&engine, HOOK, &SEAM, code).expect("code that was taken joins");

            assert!(code.says_whether_it_counts());

            Code::read(&joined, &AS_THE_HOOK_IS_CALLED).expect("a whole again");
        }

        Verdict::of(&read)
    });
}
