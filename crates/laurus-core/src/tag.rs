#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag<'a> {
    pub closes: bool,
    pub name: &'a str,
    pub argument: &'a str,
}

const CLOSES_BEFORE_ITS_NAME: char = '/';
const BETWEEN_NAME_AND_ARGUMENT: [char; 3] = ['.', ' ', '\t'];

impl<'a> Tag<'a> {
    pub fn read(inside: &'a str) -> Self {
        let (closes, named) = match inside.strip_prefix(CLOSES_BEFORE_ITS_NAME) {
            Some(named) => (true, named),
            None => (false, inside),
        };
        let (name, argument) = named
            .split_once(BETWEEN_NAME_AND_ARGUMENT)
            .unwrap_or((named, ""));

        Self {
            closes,
            name,
            argument: argument.trim(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tag;

    #[test]
    fn a_tag_says_whether_it_closes_its_name_and_what_follows_it() {
        let read = |inside| {
            let Tag {
                closes,
                name,
                argument,
            } = Tag::read(inside);

            (closes, name, argument)
        };

        assert_eq!(read("b"), (false, "b", ""));
        assert_eq!(read("/i"), (true, "i", ""));
        assert_eq!(read("c warn"), (false, "c", "warn"));
        assert_eq!(read("c.red"), (false, "c", "red"));
        assert_eq!(read("v\tRoger "), (false, "v", "Roger"));
        assert_eq!(read(""), (false, "", ""));
    }
}
