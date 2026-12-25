use laurus_fuzz::{Fuzzer, Verdict};

use crate::tailored::{Rules, tests::ALL_FOUR};

const ANOTHER: &str = r#"laurus = "brought"
version = 1

[[files]]
named = "**/voices/*"
mono = false
silence_under = -40
"#;

#[test]
fn what_is_done_to_files_said_in_any_text_is_read_and_written_as_the_same_or_refused() {
    let words = [
        "[[files]]",
        "[files]",
        "named",
        "mono",
        "silence_under",
        "loops_over",
        "most_across",
        "\"**/*\"",
        "\"../a\"",
        "\"*a*a*a*a*b\"",
        "true",
        "-60.0",
        "nan",
        "inf",
        "1e400",
        "-0",
        "4294967296",
        "=",
        "\n",
    ]
    .map(str::to_owned);

    Fuzzer::of_text([ALL_FOUR, ANOTHER], words).texts(|text| {
        let read = Rules::read(text);

        if let Ok(rules) = &read {
            let written = rules.written();
            let again = Rules::read(&written).expect("rules");

            assert_eq!(again.written(), written);
            assert_eq!(again.amiss(), rules.amiss());

            for file in ["ambience/wind.wav", "a/voices/one.ogg", "rocks-1.png"] {
                let says = rules.say_of(file);

                assert_eq!(says, again.say_of(file));
                assert!(says.loops_over.is_none_or(f64::is_finite));
                assert!(says.silence_under.is_none_or(f64::is_finite));
            }
        }

        Verdict::of(&read)
    });
}
