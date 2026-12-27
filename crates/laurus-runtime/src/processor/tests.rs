use super::{
    BASELINE, FEATURES, Feature, Level, Processors, Word, lacking, level_of, read_here,
    refused_by_the_processor, told,
};

fn needed(word: Word, bits: u32) -> Feature {
    Feature {
        name: "made up",
        word,
        bits,
        level: Level::Alone,
        is_compiled_in: true,
    }
}

#[test]
fn a_program_needs_the_lowest_level_that_holds_all_it_was_compiled_with() {
    let of = |features: &[&str]| Processors::needing(features.iter().copied());

    assert_eq!(of(&[]).level, Level::V1);
    assert_eq!(of(&["sse", "sse2", "fxsr"]).level, Level::V1);
    assert_eq!(of(&["sse2", "popcnt"]).level, Level::V2);
    assert_eq!(of(&["popcnt", "avx2", "fma"]).level, Level::V3);
    assert_eq!(of(&["avx2", "avx512f"]).level, Level::V4);
    assert_eq!(of(&["avx2", "avx512vnni"]).level, Level::Alone);
    assert_eq!(of(&["something-new"]).level, Level::Alone);
    assert_eq!(BASELINE, Level::V3);
}

#[test]
fn what_is_past_the_baseline_is_listed_and_said() {
    let within = Processors::needing(["avx2", "sse2"]);
    let past = Processors::needing(["sha", "avx2", "avx512f"]);
    let wider = Processors::needing(["avx512f", "avx2"]);

    assert!(!within.is_past_the_baseline());
    assert_eq!(past.past_the_baseline, ["avx512f", "sha"]);
    assert_eq!(within.said(), "runs on x86-64-v3 processors and later");
    assert_eq!(
        wider.said(),
        "runs on x86-64-v4 processors and later only, needing avx512f past x86-64-v3"
    );
    assert!(past.said().contains("like the one it was built for alone"));
}

#[test]
fn a_needed_feature_that_the_processor_lacks_is_the_only_one_named() {
    let features = [
        needed(Word::BasicEcx, 0b0011),
        needed(Word::SeventhEbx, 0b0100),
        Feature {
            is_compiled_in: false,
            ..needed(Word::SeventhEcx, 0b1000)
        },
    ];

    let has_all = lacking(&features, |_| u32::MAX);
    let has_none = lacking(&features, |_| 0);
    let has_half = lacking(&features, |word| match word {
        Word::BasicEcx => 0b0001,
        _ => u32::MAX,
    });

    assert_eq!(has_all, 0);
    assert_eq!(has_none, 0b011);
    assert_eq!(has_half, 0b001);
}

#[test]
fn the_refusal_names_the_program_and_what_is_missing() {
    let at = FEATURES
        .iter()
        .position(|feature| feature.name == "avx2")
        .expect("avx2");
    let mut said = Vec::new();

    told("laurus", 1 << at, &mut said).expect("written");

    assert_eq!(
        String::from_utf8(said).expect("text"),
        "laurus: this processor cannot run this program, which needs what it does not have: avx2\n"
    );
}

#[test]
fn the_processor_running_this_has_all_it_was_compiled_for() {
    assert!(FEATURES.len() <= 64);
    assert_eq!(lacking(FEATURES, read_here), 0);
    assert_eq!(refused_by_the_processor("laurus"), None);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn every_feature_the_build_names_is_one_known_here() {
    let named = env!("FEATURES_IT_IS_BUILT_WITH");

    for name in named.split(',') {
        let is_known = FEATURES
            .iter()
            .any(|feature| feature.name == name && feature.is_compiled_in);

        assert!(is_known, "{name} of {named}");
    }
}

#[cfg(target_arch = "x86_64")]
#[test]
fn what_is_read_of_the_processor_agrees_with_the_standard_library() {
    let read = |name: &str| {
        FEATURES
            .iter()
            .find(|feature| feature.name == name)
            .is_some_and(|feature| read_here(feature.word) & feature.bits == feature.bits)
    };

    assert_eq!(
        read("avx512f"),
        std::arch::is_x86_feature_detected!("avx512f")
    );
    assert_eq!(read("sha"), std::arch::is_x86_feature_detected!("sha"));
    assert_eq!(read("sse4a"), std::arch::is_x86_feature_detected!("sse4a"));
    assert_eq!(read("tbm"), std::arch::is_x86_feature_detected!("tbm"));
    assert_eq!(level_of("avx2"), Level::V3);
}
