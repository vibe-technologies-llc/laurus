use std::collections::BTreeMap;

use super::scanned::{Line, lines, number};
use crate::brought::{
    beside::{Beside, Found},
    drawn::{Part, Source},
    look::{DrawnOut, Look, Mapped, REFLECTS_AS_GLASS, Relief, Times, shine_as_roughness},
    told::Laid,
};

const WRITTEN_BY_BLENDER: &[u8] = b"# Blender";
const SHINE_BLENDER_COUNTS_TO: f32 = 1000.0;
const WITHOUT_A_HIGHLIGHT: [f32; 2] = [0.0, 1.0];

#[derive(Clone, Debug, Default)]
struct Written {
    numbers: BTreeMap<String, Vec<f32>>,
    maps: BTreeMap<String, Map>,
}

#[derive(Clone, Debug, PartialEq)]
struct Map {
    file: String,
    offset: [f32; 2],
    scale: [f32; 2],
    is_held: bool,
    strength: f32,
    part: Option<Part>,
}

#[derive(Debug, Default)]
pub struct Materials {
    is_of_blender: bool,
    written: Vec<(String, Written)>,
}

struct Looking<'a> {
    beside: &'a Beside,
    look: Look,
}

fn is_a_map(word: &str) -> bool {
    word.starts_with("map_") || matches!(word, "bump" | "norm" | "disp" | "refl" | "decal")
}

fn first_words(rest: &str) -> (&str, &str) {
    let rest = rest.trim_start();

    rest.split_once(|letter: char| letter.is_ascii_whitespace())
        .unwrap_or((rest, ""))
}

fn numbers_at(rest: &mut &str, most: usize) -> Vec<f32> {
    let mut numbers = Vec::new();

    while numbers.len() < most {
        let (word, after) = first_words(rest);
        let Some(number) = number(word.as_bytes()) else {
            break;
        };

        numbers.push(number as f32);
        *rest = after;
    }

    numbers
}

impl Map {
    fn read(rest: &str) -> Option<Self> {
        let mut map = Self {
            file: String::new(),
            offset: [0.0; 2],
            scale: [1.0; 2],
            is_held: false,
            strength: 1.0,
            part: None,
        };
        let mut rest = rest;

        while let (option, after) = first_words(rest)
            && option.starts_with('-')
            && !after.is_empty()
        {
            rest = after;

            match option.to_ascii_lowercase().as_str() {
                "-o" => pair_of(&mut map.offset, &numbers_at(&mut rest, 3)),
                "-s" => pair_of(&mut map.scale, &numbers_at(&mut rest, 3)),

                "-t" => {
                    numbers_at(&mut rest, 3);
                }

                "-mm" => {
                    numbers_at(&mut rest, 2);
                }

                "-bm" => {
                    if let [strength] = numbers_at(&mut rest, 1)[..] {
                        map.strength = strength;
                    }
                }

                "-imfchan" => {
                    let (channel, after) = first_words(rest);

                    map.part = match channel {
                        "r" => Some(Part::Red),
                        "g" => Some(Part::Green),
                        "b" => Some(Part::Blue),
                        "m" => Some(Part::Alpha),
                        _ => Some(Part::Brightness),
                    };
                    rest = after;
                }

                "-clamp" => {
                    let (is_on, after) = first_words(rest);

                    map.is_held = is_on == "on";
                    rest = after;
                }

                "-blendu" | "-blendv" | "-cc" | "-boost" | "-texres" | "-type" => {
                    rest = first_words(rest).1;
                }

                _ => break,
            }
        }

        map.file = rest.trim().to_owned();

        let is_sound = map
            .offset
            .iter()
            .chain(&map.scale)
            .chain([&map.strength])
            .all(|part| part.is_finite());

        (is_sound && !map.file.is_empty()).then_some(map)
    }

    fn laid(&self) -> Laid {
        let [across, up] = self.scale;
        let [right, raised] = self.offset;

        Laid {
            set: 0,
            offset: [right, 1.0 - up - raised],
            scale: [across, up],
            rotation: 0.0,
            is_held: [self.is_held; 2],
            is_nearest: false,
        }
    }
}

fn pair_of(into: &mut [f32; 2], numbers: &[f32]) {
    for (into, number) in into.iter_mut().zip(numbers) {
        *into = *number;
    }
}

impl Written {
    fn takes(&mut self, line: &Line<'_>) {
        let word = String::from_utf8_lossy(line.word);
        let lower = word.to_ascii_lowercase();

        if is_a_map(&lower) {
            if let Some(map) = Map::read(&line.name()) {
                self.maps.insert(lower, map);
            }

            return;
        }

        let numbers = numbers_at(&mut &*line.name(), 4);

        if !numbers.is_empty() && numbers.iter().all(|number| number.is_finite()) {
            self.numbers.insert(lower, numbers);
        }
    }

    fn one(&self, word: &str) -> Option<f32> {
        self.numbers.get(word)?.first().copied()
    }

    fn colour(&self, word: &str) -> Option<[f32; 3]> {
        match self.numbers.get(word)?[..] {
            [red, green, blue, ..] => Some([red, green, blue]),
            [grey, ..] => Some([grey; 3]),
            [] => None,
        }
    }

    fn map(&self, words: &[&str]) -> Option<&Map> {
        words.iter().find_map(|word| self.maps.get(*word))
    }
}

impl Looking<'_> {
    fn found(&mut self, map: &Map) -> Option<Mapped> {
        match self.beside.picture(&map.file) {
            Found::At(path) => {
                let mut mapped = Mapped::whole(Source::File(path), map.laid());

                if let Some(part) = map.part {
                    mapped.channel.part = part;
                }

                Some(mapped)
            }

            Found::OfAKindNotRead => {
                self.look
                    .leaves_out(format!("{}, a picture of a kind not read", map.file));

                None
            }

            Found::Nowhere => {
                self.look
                    .leaves_out(format!("{}, which is not beside it", map.file));

                None
            }
        }
    }

    fn times<T: Copy + PartialEq>(
        &mut self,
        said: Option<T>,
        map: Option<&Map>,
        [nothing, whole, unsaid]: [T; 3],
    ) -> Times<T> {
        let map = map.and_then(|map| self.found(map));

        let factor = match (&map, said) {
            (Some(_), Some(said)) if said != nothing => said,
            (Some(_), _) => whole,
            (None, said) => said.unwrap_or(unsaid),
        };

        Times { factor, map }
    }
}

impl Materials {
    pub fn read(&mut self, text: &[u8]) {
        self.is_of_blender |= text.starts_with(WRITTEN_BY_BLENDER);

        for (_, line) in lines(text) {
            if line.word.eq_ignore_ascii_case(b"newmtl") {
                self.written
                    .push((line.name().into_owned(), Written::default()));
            } else if let Some((_, written)) = self.written.last_mut() {
                written.takes(&line);
            }
        }
    }

    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        self.written
            .iter()
            .flat_map(|(_, written)| written.maps.values())
            .map(|map| map.file.as_str())
    }

    pub fn look(&self, name: &str, beside: &Beside) -> Look {
        let written = self
            .written
            .iter()
            .find_map(|(held, written)| (held == name).then_some(written));
        let named = (!name.is_empty()).then(|| name.to_owned());

        match written {
            Some(written) => self.look_of(written, named, beside),

            None => Look {
                name: named,
                ..Look::default()
            },
        }
    }

    fn look_of(&self, written: &Written, name: Option<String>, beside: &Beside) -> Look {
        let mut looking = Looking {
            beside,
            look: Look {
                name,
                ..Look::default()
            },
        };

        let has_a_highlight = !written
            .one("illum")
            .is_some_and(|illum| WITHOUT_A_HIGHLIGHT.contains(&illum));
        let is_physical = ["pr", "pm", "map_pr", "map_pm", "map_rma", "map_orm"]
            .iter()
            .any(|word| written.numbers.contains_key(*word) || written.maps.contains_key(*word));

        looking.colours(written);
        looking.finish(written, is_physical || has_a_highlight, self.is_of_blender);
        looking.polish(written);
        looking.packed(written);
        looking.reflects(written, is_physical || has_a_highlight);
        looking.relief(written);
        looking.leaves_out(written);

        looking.look
    }
}

impl Looking<'_> {
    fn colours(&mut self, written: &Written) {
        let black = [0.0; 3];
        let white = [1.0; 3];
        let unsaid = self.look.colour.factor;

        let clear = written.one("tr").map(|clear| 1.0 - clear);
        let covers = written.one("d").or(clear);
        let mut covers = self.times(
            covers,
            written.map(&["map_d", "map_opacity"]),
            [0.0, 1.0, 1.0],
        );

        if let Some(map) = &mut covers.map
            && map.channel.part == Part::Brightness
        {
            map.channel.part = Part::AlphaOrBrightness;
        }

        self.look.colour = self.times(
            written.colour("kd"),
            written.map(&["map_kd"]),
            [black, white, unsaid],
        );
        self.look.covers = covers;
        self.look.glow = self.times(
            written.colour("ke"),
            written.map(&["map_ke"]),
            [black, white, black],
        );
        self.look.sheen = self.times(
            written.colour("ps"),
            written.map(&["map_ps"]),
            [black, white, black],
        );
    }

    fn polish(&mut self, written: &Written) {
        self.look.coat = self.times(written.one("pc"), written.map(&["map_pc"]), [0.0, 1.0, 0.0]);
        self.look.coat_roughness = self.times(
            written.one("pcr"),
            written.map(&["map_pcr"]),
            [0.0, 1.0, 0.0],
        );
        self.look.drawn_out = DrawnOut {
            share: written.one("aniso").unwrap_or_default(),
            turns: written.one("anisor").unwrap_or_default(),
        };
    }

    fn finish(&mut self, written: &Written, has_a_highlight: bool, is_of_blender: bool) {
        let shine = written.one("ns").map(|exponent| {
            if is_of_blender {
                1.0 - (exponent.max(0.0) / SHINE_BLENDER_COUNTS_TO).sqrt()
            } else {
                shine_as_roughness(exponent)
            }
        });
        let shine_map = written.map(&["map_ns"]);
        let unsaid = if has_a_highlight {
            self.look.roughness.factor
        } else {
            1.0
        };

        let [rough, metal] = [["map_pr"], ["map_pm"]].map(|words| written.map(&words));

        self.look.metalness = self.times(written.one("pm"), metal, [0.0, 1.0, 0.0]);
        self.look.roughness = match (written.one("pr"), rough) {
            (None, None) if has_a_highlight && shine_map.is_some() => {
                let mut shine = self.times(None, shine_map, [0.0, 1.0, unsaid]);

                if let Some(map) = &mut shine.map {
                    map.channel.is_turned_over = !is_of_blender;
                }

                shine
            }

            (None, None) => Times::of(shine.filter(|_| has_a_highlight).unwrap_or(unsaid)),
            (said, map) => self.times(said, map, [0.0, 1.0, unsaid]),
        };
    }

    fn packed(&mut self, written: &Written) {
        let [rma, orm] = [["map_rma"], ["map_orm"]].map(|words| written.map(&words));

        let (map, rough, metal) = match (rma, orm) {
            (Some(map), _) => (map, Part::Red, Part::Green),
            (None, Some(map)) => (map, Part::Green, Part::Blue),
            (None, None) => return,
        };

        if let Some(map) = self.found(map) {
            let of = |part| {
                let mut map = map.clone();

                map.channel.part = part;

                Times {
                    factor: 1.0,
                    map: Some(map),
                }
            };

            self.look.roughness = of(rough);
            self.look.metalness = of(metal);
        }
    }

    fn reflects(&mut self, written: &Written, has_a_highlight: bool) {
        let colour = written.colour("ks").unwrap_or([REFLECTS_AS_GLASS; 3]);
        let most = colour.into_iter().fold(0.0, f32::max);

        self.look.index = written
            .one("ni")
            .filter(|index| *index >= 1.0)
            .unwrap_or(self.look.index);
        self.look.reflects = Times::of(if has_a_highlight {
            most / REFLECTS_AS_GLASS
        } else {
            0.0
        });

        if most > 0.0 {
            self.look.reflects_in.factor = colour.map(|part| part / most);
        }

        if has_a_highlight && let Some(map) = written.map(&["map_ks"]) {
            let map = self.found(map);

            if map.is_some() && most == 0.0 {
                self.look.reflects.factor = 1.0;
            }

            self.look.reflects_in.map = map;
        }
    }

    fn relief(&mut self, written: &Written) {
        let normals = written.map(&["norm", "map_norm", "map_normal"]);
        let either = written.map(&["map_bump", "bump"]);

        let (map, kind) = match (normals, either) {
            (Some(map), _) => (map, Relief::Normals),
            (None, Some(map)) => (map, Relief::EitherKind),
            (None, None) => return,
        };

        self.look.relief = self.found(map).map(|found| (found, kind, map.strength));
    }

    fn leaves_out(&mut self, written: &Written) {
        for word in ["map_aniso", "map_anisor"] {
            if written.maps.contains_key(word) {
                self.look
                    .leaves_out("a picture of how far its highlight is drawn out");
            }
        }

        for (word, what) in [
            ("disp", "displacement"),
            ("map_disp", "displacement"),
            ("refl", "a picture of what it reflects"),
            ("map_refl", "a picture of what it reflects"),
            ("decal", "a decal"),
        ] {
            if written.maps.contains_key(word) {
                self.look.leaves_out(what);
            }
        }

        if let Some(ambient) = written.map(&["map_ka"])
            && written.map(&["map_kd"]).map(|map| &map.file) != Some(&ambient.file)
        {
            self.look.leaves_out("a picture of its ambient light");
        }
    }
}
