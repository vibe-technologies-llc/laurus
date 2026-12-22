use laurus_fuzz::{Fuzzer, Verdict};

use super::{MOST_PLACES, Record};

const KEPT: &str = r#"laurus = "fetched"
version = 1
form = "0123456789abcdef0123456789abcdef"
lies = ["/somewhere/first/models/poly-haven/chair-1k-jpg", "/somewhere/second"]

[files]
"chair.gltf" = "00112233445566778899aabbccddeeff"
"textures/chair 1.jpg" = "ffeeddccbbaa99887766554433221100"
"#;
const MEANT_TO_BE_DROPPED: &str = r#"laurus = "fetched"
version = 1
form = 4
lies = ["relative", 7, "/somewhere"]

[files]
"chair.gltf" = 1
"../out.gltf" = "00"
"#;
const WORDS: [&str; 10] = [
    "laurus",
    "version",
    "\"fetched\"",
    "form",
    "lies",
    "files",
    "[files]",
    "\"/somewhere\"",
    "\"../../out\"",
    "18446744073709551615",
];

#[test]
fn where_what_was_fetched_lies_in_any_text_is_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text([KEPT, MEANT_TO_BE_DROPPED], WORDS).texts(|text| {
        let read = Record::read(text);

        if let Ok(record) = &read {
            assert!(record.lies.len() <= MOST_PLACES);
            assert!(record.lies.iter().all(|folder| folder.is_absolute()));
            assert_eq!(
                Record::read(&record.written()).expect("what was written"),
                *record
            );
        }

        Verdict::of(&read)
    });
}
