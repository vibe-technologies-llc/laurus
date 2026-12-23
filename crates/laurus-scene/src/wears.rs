use std::collections::BTreeMap;

pub const EVERY_SLOT: Option<&str> = None;
const BEFORE_ITS_FILE: char = ':';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wears {
    everywhere: String,
    by_slot: BTreeMap<String, String>,
}

impl Wears {
    pub fn read(text: &str) -> Self {
        let mut wears = Self::default();

        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            match line.rsplit_once(BEFORE_ITS_FILE) {
                Some((slot, file)) => wears.puts(Some(slot.trim()), file.trim()),
                None => wears.puts(EVERY_SLOT, line),
            }
        }

        wears
    }

    pub fn puts(&mut self, slot: Option<&str>, file: &str) {
        match slot {
            Some(slot) => {
                self.by_slot.insert(slot.to_owned(), file.to_owned());
            }

            None => file.clone_into(&mut self.everywhere),
        }
    }

    #[must_use]
    pub fn with(mut self, slot: Option<&str>, file: &str) -> Self {
        match slot {
            Some(slot) if file == self.everywhere => {
                self.by_slot.remove(slot);
            }

            Some(_) => self.puts(slot, file),

            None => {
                self.by_slot.clear();
                self.puts(EVERY_SLOT, file);
            }
        }

        self
    }

    pub fn on(&self, slot: &str) -> Option<&str> {
        self.by_slot
            .get(slot)
            .or(Some(&self.everywhere))
            .map(String::as_str)
            .filter(|file| !file.is_empty())
    }

    pub fn said_of(&self, slot: Option<&str>) -> Option<&str> {
        match slot {
            Some(slot) => self.by_slot.get(slot).map(String::as_str),
            None => Some(self.everywhere.as_str()).filter(|file| !file.is_empty()),
        }
    }

    #[must_use]
    pub fn without(mut self, slot: Option<&str>) -> Self {
        match slot {
            Some(slot) => {
                self.by_slot.remove(slot);
            }

            None => self.everywhere.clear(),
        }

        self
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        [&self.everywhere]
            .into_iter()
            .chain(self.by_slot.values())
            .map(String::as_str)
            .filter(|file| !file.is_empty())
    }

    pub fn slots(&self) -> impl Iterator<Item = &str> {
        self.by_slot.keys().map(String::as_str)
    }

    pub fn renamed(&self, called: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let mut is_changed = false;

        let mut anew = |file: &str| {
            called(file).filter(|_| !file.is_empty()).map_or_else(
                || file.to_owned(),
                |now| {
                    is_changed = true;
                    now
                },
            )
        };

        let renamed = Self {
            everywhere: anew(&self.everywhere),
            by_slot: self
                .by_slot
                .iter()
                .map(|(slot, file)| (slot.clone(), anew(file)))
                .collect(),
        };

        is_changed.then_some(renamed)
    }

    pub fn written(&self) -> String {
        let everywhere = (!self.everywhere.is_empty()).then(|| self.everywhere.clone());

        everywhere
            .into_iter()
            .chain(
                self.by_slot
                    .iter()
                    .map(|(slot, file)| format!("{slot}{BEFORE_ITS_FILE} {file}")),
            )
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::{EVERY_SLOT, Wears};

    const A_CAR: &str = "paint.toml\nGlass: panes/dark.toml\n Trim : chrome: x.toml \nSeats:\n";

    #[test]
    fn a_slot_wears_what_is_said_of_it_and_the_rest_what_is_said_of_all() {
        let wears = Wears::read(A_CAR);

        assert_eq!(wears.on("Body"), Some("paint.toml"));
        assert_eq!(wears.on("Glass"), Some("panes/dark.toml"));
        assert_eq!(wears.on("Trim : chrome"), Some("x.toml"));
        assert_eq!(wears.on("Seats"), None);
        assert_eq!(Wears::read("").on("Body"), None);
        assert_eq!(Wears::read(&wears.written()), wears);
        assert_eq!(wears.files().count(), 3);
        assert_eq!(wears.said_of(Some("Body")), None);
        assert_eq!(wears.said_of(Some("Seats")), Some(""));
        assert_eq!(wears.said_of(EVERY_SLOT), Some("paint.toml"));
        assert_eq!(
            wears.clone().without(Some("Seats")).on("Seats"),
            Some("paint.toml")
        );
        assert_eq!(wears.clone().without(EVERY_SLOT).on("Body"), None);
    }

    #[test]
    fn all_of_it_is_dressed_at_once_and_a_slot_that_wears_the_same_is_not_said() {
        let wears = Wears::read(A_CAR);

        let all = wears.clone().with(EVERY_SLOT, "gold.toml");
        let one = all.clone().with(Some("Glass"), "clear.toml");
        let own = one.clone().with(Some("Glass"), "");

        assert_eq!(all.written(), "gold.toml");
        assert_eq!(one.written(), "gold.toml\nGlass: clear.toml");
        assert_eq!(own.on("Glass"), None);
        assert_eq!(one.with(Some("Glass"), "gold.toml"), all);
        assert_eq!(all.with(EVERY_SLOT, "").written(), "");
    }

    #[test]
    fn a_file_called_otherwise_is_worn_under_its_new_name() {
        let wears = Wears::read(A_CAR);

        let renamed = wears.renamed(|file| (file == "x.toml").then(|| "y.toml".to_owned()));

        assert_eq!(
            renamed.expect("it is changed").on("Trim : chrome"),
            Some("y.toml")
        );
        assert!(wears.renamed(|_| None).is_none());
    }
}
