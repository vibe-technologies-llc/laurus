use crate::{clips::MOST_FRAMES, value::Kind};

const WHOLE_TURNS: Kind = Kind::number(-360.0, 360.0, "°");
const LIGHT_OF_A_BODY: Kind = Kind::number(1000.0, 40_000.0, "K");
const TIMES: Kind = Kind::number(0.0, 1e12, "×");
const STOPS: Kind = Kind::number(-64.0, 64.0, "stops");
const SHARE: Kind = Kind::number(0.0, 1.0, "");
const LAYERS: Kind = Kind::number(-1000.0, 1000.0, "");
const NITS: Kind = Kind::number(0.0, 1e9, "nt");
const FRAMES_A_SIDE: Kind = Kind::number(1.0, 32.0, "");
const FRAME: Kind = Kind::number(0.0, (MOST_FRAMES - 1) as f64, "");
const BOX: &str = "box";
const BALL: &str = "ball";

crate::part! {
    "place" => Place {
        at: [f64; 3] = [0.0; 3], Kind::Place;
        bearing: f32 = 0.0, WHOLE_TURNS;
        pitch: f32 = 0.0, WHOLE_TURNS;
        roll: f32 = 0.0, WHOLE_TURNS;
        scale: f32 = 1.0, Kind::number(1e-6, 1e6, "×");
    }
}

crate::part! {
    "model" => Model {
        file: String = String::new(), Kind::Text;
        nits: f32 = 1.0, TIMES;
        lamps: f32 = 1.0, TIMES;
        kelvin: Option<f32> = None, LIGHT_OF_A_BODY;
    }
}

crate::part! {
    "static" => Static {
        bakes: bool = true, Kind::Flag;
    }
}

crate::part! {
    "terrain" => Terrain {
        heights: String = String::new(), Kind::Text;
        across: f32 = 1000.0, Kind::number(1.0, 1e5, "m");
        rises: f32 = 100.0, Kind::number(0.0, 1e5, "m");
    }
}

crate::part! {
    "ground" => Ground {
        over: u32 = 0, Kind::number(0.0, 1e6, "");
        colour: String = String::new(), Kind::Text;
        relief: String = String::new(), Kind::Text;
        rough: String = String::new(), Kind::Text;
        tint: [f32; 3] = [1.0; 3], Kind::Colour;
        roughness: f32 = 1.0, SHARE;
        stands_out: f32 = 1.0, Kind::number(0.0, 10.0, "×");
        repeats: f32 = 2.0, Kind::number(0.01, 1e5, "m");
        flattest: f32 = 0.0, Kind::number(0.0, 90.0, "°");
        steepest: f32 = 90.0, Kind::number(0.0, 90.0, "°");
        lowest: Option<f32> = None, Kind::number(-1e5, 1e5, "m");
        highest: Option<f32> = None, Kind::number(-1e5, 1e5, "m");
        painted: String = String::new(), Kind::Text;
    }
}

crate::part! {
    "strewn" => Strewn {
        model: String = String::new(), Kind::Text;
        a_square_metre: f32 = 1.0, Kind::number(1e-6, 1000.0, "/m²");
        smallest: f32 = 0.8, TIMES;
        largest: f32 = 1.2, TIMES;
        leans: f32 = 0.0, SHARE;
        sinks: f32 = 0.0, Kind::number(-1000.0, 1000.0, "m");
        gathers: f32 = 0.0, Kind::number(0.0, 1e5, "m");
        sways: f32 = 0.0, Kind::number(0.0, 100.0, "×");
        number: u32 = 0, Kind::number(0.0, 1e9, "");
        flattest: f32 = 0.0, Kind::number(0.0, 90.0, "°");
        steepest: f32 = 90.0, Kind::number(0.0, 90.0, "°");
        lowest: Option<f32> = None, Kind::number(-1e5, 1e5, "m");
        highest: Option<f32> = None, Kind::number(-1e5, 1e5, "m");
        painted: String = String::new(), Kind::Text;
    }
}

crate::part! {
    "wind" => Wind {
        toward: f32 = 90.0, WHOLE_TURNS;
        speed: f32 = 4.0, Kind::number(0.0, 100.0, "m/s");
    }
}

crate::part! {
    "water" => Water {
        wide: f32 = 100.0, Kind::number(0.1, 1e5, "m");
        long: f32 = 100.0, Kind::number(0.1, 1e5, "m");
        colour: [f32; 3] = [0.04, 0.3, 0.32], Kind::Colour;
        clear: f32 = 8.0, Kind::number(1e-3, 1e5, "m");
        murky: f32 = 0.06, SHARE;
        ripples: f32 = 1.0, Kind::number(0.0, 10.0, "×");
    }
}

crate::part! {
    "region" => Region {
        reach: f32 = 200.0, Kind::number(1.0, 1e6, "m");
    }
}

crate::part! {
    "lamp" => Lamp {
        lumens: f32 = 800.0, Kind::number(0.0, 1e12, "lm");
        kelvin: f32 = 2700.0, LIGHT_OF_A_BODY;
        radius: f32 = 0.03, Kind::number(0.0, 1000.0, "m");
    }
}

crate::part! {
    "spot" => Spot {
        inner: f32 = 20.0, Kind::number(0.0, 90.0, "°");
        outer: f32 = 40.0, Kind::number(0.0, 90.0, "°");
    }
}

crate::part! {
    "view" => View {
        rank: u32 = 0, Kind::number(0.0, 1e6, "");
        field: f32 = 50.0, Kind::number(1.0, 170.0, "°");
        stops: Option<f32> = None, STOPS;
        brighter: f32 = 0.0, STOPS;
        white: Option<f32> = None, LIGHT_OF_A_BODY;
    }
}

crate::part! {
    "sky" => Sky {
        sun_height: f32 = 50.0, Kind::number(-90.0, 90.0, "°");
        sun_bearing: f32 = 0.0, WHOLE_TURNS;
        sun_across: f32 = 0.53, Kind::number(0.0, 90.0, "°");
        lux: f32 = 128_000.0, Kind::number(0.0, 1e12, "lx");
        kelvin: f32 = 5772.0, LIGHT_OF_A_BODY;
        haze: f32 = 1.0, Kind::number(0.0, 100.0, "×");
        ground: f32 = 0.3, SHARE;
        above_the_sea: f64 = 200.0, Kind::number(-1e5, 1e5, "m");
        moon_height: Option<f32> = None, Kind::number(-90.0, 90.0, "°");
        moon_bearing: f32 = 0.0, WHOLE_TURNS;
        moon_across: f32 = 0.52, Kind::number(0.0, 90.0, "°");
        stars: f32 = 0.0, TIMES;
        stars_bearing: f32 = 0.0, WHOLE_TURNS;
    }
}

crate::part! {
    "fog" => Fog {
        visibility: f32 = 1000.0, Kind::number(0.1, 1e6, "m");
        colour: [f32; 3] = [0.99; 3], Kind::Colour;
        forward: f32 = 0.7, Kind::number(-0.95, 0.95, "");
        level: f64 = 0.0, Kind::number(-1e7, 1e7, "m");
        thins_over: f32 = 30.0, Kind::number(0.01, 1e6, "m");
    }
}

crate::part! {
    "clouds" => Clouds {
        covers: f32 = 0.4, SHARE;
        level: f64 = 1500.0, Kind::number(-1e5, 1e5, "m");
        thick: f32 = 800.0, Kind::number(1.0, 2e4, "m");
        visibility: f32 = 80.0, Kind::number(1.0, 1e6, "m");
        across: f32 = 2500.0, Kind::number(10.0, 1e6, "m");
        pattern: u32 = 0, Kind::number(0.0, 1e6, "");
    }
}

crate::part! {
    "murk" => Murk {
        shape: String = BOX.to_owned(), Kind::OneOf(&[BOX, BALL]);
        size: [f64; 3] = [4.0; 3], Kind::Size;
        visibility: f32 = 10.0, Kind::number(0.1, 1e6, "m");
        colour: [f32; 3] = [0.95; 3], Kind::Colour;
        forward: f32 = 0.7, Kind::number(-0.95, 0.95, "");
        thins_over: f32 = 0.5, Kind::number(0.0, 1e6, "m");
    }
}

impl Murk {
    pub fn is_a_ball(&self) -> bool {
        self.shape == BALL
    }
}

crate::part! {
    "flat" => Flat {
        high: f32 = 10.0, Kind::number(0.01, 1e5, "m");
    }
}

crate::part! {
    "sprite" => Sprite {
        picture: String = String::new(), Kind::Text;
        normals: String = String::new(), Kind::Text;
        glow: String = String::new(), Kind::Text;
        nits: f32 = 0.0, NITS;
        wide: Option<f32> = None, Kind::number(1e-3, 1e5, "m");
        high: Option<f32> = None, Kind::number(1e-3, 1e5, "m");
        pivot_across: f32 = 0.5, SHARE;
        pivot_up: f32 = 0.5, SHARE;
        flips_across: bool = false, Kind::Flag;
        flips_up: bool = false, Kind::Flag;
        tint: [f32; 3] = [1.0; 3], Kind::Colour;
        layer: i32 = 0, LAYERS;
        nearest: bool = false, Kind::Flag;
        columns: u32 = 1, FRAMES_A_SIDE;
        rows: u32 = 1, FRAMES_A_SIDE;
        frame: u32 = 0, FRAME;
    }
}

crate::part! {
    "flipbook" => Flipbook {
        clips: String = String::new(), Kind::Text;
        clip: String = String::new(), Kind::Text;
        plays: bool = true, Kind::Flag;
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s");
        next: String = String::new(), Kind::Text;
    }
}

crate::part! {
    "tilemap" => Tilemap {
        tileset: String = String::new(), Kind::Text;
        normals: String = String::new(), Kind::Text;
        glow: String = String::new(), Kind::Text;
        nits: f32 = 0.0, NITS;
        pixels: u32 = 16, Kind::number(1.0, 4096.0, "px");
        metres: f32 = 1.0, Kind::number(1e-3, 1e4, "m");
        tiles: String = String::new(), Kind::Text;
        tint: [f32; 3] = [1.0; 3], Kind::Colour;
        layer: i32 = 0, LAYERS;
        nearest: bool = false, Kind::Flag;
    }
}
