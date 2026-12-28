mod inked;
mod leftward;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ops::Range,
    sync::{Arc, LazyLock},
};

use cosmic_text::{
    Align, Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, LayoutGlyph, Metrics,
    Shaping, Wrap,
    fontdb::{Database, ID, Source, Stretch, Style, Weight},
};
use swash::FontRef;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

pub use self::inked::Inked;
use self::leftward::each_after_the_one_before;
use crate::{
    embedded::{INTER_FONT, SIGN_FONTS},
    emphasis::{Emphasis, Emphasised, Tint},
    laid::Rect,
    pen::{HEAVY, Letter, Pen},
    sheet::Image,
    signs::font_of_signs,
    speech::keys::Around,
};

pub const INTER: &[u8] = INTER_FONT.bytes;

const LINE: f32 = 1.25;
const LOCALE: &str = "en";
const MOST_LETTERS: usize = 1 << 16;
const SMALLEST: f32 = 1.0;
const LARGEST: f32 = 2000.0;
const KEPT_UNSEEN_FOR: u64 = 16;
const TOUCHES: f32 = 0.5;
const FARTHEST_ALONG_A_LINE: i32 = 1 << 24;
const NO_LETTER: u16 = 0;
const SIZE_A_LETTER_IS_LOOKED_FOR_AT: f32 = 16.0;
const UNDERLINED: usize = 1;
const IN_A_CAP: usize = 1 << 1;
const IN_A_DISC: usize = 1 << 2;
const BITS_BELOW_THE_COLOUR: u32 = 3;
const A_CAP_RISES: f32 = 0.92;
const A_CAP_FALLS: f32 = 0.24;
const ROUND_OF_A_CAP: f32 = 0.24;
const THICKNESS_OF_A_LINE_BELOW: f32 = 0.06;
const A_LINE_BELOW: f32 = 0.1;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Unwritten {
    pub letter: char,
    pub script: &'static str,
}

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
    emphasised: Emphasised,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub form: CacheKey,
    pub at: [i32; 2],
    pub colour: Option<Tint>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Underline {
    pub rect: Rect,
    pub colour: Option<Tint>,
}

#[derive(Clone, Debug, PartialEq)]
struct Cluster {
    of: Range<usize>,
    left: f32,
    right: f32,
    runs_left: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    pub from: usize,
    pub to: usize,
    pub top: f32,
    pub high: f32,
    pub runs_left: bool,
    begins: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub row: usize,
    pub ends: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cap {
    pub rect: Rect,
    pub radius: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shaped {
    pub size: [f32; 2],
    pub glyphs: Vec<Glyph>,
    pub underlines: Vec<Underline>,
    pub caps: Vec<Cap>,
    pub runs_left: bool,
    pub rows: Vec<Row>,
    clusters: Vec<Cluster>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line<'a> {
    pub says: &'a str,
    pub font: &'a str,
    pub size: f32,
    pub within: Option<f32>,
    pub across: f32,
    pub emphasised: &'a Emphasised,
}

impl Shaped {
    fn bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&self.glyphs[..])
            + size_of_val(&self.underlines[..])
            + size_of_val(&self.caps[..])
            + size_of_val(&self.rows[..])
            + size_of_val(&self.clusters[..])
    }
}

impl Face {
    fn attributes(&self) -> Attrs<'_> {
        Attrs::new()
            .family(Family::Name(&self.family))
            .weight(self.weight)
            .style(self.style)
            .stretch(self.stretch)
    }

    fn emphasised(&self, emphasis: Emphasis, colour: usize) -> Attrs<'_> {
        let mut flags = CacheKeyFlags::empty();

        flags.set(
            CacheKeyFlags::FAKE_ITALIC,
            emphasis.leans && self.style == Style::Normal,
        );
        flags.set(HEAVY, emphasis.is_heavy);

        let underlined = if emphasis.is_underlined {
            UNDERLINED
        } else {
            0
        };
        let around = match emphasis.around {
            Around::Nothing => 0,
            Around::Cap => IN_A_CAP,
            Around::Disc => IN_A_DISC,
        };

        self.attributes()
            .cache_key_flags(flags)
            .metadata(underlined | around | colour << BITS_BELOW_THE_COLOUR)
    }
}

impl Cluster {
    fn share_before(&self, says: &str, at: usize) -> f32 {
        let letters_in = |range: Range<usize>| {
            says.get(range)
                .map_or(0, |letters| letters.graphemes(true).count())
        };
        let before = letters_in(self.of.start..at.clamp(self.of.start, self.of.end));
        let whole = letters_in(self.of.clone()).max(1);

        before as f32 / whole as f32
    }

    fn x_at(&self, share: f32) -> f32 {
        let gone = (self.right - self.left) * share;

        if self.runs_left {
            self.right - gone
        } else {
            self.left + gone
        }
    }
}

fn clustered(glyphs: impl Iterator<Item = Cluster>) -> Vec<Cluster> {
    let mut clusters: Vec<Cluster> = Vec::new();

    for glyph in glyphs {
        match clusters.last_mut().filter(|last| last.of == glyph.of) {
            Some(last) => {
                last.left = last.left.min(glyph.left);
                last.right = last.right.max(glyph.right);
            }

            None => clusters.push(glyph),
        }
    }

    clusters.sort_by_key(|cluster| cluster.of.start);

    clusters
}

fn the_first_of(says: &str, most: usize) -> &str {
    if says.len() <= most {
        return says;
    }

    let ends = says.char_indices().nth(most);

    ends.map_or(says, |(at, _)| &says[..at])
}

fn whole_pixel(along: f32) -> f32 {
    (along.round() as i32).clamp(-FARTHEST_ALONG_A_LINE, FARTHEST_ALONG_A_LINE) as f32
}

fn colour_of(metadata: usize, colours: &[Tint]) -> Option<Tint> {
    (metadata >> BITS_BELOW_THE_COLOUR)
        .checked_sub(1)
        .and_then(|at| colours.get(at))
        .copied()
}

fn underlined(says: &str, glyphs: &[LayoutGlyph]) -> Vec<([f32; 2], usize)> {
    let mut lines = Vec::new();
    let mut open: Option<([f32; 2], usize)> = None;

    for glyph in glyphs {
        if glyph.metadata & UNDERLINED == 0 || glyph.metadata & (IN_A_CAP | IN_A_DISC) != 0 {
            lines.extend(open.take());

            continue;
        }

        let is_blank = says
            .get(glyph.start..glyph.end)
            .is_none_or(|letters| letters.trim().is_empty());

        if is_blank {
            continue;
        }

        let colour = glyph.metadata >> BITS_BELOW_THE_COLOUR;

        if open.is_some_and(|(_, before)| before != colour) {
            lines.extend(open.take());
        }

        let ([from, to], _) = open.unwrap_or(([f32::INFINITY, f32::NEG_INFINITY], colour));

        open = Some(([from.min(glyph.x), to.max(glyph.x + glyph.w)], colour));
    }

    lines.extend(open);
    lines
}

fn capped(glyphs: &[LayoutGlyph], line: f32, size: f32) -> Vec<Cap> {
    let high = size * (A_CAP_RISES + A_CAP_FALLS);

    glyphs
        .chunk_by(|one, other| one.metadata == other.metadata)
        .filter(|glyphs| glyphs[0].metadata & (IN_A_CAP | IN_A_DISC) != 0)
        .map(|glyphs| {
            let from = glyphs.iter().map(|glyph| glyph.x).fold(f32::MAX, f32::min);
            let to = glyphs
                .iter()
                .map(|glyph| glyph.x + glyph.w)
                .fold(f32::MIN, f32::max);

            let wide = (to - from).max(high);

            Cap {
                rect: Rect {
                    at: [
                        whole_pixel((from + to - wide) / 2.0),
                        whole_pixel(line - size * A_CAP_RISES),
                    ],
                    size: [wide, high].map(whole_pixel),
                },
                radius: if glyphs[0].metadata & IN_A_DISC == 0 {
                    size * ROUND_OF_A_CAP
                } else {
                    high / 2.0
                },
            }
        })
        .collect()
}

fn holding(clusters: &[Cluster], at: usize) -> Option<&Cluster> {
    let after = clusters.partition_point(|cluster| cluster.of.start <= at);

    clusters.get(after.checked_sub(1)?)
}

impl Shaped {
    fn those_in(&self, row: usize) -> &[Cluster] {
        let [from, to] = self.rows.get(row).map_or([0; 2], |row| [row.from, row.to]);

        let [first, past] = [from, to].map(|at| {
            self.clusters
                .partition_point(|cluster| cluster.of.start < at)
        });

        &self.clusters[first..past]
    }

    pub fn row_of(&self, at: usize) -> usize {
        self.rows
            .partition_point(|row| row.from <= at)
            .saturating_sub(1)
    }

    pub fn starts_at(&self, says: &str, at: usize) -> f32 {
        let row = self.row_of(at);
        let clusters = self.those_in(row);

        if let Some(cluster) = holding(clusters, at) {
            return cluster.x_at(cluster.share_before(says, at));
        }

        clusters.first().map_or_else(
            || self.rows.get(row).map_or(0.0, |row| row.begins),
            |first| first.x_at(0.0),
        )
    }

    fn ends_at(&self, says: &str, row: usize, at: usize) -> Option<f32> {
        let last = holding(self.those_in(row), at.checked_sub(1)?)?;

        Some(last.x_at(last.share_before(says, at)))
    }

    pub fn spans(&self, says: &str, range: Range<usize>) -> Vec<Span> {
        let letters = says
            .get(range.clone())
            .unwrap_or_default()
            .grapheme_indices(true);
        let mut spans: Vec<Span> = letters
            .map(|(at, letter)| {
                let starts = range.start + at;
                let row = self.row_of(starts);

                let one = self.starts_at(says, starts);
                let other = self
                    .ends_at(says, row, starts + letter.len())
                    .unwrap_or(one);

                Span {
                    row,
                    ends: [one.min(other), one.max(other)],
                }
            })
            .collect();

        spans.sort_by(|one, other| {
            one.row
                .cmp(&other.row)
                .then(one.ends[0].total_cmp(&other.ends[0]))
        });

        spans.into_iter().fold(Vec::new(), |mut joined, span| {
            match joined.last_mut() {
                Some(Span {
                    row,
                    ends: [_, right],
                }) if *row == span.row && span.ends[0] <= *right + TOUCHES => {
                    *right = right.max(span.ends[1]);
                }

                _ => joined.push(span),
            }

            joined
        })
    }
}

fn row_begun_after(says: &str, last: Option<&Row>) -> Option<Row> {
    last.filter(|_| says.ends_with('\n')).map(|last| Row {
        from: says.len(),
        to: says.len(),
        top: last.top + last.high,
        ..*last
    })
}

pub fn high_of_a_row(size: f32) -> f32 {
    (size * LINE).round().max(1.0)
}

fn name_in_small(script: Script) -> String {
    script.full_name().to_lowercase().replace('_', "-")
}

pub fn is_built_in_or_of(letter: char, fonts_of_scripts: &BTreeMap<String, String>) -> bool {
    static BUILT_IN: LazyLock<Option<FontRef<'_>>> =
        LazyLock::new(|| FontRef::from_index(INTER, 0));

    let is_built_in = BUILT_IN
        .as_ref()
        .is_some_and(|font| font.charmap().map(letter) != NO_LETTER);

    is_built_in || fonts_of_scripts.contains_key(&name_in_small(letter.script()))
}

pub fn is_a_script(name: &str) -> bool {
    let full: String = name
        .split('-')
        .map(|word| {
            let mut letters = word.chars();

            letters.next().map_or_else(String::new, |first| {
                format!("{}{}", first.to_uppercase(), letters.as_str())
            })
        })
        .collect::<Vec<_>>()
        .join("_");

    Script::from_full_name(&full).is_some_and(|script| name_in_small(script) == name)
}

const fn is_seen(letter: char) -> bool {
    !matches!(
        letter,
        '\0'..=' '
            | '\u{7f}'..='\u{a0}'
            | '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202f}'
            | '\u{2060}'..='\u{206f}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

pub struct Faces {
    system: FontSystem,
    fonts_of_scripts: BTreeMap<String, String>,
    unwritten: BTreeSet<&'static str>,
    newly_unwritten: Vec<Unwritten>,
    pen: Pen,
    faces: BTreeMap<String, Face>,
    lacking: BTreeSet<String>,
    shaped: HashMap<Wanted, (Arc<Shaped>, u64)>,
    frame: u64,
    revision: u64,
}

impl Default for Faces {
    fn default() -> Self {
        let mut faces = Self {
            system: FontSystem::new_with_locale_and_db(LOCALE.to_owned(), Database::new()),
            fonts_of_scripts: BTreeMap::new(),
            unwritten: BTreeSet::new(),
            newly_unwritten: Vec::new(),
            pen: Pen::default(),
            faces: BTreeMap::new(),
            lacking: BTreeSet::new(),
            shaped: HashMap::new(),
            frame: 0,
            revision: 0,
        };

        faces.give("", INTER.to_vec());

        for signs in &SIGN_FONTS {
            faces.give_for_what_others_lack(signs.bytes.to_vec());
        }

        faces.give_for_what_others_lack(font_of_signs());

        faces
    }
}

impl Faces {
    pub fn bytes(&self) -> usize {
        let mut seen = BTreeSet::new();

        let fonts: usize = self
            .system
            .db()
            .faces()
            .filter_map(|face| match &face.source {
                Source::Binary(bytes) | Source::SharedFile(_, bytes) => Some(bytes),
                Source::File(_) => None,
            })
            .filter(|bytes| seen.insert(Arc::as_ptr(bytes).cast::<()>()))
            .map(|bytes| bytes.as_ref().as_ref().len())
            .sum();
        let shaped: usize = self
            .shaped
            .iter()
            .map(|(wanted, (shaped, _))| wanted.says.len() + shaped.bytes())
            .sum();

        fonts + shaped
    }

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

        self.revision += 1;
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

    pub fn follow_the_fonts_of(&mut self, scripts: &BTreeMap<String, String>) {
        if self.fonts_of_scripts != *scripts {
            self.fonts_of_scripts.clone_from(scripts);
            self.unwritten.clear();
            self.shaped.clear();
            self.revision += 1;
        }
    }

    pub fn take_what_no_font_writes(&mut self) -> Vec<Unwritten> {
        std::mem::take(&mut self.newly_unwritten)
    }

    fn has(&mut self, face: &Face, letter: char) -> bool {
        self.system
            .get_font(face.id, face.weight)
            .is_some_and(|font| font.as_swash().charmap().map(letter) != NO_LETTER)
    }

    fn face_of_script(&mut self, script: Script) -> Option<Face> {
        let file = self.fonts_of_scripts.get(&name_in_small(script))?;
        let face = self.faces.get(file).cloned();

        if face.is_none() {
            self.lacking.insert(file.clone());
        }

        face
    }

    fn face_for(&mut self, letter: char, own: &Face, before: &Face) -> Face {
        if !is_seen(letter) || letter.script() == Script::Inherited {
            return before.clone();
        }

        if self.has(own, letter) {
            return own.clone();
        }

        if let Some(face) = self.face_of_script(letter.script()) {
            return face;
        }

        if self.has(before, letter) {
            return before.clone();
        }

        let named: Vec<Face> = self
            .fonts_of_scripts
            .values()
            .filter_map(|file| self.faces.get(file).cloned())
            .collect();

        named
            .into_iter()
            .find(|face| self.has(face, letter))
            .unwrap_or_else(|| own.clone())
    }

    fn by_font(&mut self, says: &str, own: &Face) -> Vec<(Range<usize>, Face)> {
        if self.fonts_of_scripts.is_empty() || says.is_ascii() {
            return vec![(0..says.len(), own.clone())];
        }

        let mut parts: Vec<(Range<usize>, Face)> = Vec::new();
        let mut before = own.clone();

        for (at, letter) in says.char_indices() {
            let face = self.face_for(letter, own, &before);
            let ends = at + letter.len_utf8();

            match parts.last_mut().filter(|(_, last)| last.id == face.id) {
                Some((range, _)) => range.end = ends,
                None => parts.push((at..ends, face.clone())),
            }

            before = face;
        }

        parts
    }

    fn knows_what_is_unwritten(&mut self, letter: char) {
        let script = letter.script().full_name();

        if self.lacking.is_empty() && self.unwritten.insert(script) {
            self.newly_unwritten.push(Unwritten { letter, script });
        }
    }

    #[cfg(test)]
    pub fn lines_remembered(&self) -> usize {
        self.shaped.len()
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn another_frame(&mut self) {
        let frame = self.frame + 1;

        self.frame = frame;
        self.shaped
            .retain(|_, (_, seen)| *seen + KEPT_UNSEEN_FOR >= frame);
    }

    fn missed_in(&mut self, font: &str, says: &str) -> Vec<char> {
        let wanted = Wanted {
            says: the_first_of(says, MOST_LETTERS).to_owned(),
            font: font.to_owned(),
            size: SIZE_A_LETTER_IS_LOOKED_FOR_AT.to_bits(),
            within: None,
            across: 0,
            emphasised: Emphasised::default(),
        };
        let (_, missed) = self.shape(&wanted, SIZE_A_LETTER_IS_LOOKED_FOR_AT);

        missed
    }

    pub fn shaped(&mut self, line: &Line<'_>) -> Arc<Shaped> {
        let size = line.size.clamp(SMALLEST, LARGEST);
        let wanted = Wanted {
            says: the_first_of(line.says, MOST_LETTERS).to_owned(),
            font: line.font.to_owned(),
            size: size.to_bits(),
            within: line.within.map(|within| within.max(1.0).ceil() as u32),
            across: (line.across.clamp(0.0, 1.0) * 2.0).round() as u8,
            emphasised: line.emphasised.clone(),
        };

        if let Some((shaped, seen)) = self.shaped.get_mut(&wanted) {
            *seen = self.frame;

            return shaped.clone();
        }

        if !self.faces.contains_key(&wanted.font) {
            self.lacking.insert(wanted.font.clone());
        }

        let (shaped, missed) = self.shape(&wanted, size);
        let shaped = Arc::new(shaped);

        for letter in missed {
            self.knows_what_is_unwritten(letter);
        }

        self.shaped.insert(wanted, (shaped.clone(), self.frame));

        shaped
    }

    fn shape(&mut self, wanted: &Wanted, size: f32) -> (Shaped, Vec<char>) {
        let Some(face) = self
            .faces
            .get(&wanted.font)
            .or_else(|| self.faces.get(""))
            .cloned()
        else {
            return (Shaped::default(), Vec::new());
        };
        let parts = self.by_font(&wanted.says, &face);
        let pieces: Vec<(Range<usize>, &Face, Emphasis)> = parts
            .iter()
            .flat_map(|(range, face)| {
                wanted
                    .emphasised
                    .within(&wanted.says, range.clone())
                    .into_iter()
                    .map(move |(range, emphasis)| (range, face, emphasis))
            })
            .collect();
        let mut colours: Vec<Tint> = Vec::new();

        for (_, _, emphasis) in &pieces {
            if let Some(colour) = emphasis.colour
                && !colours.contains(&colour)
            {
                colours.push(colour);
            }
        }

        let place_of = |colour: Option<Tint>| {
            colour
                .and_then(|colour| colours.iter().position(|known| *known == colour))
                .map_or(0, |at| at + 1)
        };
        let across = match wanted.across {
            0 => Align::Left,
            1 => Align::Center,
            _ => Align::Right,
        };

        let mut buffer = Buffer::new(&mut self.system, Metrics::new(size, high_of_a_row(size)));

        buffer.set_wrap(if wanted.within.is_some() {
            Wrap::WordOrGlyph
        } else {
            Wrap::None
        });
        buffer.set_rich_text(
            pieces.iter().map(|(range, face, emphasis)| {
                (
                    &wanted.says[range.clone()],
                    face.emphasised(*emphasis, place_of(emphasis.colour)),
                )
            }),
            &face.attributes(),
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

        let begin_at: Vec<usize> = buffer
            .lines
            .iter()
            .scan(0, |next, line| {
                let begins = *next;

                *next += line.text().len() + line.ending().as_str().len();

                Some(begins)
            })
            .collect();

        let mut high: f32 = 0.0;
        let mut glyphs = Vec::new();
        let mut underlines = Vec::new();
        let mut caps = Vec::new();
        let mut rows: Vec<Row> = Vec::new();
        let mut clusters = Vec::new();
        let mut runs_left = false;
        let mut missed = Vec::new();

        for run in buffer.layout_runs() {
            let laid = each_after_the_one_before(run.glyphs.to_vec());

            let begins_at = begin_at.get(run.line_i).copied().unwrap_or_default();

            if wanted.within.is_none() && rows.is_empty() {
                runs_left = run.rtl;
            }

            let is_empty_and_runs_as_before = rows
                .last()
                .filter(|_| laid.is_empty())
                .map(|before| before.runs_left);

            rows.push(Row {
                from: begins_at + laid.iter().map(|glyph| glyph.start).min().unwrap_or(0),
                to: begins_at + laid.iter().map(|glyph| glyph.end).max().unwrap_or(0),
                top: run.line_top,
                high: run.line_height,
                runs_left: is_empty_and_runs_as_before.unwrap_or(run.rtl),
                begins: wide * f32::from(wanted.across.min(2)) / 2.0,
            });
            clusters.extend(clustered(laid.iter().map(|glyph| Cluster {
                of: begins_at + glyph.start..begins_at + glyph.end,
                left: glyph.x,
                right: glyph.x + glyph.w,
                runs_left: glyph.level.is_rtl(),
            })));

            missed.extend(
                laid.iter()
                    .filter(|glyph| glyph.glyph_id == NO_LETTER)
                    .filter_map(|glyph| run.text.get(glyph.start..glyph.end)?.chars().next())
                    .filter(|letter| is_seen(*letter)),
            );
            high = high.max(run.line_top + run.line_height);
            caps.extend(capped(&laid, run.line_y, size));
            underlines.extend(
                underlined(run.text, &laid)
                    .into_iter()
                    .map(|(ends, colour)| {
                        let [from, to] = ends.map(whole_pixel);

                        Underline {
                            rect: Rect {
                                at: [from, whole_pixel(run.line_y + size * A_LINE_BELOW)],
                                size: [
                                    to - from,
                                    (size * THICKNESS_OF_A_LINE_BELOW).round().max(1.0),
                                ],
                            },
                            colour: colour_of(colour << BITS_BELOW_THE_COLOUR, &colours),
                        }
                    }),
            );
            glyphs.extend(laid.iter().map(|glyph| {
                let placed = glyph.physical((0.0, 0.0), 1.0);

                Glyph {
                    form: placed.cache_key,
                    at: [placed.x, placed.y.saturating_add(run.line_y.round() as i32)]
                        .map(|at| at.clamp(-FARTHEST_ALONG_A_LINE, FARTHEST_ALONG_A_LINE)),
                    colour: colour_of(glyph.metadata, &colours),
                }
            }));
        }

        rows.extend(row_begun_after(&wanted.says, rows.last()));

        let shaped = Shaped {
            size: [wide, high],
            glyphs,
            underlines,
            caps,
            runs_left,
            rows,
            clusters,
        };

        (shaped, missed)
    }

    pub fn image(&mut self, form: CacheKey) -> Option<Image> {
        let face = self.system.db().face(form.font_id)?.index;
        let font = self.system.get_font(form.font_id, form.font_weight)?;

        self.pen.draws(Letter {
            font: &font,
            face,
            form,
        })
    }
}

#[derive(Default)]
pub struct Lettering {
    faces: Faces,
    drawn: HashSet<char>,
}

impl Lettering {
    pub fn of(fonts_of_scripts: &BTreeMap<String, String>) -> Self {
        let mut lettering = Self::default();

        lettering.faces.follow_the_fonts_of(fonts_of_scripts);

        lettering
    }

    pub fn given(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        self.drawn.clear();

        self.faces.give(name, bytes)
    }

    pub fn missed_in(&mut self, says: &str) -> Vec<Unwritten> {
        let is_new = says
            .chars()
            .any(|letter| is_seen(letter) && !self.drawn.contains(&letter));

        if !is_new {
            return Vec::new();
        }

        let missed: BTreeSet<char> = self.faces.missed_in("", says).into_iter().collect();

        self.drawn.extend(
            says.chars()
                .filter(|letter| is_seen(*letter) && !missed.contains(letter)),
        );

        missed
            .into_iter()
            .map(|letter| Unwritten {
                letter,
                script: letter.script().full_name(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Faces, Line, Shaped};
    use crate::{
        emphasis::{Emphasis, Emphasised, UNEMPHASISED},
        fuzzed::{FEW_LETTERS, FEW_SIGNS},
    };

    const UNITS_PER_EM_IN_HEAD: usize = 18;
    const STRIKES_IN_SBIX: usize = 4;

    fn table(font: &[u8], tag: &[u8; 4]) -> usize {
        let record = font
            .windows(tag.len())
            .position(|bytes| bytes == tag)
            .expect("the font has the table");
        let starts = font[record + 8..].first_chunk().expect("where it starts");

        u32::from_be_bytes(*starts) as usize
    }

    fn written_over(font: &[u8], at: usize, with: &[u8]) -> Vec<u8> {
        let mut font = font.to_vec();

        font[at..at + with.len()].copy_from_slice(with);

        font
    }

    fn faces_of(font: Vec<u8>) -> Faces {
        let mut faces = Faces::default();

        assert!(faces.give("other.ttf", font));

        faces
    }

    fn signs(says: &str) -> Line<'_> {
        Line {
            font: "other.ttf",
            ..line(says)
        }
    }

    fn line(says: &str) -> Line<'_> {
        Line {
            says,
            font: "",
            size: 24.0,
            within: None,
            across: 0.0,
            emphasised: &UNEMPHASISED,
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

    const PLAIN: Emphasis = Emphasis::PLAIN;

    fn emphasised_of(faces: &mut Faces, says: &str, emphasis: Emphasis) -> Arc<Shaped> {
        let (says, emphasised) = Emphasised::read([(says, emphasis)]);

        faces.shaped(&Line {
            emphasised: &emphasised,
            size: 48.0,
            ..line(&says)
        })
    }

    fn rows_of(faces: &mut Faces, shaped: &Shaped) -> Vec<Vec<[f32; 2]>> {
        shaped
            .glyphs
            .iter()
            .map(|glyph| {
                let image = faces.image(glyph.form).expect("an image");

                image
                    .pixels
                    .chunks_exact(image.size[0] as usize)
                    .map(|row| {
                        let covers = |pixel: &[u8; 4]| f32::from(pixel[3]) / 255.0;
                        let covered: f32 = row.iter().map(covers).sum();
                        let along: f32 = row
                            .iter()
                            .enumerate()
                            .map(|(at, pixel)| at as f32 * covers(pixel))
                            .sum();

                        [covered, image.offset[0] as f32 + along / covered.max(1e-6)]
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn heavy_letters_cover_more_and_stand_where_plain_ones_do() {
        let mut faces = Faces::default();

        let plain = emphasised_of(&mut faces, "heavy", PLAIN);
        let heavy = emphasised_of(
            &mut faces,
            "heavy",
            Emphasis {
                is_heavy: true,
                ..PLAIN
            },
        );

        let places = |shaped: &Shaped| shaped.glyphs.iter().map(|glyph| glyph.at).collect();
        let [plain_at, heavy_at]: [Vec<[i32; 2]>; 2] = [places(&plain), places(&heavy)];

        assert_eq!(plain_at, heavy_at);
        assert_eq!(plain.size, heavy.size);

        let covered = |rows: Vec<Vec<[f32; 2]>>| -> Vec<f32> {
            rows.iter()
                .map(|rows| rows.iter().map(|[covered, _]| covered).sum())
                .collect()
        };
        let [plain, heavy] = [&plain, &heavy].map(|shaped| covered(rows_of(&mut faces, shaped)));

        for (plain, heavy) in plain.iter().zip(&heavy) {
            assert!((1.25..1.8).contains(&(heavy / plain)), "{plain} {heavy}");
        }
    }

    #[test]
    fn a_leaning_letter_stands_farther_right_the_higher_it_goes() {
        let mut faces = Faces::default();
        let leans = Emphasis {
            leans: true,
            ..PLAIN
        };

        let [plain, leaning] = [PLAIN, leans].map(|emphasis| {
            let shaped = emphasised_of(&mut faces, "l", emphasis);
            let rows = rows_of(&mut faces, &shaped).remove(0);

            rows[1][1] - rows[rows.len() - 2][1]
        });

        assert!(plain.abs() < 1.0, "{plain}");
        assert!((6.0..12.0).contains(&leaning), "{leaning}");
    }

    #[test]
    fn a_line_is_drawn_below_what_is_underlined_on_each_line_and_not_below_the_blank_around_it() {
        let mut faces = Faces::default();
        let underlined = Emphasis {
            is_underlined: true,
            ..PLAIN
        };

        let (says, emphasised) = Emphasised::read([
            ("plain ", PLAIN),
            (" one two ", underlined),
            ("plain\n", PLAIN),
            ("three", underlined),
        ]);

        let of = Line {
            emphasised: &emphasised,
            ..line(&says)
        };

        let shaped = faces.shaped(&of);
        let before = faces.shaped(&line("plain  "));
        let whole = faces.shaped(&line("plain  one two"));
        let [first, second] = shaped.underlines.as_slice() else {
            panic!("{:?}", shaped.underlines)
        };

        let [first, second] = [first.rect, second.rect];

        assert!((first.at[0] - before.size[0]).abs() <= 1.0, "{first:?}");
        assert!((first.at[0] + first.size[0] - whole.size[0]).abs() <= 1.0);
        assert_eq!(second.at[0], 0.0);
        assert_eq!(second.at[1] - first.at[1], 30.0);
        assert!((20.0..30.0).contains(&first.at[1]), "{first:?}");
        assert!(faces.shaped(&line(&says)).underlines.is_empty());
    }

    #[test]
    fn letters_that_join_stay_joined_where_their_emphasis_changes() {
        let mut faces = Faces::default();
        let leans = Emphasis {
            leans: true,
            is_heavy: true,
            ..PLAIN
        };
        let (says, emphasised) = Emphasised::read([("ff", PLAIN), ("i AV", leans)]);

        let forms = |shaped: Arc<Shaped>| -> Vec<(u16, [i32; 2])> {
            shaped
                .glyphs
                .iter()
                .map(|glyph| (glyph.form.glyph_id, glyph.at))
                .collect()
        };

        assert_eq!(
            forms(faces.shaped(&Line {
                emphasised: &emphasised,
                ..line(&says)
            })),
            forms(faces.shaped(&line(&says)))
        );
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

    #[test]
    fn a_sign_kept_as_a_picture_or_as_coloured_layers_is_drawn_in_its_own_colours() {
        let mut faces = faces_of(FEW_SIGNS.to_vec());

        let shaped = faces.shaped(&Line {
            size: 48.0,
            ..signs("AV")
        });
        let images: Vec<_> = shaped
            .glyphs
            .iter()
            .map(|glyph| faces.image(glyph.form).expect("an image"))
            .collect();

        assert!(images.iter().all(|image| image.has_its_own_colour));
        assert_eq!(images[0].size, [24, 24]);
        assert_eq!(images[0].offset, [0, -24]);
    }

    #[test]
    fn a_font_that_claims_more_sizes_of_its_pictures_than_it_holds_draws_none_of_them() {
        let strikes = table(FEW_SIGNS, b"sbix") + STRIKES_IN_SBIX;

        let mut faces = faces_of(written_over(FEW_SIGNS, strikes, &u32::MAX.to_be_bytes()));

        let sign = faces.shaped(&signs("A")).glyphs[0];

        assert!(
            faces
                .image(sign.form)
                .is_none_or(|image| !image.has_its_own_colour)
        );
    }

    #[test]
    fn a_font_is_weighed_once_and_the_words_laid_out_in_it_as_they_come() {
        let mut faces = Faces::default();

        let before = faces.bytes();

        assert!(faces.give("few", FEW_LETTERS.to_vec()));

        let with_a_font = faces.bytes();

        drop(faces.shaped(&signs("A")));

        assert_eq!(with_a_font - before, FEW_LETTERS.len());
        assert!(faces.bytes() > with_a_font);
    }

    #[test]
    fn a_letter_too_large_for_any_screen_is_not_drawn() {
        let units = table(FEW_LETTERS, b"head") + UNITS_PER_EM_IN_HEAD;

        let mut faces = faces_of(written_over(FEW_LETTERS, units, &16_u16.to_be_bytes()));

        let letter = faces.shaped(&Line {
            size: 2000.0,
            ..signs("A")
        });

        assert!(
            letter
                .glyphs
                .iter()
                .all(|glyph| faces.image(glyph.form).is_none())
        );
    }
}
