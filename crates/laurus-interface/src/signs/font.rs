use super::{ACROSS, FIRST_LETTER, Sign};

const NAMES: [(u16, &str); 3] = [
    (1, "Laurus Signs"),
    (2, "Regular"),
    (6, "LaurusSigns-Regular"),
];
const ABOVE: i16 = 900;
const BELOW: i16 = -200;
const ON_THE_LINE: u8 = 1;
const A_TRUETYPE_FONT: u32 = 0x0001_0000;
const MAGIC: u32 = 0x5f0f_3cf5;
const BYTES_OF_A_RECORD: usize = 16;

pub type Contour = Vec<Point>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    at: [i16; 2],
    is_on: bool,
}

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Point {
    pub fn on(at: [f32; 2]) -> Self {
        Self {
            at: at.map(|along| along.round() as i16),
            is_on: true,
        }
    }

    pub fn off(at: [f32; 2]) -> Self {
        Self {
            is_on: false,
            ..Self::on(at)
        }
    }
}

impl Bytes {
    fn wide<const MANY: usize>(mut self, numbers: [u32; MANY]) -> Self {
        self.0
            .extend(numbers.iter().flat_map(|number| number.to_be_bytes()));

        self
    }

    fn half<const MANY: usize>(mut self, numbers: [u16; MANY]) -> Self {
        self.0
            .extend(numbers.iter().flat_map(|number| number.to_be_bytes()));

        self
    }

    fn signed(mut self, numbers: impl IntoIterator<Item = i16>) -> Self {
        self.0
            .extend(numbers.into_iter().flat_map(i16::to_be_bytes));

        self
    }

    fn padded(mut self) -> Vec<u8> {
        self.0.resize(self.0.len().next_multiple_of(4), 0);

        self.0
    }
}

fn bounds(contours: &[Contour]) -> [i16; 4] {
    let along = |axis: usize| contours.iter().flatten().map(move |point| point.at[axis]);
    let least = |axis| along(axis).min().unwrap_or_default();
    let most = |axis| along(axis).max().unwrap_or_default();

    [least(0), least(1), most(0), most(1)]
}

fn glyph(contours: &[Contour]) -> Vec<u8> {
    if contours.is_empty() {
        return Vec::new();
    }

    let points: Vec<Point> = contours.iter().flatten().copied().collect();
    let ends = contours.iter().scan(0, |end, contour| {
        *end += contour.len() as i16;

        Some(*end - 1)
    });
    let steps = |axis: usize| {
        let before = std::iter::once(0).chain(points.iter().map(move |point| point.at[axis]));

        points
            .iter()
            .zip(before)
            .map(move |(point, before)| point.at[axis] - before)
    };

    let mut bytes = Bytes::default()
        .signed([contours.len() as i16])
        .signed(bounds(contours))
        .signed(ends)
        .half([0]);

    bytes.0.extend(
        points
            .iter()
            .map(|point| if point.is_on { ON_THE_LINE } else { 0 }),
    );

    bytes.signed(steps(0)).signed(steps(1)).padded()
}

fn names() -> Vec<u8> {
    const WINDOWS: u16 = 3;
    const IN_UNICODE: u16 = 1;
    const ENGLISH: u16 = 0x409;
    const MANY: u16 = NAMES.len() as u16;

    let mut from = 0;
    let mut bytes = Bytes::default().half([0, MANY, 6 + MANY * 12]);

    for (id, name) in NAMES {
        let long = name.len() as u16 * 2;

        bytes = bytes.half([WINDOWS, IN_UNICODE, ENGLISH, id, long, from]);
        from += long;
    }

    bytes.0.extend(
        NAMES
            .iter()
            .flat_map(|(_, name)| name.encode_utf16())
            .flat_map(u16::to_be_bytes),
    );

    bytes.padded()
}

fn letters(many: u32) -> Vec<u8> {
    const WINDOWS: u16 = 3;
    const ALL_OF_UNICODE: u16 = 10;
    const IN_RANGES: u16 = 12;

    Bytes::default()
        .half([0, 1, WINDOWS, ALL_OF_UNICODE])
        .wide([12])
        .half([IN_RANGES, 0])
        .wide([28, 0, 1, FIRST_LETTER, FIRST_LETTER + many - 1, 1])
        .padded()
}

fn sum_of(table: &[u8]) -> u32 {
    table
        .iter()
        .zip([24, 16, 8, 0].into_iter().cycle())
        .fold(0, |sum, (byte, up)| {
            sum.wrapping_add(u32::from(*byte) << up)
        })
}

fn in_one_file(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let many = tables.len() as u16;
    let halvings = many.ilog2() as u16;
    let within = (1 << halvings) * BYTES_OF_A_RECORD as u16;
    let mut from = 12 + tables.len() * BYTES_OF_A_RECORD;

    let mut file = Bytes::default().wide([A_TRUETYPE_FONT]).half([
        many,
        within,
        halvings,
        many * BYTES_OF_A_RECORD as u16 - within,
    ]);

    for (name, table) in tables {
        file.0.extend_from_slice(*name);
        file = file.wide([sum_of(table), from as u32, table.len() as u32]);
        from += table.len();
    }

    file.0
        .extend(tables.iter().flat_map(|(_, table)| table.iter().copied()));

    file.0
}

pub fn font_of_signs() -> Vec<u8> {
    let outlines: Vec<Vec<Contour>> = std::iter::once(Vec::new())
        .chain(Sign::ALL.into_iter().map(Sign::outlined))
        .collect();
    let many = outlines.len() as u16;
    let glyphs: Vec<Vec<u8>> = outlines.iter().map(|contours| glyph(contours)).collect();
    let [left, bottom, right, top] = bounds(&outlines.concat());

    let most = |count: fn(&Vec<Contour>) -> usize| {
        outlines.iter().map(count).max().unwrap_or_default() as u16
    };
    let starts = glyphs.iter().scan(0, |from, glyph| {
        *from += glyph.len() as u32;

        Some(*from)
    });

    let head = Bytes::default()
        .wide([A_TRUETYPE_FONT, A_TRUETYPE_FONT, 0, MAGIC])
        .half([0, ACROSS as u16])
        .wide([0; 4])
        .signed([left, bottom, right, top])
        .half([0, 8, 2, 1, 0]);
    let hhea = Bytes::default()
        .wide([A_TRUETYPE_FONT])
        .signed([ABOVE, BELOW, 0])
        .half([ACROSS as u16])
        .signed([0, 0, right, 1, 0, 0, 0, 0, 0, 0, 0])
        .half([many]);
    let maxp = Bytes::default().wide([A_TRUETYPE_FONT]).half([
        many,
        most(|contours| contours.iter().map(Vec::len).sum()),
        most(Vec::len),
        0,
        0,
        2,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ]);
    let hmtx = outlines.iter().fold(Bytes::default(), |bytes, contours| {
        bytes.half([ACROSS as u16]).signed([bounds(contours)[0]])
    });
    let loca = starts.fold(Bytes::default().wide([0]), |bytes, from| bytes.wide([from]));

    in_one_file(&[
        (b"cmap", letters(u32::from(many) - 1)),
        (b"glyf", glyphs.concat()),
        (b"head", head.padded()),
        (b"hhea", hhea.padded()),
        (b"hmtx", hmtx.padded()),
        (b"loca", loca.padded()),
        (b"maxp", maxp.padded()),
        (b"name", names()),
    ])
}
