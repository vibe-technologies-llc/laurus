use std::{fs, io::Read as _};

use laurus_fuzz::{Fuzzer, Scratch, Verdict};

use crate::{
    library::sounds::{SoundKept, tests::kept_in},
    tailored::{Rules, tests::ALL_FOUR},
};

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
        "turns_green",
        "as_numbers",
        "packs",
        "scale",
        "turned",
        "leaves_out",
        "clips_a_second",
        "[0, 90, 0]",
        "[\"LOD*\"]",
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

            for file in [
                "ambience/wind.wav",
                "a/voices/one.ogg",
                "rocks-1.png",
                "hero.glb",
            ] {
                let says = rules.say_of(file);

                assert_eq!(says, again.say_of(file));
                assert!(says.loops_over.is_none_or(f64::is_finite));
                assert!(says.silence_under.is_none_or(f64::is_finite));
                assert!(says.scale.is_none_or(f64::is_finite));
                assert!(
                    says.turned
                        .is_none_or(|three| three.iter().all(|part| part.is_finite()))
                );
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_sound_kept_of_any_bytes_is_read_from_within_itself_or_as_it_lies() {
    let scratch = Scratch::made();
    let path = scratch.path("kept");
    let kept = fs::read(kept_in(&scratch.path("sounds"))).expect("a sound");

    Fuzzer::of_bytes([kept]).each(|bytes| {
        fs::write(&path, bytes).expect("a scratch file");

        let mut kept = SoundKept::at(&path).expect("a file that is there");
        let mut read = Vec::new();

        kept.file.read_to_end(&mut read).expect("read");

        assert_eq!(read, bytes[kept.begins_at as usize..]);

        if kept.cut.is_some_and(|cut| cut.begins_after().is_finite()) {
            Verdict::Taken
        } else {
            Verdict::REFUSED
        }
    });
}
