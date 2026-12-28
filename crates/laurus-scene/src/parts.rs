use glam::{DVec3, Vec3};

use crate::{
    clips::MOST_FRAMES,
    lattice::{HEXAGONS, HEXAGONS_FLAT, ISOMETRIC, SQUARE},
    standing::Standing,
    tiles::WrittenTiles,
    value::Kind,
};

pub const STUFFS: [&str; 7] = ["stone", "wood", "glass", "cloth", "metal", "earth", "water"];
const WHOLE_TURNS: Kind = Kind::number(-360.0, 360.0, "°");
const LIGHT_OF_A_BODY: Kind = Kind::number(1000.0, 40_000.0, "K");
const TIMES: Kind = Kind::number(0.0, 1e12, "×");
const STOPS: Kind = Kind::number(-64.0, 64.0, "stops");
const SHARE: Kind = Kind::number(0.0, 1.0, "");
const LAYERS: Kind = Kind::number(-1000.0, 1000.0, "");
const NITS: Kind = Kind::number(0.0, 1e9, "nt");
pub const FRAMES_A_SIDE: Kind = Kind::number(1.0, 32.0, "");
pub const FRAME: Kind = Kind::number(0.0, (MOST_FRAMES - 1) as f64, "");
const SHARE_OF_THE_WAY: Kind = Kind::number(0.0, 16.0, "×");
const METRES_APART: Kind = Kind::number(0.0, 1e6, "m");
const IN_THE_PLANE: Kind = Kind::number(-1e7, 1e7, "m");
const HIGH_IN_A_VIEW: Kind = Kind::number(0.01, 1e5, "m");
const BOX: &str = "box";
const BALL: &str = "ball";
const RAMP: &str = "ramp";
const STAIRS: &str = "stairs";
const DOORWAY: &str = "doorway";
const MOST_STEPS: u32 = 256;
const HIGHEST_STEP_UNSAID: f64 = 0.18;
const POINT: &str = "point";
pub const COMES_NEAR: &str = "near";
pub const COMES_ASKED: &str = "asked";
const PASSES: &str = "passes";
const BOUNCES: &str = "bounces";
const SLIDES: &str = "slides";
const STAYS: &str = "stays";
const GOES: &str = "goes";
const SCENERY: &str = "scenery";
const PARENT: &str = "parent";
const EVERYTHING: &str = "everything";
const OF_THE_PICTURE: &str = "picture";
const OF_THE_SCENE: &str = "scene";
const OF_NEITHER: &str = "neither";
const OF_A_FINISHED_PICTURE: &str = "srgb";
pub const ACES_CCT: &str = "acescct";
pub const LOG_C3: &str = "logc3";
pub const S_LOG3: &str = "slog3";
pub const V_LOG: &str = "vlog";
pub const LOG_C4: &str = "logc4";
pub const LOG3G10: &str = "log3g10";
pub const DA_VINCI_INTERMEDIATE: &str = "davinci";
pub const RECTANGLE: &str = "rectangle";
pub const DISC: &str = "disc";
pub const POLYGON: &str = "polygon";
pub const LINE: &str = "line";
pub const FACES_NOTHING: &str = "nothing";
pub const FACES_UPRIGHT: &str = "upright";
pub const FACES_WHOLLY: &str = "wholly";
const A_SECOND: Kind = Kind::number(0.0, 1e5, "/s");
const AT_ONCE: Kind = Kind::number(0.0, 65_536.0, "");
const ACROSS: Kind = Kind::number(0.0, 1e4, "m");

crate::part! {
    "place" => Place says "Where an entity stands in the world and how it is turned, relative to what it hangs from." {
        at: [f64; 3] = [0.0; 3], Kind::Place, "Where it stands, in metres.";
        bearing: f32 = 0.0, WHOLE_TURNS, "How far it is turned to the right seen from above, in degrees.";
        pitch: f32 = 0.0, WHOLE_TURNS, "How far it looks up, in degrees; negative looks down.";
        roll: f32 = 0.0, WHOLE_TURNS, "How far it leans to the right, in degrees.";
        scale: f32 = 1.0, Kind::number(1e-6, 1e6, "×"), "How many times as large it is.";
    },
    shown: {
        "" [
            at as "Position",
            bearing,
            pitch,
            roll,
            scale,
        ]
    }
}

crate::part! {
    "model" => Model says "A model from a file, drawn where the entity stands." {
        file: String = String::new(), Kind::Text, "The model's file, found beside the scene or among the sources.";
        variant: String = String::new(), Kind::Text, "Which of the variants its file has it wears, by name; empty wears it as it was made.";
        wears: String = String::new(), Kind::Text, "The materials of the project's own it wears, one a line: a file for all of it, or a slot, a colon and a file.";
        nits: f32 = 1.0, TIMES, "How many times brighter what glows in it is made.";
        lamps: f32 = 1.0, TIMES, "How many times brighter the lamps in it are made.";
        tint: [f32; 3] = [1.0; 3], Kind::Colour, "The colour all of its surfaces are multiplied by; white leaves them as they are.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        kelvin: Option<f32> = None, LIGHT_OF_A_BODY, "The colour of the light of its lamps and bare bulbs, in kelvin; nothing keeps what the model says.";
        keeps_volume: f32 = 0.0, SHARE, "How far what twists between two joints keeps its volume, from 0 to 1; 0 bends it as glTF does.";
    },
    shown: {
        "" [
            file,
            variant,
            wears,
            tint,
            means as "Colour of",
        ]
        "Light" [
            nits as "Glow" in 0.0 .. 10.0,
            lamps as "Lamps" in 0.0 .. 10.0,
            kelvin as "Temperature" in 1000.0 .. 12_000.0,
        ]
        "Bending" [
            keeps_volume as "Keeps volume" in 0.0 .. 1.0,
        ]
    }
}

#[derive(Clone, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dress {
    pub file: String,
    pub variant: String,
}

impl Figure {
    pub fn each_shown(&self) -> impl Iterator<Item = (&str, &str)> {
        self.shows.lines().filter_map(|line| {
            let (piece, picture) = line.split_once(':')?;

            Some((piece.trim(), picture.trim())).filter(|(piece, _)| !piece.is_empty())
        })
    }

    pub fn shown_by(&self, piece: &str) -> Option<&str> {
        self.each_shown()
            .filter(|(named, _)| *named == piece)
            .last()
            .map(|(_, picture)| picture)
    }

    #[must_use]
    pub fn showing(&self, piece: &str, picture: &str) -> String {
        let others = self
            .each_shown()
            .filter(|(named, _)| *named != piece)
            .map(|(named, picture)| format!("{named}: {picture}"));
        let its_own = (!picture.is_empty()).then(|| format!("{piece}: {picture}"));

        others.chain(its_own).collect::<Vec<_>>().join("\n")
    }
}

impl Model {
    pub fn dress(&self) -> Dress {
        Dress {
            file: self.file.clone(),
            variant: self.variant.clone(),
        }
    }
}

crate::part! {
    "known_as" => KnownAs says "What the entity is called together with others, which scripts and the editor's search find it by." {
        names: Vec<String> = Vec::new(), Kind::Names, "Its names, each of small letters, digits and dashes.";
    },
    shown: {
        "" [
            names,
        ]
    }
}

crate::part! {
    "static" => Static says "Says a thing never moves, so its light may be kept from one frame to the next." {
        bakes: bool = true, Kind::Flag, "Whether its light goes into what is kept of bounced light.";
    },
    shown: {
        "" [
            bakes as "Keeps its light",
        ]
    }
}

crate::part! {
    "hidden" => Hidden says "Takes a thing and all that hangs from it out of what is seen: no eye, mirror or shadow shows it, while it goes on being solid, heard and scripted. A panel is hidden by its own `shown` instead." {
        is_hidden: bool = true, Kind::Flag, "Whether it is hidden now.";
    },
    shown: {
        "" [
            is_hidden as "Hidden",
        ]
    }
}

crate::part! {
    "resting" => Resting says "Takes a thing and all that hangs from it out of the game until it is woken: not seen, as `hidden`, neither solid nor heard, its scripts not run and its clocks standing still. The script of another wakes it by its id; its own cannot, since it does not run." {
        rests: bool = true, Kind::Flag, "Whether it rests now.";
    },
    shown: {
        "" [
            rests as "At rest",
        ]
    }
}

crate::part! {
    "terrain" => Terrain says "Ground shaped by a picture of heights, standing around its entity's place." {
        heights: String = String::new(), Kind::Text, "The picture of heights, from black for the lowest to white for the highest.";
        across: f32 = 1000.0, Kind::number(1.0, 1e5, "m"), "How far across its longer side is, in metres.";
        rises: f32 = 100.0, Kind::number(0.0, 1e5, "m"), "How high white stands over black, in metres.";
        holes: String = String::new(), Kind::Text, "A picture that says where there is no ground, white where it is open and black where it is whole, of as many samples as the heights.";
    },
    shown: {
        "" [
            heights as "Height map",
            across as "Width",
            rises as "Height",
            holes,
        ]
    }
}

crate::part! {
    "ground" => Ground says "What covers a terrain, on an entity that hangs from it: the lowest one lies everywhere and the rest over it." {
        over: u32 = 0, Kind::number(0.0, 1e6, ""), "Where it lies in the order of covers; the lowest lies everywhere.";
        colour: String = String::new(), Kind::Text, "The picture of its colour.";
        relief: String = String::new(), Kind::Text, "The picture of how its surface is raised and sunk.";
        rough: String = String::new(), Kind::Text, "The picture of how rough its surface is.";
        tint: [f32; 3] = [1.0; 3], Kind::Colour, "The colour it is multiplied by.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        roughness: f32 = 1.0, SHARE, "How rough it is where no picture says, from 0 to 1.";
        stands_out: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as strongly its relief shows.";
        repeats: f32 = 2.0, Kind::number(0.01, 1e5, "m"), "How many metres across its pictures are before they repeat.";
        flattest: f32 = 0.0, Kind::number(0.0, 90.0, "°"), "The flattest slope it lies on, in degrees.";
        steepest: f32 = 90.0, Kind::number(0.0, 90.0, "°"), "The steepest slope it lies on, in degrees.";
        lowest: Option<f32> = None, Kind::number(-1e5, 1e5, "m"), "The lowest height it lies at, in metres; nothing sets no least.";
        highest: Option<f32> = None, Kind::number(-1e5, 1e5, "m"), "The highest height it lies at, in metres; nothing sets no most.";
        painted: String = String::new(), Kind::Text, "A picture that says where it lies, white where it does and black where it does not.";
        kind: String = String::new(), Kind::Text, "What kind of ground it is where it lies thickest, as walkers name it in what they say it costs: road, mud, lawn.";
        friction: Option<f32> = None, Kind::number(0.0, 100.0, ""), "How well it grips what slides or rolls over it where it lies thickest; 0 is ice, and nothing keeps what the terrain's solid says.";
        bounce: Option<f32> = None, Kind::number(0.0, 1.0, ""), "How much of a fall it gives back where it lies thickest, from 0 to 1; nothing keeps what the terrain's solid says.";
        sounds_like: Option<String> = None, Kind::OneOf(&STUFFS), "What it is made of to sound where it lies thickest: stone, wood, glass, cloth, metal, earth or water; nothing keeps what the terrain's solid says.";
    },
    shown: {
        "" [
            over as "Order",
            repeats as "Repeats every" in 0.1 .. 20.0,
            tint,
            means as "Colour of",
        ]
        "Pictures" [
            colour,
            relief,
            rough as "Roughness",
        ]
        "Surface" [
            roughness,
            stands_out as "Relief" in 0.0 .. 3.0,
        ]
        "Where it lies" [
            flattest as "Least slope",
            steepest as "Most slope",
            lowest as "Least height",
            highest as "Most height",
            painted as "Mask",
        ]
        "Underfoot" [
            kind as "Kind of ground",
            friction in 0.0 .. 2.0,
            bounce,
            sounds_like as "Sounds like",
        ]
    }
}

crate::part! {
    "strewn" => Strewn says "Plants or stones sown over the terrain its entity hangs from, or over what is solid in a box about it: one model, many times over." {
        model: String = String::new(), Kind::Text, "The model that is sown.";
        size: Option<[f64; 3]> = None, Kind::Size, "How wide, high and deep the box about its entity is that they grow in, on the topmost of what is solid and stands still there; nothing sows them over the terrain it hangs from.";
        a_square_metre: f32 = 1.0, Kind::number(1e-6, 1000.0, "/m²"), "How many are sown to a square metre.";
        smallest: f32 = 0.8, TIMES, "How many times as large the smallest is.";
        largest: f32 = 1.2, TIMES, "How many times as large the largest is.";
        leans: f32 = 0.0, SHARE, "How far each leans with the slope under it, from 0 to 1.";
        sinks: f32 = 0.0, Kind::number(-1000.0, 1000.0, "m"), "How far each sinks into the ground, in metres.";
        gathers: f32 = 0.0, Kind::number(0.0, 1e5, "m"), "How many metres across the patches they grow in are; 0 spreads them evenly.";
        sways: f32 = 0.0, Kind::number(0.0, 100.0, "×"), "How many times as strongly the wind moves them.";
        yields: f32 = 0.0, SHARE, "How far they bend under who treads on them, from 0, which stands, to 1, which lies down.";
        number: u32 = 0, Kind::number(0.0, 1e9, ""), "Tells one sowing from another, so two of the same model grow differently.";
        flattest: f32 = 0.0, Kind::number(0.0, 90.0, "°"), "The flattest slope they grow on, in degrees.";
        steepest: f32 = 90.0, Kind::number(0.0, 90.0, "°"), "The steepest slope they grow on, in degrees.";
        lowest: Option<f32> = None, Kind::number(-1e5, 1e5, "m"), "The lowest height they grow at, in metres; nothing sets no least.";
        highest: Option<f32> = None, Kind::number(-1e5, 1e5, "m"), "The highest height they grow at, in metres; nothing sets no most.";
        painted: String = String::new(), Kind::Text, "A picture that says where they grow, white where they do and black where they do not.";
    },
    shown: {
        "" [
            model,
            size as "Box",
            a_square_metre as "Density" in 0.0 .. 20.0,
            gathers as "Patches",
            number as "Seed",
        ]
        "Each one" [
            smallest in 0.0 .. 3.0,
            largest in 0.0 .. 3.0,
            leans as "Leans to slope",
            sinks in -1.0 .. 1.0,
            sways as "Sways in wind" in 0.0 .. 3.0,
            yields as "Bends under",
        ]
        "Where they grow" [
            flattest as "Least slope",
            steepest as "Most slope",
            lowest as "Least height",
            highest as "Most height",
            painted as "Mask",
        ]
    }
}

crate::part! {
    "wind" => Wind says "The wind of the whole scene, which raises waves, moves clouds and sways what is sown." {
        toward: f32 = 90.0, WHOLE_TURNS, "The bearing it blows toward, in degrees.";
        speed: f32 = 4.0, Kind::number(0.0, 100.0, "m/s"), "How fast it blows, in metres a second.";
    },
    shown: {
        "" [
            toward as "Direction",
            speed in 0.0 .. 30.0,
        ]
    }
}

impl Wind {
    pub fn blows(&self) -> [f32; 2] {
        let (east, north) = self.toward.to_radians().sin_cos();

        [east, -north]
    }
}

crate::part! {
    "water" => Water says "A flat sheet of water, standing at its entity's place." {
        wide: f32 = 100.0, Kind::number(0.1, 1e5, "m"), "How far it reaches across, in metres.";
        long: f32 = 100.0, Kind::number(0.1, 1e5, "m"), "How far it reaches along, in metres.";
        colour: [f32; 3] = [0.04, 0.3, 0.32], Kind::Colour, "The colour of the water itself.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        clear: f32 = 8.0, Kind::number(1e-3, 1e5, "m"), "How many metres one sees into it before it is dark.";
        murky: f32 = 0.06, SHARE, "How much of its colour the water takes up, from 0 to 1.";
        ripples: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as high its waves are.";
    },
    shown: {
        "" [
            wide as "Width",
            long as "Length",
            ripples as "Waves" in 0.0 .. 3.0,
        ]
        "Colour" [
            colour,
            means as "Colour of",
            clear as "Clarity" in 0.0 .. 50.0,
            murky as "Murkiness",
        ]
    }
}

crate::part! {
    "river" => River says "Water that runs down through the points right below its entity." {
        wide: f32 = 6.0, Kind::number(0.1, 1e4, "m"), "How far it is from bank to bank, in metres; the ground beside it hides what is too wide.";
        deep: f32 = 1.5, Kind::number(0.01, 1e3, "m"), "How deep what floats in it can go, in metres.";
        speed: f32 = 1.5, Kind::number(0.0, 100.0, "m/s"), "How fast it carries what floats down it, in metres a second.";
        colour: [f32; 3] = [0.05, 0.28, 0.26], Kind::Colour, "The colour of the water itself.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        clear: f32 = 4.0, Kind::number(1e-3, 1e5, "m"), "How many metres one sees into it before it is dark.";
        murky: f32 = 0.08, SHARE, "How much of its colour the water takes up, from 0 to 1.";
        ripples: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as rough its face is.";
    },
    shown: {
        "" [
            wide as "Width" in 0.5 .. 50.0,
            deep as "Depth" in 0.1 .. 10.0,
            speed in 0.0 .. 10.0,
            ripples as "Roughness" in 0.0 .. 3.0,
        ]
        "Colour" [
            colour,
            means as "Colour of",
            clear as "Clarity" in 0.0 .. 50.0,
            murky as "Murkiness",
        ]
    }
}

crate::part! {
    "road" => Road says "A road, or the bed of a river, laid into the ground of every terrain under the points right below its entity." {
        wide: f32 = 5.0, Kind::number(0.1, 1e3, "m"), "How far it is from side to side, in metres; it is level across.";
        shoulders: f32 = 4.0, Kind::number(0.0, 1e3, "m"), "How far beside it the ground is as it was again, in metres.";
        sinks: f32 = 0.0, Kind::number(0.0, 100.0, "m"), "How far below its points its middle lies, in metres, which makes it the bed of a river and no road.";
        clears: f32 = 0.5, Kind::number(0.0, 1e3, "m"), "How far beside it nothing that is strewn grows, in metres.";
    },
    shown: {
        "" [
            wide as "Width" in 1.0 .. 30.0,
            shoulders in 0.0 .. 30.0,
            sinks as "Bed depth" in 0.0 .. 10.0,
            clears as "Clear of plants" in 0.0 .. 10.0,
        ]
    }
}

crate::part! {
    "row" => Row says "A model stood over and over along the curve through the points right below its entity: a fence, a hedge, a row of lamps. Its width, from left to right, lies along the curve." {
        model: String = String::new(), Kind::Text, "The model that is stood along the curve.";
        variant: String = String::new(), Kind::Text, "Which of the variants its files have they wear, by name; empty wears them as they were made.";
        wears: String = String::new(), Kind::Text, "The materials of the project's own they wear, one a line: a file for all of each, or a slot, a colon and a file.";
        nits: f32 = 1.0, TIMES, "How many times brighter what glows in them is made.";
        lamps: f32 = 1.0, TIMES, "How many times brighter the lamps in them are made.";
        every: f32 = 2.0, Kind::number(0.01, 1e5, "m"), "How far one is from the next, in metres; it is made a little more or less so a whole number fits.";
        turned: f32 = 0.0, WHOLE_TURNS, "How far each is turned to the right from lying along the curve, in degrees.";
        upright: bool = true, Kind::Flag, "Whether each stands plumb however steep the curve is; otherwise it leans with it.";
        aside: f32 = 0.0, Kind::number(-1e4, 1e4, "m"), "How far to the right of the curve they stand, in metres; negative is to the left.";
        above: f32 = 0.0, Kind::number(-1e4, 1e4, "m"), "How far above the curve, or the ground, they stand, in metres; negative sinks them.";
        grounded: bool = false, Kind::Flag, "Whether they stand on the ground under the curve, terrain or whatever is static and solid, and not on the curve itself.";
        closes: bool = false, Kind::Flag, "Whether the curve goes on from its last point to its first.";
        turns_unevenly: f32 = 0.0, Kind::number(0.0, 180.0, "°"), "How far each may be turned either way by chance, in degrees.";
        sizes_unevenly: f32 = 0.0, Kind::number(0.0, 0.95, ""), "By how large a share of its size each may be larger or smaller by chance.";
        number: u32 = 0, Kind::number(0.0, 1e9, ""), "Tells the chance of one row from another's.";
        first: String = String::new(), Kind::Text, "The model that stands at the beginning instead; nothing stands the same there.";
        last: String = String::new(), Kind::Text, "The model that stands at the end instead; nothing stands the same there.";
        at_points: String = String::new(), Kind::Text, "The model that stands at every point instead, with the others fitted evenly between; nothing takes no heed of where the points are.";
    },
    shown: {
        "" [
            model,
            every as "Spacing" in 0.1 .. 20.0,
            grounded as "Follows ground",
            closes as "Closed",
        ]
        "Each one" [
            turned as "Turned by",
            upright,
            aside as "Offset" in -10.0 .. 10.0,
            above as "Height" in -5.0 .. 5.0,
            turns_unevenly as "Uneven turn" in 0.0 .. 45.0,
            sizes_unevenly as "Uneven size" in 0.0 .. 0.5,
            number as "Seed",
        ]
        "Others" [
            first as "At beginning",
            last as "At end",
            at_points as "At points",
        ]
        "Look" [
            variant,
            wears,
            nits as "Glow" in 0.0 .. 10.0,
            lamps as "Lamps" in 0.0 .. 10.0,
        ]
    }
}

impl Row {
    pub fn files(&self) -> [&str; 4] {
        [&self.model, &self.first, &self.last, &self.at_points].map(String::as_str)
    }

    pub fn dressed_as(&self, file: &str) -> Model {
        Model {
            file: file.to_owned(),
            variant: self.variant.clone(),
            wears: self.wears.clone(),
            nits: self.nits,
            lamps: self.lamps,
            ..Model::default()
        }
    }
}

crate::part! {
    "profile" => Profile says "A cross-section drawn out along the curve through the points right below its entity: a wall, a kerb, a pipe, the rails of a fence." {
        points: String = String::new(), Kind::Text, "The corners of what it looks like cut across, in metres to the right of the curve and up, as -0.2 0, 0.2 0, 0.2 1; a semicolon begins another beside it. Nothing draws a round.";
        radius: f32 = 0.1, Kind::number(1e-3, 1e4, "m"), "How large a round is, in metres from its middle.";
        sides: u32 = 16, Kind::number(3.0, 128.0, ""), "How many sides a round has.";
        material: String = String::new(), Kind::Text, "The material of the project's own it wears.";
        covers: f32 = 1.0, Kind::number(1e-3, 1e4, "m"), "How many metres one time of the material's pictures covers.";
        ends_closed: bool = true, Kind::Flag, "Whether its two ends are closed.";
        upright: bool = false, Kind::Flag, "Whether it stands plumb however steep the curve is, as a wall does; otherwise it is square to it, as a pipe is.";
        aside: f32 = 0.0, Kind::number(-1e4, 1e4, "m"), "How far to the right of the curve it lies, in metres; negative is to the left.";
        above: f32 = 0.0, Kind::number(-1e4, 1e4, "m"), "How far above the curve, or the ground, it lies, in metres; negative sinks it.";
        grounded: bool = false, Kind::Flag, "Whether it lies on the ground under the curve, terrain or whatever is static and solid, and not on the curve itself.";
        closes: bool = false, Kind::Flag, "Whether the curve goes on from its last point to its first.";
    },
    shown: {
        "" [
            points as "Outline",
            radius in 0.01 .. 2.0,
            sides,
            grounded as "Follows ground",
            closes as "Closed",
        ]
        "Lies" [
            upright,
            aside as "Offset" in -10.0 .. 10.0,
            above as "Height" in -5.0 .. 5.0,
            ends_closed as "Closed ends",
        ]
        "Look" [
            material,
            covers as "Picture size" in 0.1 .. 10.0,
        ]
    }
}

crate::part! {
    "moulding" => Moulding says "A model made in one length, joined end to end and bent along the curve through the points right below its entity: a balustrade, a rail, a gutter. Its width, from left to right, lies along the curve." {
        model: String = String::new(), Kind::Text, "The model that is joined end to end and bent along the curve.";
        variant: String = String::new(), Kind::Text, "Which of the variants its files have they wear, by name; empty wears them as they were made.";
        wears: String = String::new(), Kind::Text, "The materials of the project's own they wear, one a line: a file for all of each, or a slot, a colon and a file.";
        nits: f32 = 1.0, TIMES, "How many times brighter what glows in them is made.";
        long: Option<f32> = None, Kind::number(0.01, 1e5, "m"), "How long one length is along the curve, in metres, where it is modelled to overlap the next; nothing takes the box about it.";
        turned: f32 = 0.0, WHOLE_TURNS, "How far it is turned to the right from lying along the curve before it is bent, in degrees, by whole quarter turns.";
        upright: bool = true, Kind::Flag, "Whether it stands plumb however steep the curve is; otherwise it leans with it.";
        aside: f32 = 0.0, Kind::number(-1e4, 1e4, "m"), "How far to the right of the curve it lies, in metres; negative is to the left.";
        above: f32 = 0.0, Kind::number(-1e4, 1e4, "m"), "How far above the curve, or the ground, it lies, in metres; negative sinks it.";
        grounded: bool = false, Kind::Flag, "Whether it lies on the ground under the curve, terrain or whatever is static and solid, and not on the curve itself.";
        closes: bool = false, Kind::Flag, "Whether the curve goes on from its last point to its first.";
        first: String = String::new(), Kind::Text, "The model that stands at the beginning, as it was made; nothing stands none.";
        last: String = String::new(), Kind::Text, "The model that stands at the end, as it was made; nothing stands none.";
    },
    shown: {
        "" [
            model,
            long as "Length",
            grounded as "Follows ground",
            closes as "Closed",
        ]
        "Lies" [
            turned as "Turned by",
            upright,
            aside as "Offset" in -10.0 .. 10.0,
            above as "Height" in -5.0 .. 5.0,
        ]
        "Ends" [
            first as "At beginning",
            last as "At end",
        ]
        "Look" [
            variant,
            wears,
            nits as "Glow" in 0.0 .. 10.0,
        ]
    }
}

impl Moulding {
    pub fn files(&self) -> [&str; 3] {
        [&self.model, &self.first, &self.last].map(String::as_str)
    }

    pub fn quarters(&self) -> u8 {
        ((self.turned / 90.0).round() as i64).rem_euclid(4) as u8
    }

    pub fn dressed_as(&self, file: &str) -> Model {
        Model {
            file: file.to_owned(),
            variant: self.variant.clone(),
            wears: self.wears.clone(),
            nits: self.nits,
            ..Model::default()
        }
    }
}

crate::part! {
    "point" => Point says "A point the dolly, the river, the road, the row, the profile, the moulding or the cable above it goes through, where its entity stands; its roll leans what is laid along a curve there." {
        rank: i32 = 0, Kind::number(-1e6, 1e6, ""), "Where it comes along the way; the lowest is where it leaves from.";
    }
}

crate::part! {
    "block" => Block says "A box, a ramp or a flight of stairs that stands on its place, to try a level before it has models: it is solid without a solid beside it, and its pictures go by its size in metres. A doorway or a window is one below the box it is cut through." {
        sort: String = BOX.to_owned(), Kind::OneOf(&[BOX, RAMP, STAIRS, DOORWAY]), "What it is: box, ramp and stairs, which climb the way their entity faces, or doorway, which is nothing itself and is cut through the box it hangs from, the way it faces.";
        size: [f64; 3] = [1.0; 3], Kind::Size, "How wide, how high and how deep it is, in metres; a doorway goes through however deep the box is.";
        steps: Option<u32> = None, Kind::number(1.0, MOST_STEPS as f64, ""), "How many steps stairs have; nothing makes as many as leave none higher than 18 cm.";
        material: String = String::new(), Kind::Text, "The material of the project's own it wears; nothing is a grey grid with a line every metre and a fainter one every quarter.";
        covers: f32 = 1.0, Kind::number(1e-3, 1e4, "m"), "How many metres one time of the material's pictures covers.";
    },
    shown: {
        "" [
            sort,
            size,
            steps,
        ]
        "Look" [
            material,
            covers as "Picture size" in 0.1 .. 10.0,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockSort {
    Box,
    Ramp,
    Stairs { steps: u32 },
    Doorway,
}

impl BlockSort {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Box => BOX,
            Self::Ramp => RAMP,
            Self::Stairs { .. } => STAIRS,
            Self::Doorway => DOORWAY,
        }
    }
}

impl Block {
    pub fn sorted(&self) -> BlockSort {
        let as_many_as_are_easy = || {
            let steps = (self.size[1] / HIGHEST_STEP_UNSAID).ceil();

            (steps as u32).clamp(1, MOST_STEPS)
        };

        match self.sort.as_str() {
            RAMP => BlockSort::Ramp,
            DOORWAY => BlockSort::Doorway,

            STAIRS => BlockSort::Stairs {
                steps: self.steps.unwrap_or_else(as_many_as_are_easy),
            },

            _ => BlockSort::Box,
        }
    }
}

crate::part! {
    "region" => Region says "Makes what an entity holds a region of a world that is never loaded whole." {
        reach: f32 = 200.0, Kind::number(1.0, 1e6, "m"), "How near an eye must come for it to be loaded, in metres.";
        comes: String = COMES_NEAR.to_owned(), Kind::OneOf(&[COMES_NEAR, COMES_ASKED]), "What brings it: near, an eye within its reach, or asked, nothing but a script.";
    },
    shown: {
        "" [
            comes,
            reach as "Loads within",
        ]
    }
}

crate::part! {
    "lamp" => Lamp says "A light that shines from where its entity stands." {
        lumens: f32 = 800.0, Kind::number(0.0, 1e12, "lm"), "How much light it gives, in lumens.";
        kelvin: f32 = 2700.0, LIGHT_OF_A_BODY, "The colour of its light, in kelvin.";
        radius: f32 = 0.03, Kind::number(0.0, 1000.0, "m"), "How large the light itself is, in metres, which softens its shadows.";
        tint: [f32; 3] = [1.0; 3], Kind::Colour, "The colour of a gel before it, which colours its light and leaves it as many lumens; black gives none.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        profile: String = String::new(), Kind::Text, "The file of how a real lamp was measured, an IES file (LM-63), which spreads its lumens over every way as that lamp gives them; straight down as measured is the way its entity faces, so a lamp in a ceiling is pitched to -90. Nothing shines alike every way.";
    },
    shown: {
        "" [
            lumens as "Brightness" in 0.0 .. 5000.0,
            kelvin as "Temperature" in 1000.0 .. 12_000.0,
            tint,
            means as "Colour of",
            radius as "Source size" in 0.0 .. 1.0,
        ]
        "Measured" [
            profile as "File",
        ]
    }
}

crate::part! {
    "spot" => Spot says "Makes a lamp a cone of light that shines the way its entity faces." {
        inner: f32 = 20.0, Kind::number(0.0, 90.0, "°"), "How far from its middle the light is still at full strength, in degrees.";
        outer: f32 = 40.0, Kind::number(0.0, 90.0, "°"), "How far from its middle the light has gone out, in degrees.";
        picture: String = String::new(), Kind::Text, "The file of a picture it shines through, as a stencil or a slide: white lets all of its light by and black none. It falls upright for whoever looks the way the lamp shines, its shorter side as wide as the whole cone, and the roll of its entity turns it. Nothing for none.";
    },
    shown: {
        "" [
            inner as "Inner angle",
            outer as "Outer angle",
        ]
        "Shines through" [
            picture as "File",
        ]
    }
}

crate::part! {
    "view" => View says "An eye the scene can be seen from, facing the way its entity does." {
        rank: u32 = 0, Kind::number(0.0, 1e6, ""), "Where it comes in the list of views; the first is where the scene opens.";
        field: f32 = 50.0, Kind::number(1.0, 170.0, "°"), "How wide it sees from top to bottom, in degrees.";
        high: Option<f32> = None, HIGH_IN_A_VIEW, "How many metres it shows from bottom to top in a flat scene; nothing shows as many as the scene says.";
        stops: Option<f32> = None, STOPS, "A fixed exposure in stops; nothing meters the light.";
        brighter: f32 = 0.0, STOPS, "How many stops brighter than metered the picture is made.";
        white: Option<f32> = None, LIGHT_OF_A_BODY, "The colour of the light the eye is used to, in kelvin; nothing leaves it to the scene.";
        lift: [f32; 3] = [0.0; 3], Kind::Channels { least: -0.5, most: 0.5 }, "How far black is raised, for red, green and blue: 0.1 makes black a tenth of the signal of white, which stays; below 0 more is lost to black.";
        gamma: [f32; 3] = [1.0; 3], Kind::Channels { least: 0.2, most: 5.0 }, "How far what lies between black and white is brightened, for red, green and blue; over 1 is brighter, and black and white stay.";
        gain: [f32; 3] = [1.0; 3], Kind::Channels { least: 0.0, most: 16.0 }, "How many times as bright everything is made, for red, green and blue.";
        contrast: f32 = 1.0, Kind::number(0.25, 4.0, ""), "How far light is parted from middle grey, which stays: over 1 is harder, under 1 flatter.";
        saturation: f32 = 1.0, Kind::number(0.0, 4.0, ""), "How strong colours are: 0 leaves greys as bright as they were, 2 is twice as strong.";
        warmth: f32 = 0.0, Kind::number(-1.0, 1.0, ""), "How far the picture leans to the light of a fire, or below 0 to that of a blue sky.";
        tint: f32 = 0.0, Kind::number(-1.0, 1.0, ""), "How far the picture leans to magenta, or below 0 to green.";
        table: String = String::new(), Kind::Text, "The file of a table of colours to lay after all the rest, a .cube of curves or of a cube; nothing for none.";
        table_expects: String = OF_A_FINISHED_PICTURE.to_owned(), Kind::OneOf(&[OF_A_FINISHED_PICTURE, ACES_CCT, LOG_C3, S_LOG3, V_LOG, LOG_C4, LOG3G10, DA_VINCI_INTERMEDIATE]), "What the table was made for: a finished picture in sRGB, as most are, or the log of a camera, ACEScct, ARRI LogC3 or LogC4, Sony S-Log3 with S-Gamut3.Cine, Panasonic V-Log, RED Log3G10 or DaVinci Intermediate.";
        table_shows: f32 = 1.0, SHARE, "How much of the table shows, from 0 to 1.";
        vignette: f32 = 0.0, SHARE, "How much of the light the corners of the picture lose, from 0 to 1.";
        vignette_reaches: f32 = 0.6, Kind::number(0.01, 1.0, ""), "How far from the corners toward the middle of the picture it reaches; 1 is all the way.";
        aperture: Option<f32> = None, Kind::number(0.5, 64.0, ""), "How wide the lens is open, as an f-number: 1.4 leaves much of the picture out of focus, 16 little. Its length follows from the field and the sensor; nothing leaves all in focus. A flat scene has no use for it.";
        focus: f32 = 5.0, Kind::number(0.05, 1e6, "m"), "How far ahead is in focus, in metres.";
        focuses_on: String = String::new(), Kind::Entity, "The entity that is kept in focus, wherever it goes; nothing keeps to the distance.";
        sensor: f32 = 24.0, Kind::number(1.0, 1000.0, "mm"), "How high the sensor behind the lens is, in millimetres: 24 for full frame, 18.7 for the cinema, 5 for a telephone. A larger one leaves more out of focus.";
        blades: u32 = 0, Kind::number(0.0, 16.0, ""), "How many blades close the lens, which gives what is out of focus as many corners; under 3 it is round.";
        shutter: Option<f32> = None, Kind::number(1e-5, 1.0, "s"), "How long the shutter is open, in seconds, which smears what moves for as long whatever the frame rate: 0.02 is a film's at 24 frames a second. Nothing smears nothing.";
    },
    shown: {
        "" [
            field as "Field of view",
            high as "Height shown",
            rank as "Order",
        ]
        "Exposure" [
            stops as "Fixed" in -10.0 .. 20.0,
            brighter as "Correction" in -4.0 .. 4.0,
            white as "White balance" in 2000.0 .. 12_000.0,
        ]
        "Grade" folded [
            warmth,
            tint,
            contrast in 0.5 .. 2.0,
            saturation in 0.0 .. 2.0,
            lift,
            gamma,
            gain,
        ]
        "Table" folded [
            table as "File",
            table_expects as "Made for",
            table_shows as "Strength",
        ]
        "Vignette" folded [
            vignette as "Strength",
            vignette_reaches as "Reach",
        ]
        "Lens" folded [
            aperture as "Aperture (f/)" in 1.0 .. 22.0,
            focus as "Focus distance" in 0.1 .. 50.0,
            focuses_on as "Focuses on",
            sensor as "Sensor height" in 5.0 .. 60.0,
            blades,
        ]
        "Shutter" folded [
            shutter as "Open for" in 0.001 .. 0.1,
        ]
    }
}

crate::part! {
    "sky" => Sky says "The sky of the scene: its sun, moon and stars, and the air they are seen through." {
        sun_height: f32 = 50.0, Kind::number(-90.0, 90.0, "°"), "How high the sun stands, in degrees.";
        sun_bearing: f32 = 0.0, WHOLE_TURNS, "The bearing the sun stands at, in degrees.";
        sun_across: f32 = 0.53, Kind::number(0.0, 90.0, "°"), "How wide the sun looks, in degrees.";
        lux: f32 = 128_000.0, Kind::number(0.0, 1e12, "lx"), "How much light the sun gives at the top of the air, in lux.";
        kelvin: f32 = 5772.0, LIGHT_OF_A_BODY, "The colour of the sun's light, in kelvin.";
        haze: f32 = 1.0, Kind::number(0.0, 100.0, "×"), "How many times as hazy the air is.";
        ground: f32 = 0.3, SHARE, "How much of the light that falls on the ground it gives back, from 0 to 1.";
        above_the_sea: f64 = 200.0, Kind::number(-1e5, 1e5, "m"), "How high the scene's zero is above the sea, in metres.";
        moon_height: Option<f32> = None, Kind::number(-90.0, 90.0, "°"), "How high the moon stands, in degrees; nothing sets no moon.";
        moon_bearing: f32 = 0.0, WHOLE_TURNS, "The bearing the moon stands at, in degrees.";
        moon_across: f32 = 0.52, Kind::number(0.0, 90.0, "°"), "How wide the moon looks, in degrees.";
        stars: f32 = 0.0, TIMES, "How many times as bright the stars are; 0 is none.";
        stars_bearing: f32 = 0.0, WHOLE_TURNS, "How far the stars are turned, in degrees: about what is straight up, and with a day beside the sky about the celestial pole.";
        picture: String = String::new(), Kind::Text, "The file of a picture of a whole sky, an OpenEXR or Radiance HDR file twice as wide as it is high, shown, mirrored and lit from in place of the sky worked out from the air; nothing for none. With one the moon, the stars and the clouds of the scene are left out, and fog, murk and the haze before what is near stay.";
        nits: f32 = 10_000.0, NITS, "How bright a one in the picture stands for, in nits: some ten thousand for a day outside, some hundreds for a lit room.";
        turned: f32 = 0.0, WHOLE_TURNS, "How far the picture is turned clockwise seen from above, in degrees; at 0 its middle is to the north.";
        shines: String = OF_THE_PICTURE.to_owned(), Kind::OneOf(&[OF_THE_PICTURE, OF_THE_SCENE, OF_NEITHER]), "The sun that shines with a picture: the one found in the picture, where it has one, the one told here, or neither.";
    },
    shown: {
        "Sun" [
            sun_height as "Height",
            sun_bearing as "Bearing",
            lux as "Brightness" in 0.0 .. 130_000.0,
            kelvin as "Temperature" in 1000.0 .. 12_000.0,
            sun_across as "Size" in 0.0 .. 5.0,
        ]
        "Air" [
            haze in 0.0 .. 10.0,
            ground as "Light off ground",
            above_the_sea as "Altitude",
        ]
        "Moon" folded [
            moon_height as "Height",
            moon_bearing as "Bearing",
            moon_across as "Size" in 0.0 .. 5.0,
        ]
        "Stars" folded [
            stars as "Brightness" in 0.0 .. 10.0,
            stars_bearing as "Bearing",
        ]
        "Picture" folded [
            picture as "File",
            nits as "Brightness" in 0.0 .. 20_000.0,
            turned as "Turned",
            shines as "Sun of",
        ]
    }
}

crate::part! {
    "fog" => Fog says "Fog over the whole scene, up to a height." {
        visibility: f32 = 1000.0, Kind::number(0.1, 1e6, "m"), "How far one sees in it, in metres.";
        colour: [f32; 3] = [0.99; 3], Kind::Colour, "What colour of the light it meets it gives back.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        forward: f32 = 0.7, Kind::number(-0.95, 0.95, ""), "How much of that light goes on ahead, from -0.95 to 0.95.";
        level: f64 = 0.0, Kind::number(-1e7, 1e7, "m"), "The height it is full up to, in metres.";
        thins_over: f32 = 30.0, Kind::number(0.01, 1e6, "m"), "How many metres above its level it falls to a third.";
    },
    shown: {
        "" [
            visibility,
            colour,
            means as "Colour of",
        ]
        "Shape" [
            level as "Height",
            thins_over as "Thins over" in 0.0 .. 200.0,
            forward as "Scatters ahead" in -0.95 .. 0.95,
        ]
    }
}

crate::part! {
    "grain" => Grain says "The grain of a traced picture laid over the finished one." {
        strength: f32 = 0.0, Kind::number(0.0, 4.0, "×"), "How strong it is; 1 is that of a picture traced for 64 frames and not reconstructed, 0 is none.";
    },
    shown: {
        "" [
            strength,
        ]
    }
}

crate::part! {
    "clouds" => Clouds says "A layer of clouds over the whole scene, carried by its wind." {
        covers: f32 = 0.4, SHARE, "How much of the sky they cover, from 0 to 1.";
        level: f64 = 1500.0, Kind::number(-1e5, 1e5, "m"), "How high their base is above the sea, in metres.";
        thick: f32 = 800.0, Kind::number(1.0, 2e4, "m"), "How thick the layer is, in metres.";
        visibility: f32 = 80.0, Kind::number(1.0, 1e6, "m"), "How far one sees within them, in metres.";
        across: f32 = 2500.0, Kind::number(10.0, 1e6, "m"), "How far across a cloud is, in metres.";
        pattern: u32 = 0, Kind::number(0.0, 1e6, ""), "Tells one sky from another.";
    },
    shown: {
        "" [
            covers as "Coverage",
            across as "Size" in 100.0 .. 10_000.0,
            pattern as "Seed",
        ]
        "Layer" [
            level as "Base",
            thick as "Thickness" in 0.0 .. 4000.0,
            visibility as "Seen within",
        ]
    }
}

crate::part! {
    "murk" => Murk says "Fog in a place of its own, turning, moving and growing with its entity." {
        shape: String = BOX.to_owned(), Kind::OneOf(&[BOX, BALL]), "Whether it is a box or a ball.";
        size: [f64; 3] = [4.0; 3], Kind::Size, "How large it is along each side, in metres.";
        visibility: f32 = 10.0, Kind::number(0.1, 1e6, "m"), "How far one sees in it, in metres.";
        colour: [f32; 3] = [0.95; 3], Kind::Colour, "What colour of the light it meets it gives back.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        forward: f32 = 0.7, Kind::number(-0.95, 0.95, ""), "How much of that light goes on ahead, from -0.95 to 0.95.";
        thins_over: f32 = 0.5, Kind::number(0.0, 1e6, "m"), "How many metres at its edges it thins over.";
    },
    shown: {
        "" [
            shape,
            size,
            visibility,
            colour,
            means as "Colour of",
        ]
        "Look" [
            thins_over as "Soft edge" in 0.0 .. 5.0,
            forward as "Scatters ahead" in -0.95 .. 0.95,
        ]
    }
}

impl Strewn {
    pub fn box_about(&self, standing: &Standing) -> Option<(Standing, Vec3)> {
        let size = DVec3::from(self.size?).as_vec3();
        let bottom = Standing {
            at: standing.point(Vec3::NEG_Y * size.y * 0.5),
            turned: standing.turned,
        };

        Some((bottom, size))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnStriking {
    Passes,
    Bounces,
    Slides,
    Stays,
    Goes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shines {
    OfThePicture,
    OfTheScene,
    OfNeither,
}

impl Sky {
    pub fn sun_that_shines(&self) -> Shines {
        match self.shines.as_str() {
            _ if self.picture.is_empty() => Shines::OfTheScene,
            OF_THE_SCENE => Shines::OfTheScene,
            OF_NEITHER => Shines::OfNeither,
            _ => Shines::OfThePicture,
        }
    }
}

impl Murk {
    pub fn is_a_ball(&self) -> bool {
        self.shape == BALL
    }
}

crate::part! {
    "patch" => Patch says "Says more or less of what weather leaves, within a box: a drift, a cleared path, a dry yard or a leak under a roof. What it says stands instead of the scene's number there, and what it leaves unsaid is the scene's." {
        half: [f32; 3] = [2.0, 1.0, 2.0], Kind::Size, "How far its box reaches from its entity each way, in metres, turned and scaled with it.";
        fades: f32 = 0.5, Kind::number(0.0, 1e6, "m"), "How many metres inward from its faces it comes in over.";
        wet: Option<f32> = None, SHARE, "How wet all that lies within is, from 0 to 1; nothing leaves the scene's.";
        pools: Option<f32> = None, SHARE, "How full the puddles within are, from 0 to 1; nothing leaves the scene's.";
        lies: Option<f32> = None, Kind::number(0.0, 10.0, "m"), "How deep snow lies within on what faces up, in metres; nothing leaves the scene's.";
    },
    shown: {
        "" [
            half as "Reaches",
            fades as "Soft edge" in 0.0 .. 5.0,
        ]
        "Within" [
            wet as "Wetness",
            pools as "Puddles filled",
            lies as "Snow depth" in 0.0 .. 0.5,
        ]
    }
}

crate::part! {
    "decal" => Decal says "Pictures laid over the surfaces that lie in a box about its entity, as paint, dirt or a mark a game leaves." {
        picture: String = String::new(), Kind::Text, "The picture of its colour, which shows what is under it where it is clear; nothing covers the whole box.";
        relief: String = String::new(), Kind::Text, "The picture of how it is raised and sunk.";
        finish: String = String::new(), Kind::Text, "The picture of how rough it is, in green, and of what is metal, in blue; a grey one says how rough alone where metal is 0.";
        size: [f64; 3] = [1.0, 1.0, 0.5], Kind::Size, "How wide, high and deep the box is, in metres; its entity looks along its depth, onto what it is laid on.";
        tint: [f32; 3] = [1.0; 3], Kind::Colour, "The colour it is multiplied by.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        opacity: f32 = 1.0, SHARE, "How much all of it shows, from 0 to 1.";
        colour_shows: f32 = 1.0, SHARE, "How much of its colour covers what is under it, from 0 to 1.";
        relief_shows: f32 = 1.0, SHARE, "How much of its relief is laid on what is under it, from 0 to 1.";
        rough_shows: f32 = 1.0, SHARE, "How much of its roughness covers what is under it, from 0 to 1.";
        metal_shows: f32 = 1.0, SHARE, "How much of whether it is metal covers what is under it, from 0 to 1.";
        roughness: f32 = 0.7, SHARE, "How rough it is where no picture says, from 0 to 1.";
        metal: f32 = 0.0, SHARE, "How much of it is metal, from 0 to 1, which what a picture says is multiplied by.";
        falls_on: String = SCENERY.to_owned(), Kind::OneOf(&[SCENERY, PARENT, EVERYTHING]), "What it is laid on: scenery, which is what no body carries and nothing poses, and what it hangs from; its parent alone, which is what it hangs from; or everything.";
        leans: f32 = 75.0, Kind::number(0.0, 90.0, "°"), "How far a surface may lean from it before none of it is laid there, in degrees; it fades over the last 15.";
        fades: f32 = 0.2, SHARE, "The share of its depth it fades over toward each end, from 0 to 1.";
        over: u32 = 0, Kind::number(0.0, 1e6, ""), "Where it lies in the order of decals; a higher one lies over a lower.";
        laid: u32 = 0, Kind::number(0.0, 4_294_967_295.0, ""), "Which of the marks a game has left it is, counted from the first; the first go when there are too many, and 0 is none of them.";
        goes: bool = false, Kind::Flag, "Whether it fades away and is gone in half a second, as the first marks do once there are too many.";
    },
    shown: {
        "" [
            picture,
            size,
            tint,
            means as "Colour of",
            opacity,
            falls_on,
        ]
        "Surface" [
            relief,
            finish,
            roughness,
            metal,
        ]
        "How much shows" folded [
            colour_shows as "Colour",
            relief_shows as "Relief",
            rough_shows as "Roughness",
            metal_shows as "Metal",
        ]
        "Edges and order" folded [
            leans as "Leans at most",
            fades,
            over,
            laid,
            goes,
        ]
    }
}

impl Decal {
    pub fn falls_on_scenery(&self) -> bool {
        self.falls_on == SCENERY
    }

    pub fn falls_on_its_parent_alone(&self) -> bool {
        self.falls_on == PARENT
    }
}

crate::part! {
    "particles" => Particles says "Smoke, fire, sparks or dust let go where its entity stands." {
        plays: bool = true, Kind::Flag, "Whether it lets any go.";
        a_second: f32 = 30.0, A_SECOND, "How many it lets go a second.";
        burst: u32 = 0, AT_ONCE, "How many it lets go at once when it starts; one already going has let them go long ago.";
        let_go: u32 = 0, Kind::number(0.0, 4_294_967_295.0, ""), "How many bursts have let go in all; raising it lets more go at once.";
        already_going: bool = true, Kind::Flag, "Whether it looks as if it had been going for long when the scene begins.";
        life: f32 = 2.0, Kind::number(0.01, 600.0, "s"), "How long the longest of them lasts, in seconds.";
        varies: f32 = 0.3, SHARE, "How far their lives, speeds and sizes fall short of what is said, from 0 to 1.";
        from: String = BALL.to_owned(), Kind::OneOf(&[POINT, BALL, BOX]), "Where they start: a point, anywhere in a ball or anywhere in a box.";
        size: [f64; 3] = [0.3; 3], Kind::Size, "How large that ball or box is along each side, in metres.";
        speed: f32 = 1.0, Kind::number(0.0, 1000.0, "m/s"), "How fast they start, in metres a second.";
        spread: f32 = 20.0, Kind::number(0.0, 180.0, "°"), "How far from straight up they start, in degrees; 180 is every way.";
        weight: f32 = 0.0, Kind::number(-100.0, 100.0, "×"), "How strongly they fall, 1 as a stone does; negative rises.";
        drag: f32 = 1.0, Kind::number(0.0, 1000.0, "/s"), "How fast the air slows them and the wind takes them along, by the second.";
        swirls: f32 = 0.0, Kind::number(0.0, 1000.0, "m"), "How far the air stirs them from their way over their life, in metres.";
        spin: f32 = 0.0, Kind::number(0.0, 3600.0, "°/s"), "How fast the fastest of them turn, in degrees a second.";
        streaks: f32 = 0.0, Kind::number(0.0, 10.0, "s"), "How many seconds of its way each is drawn out over.";
        carried: bool = false, Kind::Flag, "Whether what is aloft goes with its entity, as a glow about a sword, instead of staying where it was let go.";
        strikes: String = PASSES.to_owned(), Kind::OneOf(&[PASSES, BOUNCES, SLIDES, STAYS, GOES]), "What one does where it strikes a wall, the ground, water or anything else that is seen: passes through, bounces, slides along it, stays there lying flat, or goes; in a flat scene all pass.";
        keeps_along: f32 = 0.7, SHARE, "How much of its speed along a surface one keeps as it strikes, from 0 to 1; one that slides keeps as much of it with every second.";
        keeps_against: f32 = 0.4, SHARE, "How much of its speed against a surface one springs back with, from 0 to 1.";
        solid: f32 = 0.5, SHARE, "How much of its size is solid to what it strikes, from 0 for a point to 1 for all of it.";
        most_strikes: u32 = 0, Kind::number(0.0, 1000.0, ""), "How often one strikes before it is gone; 0 is as often as it lives to.";
        splashes: String = String::new(), Kind::Entity, "The entity whose particles are let go where one strikes, outward from what it struck and as many as they let go at once; nothing lets none go.";
        ripe: f32 = 0.3, SHARE, "How far into its life each is what it is when ripe, from 0 to 1.";
        young_size: f32 = 0.2, ACROSS, "How far across each is when let go, in metres.";
        young_colour: [f32; 3] = [0.8; 3], Kind::Colour, "What colour of the light each gives back, and glows in, when let go.";
        young_opacity: f32 = 0.0, SHARE, "How much each hides when let go, from 0 to 1.";
        young_nits: f32 = 0.0, NITS, "How brightly each glows when let go.";
        ripe_size: f32 = 0.4, ACROSS, "How far across each is when ripe, in metres.";
        ripe_colour: [f32; 3] = [0.8; 3], Kind::Colour, "Its colour when ripe.";
        ripe_opacity: f32 = 0.3, SHARE, "How much each hides when ripe, from 0 to 1.";
        ripe_nits: f32 = 0.0, NITS, "How brightly each glows when ripe.";
        old_size: f32 = 0.8, ACROSS, "How far across each is at its end, in metres.";
        old_colour: [f32; 3] = [0.8; 3], Kind::Colour, "Its colour at its end.";
        old_opacity: f32 = 0.0, SHARE, "How much each hides at its end, from 0 to 1.";
        old_nits: f32 = 0.0, NITS, "How brightly each glows at its end.";
        ragged: f32 = 0.5, SHARE, "How ragged each is where no picture says, from 0 for a soft ball to 1.";
        picture: String = String::new(), Kind::Text, "A picture of one, or a sheet of frames played once over its life; nothing draws a soft ball.";
        columns: u32 = 1, FRAMES_A_SIDE, "How many frames the picture is cut into across.";
        rows: u32 = 1, FRAMES_A_SIDE, "How many frames the picture is cut into down.";
        number: u32 = 0, Kind::number(0.0, 1e6, ""), "Tells one from another; the same number does the same every time.";
    },
    shown: {
        "" [
            plays as "Playing",
            a_second as "Rate" in 0.0 .. 500.0,
            life as "Lifetime" in 0.0 .. 10.0,
            varies as "Variation",
            already_going as "Already going",
        ]
        "Start" [
            from as "Starts in",
            size,
            speed in 0.0 .. 20.0,
            spread,
            burst as "At once" in 0.0 .. 500.0,
            let_go as "Bursts so far",
        ]
        "Motion" [
            weight in -2.0 .. 2.0,
            drag in 0.0 .. 10.0,
            swirls as "Swirl" in 0.0 .. 5.0,
            spin in 0.0 .. 720.0,
            streaks as "Stretch" in 0.0 .. 1.0,
            carried as "Carried along",
        ]
        "Where it strikes" [
            strikes as "On striking",
            keeps_along as "Kept along",
            keeps_against as "Bounce",
            solid as "Solid part",
            most_strikes as "Strikes at most" in 0.0 .. 10.0,
            splashes as "Splash of",
        ]
        "Picture" [
            picture,
            columns,
            rows,
            ragged as "Raggedness",
            number as "Seed",
        ]
        "Young" [
            young_size as "Size" in 0.0 .. 5.0,
            young_colour as "Colour",
            young_opacity as "Opacity",
            young_nits as "Glow",
        ]
        "Ripe" [
            ripe as "Ripe at",
            ripe_size as "Size" in 0.0 .. 5.0,
            ripe_colour as "Colour",
            ripe_opacity as "Opacity",
            ripe_nits as "Glow",
        ]
        "Old" [
            old_size as "Size" in 0.0 .. 5.0,
            old_colour as "Colour",
            old_opacity as "Opacity",
            old_nits as "Glow",
        ]
    }
}

crate::part! {
    "effect" => Effect says "An effect of a file played where its entity stands: particles laid out as nodes, any number of emitters in one." {
        file: String = String::new(), Kind::Text, "The file of the effect.";
        plays: bool = true, Kind::Flag, "Whether it plays.";
        let_go: u32 = 0, Kind::number(0.0, 4_294_967_295.0, ""), "How often it was let go again in all; raising it plays its bursts and all that ends by itself once more.";
        number: u32 = 0, Kind::number(0.0, 1e6, ""), "Tells one from another; the same number does the same every time.";
    },
    shown: {
        "" [
            file,
            plays as "Playing",
            let_go as "Times let go",
            number as "Seed",
        ]
    }
}

impl Particles {
    pub fn begin_in_a_ball(&self) -> bool {
        self.from == BALL
    }

    pub fn begin_in_a_box(&self) -> bool {
        self.from == BOX
    }

    pub fn on_striking(&self) -> OnStriking {
        match self.strikes.as_str() {
            BOUNCES => OnStriking::Bounces,
            SLIDES => OnStriking::Slides,
            STAYS => OnStriking::Stays,
            GOES => OnStriking::Goes,
            _ => OnStriking::Passes,
        }
    }
}

crate::part! {
    "flat" => Flat says "Makes a scene flat: every view looks straight down and sprites and tilemaps stand in it." {
        high: f32 = 10.0, HIGH_IN_A_VIEW, "How many metres a view shows from bottom to top where it says no height of its own.";
        falls: bool = true, Kind::Flag, "Whether things fall down the picture, as seen from the side; without it they lie on the plane, as seen from above.";
    },
    shown: {
        "" [
            high as "Height shown",
            falls as "Things fall",
        ]
    }
}

crate::part! {
    "parallax" => Parallax says "Makes its entity and all that hangs from it a layer of a flat scene that goes by more slowly or faster than the rest as the view moves." {
        across: f32 = 0.5, SHARE_OF_THE_WAY, "How fast it goes by across, beside what stands in the scene: 1 is as fast, 0.2 a fifth as hills far off do, 0 never, as a moon, and 2 twice as fast, as what is close.";
        up: f32 = 0.5, SHARE_OF_THE_WAY, "How fast it goes by up and down, beside what stands in the scene.";
        from_across: f64 = 0.0, IN_THE_PLANE, "Where across the view stands when the layer is seen where it is written, in metres.";
        from_up: f64 = 0.0, IN_THE_PLANE, "Where up the view stands when the layer is seen where it is written, in metres.";
        again_across: f64 = 0.0, METRES_APART, "How many metres further across its sprites, shapes and tilemaps come again, without an end; 0 is never.";
        again_up: f64 = 0.0, METRES_APART, "How many metres further up they come again, without an end; 0 is never.";
    },
    shown: {
        "Goes by" [across in 0.0 .. 2.0, up in 0.0 .. 2.0]
        "Seen as written from" [from_across as "Across", from_up as "Up"]
        "Comes again after" [again_across as "Across" in 0.0 .. 100.0, again_up as "Up" in 0.0 .. 100.0]
    }
}

crate::part! {
    "sprite" => Sprite says "A picture standing in a scene, lit like anything else." {
        picture: String = String::new(), Kind::Text, "The picture's file; one of Aseprite is a sheet of its own frames.";
        normals: String = String::new(), Kind::Text, "The file of a picture of which way its surface faces, for lighting.";
        glow: String = String::new(), Kind::Text, "The file of a picture of what glows in it.";
        nits: f32 = 0.0, NITS, "How brightly what glows shines.";
        wide: Option<f32> = None, Kind::number(1e-3, 1e5, "m"), "How wide it is, in metres; nothing follows the picture.";
        high: Option<f32> = None, Kind::number(1e-3, 1e5, "m"), "How high it is, in metres; nothing follows the picture.";
        pivot_across: f32 = 0.5, SHARE, "Where across it stands on its place, from 0 at the left to 1 at the right.";
        pivot_up: f32 = 0.5, SHARE, "Where up it stands on its place, from 0 at the bottom to 1 at the top.";
        pivot_of: String = String::new(), Kind::Text, "The slice, by its name in Aseprite, whose pivot it stands on frame by frame; empty, or where that has none, the two shares hold.";
        flips_across: bool = false, Kind::Flag, "Whether it is mirrored from left to right.";
        flips_up: bool = false, Kind::Flag, "Whether it is mirrored from top to bottom.";
        tint: [f32; 3] = [1.0; 3], Kind::Colour, "The colour it is multiplied by.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        layer: i32 = 0, LAYERS, "Which is drawn before which; a higher layer is nearer.";
        nearest: bool = false, Kind::Flag, "Whether each texel shows as a flat square, as pixel art does.";
        loose: bool = false, Kind::Flag, "Whether the frames of the picture lie anywhere in it and are found by what is clear between them; columns and rows are then not read, and a file of Aseprite does not heed it.";
        columns: u32 = 1, FRAMES_A_SIDE, "How many frames the picture is cut into across; a file of Aseprite says so itself.";
        rows: u32 = 1, FRAMES_A_SIDE, "How many frames the picture is cut into down; a file of Aseprite says so itself.";
        frame: u32 = 0, FRAME, "Which frame of the sheet it shows, counted along the rows.";
        faces: String = FACES_NOTHING.to_owned(), Kind::OneOf(&[FACES_NOTHING, FACES_UPRIGHT, FACES_WHOLLY]), "How it faces the eye in a scene of three dimensions: nothing, as its entity is turned; upright, turned about the upright until it looks at the eye; or wholly, its plane square to the way to the eye, keeping its own roll. A flat scene does not heed it.";
    },
    shown: {
        "" [picture, normals as "Normal map", glow as "Glow map", nits as "Glow", tint, means as "Colour of"]
        "Order" [layer, nearest as "Pixel art"]
        "Size" [
            wide as "Width",
            high as "Height",
            pivot_across as "Pivot across",
            pivot_up as "Pivot up",
            pivot_of as "Pivot of slice",
            flips_across as "Flip across",
            flips_up as "Flip up",
            faces as "Faces",
        ]
        "Sheet" [loose as "Loose sheet", columns, rows, frame]
    }
}

crate::part! {
    "flipbook" => Flipbook says "Plays clips of the sheet of the sprite beside it." {
        clips: String = String::new(), Kind::Text, "The clips, a line each: a name, its frames, its rate, once where it does not loop, and words told at frames, as hit@6; left empty, they are the tags given in Aseprite.";
        clip: String = String::new(), Kind::Text, "The clip that is playing.";
        plays: bool = true, Kind::Flag, "Whether it is playing.";
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s"), "How far into the clip it is, in seconds.";
        next: String = String::new(), Kind::Text, "The clip that follows where this one ends; nothing goes on with it.";
    },
    shown: {
        "" [
            clip,
            plays as "Playing",
            seconds as "Time",
            next,
            clips,
        ]
    }
}

crate::part! {
    "shape" => FlatShape says "A flat shape of one colour standing in a flat scene, drawn from no picture." {
        form: String = RECTANGLE.to_owned(), Kind::OneOf(&[RECTANGLE, DISC, POLYGON, LINE]), "What it is: rectangle, disc, polygon or line.";
        wide: f32 = 1.0, Kind::number(1e-3, 1e5, "m"), "How wide a rectangle or a disc is, in metres.";
        high: f32 = 1.0, Kind::number(1e-3, 1e5, "m"), "How high a rectangle or a disc is, in metres.";
        points: String = String::new(), Kind::Text, "The corners of a polygon or a line from its place, in metres across and up, as 0 0, 2 0, 1 1.5.";
        width: f32 = 0.1, Kind::number(1e-3, 1e4, "m"), "How wide a line is, in metres.";
        round: f32 = 0.0, Kind::number(0.0, 1e4, "m"), "The radius its corners are rounded by, in metres; 0 leaves them sharp and the ends of a line square.";
        colour: [f32; 3] = [1.0; 3], Kind::Colour, "Its colour.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        nits: f32 = 0.0, NITS, "How brightly it shines in its colour; 0 is lit as anything is.";
        layer: i32 = 0, LAYERS, "Which is drawn before which; a higher layer is nearer.";
    },
    shown: {
        "" [form, wide as "Width", high as "Height", points, width as "Line width" in 0.0 .. 1.0, round as "Rounded by" in 0.0 .. 1.0]
        "Look" [colour, means as "Colour of", nits as "Glow", layer]
    }
}

crate::part! {
    "figure" => Figure says "How a model that is a figure of cut-out pieces stands in a scene: its layer, and which picture each of its pieces shows instead of what its clip says." {
        layer: i32 = 0, LAYERS, "Which is drawn before which in a flat scene; a higher layer is nearer, and all its pieces lie within the one.";
        shows: String = String::new(), Kind::Text, "What its pieces show whatever its clips say, one a line: a piece, a colon and one of its pictures, itself for the one it rests with or nothing to hide it.";
    },
    shown: {
        "" [layer, shows as "Shows"]
    }
}

crate::part! {
    "among" => Among says "Stands a sprite, a shape or a figure of cut-out pieces among the tiles of a tilemap that is not square: what is nearer the foot of the picture than its place hides it, and it hides what is farther. The layer is then the tilemap's." {
        tilemap: String = String::new(), Kind::Entity, "The tilemap it stands among.";
    },
    shown: {
        "" [tilemap]
    }
}

crate::part! {
    "tilemap" => Tilemap says "A grid of tiles cut from one picture, in a flat scene." {
        tileset: String = String::new(), Kind::Text, "The picture the tiles are cut from.";
        normals: String = String::new(), Kind::Text, "The file of a picture of which way each tile faces, for lighting.";
        glow: String = String::new(), Kind::Text, "The file of a picture of what glows.";
        nits: f32 = 0.0, NITS, "How brightly what glows shines.";
        pixels: u32 = 16, Kind::number(1.0, 4096.0, "px"), "How many pixels a tile is across in the picture.";
        metres: f32 = 1.0, Kind::number(1e-3, 1e4, "m"), "How far across a tile is, in metres.";
        grid: String = SQUARE.to_owned(), Kind::OneOf(&[SQUARE, ISOMETRIC, HEXAGONS, HEXAGONS_FLAT]), "What its cells are: square; isometric, diamonds whose rows go down to the left and whose columns go down to the right; hexagons with a point up, each second row moved right by half a tile; or hexagons-flat with a side up, each second column moved down by half a tile.";
        pixels_high: Option<u32> = None, Kind::number(1.0, 4096.0, "px"), "How many pixels a tile is high in the picture, for what stands up out of its cell; nothing is as many as its cell is high. Square tiles do not heed it.";
        metres_high: Option<f32> = None, Kind::number(1e-3, 1e4, "m"), "How high a cell is, in metres; nothing is half as high as wide where isometric and as high as a regular hexagon. Square cells do not heed it.";
        tiles: WrittenTiles = WrittenTiles::default(), Kind::Text, "The grid as text, a row a line from the top: the number of a tile counted along the set, or . for none.";
        kinds: String = String::new(), Kind::Text, "What its tiles are of, a kind a line, for painting that chooses each tile by its neighbours: a name, how it is laid out in the set, other kinds it joins as if they were its own, and tiles with the sides they join, as grass edges 0 4 +dirt or dirt 2:all 5:n+e.";
        feels: String = String::new(), Kind::Text, "How its tiles are to the touch where it is solid, a line a way: open, platform, ladder, slope 0 1 or ceiling 0 1, and the tiles that are so, by number, as 4-7 or by kind. A tile not named is whole.";
        cycles: String = String::new(), Kind::Text, "Tiles that turn into one another by themselves, a cycle a line: the tiles in order, as 12-15, and how many go by a second.";
        tint: [f32; 3] = [1.0; 3], Kind::Colour, "The colour it is multiplied by.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        layer: i32 = 0, LAYERS, "Which is drawn before which; a higher layer is nearer.";
        nearest: bool = false, Kind::Flag, "Whether each texel shows as a flat square, as pixel art does.";
    },
    shown: {
        "" [tileset, normals as "Normal map", glow as "Glow map", nits as "Glow", tint, means as "Colour of"]
        "Grid" [grid as "Cells", pixels as "Tile in pixels", pixels_high as "Picture's height", metres as "Tile in metres", metres_high as "Cell's height", tiles, kinds, feels as "To the touch", cycles as "Moving tiles"]
        "Order" [layer, nearest as "Pixel art"]
    }
}
