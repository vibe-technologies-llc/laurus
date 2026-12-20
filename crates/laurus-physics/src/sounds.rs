#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sounds {
    #[default]
    Stone,
    Wood,
    Glass,
    Cloth,
    Metal,
    Earth,
    Water,
}

impl Sounds {
    pub const ALL: [Self; 7] = [
        Self::Stone,
        Self::Wood,
        Self::Glass,
        Self::Cloth,
        Self::Metal,
        Self::Earth,
        Self::Water,
    ];
    pub const NAMES: [&'static str; 7] =
        ["stone", "wood", "glass", "cloth", "metal", "earth", "water"];

    pub fn named(name: &str) -> Self {
        Self::NAMES
            .iter()
            .position(|named| *named == name)
            .map_or(Self::Stone, |at| Self::ALL[at])
    }

    pub const fn name(self) -> &'static str {
        Self::NAMES[self.number() as usize]
    }

    pub const fn number(self) -> u8 {
        self as u8
    }

    pub fn numbered(number: u8) -> Self {
        Self::ALL
            .get(usize::from(number))
            .copied()
            .unwrap_or_default()
    }

    pub const fn absorbs(self) -> [f32; 3] {
        match self {
            Self::Stone => [0.01, 0.02, 0.03],
            Self::Wood => [0.15, 0.10, 0.08],
            Self::Glass => [0.18, 0.04, 0.02],
            Self::Cloth => [0.07, 0.50, 0.65],
            Self::Metal => [0.02, 0.02, 0.03],
            Self::Earth => [0.15, 0.35, 0.60],
            Self::Water => [0.01, 0.01, 0.02],
        }
    }

    pub const fn kept_through_decibels(self) -> [f32; 3] {
        match self {
            Self::Stone => [40.0, 50.0, 60.0],
            Self::Wood => [20.0, 25.0, 30.0],
            Self::Glass => [22.0, 28.0, 32.0],
            Self::Cloth => [3.0, 5.0, 8.0],
            Self::Metal => [25.0, 30.0, 35.0],
            Self::Earth | Self::Water => [60.0, 70.0, 80.0],
        }
    }

    pub fn lets_through(self) -> [f32; 3] {
        self.kept_through_decibels()
            .map(|decibels| 10.0_f32.powf(-decibels / 20.0))
    }

    pub fn reflects(self) -> [f32; 3] {
        self.absorbs().map(|absorbed| (1.0 - absorbed).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::Sounds;

    #[test]
    fn every_kind_of_stuff_is_known_by_its_name_and_its_number() {
        for sounds in Sounds::ALL {
            assert_eq!(Sounds::named(sounds.name()), sounds);
            assert_eq!(Sounds::numbered(sounds.number()), sounds);
        }

        assert_eq!(Sounds::named("cheese"), Sounds::Stone);
        assert_eq!(Sounds::numbered(200), Sounds::Stone);
    }

    #[test]
    fn a_curtain_lets_more_through_than_a_wall_and_takes_more_of_the_highs() {
        let curtain = Sounds::Cloth;
        let wall = Sounds::Stone;

        assert!(curtain.lets_through()[1] > 100.0 * wall.lets_through()[1]);
        assert!(curtain.absorbs()[2] > 10.0 * wall.absorbs()[2]);
        assert!(
            Sounds::ALL
                .iter()
                .flat_map(|sounds| sounds.lets_through().into_iter().chain(sounds.reflects()))
                .all(|share| (0.0..=1.0).contains(&share))
        );
    }
}
