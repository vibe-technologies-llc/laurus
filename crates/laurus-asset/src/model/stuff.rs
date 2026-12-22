use super::{Cut, Material, Surface};

const METAL_FROM: f32 = 0.5;
const NAMED: [(&str, Stuff); 14] = [
    ("wood", Stuff::Wood),
    ("wooden", Stuff::Wood),
    ("timber", Stuff::Wood),
    ("plank", Stuff::Wood),
    ("planks", Stuff::Wood),
    ("plywood", Stuff::Wood),
    ("cloth", Stuff::Cloth),
    ("fabric", Stuff::Cloth),
    ("curtain", Stuff::Cloth),
    ("curtains", Stuff::Cloth),
    ("carpet", Stuff::Cloth),
    ("rug", Stuff::Cloth),
    ("linen", Stuff::Cloth),
    ("velvet", Stuff::Cloth),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Stone,
    Wood,
    Glass,
    Cloth,
    Metal,
}

fn words_in(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut follows_a_small_letter = false;

    for letter in name.chars() {
        let begins_a_word = letter.is_uppercase() && follows_a_small_letter;

        if begins_a_word || !letter.is_alphabetic() {
            words.push(String::new());
        }

        if letter.is_alphabetic()
            && let Some(word) = words.last_mut()
        {
            word.extend(letter.to_lowercase());
        }

        follows_a_small_letter = letter.is_lowercase();
    }

    words
}

impl Stuff {
    pub const ALL: [Self; 5] = [
        Self::Stone,
        Self::Wood,
        Self::Glass,
        Self::Cloth,
        Self::Metal,
    ];

    pub const fn number(self) -> u8 {
        self as u8
    }

    pub fn numbered(number: u8) -> Option<Self> {
        Self::ALL.get(usize::from(number)).copied()
    }

    pub fn named_in(name: &str) -> Option<Self> {
        let mut named = words_in(name).into_iter().filter_map(|word| {
            NAMED
                .iter()
                .find(|(plain, _)| word == *plain)
                .map(|(_, stuff)| *stuff)
        });

        let first = named.next()?;

        named.all(|stuff| stuff == first).then_some(first)
    }

    pub fn metal_by(factor: f32, of_its_texture: f32) -> Option<Self> {
        (factor * of_its_texture >= METAL_FROM).then_some(Self::Metal)
    }
}

impl Surface {
    fn is_plainly_metal(&self) -> bool {
        match self {
            Self::MetalAndRoughness {
                metalness,
                texture: None,
                ..
            } => *metalness >= METAL_FROM,

            Self::SpecularAndGloss {
                specular,
                texture: None,
                ..
            } => specular.iter().any(|part| *part >= METAL_FROM),

            Self::MetalAndRoughness { .. } | Self::SpecularAndGloss { .. } => false,
        }
    }
}

impl Material {
    pub fn is_seen_through(&self) -> bool {
        let is_faint_all_over = self.cut == Cut::ByChance && self.colour.texture.is_none();

        self.transmission > 0.0 || is_faint_all_over
    }

    pub fn made_of(&self) -> Stuff {
        if self.is_seen_through() {
            return Stuff::Glass;
        }

        self.said_to_be
            .unwrap_or(if self.surface.is_plainly_metal() {
                Stuff::Metal
            } else {
                Stuff::Stone
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Stuff;

    #[test]
    fn a_name_says_wood_or_cloth_only_by_a_plain_word_of_it() {
        for (name, stuff) in [
            ("wood", Some(Stuff::Wood)),
            ("MI_OldWood_02", Some(Stuff::Wood)),
            ("WoodenPlanks", Some(Stuff::Wood)),
            ("wood.001", Some(Stuff::Wood)),
            ("Curtain_Blue", Some(Stuff::Cloth)),
            ("CARPET", Some(Stuff::Cloth)),
            ("élanVelvet", Some(Stuff::Cloth)),
            ("Hollywood", None),
            ("drugstore", None),
            ("wood under a carpet", None),
            ("Material #7", None),
            ("", None),
        ] {
            assert_eq!(Stuff::named_in(name), stuff, "{name}");
        }
    }

    #[test]
    fn every_stuff_comes_back_by_its_number() {
        for stuff in Stuff::ALL {
            assert_eq!(Stuff::numbered(stuff.number()), Some(stuff));
        }

        assert_eq!(Stuff::numbered(Stuff::ALL.len() as u8), None);
    }
}
