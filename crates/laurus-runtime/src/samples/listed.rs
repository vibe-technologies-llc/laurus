#[derive(Debug, PartialEq)]
pub struct Sample {
    pub name: &'static str,
    pub called: &'static str,
    pub shows: &'static str,
    pub pictured_from: Option<&'static str>,
    pub pictured_after: f32,
}

pub const SAMPLES: &[Sample] = &[
    Sample::of(
        "street",
        "A street in the rain",
        "Night, lit signs and shop windows, mirrored in wet setts and puddles",
    )
    .from("Low over a puddle")
    .after(3.0),
    Sample::of(
        "cave",
        "The cave",
        "A hill with a way in: grass above, halls lit by lamps and a shaft beneath",
    )
    .from("mouth"),
    Sample::of(
        "parkour",
        "Over the rooftops",
        "A whole game: run, vault and climb over a town, against the clock",
    ),
    Sample::of(
        "cove",
        "The cove",
        "Surf on a beach, a river that comes down to it and boats on the water",
    )
    .from("mouth"),
    Sample::of(
        "lands",
        "A land in four parts",
        "Country with a road and a river, brought in as one nears it",
    )
    .from("road"),
    Sample::of(
        "along",
        "Along a lane",
        "A fence, a wall, lamps and a pipe laid along a few points",
    )
    .from("Down the lane"),
    Sample::of(
        "lens",
        "Through a lens",
        "Depth of field and motion blur, as a camera takes them",
    ),
    Sample::of(
        "worked",
        "Surfaces of code",
        "Moss, patina, crust and flagstones worked out by a few lines of Slang",
    ),
    Sample::of(
        "yard",
        "The yard",
        "A 2D world of sprites and tiles, lit as any other and full of things to use",
    ),
    Sample::of(
        "court",
        "The court",
        "Isometric tiles, with walls a gardener goes behind and before",
    ),
    Sample::of(
        "puppet",
        "The puppet",
        "A figure of cut-out pieces that stands, walks and waves on its joints",
    ),
    Sample::of(
        "arrival",
        "The arrival",
        "A cutscene: cameras, lines, a lamp and the sky led along one time",
    )
    .after(12.0),
    Sample::of(
        "gate",
        "At the gate",
        "A talk that branches: a watchman, what one may answer and a gate that opens",
    )
    .after(4.0),
    Sample::of(
        "puddles",
        "After the rain",
        "One value a script turns wets the paving, the wall and the paint",
    ),
    Sample::of(
        "effects",
        "Fire and fireworks",
        "Effects made of nodes, whose values the scene sets",
    )
    .after(4.0),
    Sample::of(
        "weather",
        "A front comes in",
        "Rain, then snow at night: what is under a roof, wet, white and trodden",
    )
    .after(75.0),
    Sample::of(
        "campfire",
        "The campfire",
        "Flames, sparks and smoke of particles, beside a lamp",
    )
    .after(4.0),
    Sample::of(
        "climbs",
        "Ways up and over",
        "People who find ways by ladder, ramp, drop and leap",
    )
    .after(6.0),
    Sample::of(
        "rooms",
        "Rooms from blocks",
        "Walls, a doorway, stairs and a ramp drawn in the view, before there are models",
    )
    .after(12.0),
    Sample::of(
        "breaking",
        "Things that break",
        "Crates and a wall cut into pieces that fly by how hard they are struck",
    )
    .after(2.0),
    Sample::of(
        "rubble",
        "One brings down the next",
        "Slabs that fall on slabs, whose pieces break again and tell a script how hard",
    )
    .after(2.0),
    Sample::of(
        "wreck",
        "What is left lying",
        "A timber bridge that falls into the water and floats, and a heap somebody walks around",
    )
    .after(9.0),
    Sample::of(
        "wired",
        "Surfaces of nodes",
        "Materials made on the canvas of nodes: moss on tiles, and rust",
    ),
    Sample::of(
        "dressed",
        "Things dressed anew",
        "The same models in tiles, clay, gold, glass and embers",
    ),
    Sample::of(
        "cloths",
        "Cloths in the wind",
        "A flag, washing on a line and a sheet thrown over a crate",
    )
    .after(3.0),
    Sample::of(
        "soft",
        "Soft things",
        "A jelly, a crate on a cushion and a tyre that rolls, with a ball to throw at them by G",
    )
    .after(1.7),
    Sample::of(
        "cables",
        "Ropes and wires",
        "Power lines that sway, ropes over a crate and under weights, and one that C cuts",
    )
    .from("At the frame")
    .after(4.0),
    Sample::of(
        "cape",
        "A cape",
        "Cloth pinned to the shoulders of a figure that walks its laps",
    )
    .after(3.0),
    Sample::of(
        "swings",
        "Hair in the wind",
        "A ponytail, a scarf and a pouch that swing after a figure that runs and halts",
    )
    .after(4.0),
    Sample::of(
        "fabrics",
        "Velvet, linen, satin and wool",
        "Cloths with the sheen of their fibres in a low sun, and a curtain lit from behind",
    )
    .after(4.0),
    Sample::of(
        "polished",
        "Car paint, lacquer and brushed steel",
        "Clear coats over paint and wood, metal with a grain and satin thrown over a ball",
    )
    .after(4.0),
    Sample::of(
        "skins",
        "Light that seeps",
        "A face, a candle about its flame and a slab of marble with a lamp behind it",
    ),
    Sample::of(
        "spray",
        "Water, sparks and smoke",
        "Particles that strike a wall, splash, wet it, bounce and part",
    )
    .after(3.0),
    Sample::of(
        "marks",
        "Marks and signs",
        "Decals: a sign and dirt laid on, and holes a script leaves",
    )
    .after(2.0),
    Sample::of(
        "smash",
        "Breaking in 2D",
        "Flat shapes and sprites that go to pieces where they are struck",
    )
    .after(1.4),
    Sample::of(
        "drive",
        "A car to drive",
        "Springs, tyres and an engine to hear, a ramp and a second car",
    )
    .from("overlook")
    .after(3.0),
    Sample::of(
        "basin",
        "The basin",
        "A boat to steer over deep water, and another that circles",
    )
    .from("overlook")
    .after(6.0),
    Sample::of(
        "lock",
        "The lock",
        "Water let into a lock, a raft it lifts and the cellar it floods",
    )
    .from("overlook")
    .after(26.0),
    Sample::of(
        "crowd",
        "The crowd",
        "Walkers sent across each other who step round one another",
    )
    .after(4.0),
    Sample::of(
        "watch",
        "The watch",
        "Characters with minds: one patrols, one sees a stranger and gives chase",
    )
    .after(3.0),
    Sample::of(
        "ragdoll",
        "Struck down",
        "A figure that goes limp where it is hit, and gets up again",
    )
    .after(1.4),
    Sample::of(
        "gale",
        "The gale",
        "A door, a sign and barrels that the wind has its way with",
    )
    .after(2.0),
    Sample::of(
        "satchel",
        "A satchel",
        "A menu: pages, a list that drops down and things carried between slots",
    )
    .after(1.0),
    Sample::of(
        "heads-up",
        "Over the play",
        "A compass, a map, a mirror and health, laid over a game and in it",
    ),
    Sample::of(
        "market",
        "The market stall",
        "Panels, buttons and a field, in English and in Arabic",
    ),
    Sample::of(
        "gels",
        "Coloured lamps",
        "Two tinted spots that cross on a wall, and a green glow at its foot",
    ),
    Sample::of(
        "stencils",
        "Lamps that throw patterns",
        "The bars of a window on a wall, a slide of coloured glass on the floor and lamps as they were measured",
    ),
    Sample::of(
        "tunes",
        "Music in layers",
        "A piece whose parts come in by where one stands, and turns into a storm",
    ),
    Sample::of(
        "speaks",
        "A face that speaks",
        "Lips that follow the sound of a voice, in two languages chosen in Settings",
    )
    .after(1.0),
    Sample::of(
        "chimes",
        "Chimes and a voice",
        "Another note each time, and all that sounds sinks while someone speaks",
    )
    .after(5.5),
    Sample::of(
        "dive",
        "Ears under water",
        "A dive past a voice, a chime and a knocking pipe, and the voice over a telephone, a radio and through a door",
    )
    .after(1.0),
    Sample::of(
        "touches",
        "Where the feet come down",
        "Clips bent so that a step, a vault and a hop end on their marks, one of which moves",
    )
    .after(1.2),
    Sample::of(
        "figure",
        "A figure that moves",
        "A graph of motion: gaits blended by pace, turned to by their conditions",
    ),
    Sample::of(
        "roams",
        "Clips that match",
        "A rover whose clip is chosen by where it is steered",
    )
    .after(2.0),
    Sample::of(
        "sketches",
        "What a maker sees",
        "Lines, shapes and values a script draws while a game is made",
    )
    .after(1.0),
    Sample::of(
        "plates",
        "Two plates and a gate",
        "For several: one holds a gate while another goes by, or a crate does",
    ),
    Sample::of(
        "bistro",
        "The bistro at dusk",
        "A street corner of Paris under its own lamps",
    ),
    Sample::of(
        "bistro-day",
        "The bistro by day",
        "The same street in full sun",
    ),
    Sample::of(
        "bistro-fog",
        "The bistro in fog",
        "The same street at dusk, in fog that takes the light",
    ),
    Sample::of("sponza", "Sponza", "An atrium with the sun high over it"),
    Sample::of(
        "sponza-night",
        "Sponza at night",
        "Lanterns that swing, a menu, sounds and things to throw",
    ),
    Sample::of(
        "intel-sponza",
        "Sponza by lanterns",
        "A finer Sponza after sunset, with its curtains",
    ),
    Sample::of(
        "valley",
        "The valley",
        "Mountains, forest and a lake, sown over kilometres of ground",
    )
    .from("above"),
    Sample::of(
        "valley-night",
        "The valley at night",
        "The valley under the moon and the stars",
    ),
];

impl Sample {
    const fn of(name: &'static str, called: &'static str, shows: &'static str) -> Self {
        Self {
            name,
            called,
            shows,
            pictured_from: None,
            pictured_after: 0.0,
        }
    }

    const fn from(self, view: &'static str) -> Self {
        Self {
            pictured_from: Some(view),
            ..self
        }
    }

    const fn after(self, seconds: f32) -> Self {
        Self {
            pictured_after: seconds,
            ..self
        }
    }

    pub fn scene(&self) -> String {
        format!("{}.toml", self.name)
    }
}
