use toml::Table;

use crate::{
    error::{Error, Result},
    header::{headed, is_headed_as, undated},
    part::{Look, Part},
    spelt::{Fields, Spelling, written_as_spelt},
    value::{Field, Kind, Step, Value},
};

const KIND: &str = "material";
const AFTER: &str = "after";
pub const MOST_MADE_AFTER: usize = 16;
pub const ALPHA_SOLID: &str = "solid";
pub const ALPHA_CUT: &str = "cut";
pub const ALPHA_BLENDED: &str = "blended";
const SHARE: Kind = Kind::number(0.0, 1.0, "");
const TIMES: Kind = Kind::number(0.001, 1e4, "×");
const PICTURES: Kind = Kind::number(-1e4, 1e4, "");
const NAME_A_FILE: [&str; 6] = [
    AFTER,
    "colour_picture",
    "finish_picture",
    "relief_picture",
    "occlusion_picture",
    "glow_picture",
];

crate::part! {
    "material" => Material says "How a surface looks, in values and pictures." {
        after: String = String::new(), Kind::Text, "The material this one is made after; it says only what differs.";
        colour: [f32; 3] = [1.0; 3], Kind::Colour, "Its colour, which its picture is multiplied by.";
        opacity: f32 = 1.0, SHARE, "How much of it is there, multiplied by the alpha of its picture; heeded where it is cut or blended.";
        colour_picture: String = String::new(), Kind::Text, "The picture of its colour, and of its alpha.";
        metal: f32 = 0.0, SHARE, "How much of a metal it is, multiplied by the blue of its finish picture.";
        roughness: f32 = 1.0, SHARE, "How rough it is, multiplied by the green of its finish picture.";
        finish_picture: String = String::new(), Kind::Text, "The picture of its finish: roughness in green, metal in blue.";
        relief_picture: String = String::new(), Kind::Text, "The normal map of how its surface is raised and sunk.";
        stands_out: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as strongly its relief shows.";
        occlusion_picture: String = String::new(), Kind::Text, "The picture of where little light comes to it, dark in red where it is shut off.";
        occludes: f32 = 1.0, SHARE, "How much its occlusion picture counts.";
        glow: [f32; 3] = [1.0; 3], Kind::Colour, "The colour it glows in, which its picture is multiplied by.";
        nits: f32 = 0.0, Kind::number(0.0, 1e9, "nt"), "How brightly it glows, in nits.";
        glow_picture: String = String::new(), Kind::Text, "The picture of where it glows and in which colours.";
        alpha: String = ALPHA_SOLID.to_owned(), Kind::OneOf(&[ALPHA_SOLID, ALPHA_CUT, ALPHA_BLENDED]), "What becomes of its opacity: solid heeds none, cut has holes where it is low, blended is seen through by it.";
        cut_below: f32 = 0.5, SHARE, "The opacity below which it has holes where it is cut.";
        transmission: f32 = 0.0, SHARE, "How much of the light goes through it as through glass.";
        index: f32 = 1.5, Kind::number(1.0, 4.0, ""), "How strongly it bends light and reflects it: 1.33 is water, 1.5 glass, 2.4 diamond.";
        filled: bool = false, Kind::Flag, "Whether light bends as it goes in and out of a body of it; not, it is a thin pane.";
        left: [f32; 3] = [1.0; 3], Kind::Colour, "The colour white light has left after going some way inside it.";
        left_after: f32 = 1.0, Kind::number(1e-4, 1e5, "m"), "After how many metres that colour is left.";
        lets_through: f32 = 0.0, SHARE, "How much of the light scattered by it comes out behind, as with leaves and cloth.";
        across: f32 = 1.0, TIMES, "How many times its pictures repeat across.";
        down: f32 = 1.0, TIMES, "How many times its pictures repeat down.";
        moved_across: f32 = 0.0, PICTURES, "How far its pictures are moved across, in pictures.";
        moved_down: f32 = 0.0, PICTURES, "How far its pictures are moved down, in pictures.";
    },
    looks: [
        colour, opacity, colour_picture,
        metal, roughness, finish_picture,
        relief_picture, stands_out,
        occlusion_picture, occludes,
        glow, nits, glow_picture,
        alpha, cut_below,
        transmission, index, filled, left, left_after, lets_through,
        across, down, moved_across, moved_down,
    ],
    shown: {
        "" [
            after as "Made after",
        ]
        "Surface" [
            colour as "Colour",
            colour_picture as "Colour picture",
            metal as "Metal",
            roughness as "Roughness",
            finish_picture as "Finish picture",
            relief_picture as "Relief picture",
            stands_out as "Relief" in 0.0 .. 4.0,
            occlusion_picture as "Occlusion",
            occludes as "Occludes",
        ]
        "Glow" [
            glow as "Colour",
            nits as "Brightness" in 0.0 .. 10_000.0,
            glow_picture as "Picture",
        ]
        "Transparency" [
            alpha as "Alpha",
            opacity as "Opacity",
            cut_below as "Cut below",
            lets_through as "Passes light",
        ]
        "Tiling" [
            across as "Across" in 0.1 .. 20.0,
            down as "Down" in 0.1 .. 20.0,
            moved_across as "Moved across" in -1.0 .. 1.0,
            moved_down as "Moved down" in -1.0 .. 1.0,
        ]
        "Glass" [
            transmission as "Transmission",
            index as "Index" in 1.0 .. 2.5,
            filled as "Filled",
            left as "Leaves",
            left_after as "After" in 0.001 .. 10.0,
        ]
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialFile {
    says: Material,
    spelt: Fields,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    pub material: Material,
    pub made_after: Vec<String>,
}

fn looks_said_in(table: &Table) -> Fields {
    Material::LOOKS
        .iter()
        .copied()
        .filter(|look| table.contains_key(*look))
        .collect()
}

impl MaterialFile {
    const STEPS: &'static [Step] = Material::STEPS;

    pub fn is_one(beginning: &str) -> bool {
        is_headed_as(beginning, KIND)
    }

    pub fn saying(says: Material) -> Self {
        let usual = Material::default();

        let spelt = Material::LOOKS
            .iter()
            .copied()
            .filter(|look| says.get(look) != usual.get(look))
            .collect();

        Self { says, spelt }
    }

    pub fn after(file: &str) -> Self {
        Self {
            says: Material {
                after: file.to_owned(),
                ..Material::default()
            },
            spelt: Fields::new(),
        }
    }

    pub fn read(text: &str) -> Result<Self> {
        let table = undated(text, KIND, Self::STEPS)?;
        let says = Material::read(&table).map_err(|source| Error::MaterialSaysWrong { source })?;

        Ok(Self {
            says,
            spelt: looks_said_in(&table),
        })
    }

    pub fn table(&self) -> Table {
        written_as_spelt(&self.says, self.spelt.iter().copied())
    }

    pub fn written(&self) -> String {
        let says = self.table();
        let head = headed(KIND, Self::STEPS);

        if says.is_empty() {
            head
        } else {
            format!("{head}\n{says}")
        }
    }

    pub const fn says(&self) -> &Material {
        &self.says
    }

    pub fn has_said(&self, field: &str) -> bool {
        self.spelt.contains(field) || field == AFTER && !self.says.after.is_empty()
    }

    pub fn set(&mut self, field: &str, value: &Value) -> Result<()> {
        self.says
            .set(field, value)
            .map_err(|source| Error::MaterialSaysWrong { source })?;

        let look = Material::LOOKS.iter().copied().find(|look| *look == field);

        self.spelt.extend(look);

        Ok(())
    }

    pub fn said(&self, field: &str) -> Option<Value> {
        self.says.get(field).filter(|_| self.has_said(field))
    }

    fn becomes(&mut self, field: &str, said: Option<&Value>) {
        match said {
            Some(value) => {
                self.set(field, value).ok();
            }

            None => self.leaves_unsaid(field),
        }
    }

    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let mut taken = self.clone();

        for Field { name, .. } in Material::FIELDS {
            let said = theirs.said(name);

            if said != before.said(name) {
                taken.becomes(name, said.as_ref());
            }
        }

        taken
    }

    pub fn files(&self) -> impl Iterator<Item = String> {
        NAME_A_FILE
            .into_iter()
            .filter_map(|field| match self.said(field)? {
                Value::Text(file) if !file.is_empty() => Some(file),
                _ => None,
            })
    }

    pub fn renamed(&self, called: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let mut renamed = self.clone();

        for field in NAME_A_FILE {
            if let Some(Value::Text(file)) = self.said(field)
                && let Some(anew) = called(&file)
            {
                renamed.becomes(field, Some(&Value::Text(anew)));
            }
        }

        (renamed != *self).then_some(renamed)
    }

    pub fn leaves_unsaid(&mut self, field: &str) {
        if let Some(unsaid) = Material::default().get(field) {
            self.says.set(field, &unsaid).ok();
            self.spelt.remove(field);
        }
    }
}

pub fn resolved<Lacks: From<Error>>(
    file: &str,
    mut read: impl FnMut(&str) -> std::result::Result<MaterialFile, Lacks>,
) -> std::result::Result<Resolved, Lacks> {
    let own = read(file)?;
    let mut made_after: Vec<String> = Vec::new();
    let mut beneath: Vec<MaterialFile> = Vec::new();
    let mut after = own.says.after.clone();

    while !after.is_empty() {
        if after == file || made_after.contains(&after) {
            return Err(Error::MadeAfterItself { file: after }.into());
        }

        if beneath.len() == MOST_MADE_AFTER {
            return Err(Error::MadeAfterTooMany {
                file: file.to_owned(),
                deepest: MOST_MADE_AFTER,
            }
            .into());
        }

        let other = read(&after)?;
        let further = other.says.after.clone();

        made_after.push(after);
        beneath.push(other);
        after = further;
    }

    let beneath: Vec<(&Material, Spelling<'_>)> = beneath
        .iter()
        .map(|other| (&other.says, Spelling::by(&other.spelt)))
        .collect();

    Ok(Resolved {
        material: own.says.worn_over(Spelling::by(&own.spelt), &beneath),
        made_after,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{MOST_MADE_AFTER, Material, MaterialFile, Resolved, resolved};
    use crate::{
        error::{Error, Result},
        part::{Part, Wrong},
        value::Value,
    };

    const OAK: &str = r#"laurus = "material"
version = 1

colour = [0.5, 0.4, 0.3]
colour_picture = "wood/oak.png"
finish_picture = "wood/oak_finish.png"
roughness = 0.8
"#;
    const WAXED: &str = r#"laurus = "material"
version = 1

after = "oak.toml"
colour = [1.0, 1.0, 1.0]
roughness = 0.3
"#;

    fn among<'a>(
        files: &'a BTreeMap<String, String>,
    ) -> impl Fn(&str) -> Result<MaterialFile> + 'a {
        |file| {
            files.get(file).map_or_else(
                || {
                    Err(Error::NotRead {
                        file: file.to_owned(),
                    })
                },
                |text| MaterialFile::read(text),
            )
        }
    }

    fn files<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> BTreeMap<String, String> {
        files
            .into_iter()
            .map(|(name, text)| (name.to_owned(), text.to_owned()))
            .collect()
    }

    #[test]
    fn a_material_is_written_as_it_was_read_with_only_what_it_says() {
        for text in [OAK, WAXED] {
            let file = MaterialFile::read(text).expect("a material");

            assert_eq!(MaterialFile::read(&file.written()).expect("again"), file);
            assert_eq!(file.written().lines().count(), text.lines().count());
        }

        let waxed = MaterialFile::read(WAXED).expect("a material");

        assert!(waxed.has_said("colour"));
        assert!(waxed.has_said("after"));
        assert!(!waxed.has_said("metal"));
        assert_eq!(
            MaterialFile::default().written(),
            "laurus = \"material\"\nversion = 1\n"
        );
        assert!(MaterialFile::is_one(OAK));
        assert!(!MaterialFile::is_one("laurus = \"scene\"\nversion = 1\n"));
    }

    #[test]
    fn a_material_made_after_another_is_as_that_one_but_for_what_it_says() {
        let there = files([("oak.toml", OAK), ("waxed.toml", WAXED)]);

        let Resolved {
            material,
            made_after,
        } = resolved("waxed.toml", among(&there)).expect("a material");

        assert_eq!(made_after, ["oak.toml"]);
        assert_eq!(
            material,
            Material {
                after: "oak.toml".to_owned(),
                colour: [1.0; 3],
                colour_picture: "wood/oak.png".to_owned(),
                finish_picture: "wood/oak_finish.png".to_owned(),
                roughness: 0.3,
                ..Material::default()
            }
        );
    }

    #[test]
    fn a_value_said_is_kept_though_it_is_the_usual_one_and_gone_once_left_unsaid() {
        let there = files([("oak.toml", OAK)]);
        let mut file = MaterialFile::after("oak.toml");

        file.set("roughness", &Value::Number(1.0)).expect("a share");

        let said = file.written();

        file.leaves_unsaid("roughness");

        let unsaid = file.written();
        let rough = |text: &str| {
            let mut there = there.clone();

            there.insert("mine.toml".to_owned(), text.to_owned());
            resolved("mine.toml", among(&there))
                .expect("a material")
                .material
                .roughness
        };

        assert_eq!(rough(&said), 1.0);
        assert_eq!(rough(&unsaid), 0.8);
        assert!(!unsaid.contains("roughness"));
    }

    #[test]
    fn what_changed_elsewhere_is_taken_beside_what_was_changed_here() {
        let before = MaterialFile::read(OAK).expect("a material");
        let mut mine = before.clone();
        let mut theirs = before.clone();

        mine.set("roughness", &Value::Number(0.1)).expect("a share");
        mine.set("metal", &Value::Number(0.0)).expect("a share");
        theirs.set("nits", &Value::Number(5.0)).expect("light");
        theirs.leaves_unsaid("colour_picture");

        let both = mine.taking_what_changed(&before, &theirs);

        assert_eq!(both.said("roughness"), Some(Value::Number(0.1)));
        assert_eq!(both.said("metal"), Some(Value::Number(0.0)));
        assert_eq!(both.said("nits"), Some(Value::Number(5.0)));
        assert_eq!(both.said("colour_picture"), None);
        assert_eq!(mine.taking_what_changed(&before, &before), mine);
    }

    #[test]
    fn a_picture_and_a_material_called_otherwise_are_named_by_their_new_names() {
        let waxed = MaterialFile::read(WAXED).expect("a material");
        let oak = MaterialFile::read(OAK).expect("a material");
        let anew = |file: &str| match file {
            "oak.toml" => Some("trees/oak.toml".to_owned()),
            "wood/oak.png" => Some("trees/oak.png".to_owned()),
            _ => None,
        };

        let waxed = waxed.renamed(anew).expect("it names one");
        let oak = oak.renamed(anew).expect("it names one");

        assert_eq!(waxed.files().collect::<Vec<_>>(), ["trees/oak.toml"]);
        assert_eq!(
            oak.files().collect::<Vec<_>>(),
            ["trees/oak.png", "wood/oak_finish.png"]
        );
        assert!(oak.renamed(anew).is_none());
    }

    #[test]
    fn a_ring_of_materials_one_too_long_and_one_that_is_not_there_are_told() {
        let after = |other: &str| MaterialFile::after(other).written();
        let ring = files([
            ("one.toml", after("two.toml").as_str()),
            ("two.toml", after("one.toml").as_str()),
        ]);
        let long: BTreeMap<String, String> = (0..=MOST_MADE_AFTER)
            .map(|number| (number.to_string(), after(&(number + 1).to_string())))
            .collect();
        let just = {
            let mut just = long.clone();

            just.insert(
                MOST_MADE_AFTER.to_string(),
                MaterialFile::default().written(),
            );
            just
        };

        assert!(matches!(
            resolved("one.toml", among(&ring)),
            Err(Error::MadeAfterItself { file }) if file == "one.toml"
        ));
        assert!(matches!(
            resolved("0", among(&long)),
            Err(Error::MadeAfterTooMany { file, .. }) if file == "0"
        ));
        assert_eq!(
            resolved("0", among(&just))
                .expect("a material")
                .made_after
                .len(),
            MOST_MADE_AFTER
        );
        assert!(matches!(
            resolved("one.toml", among(&BTreeMap::new())),
            Err(Error::NotRead { .. })
        ));
    }

    #[test]
    fn what_a_material_cannot_say_is_refused_by_the_name_of_its_field() {
        let refused = |says: &str| {
            MaterialFile::read(&format!("laurus = \"material\"\nversion = 1\n{says}\n"))
                .expect_err("a refusal")
        };

        for (says, field) in [
            ("metal = 2.0", "metal"),
            ("across = 0.0", "across"),
            ("alpha = \"often\"", "alpha"),
            ("nits = -1.0", "nits"),
        ] {
            assert!(matches!(
                refused(says),
                Error::MaterialSaysWrong {
                    source: Wrong::Field { field: told, .. }
                } if told == field
            ));
        }

        assert!(matches!(
            refused("sheen = 1.0"),
            Error::MaterialSaysWrong {
                source: Wrong::NoSuchField { .. }
            }
        ));
        assert!(matches!(
            MaterialFile::read("laurus = \"material\"\nversion = 9\n"),
            Err(Error::FromTheFuture { held: 9, .. })
        ));
    }

    #[test]
    fn every_value_of_a_material_is_shown_and_all_but_its_model_are_inherited() {
        let shown: Vec<&str> = Material::SHOWN
            .iter()
            .flat_map(|group| group.fields)
            .map(|shown| shown.field)
            .collect();

        for field in Material::FIELDS {
            assert!(shown.contains(&field.name), "{}", field.name);
            assert_eq!(
                Material::LOOKS.contains(&field.name),
                field.name != "after",
                "{}",
                field.name
            );
        }
    }
}
