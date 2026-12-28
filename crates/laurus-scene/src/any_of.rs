use toml::{Table, Value};

pub const MOST_FILES: usize = 64;
pub const MOST_ENTITIES: usize = 16;
const BETWEEN: char = '\n';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnyOf(Vec<String>);

impl AnyOf {
    pub fn read(text: &str) -> Self {
        if !text.contains(BETWEEN) {
            return Self::default().with(0, text);
        }

        text.lines()
            .map(str::trim)
            .fold(Self::default(), |all, file| all.and(file))
    }

    pub fn each(&self) -> impl ExactSizeIterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    pub const fn len(&self) -> usize {
        self.0.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub const fn is_several(&self) -> bool {
        self.0.len() > 1
    }

    #[must_use]
    pub fn and(self, file: &str) -> Self {
        let past_the_last = self.0.len();

        self.with(past_the_last, file)
    }

    #[must_use]
    pub fn with(mut self, at: usize, file: &str) -> Self {
        let is_named_elsewhere = self
            .0
            .iter()
            .enumerate()
            .any(|(place, named)| place != at && named == file);

        match self.0.get_mut(at) {
            Some(_) if file.is_empty() || is_named_elsewhere => {
                self.0.remove(at);
            }

            Some(held) => file.clone_into(held),
            None if file.is_empty() || is_named_elsewhere => {}
            None => self.0.push(file.to_owned()),
        }

        self
    }

    #[must_use]
    pub fn moved(mut self, from: usize, to: usize) -> Self {
        if from < self.0.len() && to < self.0.len() && from != to {
            let file = self.0.remove(from);

            self.0.insert(to, file);
        }

        self
    }

    pub fn renamed(&self, called: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let mut is_changed = false;

        let renamed = self.each().fold(Self::default(), |all, file| {
            let anew = called(file);

            is_changed |= anew.is_some();
            all.and(anew.as_deref().unwrap_or(file))
        });

        is_changed.then_some(renamed)
    }

    pub fn written(&self) -> String {
        self.0.join("\n")
    }
}

pub fn names_anew_in(table: &mut Table, key: &str, anew: impl Fn(&str) -> Option<String>) {
    let renamed = table
        .get(key)
        .and_then(Value::as_str)
        .and_then(|text| AnyOf::read(text).renamed(anew));

    match renamed {
        None => {}

        Some(nobody) if nobody.is_empty() => {
            table.remove(key);
        }

        Some(renamed) => {
            table.insert(key.to_owned(), renamed.written().into());
        }
    }
}

#[cfg(test)]
mod tests {
    use toml::Table;

    use super::{AnyOf, MOST_ENTITIES, names_anew_in};
    use crate::value::{Kind, Refused, Value};

    #[test]
    fn a_text_of_one_line_is_that_one_file_as_it_is_written() {
        let one = AnyOf::read(" a step.ogg");

        assert_eq!(one.each().collect::<Vec<_>>(), [" a step.ogg"]);
        assert_eq!(one.written(), " a step.ogg");
        assert!(!one.is_several());
        assert!(AnyOf::read("").is_empty());
        assert_eq!(AnyOf::read("").written(), "");
    }

    #[test]
    fn a_file_a_line_is_one_of_them_and_none_is_among_them_twice() {
        let several = AnyOf::read("\n a.ogg \n\nb.ogg\na.ogg\n");

        assert_eq!(several.each().collect::<Vec<_>>(), ["a.ogg", "b.ogg"]);
        assert_eq!(several.written(), "a.ogg\nb.ogg");
        assert!(several.is_several());
    }

    #[test]
    fn one_is_put_in_the_place_of_another_added_past_the_last_and_taken_out_by_nothing() {
        let two = AnyOf::read("a.ogg\nb.ogg");

        assert_eq!(two.clone().with(0, "c.ogg").written(), "c.ogg\nb.ogg");
        assert_eq!(two.clone().and("c.ogg").written(), "a.ogg\nb.ogg\nc.ogg");
        assert_eq!(two.clone().and("a.ogg"), two);
        assert_eq!(two.clone().with(0, "").written(), "b.ogg");
        assert_eq!(two.clone().with(1, "a.ogg").written(), "a.ogg");
        assert_eq!(two.clone().with(1, "b.ogg"), two);
    }

    #[test]
    fn one_file_is_moved_among_the_others() {
        let three = AnyOf::read("a.ogg\nb.ogg\nc.ogg");

        assert_eq!(three.clone().moved(0, 2).written(), "b.ogg\nc.ogg\na.ogg");
        assert_eq!(three.clone().moved(2, 0).written(), "c.ogg\na.ogg\nb.ogg");
        assert_eq!(three.clone().moved(1, 1), three);
    }

    #[test]
    fn a_file_called_otherwise_stands_where_it_stood_under_its_new_name() {
        let two = AnyOf::read("a.ogg\nb.ogg");

        let renamed = two.renamed(|file| (file == "a.ogg").then(|| "steps/a.ogg".to_owned()));

        assert_eq!(
            renamed.expect("it is changed").written(),
            "steps/a.ogg\nb.ogg"
        );
        assert!(two.renamed(|_| None).is_none());
    }

    #[test]
    fn several_are_named_anew_at_once_so_two_that_swapped_their_names_stay_both() {
        let mut table = Table::from_iter([("follows".to_owned(), "hen\nfox\ncow".into())]);
        let swapped = |said: &str| match said {
            "hen" => Some("fox".to_owned()),
            "fox" => Some("hen".to_owned()),
            _ => None,
        };

        names_anew_in(&mut table, "follows", swapped);

        assert_eq!(table["follows"].as_str(), Some("fox\nhen\ncow"));

        names_anew_in(&mut table, "follows", |_| Some(String::new()));

        assert!(table.is_empty());
    }

    #[test]
    fn no_more_entities_are_named_by_one_field_than_there_may_be() {
        let of = |many: usize| {
            let named: Vec<String> = (0..many).map(|at| format!("hen_{at}")).collect();

            Kind::Entities.refuses(&Value::Text(named.join("\n")))
        };

        assert_eq!(of(MOST_ENTITIES), None);
        assert_eq!(
            of(MOST_ENTITIES + 1),
            Some(Refused::TooManyEntities {
                most: MOST_ENTITIES
            })
        );
    }
}
