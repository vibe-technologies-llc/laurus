const TRIANGLES: u8 = 0xe1;
const SEQUENCE: u8 = 0xd1;

const REMEMBERED: usize = 16;
const BYTES_OF_THE_PAIRS: usize = 16;
const BYTES_AFTER_A_SEQUENCE: usize = 4;
const MOST_BYTES_OF_A_NUMBER: u32 = 5;

const NEXT: u8 = 0;
const ONE_BEFORE_THE_LAST: u8 = 0xd;
const ONE_AFTER_THE_LAST: u8 = 0xe;
const SAID_IN_FULL: u8 = 0xf;
const NO_EDGE: u8 = 0xf;
const FIRST_IS_NEXT: u8 = 0xe;

struct Remembered<T> {
    held: [T; REMEMBERED],
    met: usize,
}

struct Walk<'a> {
    data: &'a [u8],
    next: u32,
    last: u32,
    edges: Remembered<[u32; 2]>,
    corners: Remembered<u32>,
}

impl<T: Copy + Default> Remembered<T> {
    fn nothing() -> Self {
        Self {
            held: [T::default(); REMEMBERED],
            met: 0,
        }
    }

    const fn meets(&mut self, one: T) {
        self.held[self.met % REMEMBERED] = one;
        self.met += 1;
    }

    fn recent(&self, back: u8) -> Option<T> {
        let at = self.met.checked_sub(usize::from(back) + 1)?;

        (usize::from(back) < REMEMBERED).then(|| self.held[at % REMEMBERED])
    }
}

const fn moved_by(coded: u32) -> u32 {
    (coded >> 1) ^ (coded & 1).wrapping_neg()
}

fn number(data: &mut &[u8]) -> Option<u32> {
    let mut whole = 0;

    for byte in 0..MOST_BYTES_OF_A_NUMBER {
        let (first, rest) = data.split_first()?;

        *data = rest;
        whole |= u32::from(first & 0x7f) << (byte * 7);

        if first & 0x80 == 0 {
            return Some(whole);
        }
    }

    None
}

impl Walk<'_> {
    const fn a_new_one(&mut self) -> u32 {
        let corner = self.next;

        self.next = self.next.wrapping_add(1);

        corner
    }

    fn one_said_in_full(&mut self) -> Option<u32> {
        self.last = self.last.wrapping_add(moved_by(number(&mut self.data)?));

        Some(self.last)
    }

    fn one_beside_the_last(&mut self, by: u32) -> u32 {
        self.last = self.last.wrapping_add(by);

        self.last
    }

    fn over_an_edge(&mut self, edge: u8, third: u8) -> Option<[u32; 3]> {
        let [a, b] = self.edges.recent(edge)?;

        let c = match third {
            NEXT => self.a_new_one(),
            ONE_BEFORE_THE_LAST => self.one_beside_the_last(u32::MAX),
            ONE_AFTER_THE_LAST => self.one_beside_the_last(1),
            SAID_IN_FULL => self.one_said_in_full()?,
            back => self.corners.recent(back)?,
        };

        self.edges.meets([c, b]);
        self.edges.meets([a, c]);

        if !(1..ONE_BEFORE_THE_LAST).contains(&third) {
            self.corners.meets(c);
        }

        Some([a, b, c])
    }

    fn on_its_own(&mut self, first_is_next: bool, pair: u8) -> Option<[u32; 3]> {
        let others = [pair >> 4, pair & 15];

        let a = if first_is_next {
            self.a_new_one()
        } else {
            self.one_said_in_full()?
        };
        let mut found = [0; 2];

        for (corner, how) in found.iter_mut().zip(others) {
            *corner = match how {
                NEXT => self.a_new_one(),
                SAID_IN_FULL => self.one_said_in_full()?,
                back => self.corners.recent(back - 1)?,
            };
        }

        let [b, c] = found;

        self.edges.meets([b, a]);
        self.edges.meets([c, b]);
        self.edges.meets([a, c]);
        self.corners.meets(a);

        for (corner, how) in found.into_iter().zip(others) {
            if matches!(how, NEXT | SAID_IN_FULL) {
                self.corners.meets(corner);
            }
        }

        Some([a, b, c])
    }

    fn triangle(&mut self, code: u8, pairs: &[u8]) -> Option<[u32; 3]> {
        let [edge, third] = [code >> 4, code & 15];

        if edge != NO_EDGE {
            return self.over_an_edge(edge, third);
        }

        if third < FIRST_IS_NEXT {
            return self.on_its_own(true, pairs[usize::from(third)]);
        }

        let (pair, rest) = self.data.split_first()?;

        self.data = rest;

        if *pair == 0 {
            self.next = 0;
        }

        self.on_its_own(third == FIRST_IS_NEXT, *pair)
    }
}

pub fn triangles(bytes: &[u8], count: usize) -> Option<Vec<u32>> {
    let (kind, rest) = bytes.split_first()?;
    let (codes, rest) = rest.split_at_checked(count / 3)?;
    let (data, pairs) = rest.split_at_checked(rest.len().checked_sub(BYTES_OF_THE_PAIRS)?)?;

    let is_sound = *kind == TRIANGLES
        && count.is_multiple_of(3)
        && pairs.ends_with(&[0, 0])
        && pairs.iter().all(|pair| pair >> 4 != 15 && pair & 15 != 15);

    if !is_sound {
        return None;
    }

    let mut walk = Walk {
        data,
        next: 0,
        last: 0,
        edges: Remembered::nothing(),
        corners: Remembered::nothing(),
    };
    let mut indices = Vec::with_capacity(count);

    for code in codes {
        indices.extend(walk.triangle(*code, pairs)?);
    }

    walk.data.is_empty().then_some(indices)
}

pub fn sequence(bytes: &[u8], count: usize) -> Option<Vec<u32>> {
    let (kind, rest) = bytes.split_first()?;
    let (mut data, _) = rest.split_at_checked(rest.len().checked_sub(BYTES_AFTER_A_SEQUENCE)?)?;

    if *kind != SEQUENCE || count > data.len() {
        return None;
    }

    let mut last = [0_u32; 2];

    let indices = (0..count)
        .map(|_| {
            let coded = number(&mut data)?;
            let last = &mut last[(coded & 1) as usize];

            *last = last.wrapping_add(moved_by(coded >> 1));

            Some(*last)
        })
        .collect::<Option<Vec<u32>>>()?;

    data.is_empty().then_some(indices)
}

pub fn narrowed(indices: &[u32], stride: usize) -> Option<Vec<u8>> {
    match stride {
        2 => Some(
            indices
                .iter()
                .flat_map(|index| (*index as u16).to_le_bytes())
                .collect(),
        ),
        4 => Some(
            indices
                .iter()
                .flat_map(|index| index.to_le_bytes())
                .collect(),
        ),
        _ => None,
    }
}
