use std::collections::BTreeMap;

use toml::Table;

use crate::{
    error::{Error, Result},
    header::{headed, is_headed_as, undated},
    nodes::{As, Fault, Nodes, Told},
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
const FARTHEST_SEEPED: f64 = 6e4;
const PICTURES: Kind = Kind::number(-1e4, 1e4, "");
const TURN: Kind = Kind::number(-360.0, 360.0, "°");
const VALUES: &str = "values";
const NODES: &str = "nodes";
const CODE: &str = "code";
const NAME_A_FILE: [&str; 13] = [
    AFTER,
    CODE,
    "colour_picture",
    "finish_picture",
    "relief_picture",
    "occlusion_picture",
    "glow_picture",
    "sheen_picture",
    "seeps_picture",
    "seeps_forward_picture",
    "coat_picture",
    "coat_relief_picture",
    "grain_picture",
];

crate::part! {
    "material" => Material says "How a surface looks, in values and pictures." {
        after: String = String::new(), Kind::Text, "The material this one is made after; it says only what differs.";
        code: String = String::new(), Kind::Text, "The Slang that works out its surface from what it declares, in place of all the values here, where it is cut and what it lets through among it; it is never glass, and its glow is found by light that happens on it.";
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
        sheen: [f32; 3] = [0.0; 3], Kind::Colour, "The colour of the light its fibres give back where one looks along them, as velvet and wool do, which its picture is multiplied by; black, it has none.";
        sheen_roughness: f32 = 0.5, SHARE, "How far that light spreads: low, it stays about the edges as on velvet and satin; high, it lies over all of it as on wool. Multiplied by the alpha of its picture.";
        sheen_picture: String = String::new(), Kind::Text, "The picture of its sheen: the colour, and in the alpha how far it spreads.";
        seeps: f32 = 0.0, SHARE, "How much of the light it scatters goes about beneath its surface first and comes out at another place of the same thing. Multiplied by the alpha of its picture.";
        seeps_millimetres: [f32; 3] = [10.0; 3], Kind::Channels { least: 0.0, most: FARTHEST_SEEPED }, "How far red, green and blue light gets in it, in millimetres, before it has turned about. Multiplied by the colours of its picture.";
        seeps_forward: f32 = 0.0, Kind::number(-1.0, 1.0, ""), "How much that light goes on ahead where it turns: 0 is every way alike, towards 1 straight on, below 0 back. Multiplied by the red of its own picture.";
        seeps_picture: String = String::new(), Kind::Text, "The picture of how light seeps: how far in its colours, and in the alpha how much of it.";
        seeps_forward_picture: String = String::new(), Kind::Text, "The picture of how much seeping light goes on ahead, in red.";
        coat: f32 = 0.0, SHARE, "How much of it lies under a clear coat that mirrors by a finish of its own, as lacquer, varnish and the clear over car paint do. Multiplied by the red of its picture.";
        coat_roughness: f32 = 0.05, SHARE, "How rough that coat is, whatever lies beneath it. Multiplied by the green of its picture.";
        coat_picture: String = String::new(), Kind::Text, "The picture of its coat: how much of one there is in red, how rough it is in green.";
        coat_relief_picture: String = String::new(), Kind::Text, "The normal map of how the coat itself is raised and sunk; without one it lies smooth over the relief beneath it.";
        coat_stands_out: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as strongly the relief of its coat shows.";
        grain: f32 = 0.0, SHARE, "How far what it mirrors is drawn out along its grain, as on brushed metal and satin. Multiplied by the blue of its picture.";
        grain_turned: f32 = 0.0, TURN, "How far that grain is turned from the way its pictures run across, towards the way they run up.";
        grain_picture: String = String::new(), Kind::Text, "The picture of its grain: which way it runs in red and green, half of each being none, and in blue how much of it there is.";
        across: f32 = 1.0, TIMES, "How many times its pictures repeat across.";
        down: f32 = 1.0, TIMES, "How many times its pictures repeat down.";
        moved_across: f32 = 0.0, PICTURES, "How far its pictures are moved across, in pictures.";
        moved_down: f32 = 0.0, PICTURES, "How far its pictures are moved down, in pictures.";
    },
    looks: [
        code,
        colour, opacity, colour_picture,
        metal, roughness, finish_picture,
        relief_picture, stands_out,
        occlusion_picture, occludes,
        glow, nits, glow_picture,
        sheen, sheen_roughness, sheen_picture,
        seeps, seeps_millimetres, seeps_forward, seeps_picture, seeps_forward_picture,
        coat, coat_roughness, coat_picture, coat_relief_picture, coat_stands_out,
        grain, grain_turned, grain_picture,
        alpha, cut_below,
        transmission, index, filled, left, left_after, lets_through,
        across, down, moved_across, moved_down,
    ],
    shown: {
        "" [
            after as "Made after",
            code as "Code",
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
        "Coat" [
            coat as "Share",
            coat_roughness as "Roughness",
            coat_picture as "Picture",
            coat_relief_picture as "Relief picture",
            coat_stands_out as "Relief" in 0.0 .. 4.0,
        ]
        "Grain" [
            grain as "Strength",
            grain_turned as "Turned" in -90.0 .. 90.0,
            grain_picture as "Picture",
        ]
        "Sheen" [
            sheen as "Colour",
            sheen_roughness as "Roughness",
            sheen_picture as "Picture",
        ]
        "Seeping light" [
            seeps as "Share",
            seeps_millimetres as "Gets far",
            seeps_picture as "Picture",
            seeps_forward as "Ahead",
            seeps_forward_picture as "Ahead picture",
        ]
    }
}

pub type Values = BTreeMap<String, Value>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialFile {
    says: Material,
    spelt: Fields,
    values: Values,
    nodes: Option<Nodes>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ByNodes {
    pub file: String,
    pub told: std::result::Result<Told, Fault>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    pub material: Material,
    pub values: Values,
    pub made_after: Vec<String>,
    pub by_nodes: Option<ByNodes>,
}

fn looks_said_in(table: &Table) -> Fields {
    Material::LOOKS
        .iter()
        .copied()
        .filter(|look| table.contains_key(*look))
        .collect()
}

fn can_be_a_value(value: &Value) -> bool {
    match value {
        Value::Nothing | Value::Texts(_) => false,
        Value::Number(number) => number.is_finite(),
        Value::Three(three) => three.iter().all(|part| part.is_finite()),
        Value::Flag(_) | Value::Text(_) => true,
    }
}

fn values_taken_from(table: &mut Table) -> Result<Values> {
    let said = match table.remove(VALUES) {
        None => return Ok(Values::new()),
        Some(toml::Value::Table(said)) => said,
        Some(_) => return Err(Error::ValuesAreNoTable),
    };

    said.into_iter()
        .map(|(name, written)| match Value::read(&written) {
            Some(value) if can_be_a_value(&value) => Ok((name, value)),
            _ => Err(Error::ValueOfNoKind { name }),
        })
        .collect()
}

fn nodes_taken_from(table: &mut Table) -> Result<Option<Nodes>> {
    match table.remove(NODES) {
        None => Ok(None),
        Some(toml::Value::Table(said)) => Nodes::read(said).map(Some),
        Some(_) => Err(Error::NodesAreNoTable),
    }
}

impl Material {
    pub fn said_though_worked_out_by_code(&self) -> Option<&'static str> {
        [
            ("alpha", self.alpha != ALPHA_SOLID),
            ("transmission", self.transmission > 0.0),
            ("lets_through", self.lets_through > 0.0),
        ]
        .into_iter()
        .find_map(|(field, is_said)| is_said.then_some(field))
    }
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

        Self {
            says,
            spelt,
            ..Self::default()
        }
    }

    pub fn after(file: &str) -> Self {
        Self {
            says: Material {
                after: file.to_owned(),
                ..Material::default()
            },
            ..Self::default()
        }
    }

    pub fn read(text: &str) -> Result<Self> {
        let mut table = undated(text, KIND, Self::STEPS)?;

        let values = values_taken_from(&mut table)?;
        let nodes = nodes_taken_from(&mut table)?;
        let says = Material::read(&table).map_err(|source| Error::MaterialSaysWrong { source })?;

        Ok(Self {
            says,
            spelt: looks_said_in(&table),
            values,
            nodes,
        })
    }

    pub fn table(&self) -> Table {
        let mut table = written_as_spelt(&self.says, self.spelt.iter().copied());

        if !self.values.is_empty() {
            let values: Table = self
                .values
                .iter()
                .map(|(name, value)| (name.clone(), value.said()))
                .collect();

            table.insert(VALUES.to_owned(), values.into());
        }

        if let Some(nodes) = &self.nodes {
            table.insert(NODES.to_owned(), nodes.table().into());
        }

        table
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

    pub const fn values(&self) -> &Values {
        &self.values
    }

    pub fn sets_a_value(&mut self, name: &str, value: Value) -> Result<()> {
        if !can_be_a_value(&value) {
            return Err(Error::ValueOfNoKind {
                name: name.to_owned(),
            });
        }

        self.values.insert(name.to_owned(), value);

        Ok(())
    }

    pub const fn nodes(&self) -> Option<&Nodes> {
        self.nodes.as_ref()
    }

    pub fn is_made_of(&mut self, nodes: Option<Nodes>) {
        self.nodes = nodes;
    }

    fn names_its_code(&self) -> bool {
        self.spelt.contains(CODE)
    }

    pub fn is_of_its_nodes(&self) -> bool {
        self.nodes.is_some() && self.says.code.is_empty()
    }

    pub fn leaves_a_value_unsaid(&mut self, name: &str) {
        self.values.remove(name);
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

        for name in before.values.keys().chain(theirs.values.keys()) {
            let said = theirs.values.get(name);

            if said != before.values.get(name) {
                match said {
                    Some(value) => taken.values.insert(name.clone(), value.clone()),
                    None => taken.values.remove(name),
                };
            }
        }

        taken.nodes = match (&self.nodes, &before.nodes, &theirs.nodes) {
            (_, before, theirs) if before == theirs => taken.nodes,

            (Some(mine), Some(before), Some(theirs)) => {
                Some(mine.taking_what_changed(before, theirs))
            }

            (_, _, theirs) => theirs.clone(),
        };

        taken
    }

    pub fn files(&self) -> impl Iterator<Item = String> {
        NAME_A_FILE
            .into_iter()
            .filter_map(|field| match self.said(field)? {
                Value::Text(file) if !file.is_empty() => Some(file),
                _ => None,
            })
            .chain(self.values.values().filter_map(|value| match value {
                Value::Text(file) if !file.is_empty() => Some(file.clone()),
                _ => None,
            }))
            .chain(self.nodes.iter().flat_map(Nodes::files))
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

        for value in renamed.values.values_mut() {
            if let Value::Text(file) = value
                && let Some(anew) = called(file)
            {
                *file = anew;
            }
        }

        if let Some(nodes) = &mut renamed.nodes {
            nodes.calls_files(&called);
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

    let files: Vec<(&str, &MaterialFile)> = [(file, &own)]
        .into_iter()
        .chain(made_after.iter().map(String::as_str).zip(&beneath))
        .collect();
    let lies_at = files
        .iter()
        .position(|(_, file)| file.is_of_its_nodes() || file.names_its_code())
        .filter(|at| files[*at].1.is_of_its_nodes());

    let by_nodes = lies_at.and_then(|at| {
        let (named, of) = files[at];

        Some(ByNodes {
            file: named.to_owned(),
            told: of.nodes()?.told(As::Worn),
        })
    });

    let mut values = Values::new();

    for (at, (_, file)) in files.iter().enumerate().rev() {
        if lies_at == Some(at)
            && let Some(Ok(told)) = by_nodes.as_ref().map(|by| &by.told)
        {
            values.extend(told.values.clone());
        }

        values.extend(file.values.clone());
    }

    let beneath: Vec<(&Material, Spelling<'_>)> = beneath
        .iter()
        .map(|other| (&other.says, Spelling::by(&other.spelt)))
        .collect();

    let mut material = own.says.worn_over(Spelling::by(&own.spelt), &beneath);

    if let Some(by) = &by_nodes {
        material.code.clone_from(&by.file);
    }

    Ok(Resolved {
        material,
        values,
        made_after,
        by_nodes,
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
            ..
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

    const MOSSY: &str = r#"laurus = "material"
version = 1

code = "looks/moss.slang"

[values]
bark = "wood/oak.png"
grows = 0.4
isWet = true
tint = [0.2, 0.3, 0.1]
"#;

    #[test]
    fn the_values_of_a_code_are_kept_as_said_and_taken_from_what_it_is_made_after() {
        let drier = concat!(
            "laurus = \"material\"\nversion = 1\n\nafter = \"moss.toml\"\n\n",
            "[values]\nisWet = false\n",
        );
        let there = files([("moss.toml", MOSSY), ("drier.toml", drier)]);
        let mossy = MaterialFile::read(MOSSY).expect("a material");

        let resolved = resolved("drier.toml", among(&there)).expect("a material");

        assert_eq!(mossy.written(), MOSSY);
        assert_eq!(
            mossy.files().collect::<Vec<_>>(),
            ["looks/moss.slang", "wood/oak.png"]
        );
        assert_eq!(resolved.material.code, "looks/moss.slang");
        assert_eq!(resolved.values["isWet"], Value::Flag(false));
        assert_eq!(resolved.values["grows"], Value::Number(0.4));
        assert_eq!(resolved.values.len(), 4);
    }

    #[test]
    fn a_value_that_changed_elsewhere_is_taken_beside_one_changed_here_and_named_anew() {
        let before = MaterialFile::read(MOSSY).expect("a material");
        let mut mine = before.clone();
        let mut theirs = before.clone();

        mine.sets_a_value("grows", Value::Number(0.9))
            .expect("a number");
        theirs.leaves_a_value_unsaid("isWet");
        theirs
            .sets_a_value("tint", Value::Three([1.0; 3]))
            .expect("a colour");

        let both = mine.taking_what_changed(&before, &theirs);
        let renamed = before
            .renamed(|file| (file == "wood/oak.png").then(|| "oak.png".to_owned()))
            .expect("it names one");

        assert_eq!(both.values()["grows"], Value::Number(0.9));
        assert_eq!(both.values()["tint"], Value::Three([1.0; 3]));
        assert!(!both.values().contains_key("isWet"));
        assert_eq!(renamed.values()["bark"], Value::Text("oak.png".to_owned()));
    }

    #[test]
    fn a_value_of_no_kind_a_code_takes_is_refused_by_its_name() {
        let read = |says: &str| {
            MaterialFile::read(&format!("laurus = \"material\"\nversion = 1\n{says}\n"))
        };

        for says in ["wet = nan", "wet = [1.0, 2.0]", "wet = { nothing = true }"] {
            assert!(matches!(
                read(&format!("[values]\n{says}")),
                Err(Error::ValueOfNoKind { name }) if name == "wet"
            ));
        }

        assert!(matches!(read("values = 3"), Err(Error::ValuesAreNoTable)));
    }

    #[test]
    fn what_a_code_cannot_be_is_told_by_the_name_of_its_field() {
        let told = |says: &str| {
            MaterialFile::read(&format!(
                "laurus = \"material\"\nversion = 1\ncode = \"a.slang\"\n{says}\n"
            ))
            .expect("a material")
            .says()
            .said_though_worked_out_by_code()
        };

        assert_eq!(told(""), None);
        assert_eq!(told("nits = 4.0"), None);
        assert_eq!(told("alpha = \"cut\""), Some("alpha"));
        assert_eq!(told("transmission = 0.5"), Some("transmission"));
        assert_eq!(told("lets_through = 0.5"), Some("lets_through"));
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
            ("sheen = 1.0", "sheen"),
            ("sheen_roughness = 1.5", "sheen_roughness"),
            ("seeps = 1.5", "seeps"),
            ("seeps_millimetres = [1.0, -1.0, 1.0]", "seeps_millimetres"),
            ("seeps_forward = 2.0", "seeps_forward"),
            ("coat = 1.5", "coat"),
            ("coat_roughness = -0.5", "coat_roughness"),
            ("grain = 2.0", "grain"),
            ("grain_turned = 400.0", "grain_turned"),
        ] {
            assert!(matches!(
                refused(says),
                Error::MaterialSaysWrong {
                    source: Wrong::Field { field: told, .. }
                } if told == field
            ));
        }

        assert!(matches!(
            refused("lacquer = 1.0"),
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
