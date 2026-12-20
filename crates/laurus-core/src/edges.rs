#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Edge {
    #[default]
    Repeated,
    Held,
    Mirrored,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edges {
    pub across: Edge,
    pub down: Edge,
}

impl Edge {
    const ALL: [Self; 3] = [Self::Repeated, Self::Held, Self::Mirrored];
}

impl Edges {
    pub const REPEATED: Self = Self {
        across: Edge::Repeated,
        down: Edge::Repeated,
    };

    pub const COUNT: u8 = (Edge::ALL.len() * Edge::ALL.len()) as u8;

    pub const fn number(self) -> u8 {
        self.across as u8 + self.down as u8 * Edge::ALL.len() as u8
    }

    pub fn numbered(number: u8) -> Option<Self> {
        let number = usize::from(number);

        Some(Self {
            across: Edge::ALL[number % Edge::ALL.len()],
            down: *Edge::ALL.get(number / Edge::ALL.len())?,
        })
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).filter_map(Self::numbered)
    }
}

#[cfg(test)]
mod tests {
    use super::{Edge, Edges};

    #[test]
    fn each_pair_of_edges_has_a_number_of_its_own_and_zero_repeats() {
        let all: Vec<Edges> = Edges::all().collect();

        assert_eq!(Edges::REPEATED.number(), 0);
        assert_eq!(all.len(), 9);
        assert!(
            (0..)
                .zip(&all)
                .all(|(number, edges)| edges.number() == number)
        );
        assert_eq!(
            Edges::numbered(5),
            Some(Edges {
                across: Edge::Mirrored,
                down: Edge::Held,
            })
        );
        assert_eq!(Edges::numbered(Edges::COUNT), None);
        assert_eq!(Edges::numbered(u8::MAX), None);
    }
}
