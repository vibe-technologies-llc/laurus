const KEYWORDS: [&str; 39] = [
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do", "dyn",
    "else", "enum", "extern", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop",
    "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return", "static",
    "struct", "trait", "type", "unsafe", "use",
];
const NEVER_RAW: [&str; 4] = ["crate", "self", "super", "Self"];

fn words(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let mut words = vec![String::new()];

    for (index, letter) in letters.iter().copied().enumerate() {
        let before = index.checked_sub(1).map(|before| letters[before]);
        let after = letters.get(index + 1).copied();

        let opens_a_word = letter.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_uppercase() && after.is_some_and(char::is_lowercase))
            });

        if letter == '_' || opens_a_word {
            words.push(String::new());
        }

        if letter != '_'
            && let Some(word) = words.last_mut()
        {
            word.extend(letter.to_lowercase());
        }
    }

    words.retain(|word| !word.is_empty());
    words
}

pub fn snake(name: &str) -> String {
    let joined = words(name).join("_");

    if NEVER_RAW.contains(&joined.as_str()) {
        format!("{joined}_")
    } else if KEYWORDS.contains(&joined.as_str()) {
        format!("r#{joined}")
    } else if joined.starts_with(|first: char| first.is_ascii_digit()) || joined.is_empty() {
        format!("_{joined}")
    } else {
        joined
    }
}

pub fn shouting(name: &str) -> String {
    let joined = words(name).join("_").to_uppercase();

    if joined.starts_with(|first: char| first.is_ascii_digit()) || joined.is_empty() {
        format!("_{joined}")
    } else {
        joined
    }
}

pub fn names_a_module(stem: &str) -> bool {
    let mut letters = stem.chars();

    letters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && letters
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_')
        && !KEYWORDS.contains(&stem)
        && !NEVER_RAW.contains(&stem)
}

#[cfg(test)]
mod tests {
    use super::{names_a_module, shouting, snake};

    #[test]
    fn a_camel_case_field_becomes_snake_case() {
        assert_eq!(snake("clipFromWorld"), "clip_from_world");
        assert_eq!(snake("exposure"), "exposure");
        assert_eq!(snake("HDRColour"), "hdr_colour");
        assert_eq!(snake("lightCount2D"), "light_count2_d");
        assert_eq!(snake("already_snake"), "already_snake");
    }

    #[test]
    fn a_field_named_as_a_keyword_is_written_raw() {
        assert_eq!(snake("type"), "r#type");
        assert_eq!(snake("match"), "r#match");
        assert_eq!(snake("self"), "self_");
    }

    #[test]
    fn a_name_that_starts_with_a_digit_is_given_a_letter_first() {
        assert_eq!(snake("2d"), "_2d");
        assert_eq!(shouting("3dMain"), "_3D_MAIN");
    }

    #[test]
    fn an_entry_point_becomes_a_constant_name() {
        assert_eq!(shouting("vertexMain"), "VERTEX_MAIN");
        assert_eq!(shouting("rayGen"), "RAY_GEN");
        assert_eq!(shouting("main"), "MAIN");
    }

    #[test]
    fn only_a_plain_lower_case_stem_names_a_module() {
        assert!(names_a_module("test_pattern"));
        assert!(names_a_module("pass2"));
        assert!(!names_a_module("TestPattern"));
        assert!(!names_a_module("2pass"));
        assert!(!names_a_module("test-pattern"));
        assert!(!names_a_module("mod"));
        assert!(!names_a_module(""));
    }
}
