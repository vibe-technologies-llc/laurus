use laurus_scene::{CURVES, Curve, EASED_OUT, FRAME, FRAMES_A_SIDE, Kind};

use crate::speech::{given::Given, language::Number};

pub const STANDS: [&str; 9] = [
    "top-left",
    "top",
    "top-right",
    "left",
    "middle",
    "right",
    "bottom-left",
    "bottom",
    "bottom-right",
];
pub const DOWN: &str = "down";
pub const ACROSS: &str = "across";
pub const OVER: &str = "over";
pub const WRAPS: &str = "wraps";
pub const GRID: &str = "grid";
pub const UP: &str = "up";
pub const AROUND: &str = "around";
pub const START: &str = "start";
pub const MIDDLE: &str = "middle";
pub const END: &str = "end";
pub const STRETCHED: &str = "stretched";

pub const LEFT: &str = "left";
pub const RIGHT: &str = "right";
pub const ABOVE: &str = "above";
pub const BELOW: &str = "below";
pub const ONCE_CHOSEN: &str = "chosen";
pub const ONCE_POINTED_AT: &str = "pointed-at";
const COMES: [&str; 2] = [ONCE_CHOSEN, ONCE_POINTED_AT];
const BESIDE: [&str; 4] = [BELOW, ABOVE, LEFT, RIGHT];
const BETWEEN_KINDS: char = ',';
const HOLDS: [&str; 5] = [DOWN, ACROSS, OVER, WRAPS, GRID];
const MOST_COLUMNS: i32 = 100;
const COLUMNS: Kind = Kind::number(1.0, MOST_COLUMNS as f64, "");
const TURNED: Kind = Kind::number(-360.0, 360.0, "°");
const GATHERS: [&str; 4] = [STRETCHED, START, MIDDLE, END];
const ROWS_STAND: [&str; 3] = [START, MIDDLE, END];
const FILLS: [&str; 4] = [ACROSS, DOWN, UP, AROUND];
const RASTERIZED: &str = "rasterized";
const TRACED: &str = "traced";
const AS_PLAYED: &str = "as-played";
const LIGHTS: [&str; 3] = [RASTERIZED, TRACED, AS_PLAYED];
const LENGTH: Kind = Kind::number(0.0, 1e5, "");
const EITHER_WAY: Kind = Kind::number(-1e5, 1e5, "");
const METRES: Kind = Kind::number(0.0, 1e6, "m");
const SHINES: Kind = Kind::number(0.0, 100.0, "×");
const SHARE: Kind = Kind::number(0.0, 1.0, "×");
const A_VALUE: Kind = Kind::number(-1e9, 1e9, "");
const LIT: [f32; 3] = [0.9, 0.62, 0.3];
const GROUND: [f32; 3] = [0.1, 0.1, 0.12];
const CHOSEN: [f32; 3] = [0.06, 0.17, 0.42];
const TAKEN: [f32; 3] = [0.03, 0.2, 0.07];
const REFUSED: [f32; 3] = [0.3, 0.03, 0.025];
const A_MOMENT: f32 = 0.5;
const A_STEP_OF_NONE: f32 = 0.05;
const THE_VALUE: &str = "{}";
const MOST_DECIMALS: i32 = 6;
const COUNTS_OVER: Kind = Kind::number(0.0, 600.0, "s");
pub const MOST_TYPED: usize = 4096;
const MOST_LINES: i32 = 100;

laurus_scene::part! {
    "panel" => Panel says "A box on the screen that holds what hangs from it and lays it out: down, across, over each other, in rows that wrap or in a grid." {
        shown: bool = true, Kind::Flag, "Whether it and what hangs from it is shown.";
        keeps_to_itself: bool = false, Kind::Flag, "Whether, while it is shown, keys, pad and pointer reach only what lies within it, as a question laid over a menu does; of several the one laid last holds.";
        rank: i32 = 0, Kind::number(-1e6, 1e6, ""), "Where it comes among what hangs from the same panel; the lowest comes first.";
        stands: String = MIDDLE.to_owned(), Kind::OneOf(&STANDS), "Which point of the screen it stands at where no panel is above it.";
        holds: String = DOWN.to_owned(), Kind::OneOf(&HOLDS), "Which way what it holds is laid: down, across, over each other, across in rows that go on in the next where they are full, or in a grid of equal columns.";
        columns: i32 = 1, COLUMNS, "How many columns a grid has.";
        gathers: String = STRETCHED.to_owned(), Kind::OneOf(&GATHERS), "How what it holds is spread along its way: stretched to fill it, or at the start, the middle or the end.";
        wide: Option<f32> = None, LENGTH, "How wide it is; nothing makes it as wide as what it holds. A length is a share of the screen's height.";
        high: Option<f32> = None, LENGTH, "How high it is; nothing makes it as high as what it holds. A length is a share of the screen's height.";
        share: Option<f32> = None, SHARE, "How much of the room it is given it takes, from 0 to 1.";
        fills: bool = false, Kind::Flag, "Whether it takes what the others beside it leave.";
        gap: f32 = 0.0, LENGTH, "How much room lies between what it holds.";
        within: f32 = 0.0, LENGTH, "How much room lies between what it holds and its own edge.";
        apart: f32 = 0.0, LENGTH, "How much room lies around it, between it and what lies beside it.";
        rows_stand: String = START.to_owned(), Kind::OneOf(&ROWS_STAND), "Where a row that is not full stands where what it holds goes on in rows or in a grid: at the start, the middle or the end.";
        within_across: Option<f32> = None, LENGTH, "How much room lies between what it holds and its left and right edge; nothing is as much as above and below.";
        apart_across: Option<f32> = None, LENGTH, "How much room lies to the left and right of it; nothing is as much as above and below.";
        colour: [f32; 3] = [0.02, 0.02, 0.025], Kind::Colour, "The colour it is filled with.";
        opacity: f32 = 0.0, SHARE, "How much it hides what is behind it, from 0 to 1.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
        round: f32 = 0.0, LENGTH, "How round its corners are.";
        mirrors: bool = true, Kind::Flag, "Whether what it holds, and on the screen where it stands, is mirrored in a language written from right to left.";
        called: String = String::new(), Kind::Text, "What a screen reader calls it where nothing it shows says, as a button that is a picture; what it says then stands beside that name.";
        called_key: String = String::new(), Kind::Text, "The key that name is looked up by in the tables of each language.";
        speaks_up: bool = false, Kind::Flag, "Whether a screen reader says it at once as it comes or changes, as it would a notice.";
        edge: f32 = 0.0, LENGTH, "How thick the line around the inside of its box is; 0 draws none. It takes no room.";
        edge_colour: [f32; 3] = [0.6; 3], Kind::Colour, "The colour of that line, as bright as the panel shines.";
        edge_opacity: f32 = 1.0, SHARE, "How much that line hides what is behind it, from 0 to 1.";
        shadow: f32 = 0.0, LENGTH, "How far the shadow it casts is blurred; 0 casts none.";
        shadow_across: f32 = 0.0, EITHER_WAY, "How far to the right of the box its shadow lies, or to the left where negative.";
        shadow_down: f32 = 0.0, EITHER_WAY, "How far below the box its shadow lies, or above where negative.";
        shadow_colour: [f32; 3] = [0.0; 3], Kind::Colour, "The colour of the shadow.";
        shadow_opacity: f32 = 0.5, SHARE, "How much the shadow hides what is behind it where it is darkest, from 0 to 1.";
    },
    looks: [stands, holds, columns, gathers, rows_stand, wide, high, share, fills, gap, within, apart, within_across, apart_across, colour, opacity, shines, round, mirrors, edge, edge_colour, edge_opacity, shadow, shadow_across, shadow_down, shadow_colour, shadow_opacity],
    shown: {
        "" [
            shown,
            rank as "Order",
            stands as "Anchor",
            keeps_to_itself as "Keeps to itself",
        ]
        "Layout" [
            holds as "Direction",
            columns in 1.0 .. 12.0,
            gathers as "Align",
            rows_stand as "Short rows",
            gap in 0.0 .. 100.0,
            within as "Padding" in 0.0 .. 100.0,
            within_across as "Padding across" in 0.0 .. 100.0,
            apart as "Margin" in 0.0 .. 100.0,
            apart_across as "Margin across" in 0.0 .. 100.0,
        ]
        "Size" [
            wide as "Width",
            high as "Height",
            share,
            fills as "Fills the rest",
        ]
        "Look" [
            colour,
            opacity,
            round as "Roundness" in 0.0 .. 100.0,
            shines as "Brightness" in 0.0 .. 5.0,
        ]
        "Edge" [
            edge as "Thickness" in 0.0 .. 20.0,
            edge_colour as "Colour",
            edge_opacity as "Opacity",
        ]
        "Shadow" [
            shadow as "Blur" in 0.0 .. 60.0,
            shadow_across as "Across" in -40.0 .. 40.0,
            shadow_down as "Down" in -40.0 .. 40.0,
            shadow_colour as "Colour",
            shadow_opacity as "Opacity",
        ]
        "Spoken" [
            called as "Name",
            called_key as "Key",
            speaks_up as "Announce",
            mirrors as "Mirrors",
        ]
    }
}

laurus_scene::part! {
    "words" => Words says "Words shown in a panel." {
        says: String = String::new(), Kind::Text, "The words themselves, or where a key is said what stands while no table has it.";
        size: f32 = 24.0, Kind::number(1.0, 1000.0, ""), "How tall the letters are.";
        colour: [f32; 3] = [1.0; 3], Kind::Colour, "The colour of the letters.";
        opacity: f32 = 1.0, SHARE, "How much the letters hide what is behind them, from 0 to 1.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
        stands: String = LEFT.to_owned(), Kind::OneOf(&STANDS), "Which point of the room they are given the words stand at.";
        wraps: bool = true, Kind::Flag, "Whether a line that is too long goes on in the next.";
        font: String = String::new(), Kind::Text, "The font's file; nothing uses the engine's own.";
        key: String = String::new(), Kind::Text, "The key the words are looked up by in the tables of each language; nothing shows them as they are written.";
        given: String = String::new(), Kind::Text, "The values the looked up words name in braces, a line each, as coins = 3.";
        marked: bool = false, Kind::Flag, "Whether <b>, <i>, <u>, <c name> and their closings in the words make parts of them heavy, slanted, underlined or coloured; << is then a sign itself.";
        colours: String = String::new(), Kind::Text, "The colours <c name> names, a line each, as warn = [1, 0.4, 0.2], at most 16.";
    },
    looks: [size, colour, opacity, shines, stands, wraps, font, colours],
    shown: {
        "" [
            says as "Text",
            key,
            given,
            marked as "Marked",
            colours,
        ]
        "Type" [
            font,
            size in 1.0 .. 200.0,
            stands as "Align",
            wraps,
        ]
        "Look" [
            colour,
            opacity,
            shines as "Brightness" in 0.0 .. 5.0,
        ]
    }
}

laurus_scene::part! {
    "button" => Button says "Makes what its entity holds something to choose, with the pointer, a key or a pad." {
        tells: String = String::new(), Kind::Text, "What it tells its entity and what that hangs from when it is chosen, which they hear in told.";
        is_on: bool = true, Kind::Flag, "Whether it can be chosen.";
        over: [f32; 3] = [0.16, 0.16, 0.2], Kind::Colour, "The colour its panel takes where the button is chosen.";
        over_opacity: f32 = 1.0, SHARE, "How much that colour hides what is behind it, from 0 to 1.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
        held: Option<[f32; 3]> = None, Kind::Colour, "The colour its panel takes while the button is held down; nothing is the colour it has where chosen.";
        held_opacity: Option<f32> = None, SHARE, "How much that colour hides what is behind it, from 0 to 1; nothing is as much as where chosen.";
        held_shines: Option<f32> = None, SHINES, "How many times as bright as white it shines while held down; nothing is as bright as where chosen.";
        off: Option<[f32; 3]> = None, Kind::Colour, "The colour its panel takes while the button cannot be chosen; nothing is the panel's own.";
        off_opacity: Option<f32> = None, SHARE, "How much that colour hides what is behind it, from 0 to 1; nothing is as much as the panel does.";
        off_shines: Option<f32> = None, SHINES, "How many times as bright as white it shines while it cannot be chosen; nothing is as bright as the panel.";
    },
    looks: [over, over_opacity, shines, held, held_opacity, held_shines, off, off_opacity, off_shines],
    shown: {
        "" [
            tells,
            is_on as "Enabled",
        ]
        "When chosen" [
            over as "Colour",
            over_opacity as "Opacity",
            shines as "Brightness" in 0.0 .. 5.0,
        ]
        "While held down" [
            held as "Colour",
            held_opacity as "Opacity",
            held_shines as "Brightness" in 0.0 .. 5.0,
        ]
        "While off" [
            off as "Colour",
            off_opacity as "Opacity",
            off_shines as "Brightness" in 0.0 .. 5.0,
        ]
    }
}

laurus_scene::part! {
    "tick" => Tick says "A box that is ticked or not, beside a button that chooses it." {
        is_ticked: bool = false, Kind::Flag, "Whether it is ticked.";
        size: f32 = 28.0, Kind::number(1.0, 1000.0, ""), "How large the box is.";
        colour: [f32; 3] = LIT, Kind::Colour, "The colour of the tick.";
        ground: [f32; 3] = GROUND, Kind::Colour, "The colour of the box behind it.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
    },
    looks: [size, colour, ground, shines],
    shown: {
        "" [is_ticked as "Ticked"]
        "Look" [size in 1.0 .. 100.0, colour, ground as "Behind", shines as "Brightness" in 0.0 .. 5.0]
    }
}

laurus_scene::part! {
    "choice" => Choice says "One of several: of the options that hang from it one is chosen, and where a button is beside it the words there say which." {
        chosen: String = String::new(), Kind::Text, "What the option that is chosen means; nothing, or what none of them means, chooses none.";
        tells: String = String::new(), Kind::Text, "What it tells its entity and what that hangs from once another is chosen, which they hear in told; nothing tells nothing.";
    },
    looks: [],
    shown: {
        "" [chosen, tells]
    }
}

laurus_scene::part! {
    "option" => Alternative says "One of the options of the choice it hangs from, beside a button that chooses it." {
        means: String = String::new(), Kind::Text, "What the choice says while this one is chosen.";
        opens: String = String::new(), Kind::Entity, "The panel that is shown only while this one is chosen, as the page of a tab, looked for beside this one first and then outward.";
        size: f32 = 28.0, Kind::number(0.0, 1000.0, ""), "How large its round mark is; 0 shows none.";
        colour: [f32; 3] = LIT, Kind::Colour, "The colour of the mark while it is chosen, and of its panel as far as the opacity says.";
        opacity: f32 = 0.0, SHARE, "How much that colour fills its panel while it is chosen, from 0 to 1; at 0 the panel stays as it is.";
        ground: [f32; 3] = GROUND, Kind::Colour, "The colour of the mark behind it.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
    },
    looks: [size, colour, opacity, ground, shines],
    shown: {
        "" [
            means,
            opens as "Page",
        ]
        "Look" [
            size as "Mark" in 0.0 .. 100.0,
            colour,
            opacity as "Fills its panel",
            ground as "Behind",
            shines as "Brightness" in 0.0 .. 5.0,
        ]
    }
}

laurus_scene::part! {
    "aside" => Aside says "Lifts a panel out of the button it hangs from and stands it beside that, over everything else and inside the screen, once the button is chosen or a moment after it is pointed at." {
        comes: String = ONCE_CHOSEN.to_owned(), Kind::OneOf(&COMES), "When it is shown: once its button is chosen, until something is chosen there or beside it, or while its button is pointed at or stood on.";
        stands: String = BELOW.to_owned(), Kind::OneOf(&BESIDE), "The side of its button it stands at, or the other where there is more room.";
        after: f32 = A_MOMENT, Kind::number(0.0, 60.0, "s"), "How many seconds its button is pointed at before it comes.";
        sign: f32 = 16.0, Kind::number(0.0, 1000.0, ""), "How large the sign is at the end of a button that opens it once chosen; 0 shows none.";
    },
    looks: [stands, after, sign],
    shown: {
        "" [
            comes as "Comes once",
            stands as "Side",
            after as "Waits" in 0.0 .. 5.0,
            sign in 0.0 .. 60.0,
        ]
    }
}

laurus_scene::part! {
    "drags" => Drags says "Lets what a button holds be picked up, carried and set down on a place that takes it; nothing is moved by itself, a script hears of it." {
        kind: String = String::new(), Kind::Text, "What kind of thing it is, which a place may ask for.";
        by_choosing: bool = true, Kind::Flag, "Whether choosing it picks it up; otherwise its button tells, and it is dragged or picked up by the key for it.";
    },
    looks: [by_choosing],
    shown: {
        "" [kind, by_choosing as "By choosing"]
    }
}

laurus_scene::part! {
    "takes" => TakesIn says "Makes a panel a place where what is carried is set down." {
        kinds: String = String::new(), Kind::Text, "The kinds of thing it takes, commas between; nothing takes them all.";
        colour: [f32; 3] = TAKEN, Kind::Colour, "The colour the panel has while something it takes is over it.";
        refuses: [f32; 3] = REFUSED, Kind::Colour, "The colour the panel has while something it does not take is over it.";
        opacity: f32 = 1.0, SHARE, "How much those colours hide what is behind them, from 0 to 1.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white they shine, for a screen that can show more.";
    },
    looks: [colour, refuses, opacity, shines],
    shown: {
        "" [kinds]
        "Look" [
            colour as "Where taken",
            refuses as "Where refused",
            opacity,
            shines as "Brightness" in 0.0 .. 5.0,
        ]
    }
}

laurus_scene::part! {
    "slider" => Slider says "A value dragged between two ends, beside a button that grips it." {
        at: f32 = 0.0, A_VALUE, "Where the value stands.";
        least: f32 = 0.0, A_VALUE, "The value at its start.";
        most: f32 = 1.0, A_VALUE, "The value at its end.";
        step: f32 = 0.1, Kind::number(0.0, 1e9, ""), "How far a key moves the value; 0 moves it a twentieth of the way from its start to its end.";
        thick: f32 = 10.0, LENGTH, "How thick the bar is.";
        colour: [f32; 3] = LIT, Kind::Colour, "The colour of what is filled.";
        ground: [f32; 3] = GROUND, Kind::Colour, "The colour of the bar behind it.";
        knob: [f32; 3] = [0.95; 3], Kind::Colour, "The colour of the knob.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
    },
    looks: [thick, colour, ground, knob, shines],
    shown: {
        "" [
            at as "Value",
            least,
            most,
            step,
        ]
        "Look" [
            thick as "Thickness" in 0.0 .. 100.0,
            colour,
            ground as "Behind",
            knob,
            shines as "Brightness" in 0.0 .. 5.0,
        ]
    }
}

laurus_scene::part! {
    "field" => Field says "Words that are typed into, a line of them or several, beside a button that chooses it." {
        hint: String = String::new(), Kind::Text, "What stands there while it is empty.";
        hint_key: String = String::new(), Kind::Text, "The key the hint is looked up by in the tables of each language.";
        most: i32 = 64, Kind::number(1.0, MOST_TYPED as f64, ""), "How many letters it holds at most.";
        lines: i32 = 1, Kind::number(1.0, MOST_LINES as f64, ""), "How many lines it is high; with more than one what is typed goes on in the next, Enter breaks it and it is scrolled where it is longer. A hidden one has a single line.";
        is_secret: bool = false, Kind::Flag, "Whether what is typed is hidden, as a password is.";
        chosen: [f32; 3] = CHOSEN, Kind::Colour, "The colour behind the letters that are chosen.";
    },
    looks: [chosen],
    shown: {
        "" [hint, hint_key as "Hint key", most as "Most letters", lines in 1.0 .. 12.0, is_secret as "Hidden", chosen as "Behind chosen"]
    }
}

laurus_scene::part! {
    "scrolls" => Scrolls says "Cuts a panel to its inside along the way it holds, so what it holds that is longer can be scrolled." {
        at: f32 = 0.0, Kind::number(0.0, 1e7, ""), "How far from its start it is scrolled.";
        colour: [f32; 3] = [0.6; 3], Kind::Colour, "The colour of its bar.";
        opacity: f32 = 0.6, SHARE, "How much its bar hides what is behind it, from 0 to 1.";
        takes_the_keys: bool = false, Kind::Flag, "Whether it is gone through with the keys where no button is shown at all.";
    },
    looks: [colour, opacity]
}

laurus_scene::part! {
    "picture" => Picture says "A picture shown in a panel, a PNG, a JPEG, a WebP, a KTX2 or a DDS." {
        file: String = String::new(), Kind::Text, "The picture's file; save: followed by a slot is the picture beside a save.";
        edge: f32 = 0.0, Kind::number(0.0, 1e4, "px"), "How many pixels of its edge keep their size where it is cut in nine to fit any panel; 0 does not cut it.";
        times: f32 = 1.0, Kind::number(0.0, 1e3, "×"), "How many times as large as its pixels it is shown where its panel says no size.";
        keeps_its_shape: bool = true, Kind::Flag, "Whether it keeps the shape it has within its panel.";
        points: bool = false, Kind::Flag, "Whether it is turned toward what its label is of.";
        colour: [f32; 3] = [1.0; 3], Kind::Colour, "The colour it is multiplied by.";
        opacity: f32 = 1.0, SHARE, "How much it hides what is behind it, from 0 to 1.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
        share: f32 = 1.0, SHARE, "How much of it is shown, from 0 to 1.";
        way: String = ACROSS.to_owned(), Kind::OneOf(&FILLS), "The way it is cut by its share: across, down, up or around.";
        columns: u32 = 1, FRAMES_A_SIDE, "How many frames the picture is cut into across.";
        rows: u32 = 1, FRAMES_A_SIDE, "How many frames the picture is cut into down.";
        frame: u32 = 0, FRAME, "Which frame of the sheet it shows, counted along the rows.";
        turned: f32 = 0.0, TURNED, "How far it is turned clockwise about its middle, in degrees; the room it takes stays that of one not turned.";
    },
    looks: [file, edge, times, keeps_its_shape, colour, opacity, shines, way, columns, rows, turned],
    shown: {
        "" [
            file,
            keeps_its_shape as "Keeps shape",
            times as "Scale" in 0.0 .. 4.0,
            edge as "Edge kept",
            turned in -360.0 .. 360.0,
        ]
        "Sheet" [columns, rows, frame]
        "Look" [
            colour,
            opacity,
            shines as "Brightness" in 0.0 .. 5.0,
        ]
        "Fill" [
            share,
            way as "Direction",
            points as "Points at label",
        ]
    }
}

laurus_scene::part! {
    "eye" => Eyepiece says "Shows in a panel what is seen from something in the scene, as a map or a mirror does; a picture beside it says how that is tinted, filled and turned." {
        of: String = String::new(), Kind::Entity, "The entity it sees from, looked for beside this one first and then outward: by its view or, where it has none, as a plain view there would.";
        times: f32 = 1.0, Kind::number(0.05, 4.0, "×"), "How many pixels are drawn for each it is shown on, a side; half as many cost a quarter and are softer.";
        every: i32 = 1, Kind::number(1.0, 600.0, ""), "It is drawn anew one frame in so many, and shows what it saw last in between.";
        lit: String = RASTERIZED.to_owned(), Kind::OneOf(&LIGHTS), "How what it sees is lit: rasterized, which costs least, traced, or as the game itself is played.";
        flips: bool = false, Kind::Flag, "Whether it is turned over from left to right, as a mirror shows what is behind.";
    },
    looks: [times, every, lit, flips],
    shown: {
        "" [
            of as "Sees from",
            flips as "Mirrored",
        ]
        "Cost" [
            times as "Resolution" in 0.1 .. 2.0,
            every as "Every n frames" in 1.0 .. 30.0,
            lit as "Lighting",
        ]
    }
}

laurus_scene::part! {
    "bar" => Bar says "A bar filled by a share, which is no button and cannot be dragged." {
        share: f32 = 1.0, SHARE, "How much of it is filled, from 0 to 1.";
        way: String = ACROSS.to_owned(), Kind::OneOf(&FILLS), "The way it fills: across, down, up or around as a ring.";
        thick: f32 = 12.0, LENGTH, "How thick it is.";
        round: f32 = 0.0, LENGTH, "How round its ends are.";
        colour: [f32; 3] = LIT, Kind::Colour, "The colour of what is filled.";
        ground: [f32; 3] = GROUND, Kind::Colour, "The colour of what lies under it.";
        ground_opacity: f32 = 1.0, SHARE, "How much what lies under it hides, from 0 to 1.";
        shines: f32 = 1.0, SHINES, "How many times as bright as white it shines, for a screen that can show more.";
    },
    looks: [way, thick, round, colour, ground, ground_opacity, shines],
    shown: {
        "" [
            share,
            way as "Direction",
        ]
        "Shape" [
            thick as "Thickness" in 0.0 .. 100.0,
            round as "Roundness" in 0.0 .. 100.0,
        ]
        "Look" [
            colour,
            ground as "Behind",
            ground_opacity as "Behind opacity",
            shines as "Brightness" in 0.0 .. 5.0,
        ]
    }
}

laurus_scene::part! {
    "follows" => Follows says "Binds what an entity shows to a variable its script keeps, without a line of the script." {
        variable: String = String::new(), Kind::Text, "The name of the variable that is followed.";
        least: f32 = 0.0, A_VALUE, "The value at which a bar or a picture is empty.";
        most: f32 = 1.0, A_VALUE, "The value at which a bar or a picture is full.";
        writes: String = THE_VALUE.to_owned(), Kind::Text, "How the words beside it say the value, {} standing for the number.";
        decimals: i32 = 0, Kind::number(0.0, MOST_DECIMALS as f64, ""), "How many decimals the number is written with.";
        counts_over: f32 = 0.0, COUNTS_OVER, "How many seconds a number counts to its new value; 0 shows it at once.";
        eases: String = EASED_OUT.to_owned(), Kind::OneOf(&CURVES), "The curve it counts by: linear, in, out or in-out.";
    }
}

laurus_scene::part! {
    "pointer" => Pointer says "The picture the pointer is drawn by while it is over the panel beside this and what hangs from that, or over all of the game where no panel is beside it." {
        file: String = String::new(), Kind::Text, "The picture's file; while there is none or it cannot be shown, the pointer is the person's own.";
        high: f32 = 32.0, Kind::number(4.0, 256.0, "points"), "How high it is in points of the display, which are as large on a sharp display as on any other.";
        across: f32 = 0.0, SHARE, "How far from the left of the picture the spot is that points, from 0 to 1.";
        down: f32 = 0.0, SHARE, "How far from the top of the picture the spot is that points, from 0 to 1.";
    },
    looks: [file, high, across, down],
    shown: {
        "" [
            file,
            high in 8.0 .. 128.0,
            across as "Points across",
            down as "Points down",
        ]
    }
}

laurus_scene::part! {
    "style" => Style says "Makes its entity a style: how the parts beside it look is taken by whatever wears it, and it is shown nowhere itself." {
        rests_on: String = String::new(), Kind::Entity, "Another style this one rests on, which says what this one leaves unsaid.";
        otherwise: String = String::new(), Kind::Entity, "A style that has the last word over this one for whoever asked for colours to be parted: what the colour means, said by another colour.";
    }
}

laurus_scene::part! {
    "wears" => Wears says "Takes the looks of a style wherever the parts beside it leave theirs unsaid." {
        style: String = String::new(), Kind::Entity, "The entity with the style, looked for beside this one first and then outward.";
    }
}

laurus_scene::part! {
    "label" => Label says "Makes a panel stand where its entity is seen in the world." {
        hides: bool = true, Kind::Flag, "Whether it is hidden by what stands between it and the eye.";
        reaches: Option<f32> = None, METRES, "How far away it is still shown, in metres; nothing shows it at any distance.";
        shrinks_from: Option<f32> = None, METRES, "The distance from which it grows smaller as its entity does, in metres; nothing keeps its size.";
        smallest: f32 = 0.3, SHARE, "How small it shrinks to, as a share of its size.";
        stays_on_screen: bool = false, Kind::Flag, "Whether it is held at the edge of the screen when its entity is out of sight.";
        must_be_seen: bool = false, Kind::Flag, "Whether a button in it can be chosen only where it is not hidden.";
    },
    looks: [hides, reaches, shrinks_from, smallest, stays_on_screen]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LitAs {
    Rasterized,
    Traced,
    Played,
}

impl Eyepiece {
    pub fn lit_as(&self) -> LitAs {
        match self.lit.as_str() {
            TRACED => LitAs::Traced,
            AS_PLAYED => LitAs::Played,
            _ => LitAs::Rasterized,
        }
    }
}

impl Button {
    pub fn says_how_it_looks_held(&self) -> bool {
        self.held.is_some() || self.held_opacity.is_some() || self.held_shines.is_some()
    }

    pub fn says_how_it_looks_off(&self) -> bool {
        self.off.is_some() || self.off_opacity.is_some() || self.off_shines.is_some()
    }
}

impl Aside {
    pub fn comes_once_chosen(&self) -> bool {
        self.comes != ONCE_POINTED_AT
    }
}

impl TakesIn {
    pub fn takes_the_kind(&self, kind: &str) -> bool {
        let mut kinds = self
            .kinds
            .split(BETWEEN_KINDS)
            .map(str::trim)
            .filter(|kind| !kind.is_empty())
            .peekable();

        kinds.peek().is_none() || kinds.any(|one| one == kind.trim())
    }
}

impl Slider {
    pub fn share(&self) -> f32 {
        let whole = self.most - self.least;

        if whole > 0.0 {
            ((self.at - self.least) / whole).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn at_a_share(&self, share: f32) -> f32 {
        let whole = (self.most - self.least).max(0.0);
        let along = share.clamp(0.0, 1.0) * whole;

        let on_a_step = if self.step > 0.0 {
            (along / self.step).round() * self.step
        } else {
            along
        };

        self.least + on_a_step.min(whole)
    }

    pub fn a_step(&self) -> f32 {
        if self.step > 0.0 {
            self.step
        } else {
            (self.most - self.least).max(0.0) * A_STEP_OF_NONE
        }
    }

    pub fn a_step_on(&self, sign: f32) -> f32 {
        let whole = (self.most - self.least).max(0.0);

        (self.at + sign * self.a_step()).clamp(self.least, self.least + whole)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Followed {
    pub share: f32,
    pub says: Option<String>,
    pub given: Option<(String, Given)>,
}

impl Follows {
    pub fn shows(&self, value: f64) -> Followed {
        Followed {
            share: self.share_of(value),
            says: self.says(value),
            given: Some((self.variable.clone(), Given::Number(self.number(value)))),
        }
    }

    pub fn shows_nothing(&self) -> Followed {
        Followed {
            share: 0.0,
            says: (!self.writes.is_empty()).then(String::new),
            given: None,
        }
    }

    pub fn curve(&self) -> Curve {
        Curve::named(&self.eases).unwrap_or_default()
    }

    fn number(&self, value: f64) -> Number {
        Number {
            is: value,
            decimals: Some(self.decimals.clamp(0, MOST_DECIMALS) as usize),
        }
    }

    fn says(&self, value: f64) -> Option<String> {
        (!self.writes.is_empty()).then(|| {
            self.writes
                .replace(THE_VALUE, &self.number(value).plainly())
        })
    }

    pub fn share_of(&self, value: f64) -> f32 {
        let whole = f64::from(self.most) - f64::from(self.least);
        let share = (value - f64::from(self.least)) / whole;

        if share.is_nan() {
            0.0
        } else {
            share.clamp(0.0, 1.0) as f32
        }
    }
}

impl Field {
    pub fn holds(&self) -> usize {
        (self.most.max(1) as usize).min(MOST_TYPED)
    }

    pub fn shows_lines(&self) -> usize {
        if self.is_secret {
            1
        } else {
            self.lines.clamp(1, MOST_LINES) as usize
        }
    }
}

pub fn shares_of(stands: &str) -> [f32; 2] {
    STANDS
        .iter()
        .position(|known| *known == stands)
        .map_or([0.5; 2], |index| {
            [(index % 3) as f32 / 2.0, (index / 3) as f32 / 2.0]
        })
}

#[cfg(test)]
mod tests {
    use super::{Follows, Slider, shares_of};

    #[test]
    fn a_slider_stands_on_its_steps_and_never_past_its_ends() {
        let slider = Slider {
            at: 10.0,
            least: 10.0,
            most: 20.0,
            step: 4.0,
            ..Slider::default()
        };

        assert_eq!(slider.at_a_share(0.5), 14.0);
        assert_eq!(slider.at_a_share(1.0), 20.0);
        assert_eq!(slider.a_step_on(-1.0), 10.0);
        assert_eq!(slider.a_step_on(1.0), 14.0);
        assert_eq!(slider.share(), 0.0);
    }

    #[test]
    fn what_follows_a_value_shows_its_share_between_least_and_most_and_no_more() {
        let health = Follows {
            variable: "health".to_owned(),
            least: 0.0,
            most: 200.0,
            ..Follows::default()
        };
        let cooling = Follows {
            least: 5.0,
            most: 0.0,
            ..health.clone()
        };
        let nowhere = Follows {
            least: 3.0,
            most: 3.0,
            ..health.clone()
        };

        assert_eq!(health.share_of(50.0), 0.25);
        assert_eq!(health.share_of(-10.0), 0.0);
        assert_eq!(health.share_of(1e9), 1.0);
        assert_eq!(health.share_of(f64::NAN), 0.0);
        assert_eq!(health.share_of(f64::INFINITY), 1.0);
        assert_eq!(cooling.share_of(1.0), 0.8);
        assert_eq!(nowhere.share_of(3.0), 0.0);
        assert_eq!(nowhere.share_of(4.0), 1.0);
    }

    #[test]
    fn followed_words_say_the_value_as_they_are_written_to() {
        let ammunition = Follows {
            variable: "ammunition".to_owned(),
            writes: "{} left".to_owned(),
            ..Follows::default()
        };
        let speed = Follows {
            writes: "{} m/s, {} m/s".to_owned(),
            decimals: 2,
            ..ammunition.clone()
        };
        let caption = Follows {
            writes: String::new(),
            ..ammunition.clone()
        };
        let beyond = Follows {
            decimals: 40,
            ..Follows::default()
        };

        assert_eq!(ammunition.shows(12.0).says.as_deref(), Some("12 left"));
        assert_eq!(ammunition.shows(11.6).says.as_deref(), Some("12 left"));
        assert_eq!(ammunition.shows(-0.3).says.as_deref(), Some("0 left"));
        assert_eq!(
            speed.shows(12.3456).says.as_deref(),
            Some("12.35 m/s, 12.35 m/s")
        );
        assert_eq!(
            speed.shows(-0.001).says.as_deref(),
            Some("0.00 m/s, 0.00 m/s")
        );
        assert_eq!(
            speed.shows(-2.5).says.as_deref(),
            Some("-2.50 m/s, -2.50 m/s")
        );
        assert_eq!(beyond.shows(0.5).says.as_deref(), Some("0.500000"));
        assert_eq!(caption.shows(12.0).says, None);
        assert_eq!(caption.shows_nothing().says, None);
        assert_eq!(ammunition.shows_nothing().says.as_deref(), Some(""));
        assert_eq!(Follows::default().shows(1.0).says.as_deref(), Some("1"));
    }

    #[test]
    fn what_stands_somewhere_stands_by_its_shares_of_the_room() {
        assert_eq!(shares_of("top-left"), [0.0, 0.0]);
        assert_eq!(shares_of("right"), [1.0, 0.5]);
        assert_eq!(shares_of("bottom"), [0.5, 1.0]);
        assert_eq!(shares_of("nowhere"), [0.5, 0.5]);
    }
}
