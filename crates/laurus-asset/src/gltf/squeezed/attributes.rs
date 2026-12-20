const FIRST_VERSION: u8 = 0xa0;
const SECOND_VERSION: u8 = 0xa1;

const IN_A_GROUP: usize = 16;
const MOST_IN_A_BLOCK: usize = 256;
const BYTES_OF_A_BLOCK: usize = 8192;
const MOST_STRIDE: usize = 256;
const BYTES_OF_A_CHANNEL: usize = 4;

const WIDTHS_OF_THE_FIRST_VERSION: [u32; 4] = [0, 2, 4, 8];
const NARROW_WIDTHS: [u32; 4] = [0, 1, 2, 4];
const WIDE_WIDTHS: [u32; 4] = [1, 2, 4, 8];

type Deltas = [u8; MOST_IN_A_BLOCK];

#[derive(Clone, Copy)]
enum Column {
    InGroups([u32; 4]),
    Unchanged,
    AsItIs,
}

#[derive(Clone, Copy)]
enum Channel {
    Bytes,
    Pairs,
    Whole { turned: u32 },
}

struct Tail<'a> {
    baseline: &'a [u8],
    channels: Vec<Channel>,
}

impl Column {
    const fn said_by(bits: u8) -> Self {
        match bits & 3 {
            0 => Self::InGroups(NARROW_WIDTHS),
            1 => Self::InGroups(WIDE_WIDTHS),
            2 => Self::Unchanged,
            _ => Self::AsItIs,
        }
    }
}

impl Channel {
    const fn said_by(byte: u8) -> Option<Self> {
        match (byte & 15, byte >> 4) {
            (0, 0) => Some(Self::Bytes),
            (1, 0) => Some(Self::Pairs),
            (2, turned) => Some(Self::Whole {
                turned: turned as u32,
            }),
            _ => None,
        }
    }

    fn follows(self, before: [u8; 4], delta: [u8; 4]) -> [u8; 4] {
        match self {
            Self::Bytes => {
                let byte = |at: usize| {
                    let coded = delta[at];
                    let moved = (coded >> 1) ^ (coded & 1).wrapping_neg();

                    before[at].wrapping_add(moved)
                };

                [byte(0), byte(1), byte(2), byte(3)]
            }

            Self::Pairs => {
                let pair = |at: usize| {
                    let coded = u16::from_le_bytes([delta[at], delta[at + 1]]);
                    let moved = (coded >> 1) ^ (coded & 1).wrapping_neg();

                    u16::from_le_bytes([before[at], before[at + 1]])
                        .wrapping_add(moved)
                        .to_le_bytes()
                };
                let [[a, b], [c, d]] = [pair(0), pair(2)];

                [a, b, c, d]
            }

            Self::Whole { turned } => {
                let changed = u32::from_le_bytes(delta).rotate_right(turned);

                (u32::from_le_bytes(before) ^ changed).to_le_bytes()
            }
        }
    }
}

fn taken<'a>(from: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (taken, rest) = from.split_at_checked(count)?;

    *from = rest;

    Some(taken)
}

fn group(body: &mut &[u8], width: u32) -> Option<[u8; IN_A_GROUP]> {
    let mut deltas = [0; IN_A_GROUP];

    match width {
        0 => return Some(deltas),
        8 => return taken(body, IN_A_GROUP)?.try_into().ok(),
        _ => {}
    }

    let in_a_byte = 8 / width as usize;
    let said_in_full = (1_u8 << width) - 1;
    let narrow = taken(body, IN_A_GROUP / in_a_byte)?;

    for (at, delta) in deltas.iter_mut().enumerate() {
        let within = at % in_a_byte;
        let shift = if width == 1 {
            within
        } else {
            (in_a_byte - 1 - within) * width as usize
        };
        let bits = (narrow[at / in_a_byte] >> shift) & said_in_full;

        *delta = if bits == said_in_full {
            taken(body, 1)?[0]
        } else {
            bits
        };
    }

    Some(deltas)
}

fn column(body: &mut &[u8], kind: Column, count: usize) -> Option<Deltas> {
    let mut deltas = [0; MOST_IN_A_BLOCK];

    match kind {
        Column::Unchanged => {}
        Column::AsItIs => deltas[..count].copy_from_slice(taken(body, count)?),

        Column::InGroups(widths) => {
            let groups = count.div_ceil(IN_A_GROUP);
            let said = taken(body, groups.div_ceil(4))?;

            for (number, into) in deltas
                .as_chunks_mut::<IN_A_GROUP>()
                .0
                .iter_mut()
                .take(groups)
                .enumerate()
            {
                let width = widths[usize::from((said[number / 4] >> (number % 4 * 2)) & 3)];

                *into = group(body, width)?;
            }
        }
    }

    Some(deltas)
}

impl<'a> Tail<'a> {
    fn split_from(body: &mut &'a [u8], is_the_second: bool, stride: usize) -> Option<Self> {
        let channels = stride / BYTES_OF_A_CHANNEL;
        let (held, least) = if is_the_second {
            (stride + channels, 24)
        } else {
            (stride, 32)
        };

        let (rest, tail) = body.split_at_checked(body.len().checked_sub(held.max(least))?)?;
        let (_, tail) = tail.split_at_checked(tail.len() - held)?;
        let (baseline, said) = tail.split_at_checked(stride)?;

        *body = rest;

        Some(Self {
            baseline,
            channels: if is_the_second {
                said.iter()
                    .map(|byte| Channel::said_by(*byte))
                    .collect::<Option<_>>()?
            } else {
                vec![Channel::Bytes; channels]
            },
        })
    }
}

pub fn unpacked(bytes: &[u8], count: usize, stride: usize) -> Option<Vec<u8>> {
    let is_a_stride = (BYTES_OF_A_CHANNEL..=MOST_STRIDE).contains(&stride)
        && stride.is_multiple_of(BYTES_OF_A_CHANNEL);

    if !is_a_stride {
        return None;
    }

    let (version, mut body) = bytes.split_first()?;
    let is_the_second = match *version {
        FIRST_VERSION => false,
        SECOND_VERSION => true,
        _ => return None,
    };

    let Tail { baseline, channels } = Tail::split_from(&mut body, is_the_second, stride)?;

    let most_in_a_block = ((BYTES_OF_A_BLOCK / stride) & !(IN_A_GROUP - 1)).min(MOST_IN_A_BLOCK);
    let mut whole = vec![0; count * stride];
    let mut before = baseline.to_vec();

    for block in whole.chunks_mut(most_in_a_block * stride) {
        let count = block.len() / stride;
        let said = if is_the_second {
            taken(&mut body, channels.len())?
        } else {
            &[]
        };

        for (number, channel) in channels.iter().enumerate() {
            let at = number * BYTES_OF_A_CHANNEL;
            let mut columns = [[0; MOST_IN_A_BLOCK]; BYTES_OF_A_CHANNEL];

            for (byte, into) in columns.iter_mut().enumerate() {
                let kind = said
                    .get(number)
                    .map_or(Column::InGroups(WIDTHS_OF_THE_FIRST_VERSION), |said| {
                        Column::said_by(said >> (byte * 2))
                    });

                *into = column(&mut body, kind, count)?;
            }

            let mut held: [u8; 4] = before[at..at + BYTES_OF_A_CHANNEL].try_into().ok()?;

            for (element, into) in block.chunks_exact_mut(stride).enumerate() {
                held = channel.follows(held, columns.map(|column| column[element]));
                into[at..at + BYTES_OF_A_CHANNEL].copy_from_slice(&held);
            }

            before[at..at + BYTES_OF_A_CHANNEL].copy_from_slice(&held);
        }
    }

    body.is_empty().then_some(whole)
}
