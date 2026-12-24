pub const MOST_PROPERTIES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureOf {
    Colour,
    Relief,
    Finish,
    Data,
    Channels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropertyKind {
    Number { usual: f32, least: f32, most: f32 },
    Colour { usual: [f32; 3] },
    Switch { usual: bool },
    Picture { of: PictureOf },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SharedKind {
    Number,
    Colour,
    Switch,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub name: String,
    pub hint: String,
    pub kind: PropertyKind,
    pub word: u32,
    pub shared: Option<String>,
}

impl PictureOf {
    pub const ALL: [Self; 5] = [
        Self::Colour,
        Self::Relief,
        Self::Finish,
        Self::Data,
        Self::Channels,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Colour => "colour",
            Self::Relief => "relief",
            Self::Finish => "finish",
            Self::Data => "data",
            Self::Channels => "channels",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|of| of.name() == name)
    }
}

impl SharedKind {
    pub const ALL: [Self; 3] = [Self::Number, Self::Colour, Self::Switch];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Colour => "colour",
            Self::Switch => "switch",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

impl PropertyKind {
    pub const fn may_share(&self) -> Option<SharedKind> {
        match self {
            Self::Number { .. } => Some(SharedKind::Number),
            Self::Colour { .. } => Some(SharedKind::Colour),
            Self::Switch { .. } => Some(SharedKind::Switch),
            Self::Picture { .. } => None,
        }
    }

    pub fn is_whole(&self) -> bool {
        match self {
            Self::Number { usual, least, most } => {
                least.is_finite()
                    && most.is_finite()
                    && least < most
                    && (*least..=*most).contains(usual)
            }

            Self::Colour { usual } => usual.iter().all(|part| part.is_finite()),
            Self::Switch { .. } | Self::Picture { .. } => true,
        }
    }

    pub const fn words(&self) -> u32 {
        match self {
            Self::Number { .. } | Self::Switch { .. } => 1,
            Self::Picture { .. } => 2,
            Self::Colour { .. } => 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PropertyKind;

    #[test]
    fn a_number_that_is_usual_outside_its_range_or_ranges_over_nothing_is_not_whole() {
        let number = |usual, least, most| PropertyKind::Number { usual, least, most };

        assert!(number(0.5, 0.0, 1.0).is_whole());

        for broken in [
            number(2.0, 0.0, 1.0),
            number(1.0, 1.0, 1.0),
            number(f32::NAN, 0.0, 1.0),
            number(0.0, f32::NEG_INFINITY, 1.0),
            PropertyKind::Colour {
                usual: [0.0, f32::INFINITY, 0.0],
            },
        ] {
            assert!(!broken.is_whole(), "{broken:?}");
        }
    }
}
