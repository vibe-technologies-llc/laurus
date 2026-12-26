use std::collections::BTreeSet;

pub const MOST_SCREENS: usize = 16;
pub const MOST_LETTERS_SAID_OF_A_SCREEN: usize = 64;

const SAID_WHERE_NOTHING_IS_KNOWN: &str = "unknown";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenNamed {
    pub make: String,
    pub model: String,
    pub connector: String,
}

fn kept(said: &str) -> String {
    said.chars()
        .filter(|letter| !letter.is_control())
        .take(MOST_LETTERS_SAID_OF_A_SCREEN)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn tells_something(said: &str) -> bool {
    !said.is_empty() && !said.eq_ignore_ascii_case(SAID_WHERE_NOTHING_IS_KNOWN)
}

impl ScreenNamed {
    pub fn said(make: &str, model: &str, connector: &str) -> Self {
        Self {
            make: kept(make),
            model: kept(model),
            connector: kept(connector),
        }
    }

    pub fn is_told_apart(&self) -> bool {
        [&self.make, &self.model, &self.connector]
            .into_iter()
            .any(|said| tells_something(said))
    }

    pub fn called(&self) -> String {
        let made: Vec<&str> = [&self.make, &self.model]
            .into_iter()
            .map(String::as_str)
            .filter(|said| tells_something(said))
            .collect();

        if made.is_empty() {
            self.connector.clone()
        } else {
            made.join(" ")
        }
    }

    fn is_made_as(&self, other: &Self) -> bool {
        (tells_something(&self.make) || tells_something(&self.model))
            && self.make == other.make
            && self.model == other.model
    }
}

pub fn screen_meant(wanted: &ScreenNamed, there: &[ScreenNamed]) -> Option<usize> {
    there.iter().position(|one| one == wanted).or_else(|| {
        let mut made_alike = there
            .iter()
            .enumerate()
            .filter(|(_, one)| one.is_made_as(wanted));

        let (at, _) = made_alike.next()?;

        made_alike.next().is_none().then_some(at)
    })
}

pub fn screens_called(there: &[ScreenNamed]) -> Vec<String> {
    let plainly: Vec<String> = there.iter().map(ScreenNamed::called).collect();
    let mut taken = BTreeSet::new();

    there
        .iter()
        .zip(&plainly)
        .map(|(screen, plain)| {
            let is_shared = plainly.iter().filter(|other| *other == plain).count() > 1;

            let told = if is_shared && !screen.connector.is_empty() && *plain != screen.connector {
                format!("{plain} ({})", screen.connector)
            } else {
                plain.clone()
            };
            let mut called = told.clone();
            let mut number = 1;

            while !taken.insert(called.clone()) {
                number += 1;
                called = format!("{told} {number}");
            }

            called
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{MOST_LETTERS_SAID_OF_A_SCREEN, ScreenNamed, screen_meant, screens_called};

    #[test]
    fn a_screen_is_called_by_its_make_and_model_and_by_its_connector_where_they_say_nothing() {
        assert_eq!(
            ScreenNamed::said("Dell", "U2720Q", "DP-1").called(),
            "Dell U2720Q"
        );
        assert_eq!(ScreenNamed::said("", "Panel", "eDP-1").called(), "Panel");
        assert_eq!(
            ScreenNamed::said("Unknown", "unknown", "HDMI-A-1").called(),
            "HDMI-A-1"
        );
        assert!(!ScreenNamed::said("", "unknown", "").is_told_apart());
    }

    #[test]
    fn what_a_compositor_says_of_a_screen_is_bounded_and_without_control_letters() {
        let said = ScreenNamed::said("a\0\nb ", &"long".repeat(100), " DP-1");

        assert_eq!(said.make, "ab");
        assert_eq!(said.model.len(), MOST_LETTERS_SAID_OF_A_SCREEN);
        assert_eq!(said.connector, "DP-1");
    }

    #[test]
    fn screens_that_are_called_alike_are_told_apart() {
        let there = [
            ScreenNamed::said("Dell", "U2720Q", "DP-1"),
            ScreenNamed::said("Dell", "U2720Q", "DP-2"),
            ScreenNamed::said("LG", "TV", "HDMI-A-1"),
            ScreenNamed::said("Acer", "X", ""),
            ScreenNamed::said("Acer", "X", ""),
        ];

        assert_eq!(
            screens_called(&there),
            [
                "Dell U2720Q (DP-1)",
                "Dell U2720Q (DP-2)",
                "LG TV",
                "Acer X",
                "Acer X 2"
            ]
        );
    }

    #[test]
    fn a_screen_is_told_again_by_what_it_is_and_where_it_is_plugged_and_never_by_its_number() {
        let wanted = ScreenNamed::said("Dell", "U2720Q", "DP-1");
        let other = ScreenNamed::said("LG", "TV", "DP-1");
        let moved = ScreenNamed::said("Dell", "U2720Q", "DP-3");
        let twin = ScreenNamed::said("Dell", "U2720Q", "DP-4");

        assert_eq!(
            screen_meant(&wanted, &[other.clone(), wanted.clone()]),
            Some(1)
        );
        assert_eq!(
            screen_meant(&wanted, &[other.clone(), moved.clone()]),
            Some(1)
        );
        assert_eq!(screen_meant(&wanted, std::slice::from_ref(&other)), None);
        assert_eq!(screen_meant(&wanted, &[moved, twin.clone()]), None);
        assert_eq!(screen_meant(&wanted, &[twin, wanted.clone()]), Some(1));

        let nameless = ScreenNamed::said("unknown", "unknown", "HDMI-A-1");

        assert_eq!(
            screen_meant(&nameless, std::slice::from_ref(&nameless)),
            Some(0)
        );
        assert_eq!(
            screen_meant(
                &nameless,
                &[ScreenNamed::said("unknown", "unknown", "HDMI-A-2")]
            ),
            None
        );
    }
}
