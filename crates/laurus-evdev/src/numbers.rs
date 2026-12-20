use std::collections::VecDeque;

use laurus_platform::{MOST_PADS, PadId, PadModel};

const MOST_REMEMBERED: usize = 2 * MOST_PADS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KnownBy {
    ItsName { model: PadModel, name: String },
    WhereItIsPluggedIn { model: PadModel, port: String },
}

#[derive(Debug, Default)]
pub struct Numbers {
    last: u64,
    given: VecDeque<(KnownBy, PadId)>,
}

impl KnownBy {
    pub fn of(model: PadModel, name: Option<&str>, port: Option<&str>) -> Self {
        match name.filter(|name| !name.trim().is_empty()) {
            Some(name) => Self::ItsName {
                model,
                name: name.to_owned(),
            },

            None => Self::WhereItIsPluggedIn {
                model,
                port: port.unwrap_or_default().to_owned(),
            },
        }
    }
}

impl Numbers {
    pub fn number_of(&mut self, known_by: &KnownBy, is_there: impl Fn(PadId) -> bool) -> PadId {
        let comes_back = self
            .given
            .iter()
            .find(|(other, pad)| other == known_by && !is_there(*pad))
            .map(|(_, pad)| *pad);

        comes_back.unwrap_or_else(|| {
            if self.given.len() >= MOST_REMEMBERED
                && let Some(gone) = self.given.iter().position(|(_, pad)| !is_there(*pad))
            {
                self.given.remove(gone);
            }

            self.last += 1;

            let pad = PadId(self.last);

            self.given.push_back((known_by.clone(), pad));

            pad
        })
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{PadId, PadModel};

    use super::{KnownBy, MOST_REMEMBERED, Numbers};

    const MODEL: PadModel = PadModel {
        vendor: 1,
        product: 2,
        version: 3,
    };

    fn in_port(port: &str) -> KnownBy {
        KnownBy::of(MODEL, Some(""), Some(port))
    }

    fn named(name: &str, port: &str) -> KnownBy {
        KnownBy::of(MODEL, Some(name), Some(port))
    }

    #[test]
    fn a_pad_that_comes_back_has_the_number_it_had_and_two_at_once_never_share_one() {
        let mut numbers = Numbers::default();
        let nowhere = |_| false;

        let first = numbers.number_of(&in_port("a"), nowhere);
        let other = numbers.number_of(&in_port("b"), nowhere);

        assert_ne!(first, other);
        assert_eq!(numbers.number_of(&in_port("a"), nowhere), first);

        let twin = numbers.number_of(&in_port("a"), |pad| pad == first);

        assert!(twin != first && twin != other);
        assert_eq!(
            numbers.number_of(&in_port("a"), |pad| pad == first),
            twin,
            "the one that is gone is the one that comes back"
        );
    }

    #[test]
    fn a_pad_with_a_name_of_its_own_is_known_in_whatever_it_is_plugged_into() {
        let mut numbers = Numbers::default();

        let pad = numbers.number_of(&named("e4:17", "a"), |_| false);

        assert_eq!(numbers.number_of(&named("e4:17", "b"), |_| false), pad);
        assert_ne!(numbers.number_of(&named("e4:18", "a"), |_| false), pad);
    }

    #[test]
    fn however_many_pads_come_and_go_only_so_many_are_remembered_and_none_that_is_there_is_forgotten()
     {
        let mut numbers = Numbers::default();

        let stays = numbers.number_of(&in_port("stays"), |_| false);
        let is_there = |pad: PadId| pad == stays;

        for port in 0..1000 {
            numbers.number_of(&in_port(&port.to_string()), is_there);
        }

        assert_eq!(numbers.given.len(), MOST_REMEMBERED);
        assert!(numbers.given.iter().any(|(_, pad)| *pad == stays));
    }
}
