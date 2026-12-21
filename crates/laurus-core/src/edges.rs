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

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Filter {
    #[default]
    Smooth,
    Nearest,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sampling {
    pub edges: Edges,
    pub filter: Filter,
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

impl Filter {
    const ALL: [Self; 2] = [Self::Smooth, Self::Nearest];
}

impl Sampling {
    pub const SMOOTH_AND_REPEATED: Self = Self {
        edges: Edges::REPEATED,
        filter: Filter::Smooth,
    };

    pub const COUNT: u8 = Edges::COUNT * Filter::ALL.len() as u8;

    pub const fn number(self) -> u8 {
        self.edges.number() + self.filter as u8 * Edges::COUNT
    }

    pub fn numbered(number: u8) -> Option<Self> {
        Some(Self {
            edges: Edges::numbered(number % Edges::COUNT)?,
            filter: *Filter::ALL.get(usize::from(number / Edges::COUNT))?,
        })
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).filter_map(Self::numbered)
    }
}

#[cfg(test)]
mod tests {
    use super::{Edge, Edges, Filter, Sampling};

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

    #[test]
    fn each_way_of_sampling_has_a_number_of_its_own_and_a_smooth_one_keeps_that_of_its_edges() {
        let all: Vec<Sampling> = Sampling::all().collect();

        assert_eq!(Sampling::SMOOTH_AND_REPEATED, Sampling::default());
        assert_eq!(Sampling::SMOOTH_AND_REPEATED.number(), 0);
        assert_eq!(all.len(), 18);
        assert!(
            (0..)
                .zip(&all)
                .all(|(number, sampling)| sampling.number() == number)
        );
        assert!(Edges::all().all(|edges| Sampling::numbered(edges.number())
            == Some(Sampling {
                edges,
                filter: Filter::Smooth,
            })));
        assert_eq!(
            Sampling::numbered(14),
            Some(Sampling {
                edges: Edges::numbered(5).expect("a pair"),
                filter: Filter::Nearest,
            })
        );
        assert_eq!(Sampling::numbered(Sampling::COUNT), None);
        assert_eq!(Sampling::numbered(u8::MAX), None);
    }
}
