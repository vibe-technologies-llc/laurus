use std::path::{Component, Path};

pub fn name_within(inside: &Path) -> Option<String> {
    let mut name = String::new();

    for part in inside.components() {
        match part {
            Component::CurDir => {}

            Component::Normal(part) => {
                if !name.is_empty() {
                    name.push('/');
                }

                name.push_str(part.to_str()?);
            }

            _ => return None,
        }
    }

    (!name.is_empty()).then_some(name)
}

pub fn is_one_file(one: &str, other: &str) -> bool {
    one == other
        || name_within(Path::new(one))
            .is_some_and(|one| name_within(Path::new(other)).is_some_and(|other| one == other))
}

#[cfg(test)]
mod tests {
    use super::is_one_file;

    #[test]
    fn a_file_is_one_however_it_is_written_and_never_one_reached_by_going_up() {
        for written in ["./a/b", "a//b", "a/./b", "a/b"] {
            assert!(is_one_file(written, "a/b"), "{written}");
        }

        assert!(!is_one_file("a/c/../b", "a/b"));
        assert!(!is_one_file("../a/b", "a/b"));
        assert!(!is_one_file("a/c", "a/b"));
    }
}
