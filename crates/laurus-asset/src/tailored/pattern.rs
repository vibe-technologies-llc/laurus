use std::fmt::{self, Display, Formatter};

const MOST_BYTES: usize = 1024;
const MANY: &str = "**";
const ANY: u8 = b'*';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unnamed {
    LeadsOut,
    TooLong,
}

fn matches_all<P: Copy, T: Copy>(
    pattern: &[P],
    over: &[T],
    is_any: impl Fn(P) -> bool,
    fits: impl Fn(P, T) -> bool,
) -> bool {
    let (mut said, mut at) = (0, 0);
    let mut back = None;

    while let Some(one) = over.get(at) {
        match pattern.get(said) {
            Some(any) if is_any(*any) => {
                back = Some((said + 1, at));
                said += 1;
            }

            Some(letter) if fits(*letter, *one) => {
                said += 1;
                at += 1;
            }

            _ => {
                let Some((after, taken)) = back else {
                    return false;
                };

                back = Some((after, taken + 1));
                said = after;
                at = taken + 1;
            }
        }
    }

    pattern[said..].iter().all(|rest| is_any(*rest))
}

fn name_matches(pattern: &str, name: &str) -> bool {
    matches_all(
        pattern.as_bytes(),
        name.as_bytes(),
        |letter| letter == ANY,
        |letter, other| letter == other,
    )
}

fn stays_inside(text: &str) -> bool {
    !text.contains(['\\', '\0']) && text.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

impl Pattern {
    pub fn read(text: &str) -> Result<Self, Unnamed> {
        if text.len() > MOST_BYTES {
            return Err(Unnamed::TooLong);
        }

        if !stays_inside(text) {
            return Err(Unnamed::LeadsOut);
        }

        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn has_a_star(&self) -> bool {
        self.0.contains('*')
    }

    pub fn names(&self, file: &str) -> bool {
        let pattern: Vec<&str> = self.0.split('/').collect();
        let parts: Vec<&str> = file.split('/').collect();

        matches_all(&pattern, &parts, |part| part == MANY, name_matches)
    }
}

impl Display for Pattern {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{MOST_BYTES, Pattern, Unnamed};

    const LONG_ENOUGH_FOR_ANY_MACHINE: Duration = Duration::from_secs(5);

    fn names(pattern: &str, file: &str) -> bool {
        Pattern::read(pattern).expect("a pattern").names(file)
    }

    #[test]
    fn a_star_stands_for_letters_of_one_name() {
        for (pattern, file) in [
            ("wind.wav", "wind.wav"),
            ("*.wav", "wind.wav"),
            ("*.wav", ".wav"),
            ("rocks-*.png", "rocks-of-the-sea.png"),
            ("*a*b*", "xxaxxbxxb"),
            ("ambience/*.wav", "ambience/wind.wav"),
            ("*/wind.wav", "ambience/wind.wav"),
        ] {
            assert!(names(pattern, file), "{pattern} {file}");
        }

        for (pattern, file) in [
            ("wind.wav", "Wind.wav"),
            ("*.wav", "ambience/wind.wav"),
            ("*.wav", "wind.wave"),
            ("ambience/*.wav", "wind.wav"),
            ("ambience/*", "ambience/far/wind.wav"),
            ("*ab", "aba"),
        ] {
            assert!(!names(pattern, file), "{pattern} {file}");
        }
    }

    #[test]
    fn two_stars_stand_for_any_folders_or_none() {
        for (pattern, file) in [
            ("**", "wind.wav"),
            ("**", "a/b/wind.wav"),
            ("**/*.wav", "wind.wav"),
            ("**/*.wav", "a/b/wind.wav"),
            ("a/**/wind.wav", "a/wind.wav"),
            ("a/**/b/*.wav", "a/x/b/y/b/wind.wav"),
            ("a/**", "a/b/wind.wav"),
        ] {
            assert!(names(pattern, file), "{pattern} {file}");
        }

        assert!(!names("a/**/b/*.wav", "a/x/wind.wav"));
        assert!(!names("a/**", "b/wind.wav"));
        assert!(!names("wi**nd.wav", "wi/nd.wav"));
    }

    #[test]
    fn a_pattern_made_to_take_forever_is_answered_at_once() {
        let of_one_name = "*a".repeat(MOST_BYTES / 2 - 1) + "b";
        let of_folders = "**/a/".repeat(MOST_BYTES / 5 - 1) + "b";
        let began = Instant::now();

        assert!(!names(&of_one_name, &"a".repeat(4096)));
        assert!(!names(&of_folders, &vec!["a"; 2048].join("/")));
        assert!(began.elapsed() < LONG_ENOUGH_FOR_ANY_MACHINE);
    }

    #[test]
    fn a_pattern_stays_inside_its_folder() {
        for leaves in [
            "",
            "/a.wav",
            "../a.wav",
            "a/../b.wav",
            "a//b",
            "a/",
            "./a",
            "a\\b",
        ] {
            assert_eq!(Pattern::read(leaves), Err(Unnamed::LeadsOut), "{leaves}");
        }

        assert_eq!(
            Pattern::read(&"a".repeat(MOST_BYTES + 1)),
            Err(Unnamed::TooLong)
        );
    }
}
