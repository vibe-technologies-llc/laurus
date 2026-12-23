const MAGIC: u32 = 0x0723_0203;
const WORDS_OF_A_HEADER: usize = 5;
const BOUND_AT: usize = 3;
const OPCODE_BITS: u32 = 0xffff;

#[derive(Clone, Copy, Debug)]
pub struct Instruction<'a> {
    pub op: u32,
    pub operands: &'a [u32],
}

pub struct Instructions<'a> {
    rest: &'a [u32],
    is_cut_short: bool,
}

impl<'a> Iterator for Instructions<'a> {
    type Item = Instruction<'a>;

    fn next(&mut self) -> Option<Instruction<'a>> {
        let first = *self.rest.first()?;
        let count = (first >> 16) as usize;

        if count == 0 || count > self.rest.len() {
            self.is_cut_short = true;
            self.rest = &[];

            return None;
        }

        let (whole, rest) = self.rest.split_at(count);

        self.rest = rest;

        Some(Instruction {
            op: first & OPCODE_BITS,
            operands: &whole[1..],
        })
    }
}

pub fn bound_of(words: &[u32]) -> Option<u32> {
    (words.first() == Some(&MAGIC) && words.len() >= WORDS_OF_A_HEADER).then(|| words[BOUND_AT])
}

pub fn instructions(words: &[u32]) -> Instructions<'_> {
    Instructions {
        rest: words.get(WORDS_OF_A_HEADER..).unwrap_or_default(),
        is_cut_short: false,
    }
}

pub fn all_of(words: &[u32]) -> Option<Vec<Instruction<'_>>> {
    let mut instructions = instructions(words);

    let all: Vec<_> = instructions.by_ref().collect();

    (!instructions.is_cut_short).then_some(all)
}

pub fn header_with(words: &[u32], bound: u32) -> Vec<u32> {
    let mut header = words[..WORDS_OF_A_HEADER].to_vec();

    header[BOUND_AT] = bound;

    header
}

pub fn put(into: &mut Vec<u32>, op: u32, operands: &[u32]) {
    into.push(((operands.len() as u32 + 1) << 16) | op);
    into.extend_from_slice(operands);
}

pub fn text_in(words: &[u32]) -> Option<(String, usize)> {
    let mut bytes = Vec::new();

    for (at, word) in words.iter().enumerate() {
        for byte in word.to_le_bytes() {
            if byte == 0 {
                return Some((String::from_utf8(bytes).ok()?, at + 1));
            }

            bytes.push(byte);
        }
    }

    None
}
