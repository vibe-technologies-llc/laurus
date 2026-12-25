use std::ops::Range;

use bevy_ecs::component::Component;

use crate::speech::keys::Around;

pub static UNEMPHASISED: Emphasised = Emphasised(Vec::new());

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Tint([u32; 3]);

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct Emphasis {
    pub leans: bool,
    pub is_heavy: bool,
    pub is_underlined: bool,
    pub around: Around,
    pub colour: Option<Tint>,
}

impl Tint {
    pub fn of(colour: [f32; 3]) -> Self {
        Self(colour.map(f32::to_bits))
    }

    pub fn colour(self) -> [f32; 3] {
        self.0.map(f32::from_bits)
    }
}

impl Emphasis {
    pub const PLAIN: Self = Self {
        leans: false,
        is_heavy: false,
        is_underlined: false,
        around: Around::Nothing,
        colour: None,
    };
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct UpTo {
    end: usize,
    emphasis: Emphasis,
}

#[derive(Clone, Debug, Default, Hash, PartialEq, Eq, Component)]
pub struct Emphasised(Vec<UpTo>);

impl Emphasised {
    pub fn read<'a>(spans: impl IntoIterator<Item = (&'a str, Emphasis)>) -> (String, Self) {
        let mut says = String::new();
        let mut parts: Vec<UpTo> = Vec::new();

        for (span, emphasis) in spans {
            says.push_str(span);

            match parts.last_mut().filter(|last| last.emphasis == emphasis) {
                Some(last) => last.end = says.len(),

                None => parts.push(UpTo {
                    end: says.len(),
                    emphasis,
                }),
            }
        }

        if parts
            .iter()
            .all(|part| part.emphasis == Emphasis::default())
        {
            parts.clear();
        }

        (says, Self(parts))
    }

    pub fn within(&self, says: &str, part: Range<usize>) -> Vec<(Range<usize>, Emphasis)> {
        let mut pieces = Vec::new();
        let mut from = part.start;

        let first = self.0.partition_point(|one| one.end <= from);

        for UpTo { end, emphasis } in &self.0[first..] {
            let to = says.floor_char_boundary((*end).min(part.end));

            if to > from {
                pieces.push((from..to, *emphasis));
                from = to;
            }

            if from >= part.end {
                break;
            }
        }

        if from < part.end {
            pieces.push((from..part.end, Emphasis::default()));
        }

        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::{Emphasis, Emphasised};

    const PLAIN: Emphasis = Emphasis::PLAIN;
    const LEANS: Emphasis = Emphasis {
        leans: true,
        ..PLAIN
    };

    #[test]
    fn a_part_of_the_words_is_cut_where_their_emphasis_changes() {
        let (says, emphasised) = Emphasised::read([
            ("one ", PLAIN),
            ("tw", LEANS),
            ("ó", LEANS),
            (" three", PLAIN),
        ]);

        assert_eq!(says, "one twó three");
        assert_eq!(
            emphasised.within(&says, 0..says.len()),
            [(0..4, PLAIN), (4..8, LEANS), (8..14, PLAIN)]
        );
        assert_eq!(emphasised.within(&says, 5..8), [(5..8, LEANS)]);
        assert_eq!(emphasised.within(&says, 9..9), []);
    }

    #[test]
    fn words_longer_or_other_than_those_emphasised_are_never_cut_within_a_letter() {
        let (_, emphasised) = Emphasised::read([("a", PLAIN), ("bc", LEANS)]);

        let says = "ążźć and on";

        for (range, _) in emphasised.within(says, 0..says.len()) {
            assert!(says.get(range).is_some());
        }

        assert_eq!(
            emphasised.within(says, 0..says.len()).last(),
            Some(&(2..says.len(), PLAIN))
        );
    }

    #[test]
    fn words_with_nothing_emphasised_are_as_plain_words_are() {
        let (_, emphasised) = Emphasised::read([("one", PLAIN), ("", PLAIN)]);

        assert_eq!(emphasised, Emphasised::default());
    }
}
