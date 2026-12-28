use crate::error::{Error, Result};

const LONGEST_WORD: usize = 96;
const LONGEST_PART: usize = 128;
const DEEPEST: usize = 4;
const LETTERS_SHOWN_OF_A_NAME: usize = 120;
const EXTENSIONS_OF_A_PICTURE: [&str; 6] = ["jpg", "jpeg", "png", "webp", "ktx2", "dds"];
const EXTENSIONS_BESIDE_A_MODEL: [&str; 7] = ["bin", "jpg", "jpeg", "png", "webp", "ktx2", "dds"];

fn is_plain(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_')
}

pub fn is_a_word(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST_WORD && text.chars().all(is_plain)
}

pub fn a_word(text: &str) -> Result<&str> {
    if is_a_word(text) {
        Ok(text)
    } else {
        Err(not_a_name(text))
    }
}

fn not_a_name(text: &str) -> Error {
    Error::NotAName {
        name: said_plainly(text, LETTERS_SHOWN_OF_A_NAME),
    }
}

fn is_a_part(part: &str) -> bool {
    part.len() <= LONGEST_PART
        && part.starts_with(is_plain)
        && part.ends_with(is_plain)
        && part
            .chars()
            .all(|letter| is_plain(letter) || matches!(letter, '.' | ' '))
}

fn has_extension(text: &str, extensions: &[&str]) -> bool {
    text.rsplit_once('.')
        .is_some_and(|(_, extension)| extensions.contains(&extension.to_ascii_lowercase().as_str()))
}

pub fn a_model_file(text: &str) -> Result<&str> {
    if is_a_part(text) && has_extension(text, &["obj"]) {
        Ok(text)
    } else {
        Err(not_a_name(text))
    }
}

pub fn a_material_library(text: &str) -> Result<&str> {
    if has_extension(text, &["mtl"]) {
        within_a_folder(text)
    } else {
        Err(not_a_name(text))
    }
}

pub fn a_picture_of_a_model(text: &str) -> Result<&str> {
    if has_extension(text, &EXTENSIONS_OF_A_PICTURE) {
        within_a_folder(text)
    } else {
        Err(not_a_name(text))
    }
}

pub fn beside_a_model(text: &str) -> Result<&str> {
    if has_extension(text, &EXTENSIONS_BESIDE_A_MODEL) {
        within_a_folder(text)
    } else {
        Err(not_a_name(text))
    }
}

pub fn within_a_folder(text: &str) -> Result<&str> {
    let parts: Vec<&str> = text.split('/').take(DEEPEST + 1).collect();

    if parts.len() <= DEEPEST && parts.iter().all(|part| is_a_part(part)) {
        Ok(text)
    } else {
        Err(not_a_name(text))
    }
}

pub fn said_plainly(text: &str, most: usize) -> String {
    let words: Vec<&str> = text
        .split(|letter: char| letter.is_whitespace() || letter.is_control())
        .filter(|word| !word.is_empty())
        .collect();

    words.join(" ").chars().take(most).collect()
}

#[cfg(test)]
mod tests {
    use super::{beside_a_model, is_a_word, said_plainly};

    #[test]
    fn what_lies_beside_a_model_stays_in_its_folder_and_is_only_what_a_model_reads() {
        for name in [
            "chair.bin",
            "textures/Chair_01_diff_1k.jpg",
            "a/b/c d/e.v2.PNG",
        ] {
            assert!(beside_a_model(name).is_ok(), "{name}");
        }

        for name in [
            "",
            "/etc/passwd.png",
            "../a.png",
            "a/../../b.png",
            "a//b.png",
            "./a.png",
            ".hidden.png",
            "a/.hidden/b.png",
            "a\\b.png",
            "C:a.png",
            "a\0.png",
            "a.png/",
            "a/b/c/d/e.png",
            "script.rhai",
            "scene.toml",
            "chair",
            "png",
        ] {
            assert!(beside_a_model(name).is_err(), "{name:?}");
        }

        assert!(beside_a_model(&format!("{}.png", "a".repeat(200))).is_err());
    }

    #[test]
    fn a_word_is_letters_digits_and_dashes_alone() {
        assert!(is_a_word("ArmChair_01"));
        assert!(!is_a_word(""));
        assert!(!is_a_word("a.b"));
        assert!(!is_a_word("a/b"));
        assert!(!is_a_word(&"a".repeat(200)));
    }

    #[test]
    fn a_name_is_said_on_one_line_and_no_longer_than_is_shown() {
        assert_eq!(said_plainly(" Arm\n\u{7}Chair\t01 ", 80), "Arm Chair 01");
        assert_eq!(said_plainly("Arm Chair", 3), "Arm");
    }
}
