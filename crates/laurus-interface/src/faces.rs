use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

use cosmic_text::{
    Align, Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent,
    Wrap,
    fontdb::{Database, ID, Source, Stretch, Style, Weight},
};

use crate::sheet::Image;

pub const INTER: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");

const LINE: f32 = 1.25;
const LOCALE: &str = "en";
const MOST_LETTERS: usize = 1 << 16;
const SMALLEST: f32 = 1.0;
const LARGEST: f32 = 2000.0;
const KEPT_UNSEEN_FOR: u64 = 4;

#[derive(Clone, Debug)]
struct Face {
    id: ID,
    family: String,
    weight: Weight,
    style: Style,
    stretch: Stretch,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct Wanted {
    says: String,
    font: String,
    size: u32,
    within: Option<u32>,
    across: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub form: CacheKey,
    pub at: [i32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shaped {
    pub size: [f32; 2],
    pub glyphs: Vec<Glyph>,
    pub carets: Vec<(usize, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line<'a> {
    pub says: &'a str,
    pub font: &'a str,
    pub size: f32,
    pub within: Option<f32>,
    pub across: f32,
}

pub struct Faces {
    system: FontSystem,
    drawn: SwashCache,
    faces: BTreeMap<String, Face>,
    lacking: BTreeSet<String>,
    shaped: HashMap<Wanted, (Arc<Shaped>, u64)>,
    frame: u64,
}

impl Default for Faces {
    fn default() -> Self {
        let mut faces = Self {
            system: FontSystem::new_with_locale_and_db(LOCALE.to_owned(), Database::new()),
            drawn: SwashCache::new(),
            faces: BTreeMap::new(),
            lacking: BTreeSet::new(),
            shaped: HashMap::new(),
            frame: 0,
        };

        faces.give("", INTER.to_vec());

        for signs in [
            epaint_default_fonts::NOTO_EMOJI_REGULAR,
            epaint_default_fonts::EMOJI_ICON,
        ] {
            faces.give_for_what_others_lack(signs.to_vec());
        }

        faces
    }
}

impl Faces {
    fn give_for_what_others_lack(&mut self, bytes: Vec<u8>) {
        self.system
            .db_mut()
            .load_font_source(Source::Binary(Arc::new(bytes)));
    }

    pub fn give(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        let database = self.system.db_mut();
        let first = database
            .load_font_source(Source::Binary(Arc::new(bytes)))
            .first()
            .copied();

        let face = first.and_then(|id| {
            let about = database.face(id)?;

            Some(Face {
                id,
                family: about.families.first()?.0.clone(),
                weight: about.weight,
                style: about.style,
                stretch: about.stretch,
            })
        });
        let is_a_font = face.is_some();

        self.shaped.clear();
        self.lacking.remove(name);

        if let Some(face) = face {
            let before = self.faces.insert(name.to_owned(), face);

            self.forgets(before);
        } else if !self.faces.contains_key(name)
            && let Some(face) = self.faces.get("").cloned()
        {
            self.faces.insert(name.to_owned(), face);
        }

        is_a_font
    }

    fn forgets(&mut self, face: Option<Face>) {
        if let Some(face) = face
            && self.faces.values().all(|held| held.id != face.id)
        {
            self.system.db_mut().remove_face(face.id);
        }
    }

    pub fn take_what_is_lacking(&mut self) -> BTreeSet<String> {
        std::mem::take(&mut self.lacking)
    }

    pub fn another_frame(&mut self) {
        let frame = self.frame + 1;

        self.frame = frame;
        self.shaped
            .retain(|_, (_, seen)| *seen + KEPT_UNSEEN_FOR >= frame);
    }

    pub fn shaped(&mut self, line: &Line<'_>) -> Arc<Shaped> {
        let size = line.size.clamp(SMALLEST, LARGEST);
        let wanted = Wanted {
            says: line.says.chars().take(MOST_LETTERS).collect(),
            font: line.font.to_owned(),
            size: size.to_bits(),
            within: line.within.map(|within| within.max(1.0).ceil() as u32),
            across: (line.across.clamp(0.0, 1.0) * 2.0).round() as u8,
        };

        if let Some((shaped, seen)) = self.shaped.get_mut(&wanted) {
            *seen = self.frame;

            return shaped.clone();
        }

        if !self.faces.contains_key(&wanted.font) {
            self.lacking.insert(wanted.font.clone());
        }

        let shaped = Arc::new(self.shape(&wanted, size));

        self.shaped.insert(wanted, (shaped.clone(), self.frame));

        shaped
    }

    fn shape(&mut self, wanted: &Wanted, size: f32) -> Shaped {
        let Some(face) = self
            .faces
            .get(&wanted.font)
            .or_else(|| self.faces.get(""))
            .cloned()
        else {
            return Shaped::default();
        };
        let attributes = Attrs::new()
            .family(Family::Name(&face.family))
            .weight(face.weight)
            .style(face.style)
            .stretch(face.stretch);
        let across = match wanted.across {
            0 => Align::Left,
            1 => Align::Center,
            _ => Align::Right,
        };

        let mut buffer = Buffer::new(
            &mut self.system,
            Metrics::new(size, (size * LINE).round().max(1.0)),
        );

        buffer.set_wrap(if wanted.within.is_some() {
            Wrap::WordOrGlyph
        } else {
            Wrap::None
        });
        buffer.set_text(
            &wanted.says,
            &attributes,
            Shaping::Advanced,
            Some(Align::Left),
        );
        buffer.set_size(wanted.within.map(|within| within as f32), None);
        buffer.shape_until_scroll(&mut self.system, false);

        let wide = buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
            .ceil();

        if across != Align::Left {
            buffer.set_size(Some(wide), None);

            for line in &mut buffer.lines {
                line.set_align(Some(across));
            }

            buffer.shape_until_scroll(&mut self.system, false);
        }

        let mut high: f32 = 0.0;
        let mut glyphs = Vec::new();
        let mut carets = Vec::new();
        let mut ends_at = 0.0;

        for run in buffer.layout_runs() {
            carets.extend(run.glyphs.iter().map(|glyph| (glyph.start, glyph.x)));
            ends_at = run.glyphs.last().map_or(0.0, |glyph| glyph.x + glyph.w);
            high = high.max(run.line_top + run.line_height);
            glyphs.extend(run.glyphs.iter().map(|glyph| {
                let placed = glyph.physical((0.0, 0.0), 1.0);

                Glyph {
                    form: placed.cache_key,
                    at: [placed.x, placed.y + run.line_y.round() as i32],
                }
            }));
        }

        carets.push((wanted.says.len(), ends_at));

        Shaped {
            size: [wide, high],
            glyphs,
            carets,
        }
    }

    pub fn image(&mut self, form: CacheKey) -> Option<Image> {
        let image = self.drawn.get_image_uncached(&mut self.system, form)?;
        let pixels = match image.content {
            SwashContent::Mask => image.data.iter().map(|covered| [*covered; 4]).collect(),

            SwashContent::Color => image
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|[red, green, blue, covered]| {
                    let under = |part: &u8| (u16::from(*part) * u16::from(*covered) / 255) as u8;

                    [under(red), under(green), under(blue), *covered]
                })
                .collect(),

            SwashContent::SubpixelMask => return None,
        };

        Some(Image {
            size: [image.placement.width, image.placement.height],
            offset: [image.placement.left, -image.placement.top],
            has_its_own_colour: image.content == SwashContent::Color,
            pixels,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Faces, Line};

    fn line(says: &str) -> Line<'_> {
        Line {
            says,
            font: "",
            size: 24.0,
            within: None,
            across: 0.0,
        }
    }

    #[test]
    fn words_are_broken_where_there_is_no_more_room() {
        let mut faces = Faces::default();

        let whole = faces.shaped(&line("one two three four"));
        let broken = faces.shaped(&Line {
            within: Some(whole.size[0] / 2.0),
            ..line("one two three four")
        });

        assert!(whole.size[0] > 100.0, "{:?}", whole.size);
        assert_eq!(whole.size[1], 30.0);
        assert!(broken.size[0] <= (whole.size[0] / 2.0).ceil());
        assert!(broken.size[1] >= 60.0);
    }

    #[test]
    fn a_line_is_shaped_once_while_it_is_shown() {
        let mut faces = Faces::default();

        let first = faces.shaped(&line("again"));

        faces.another_frame();

        assert!(std::sync::Arc::ptr_eq(
            &first,
            &faces.shaped(&line("again"))
        ));

        for _ in 0..=super::KEPT_UNSEEN_FOR {
            faces.another_frame();
        }

        assert!(!std::sync::Arc::ptr_eq(
            &first,
            &faces.shaped(&line("again"))
        ));
    }

    #[test]
    fn a_font_that_is_lacking_is_asked_for_once_and_stood_in_for() {
        let mut faces = Faces::default();
        let other = Line {
            font: "fonts/other.ttf",
            ..line("words")
        };

        let stands_in = faces.shaped(&other);

        assert!(!stands_in.glyphs.is_empty());
        assert_eq!(
            faces.take_what_is_lacking(),
            ["fonts/other.ttf".to_owned()].into()
        );
        assert!(!faces.give("fonts/other.ttf", b"this is no font".to_vec()));

        faces.shaped(&other);

        assert!(faces.take_what_is_lacking().is_empty());
    }

    #[test]
    fn every_letter_shown_has_an_image() {
        let mut faces = Faces::default();

        let shaped = faces.shaped(&line("Laurus♥☂"));

        assert!(shaped.glyphs.iter().all(|glyph| glyph.form.glyph_id != 0));

        for glyph in &shaped.glyphs {
            let image = faces.image(glyph.form).expect("an image");

            assert_eq!(image.pixels.len() as u32, image.size[0] * image.size[1]);
            assert!(image.pixels.iter().any(|pixel| pixel[3] > 200));
        }
    }

    #[test]
    fn a_font_given_again_takes_the_place_of_the_one_before_and_a_broken_one_does_not() {
        let mut faces = Faces::default();
        let other = Line {
            font: "fonts/other.ttf",
            ..line("words")
        };

        assert!(faces.give(other.font, epaint_default_fonts::HACK_REGULAR.to_vec()));

        let fonts = faces.system.db().len();
        let hack = faces.shaped(&other);

        assert!(faces.give(other.font, epaint_default_fonts::UBUNTU_LIGHT.to_vec()));

        let ubuntu = faces.shaped(&other);

        assert!(faces.give(other.font, epaint_default_fonts::HACK_REGULAR.to_vec()));
        assert!(!faces.give(other.font, b"this is no font".to_vec()));

        let again = faces.shaped(&other);

        assert_ne!(hack.size, ubuntu.size);
        assert_eq!(hack.size, again.size);
        assert_eq!(faces.system.db().len(), fonts);
    }
}
