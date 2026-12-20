use crate::dice::Dice;

const CHANGES_AT_MOST: usize = 8;
const RUN_AT_MOST: usize = 256;
const COPIES_AT_MOST: usize = 64;
const WHOLE_NUMBERS: [u64; 24] = [
    0,
    1,
    2,
    3,
    4,
    7,
    8,
    15,
    16,
    63,
    64,
    127,
    128,
    255,
    256,
    32_767,
    65_535,
    65_536,
    1 << 24,
    i32::MAX as u64,
    1 << 31,
    u32::MAX as u64,
    i64::MAX as u64,
    u64::MAX,
];
const FRACTIONS: [f32; 14] = [
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    1.0e-30,
    1.0e-45,
    1.0e30,
    -1.0e30,
    f32::MAX,
    f32::MIN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NAN,
];

pub fn broken(whole: &[u8], other: &[u8], dice: &mut Dice, most: usize) -> Vec<u8> {
    let mut bytes = whole.to_vec();

    for _ in 0..dice.few(CHANGES_AT_MOST) {
        changed(&mut bytes, other, dice);
    }

    bytes.truncate(most);
    bytes
}

fn changed(bytes: &mut Vec<u8>, other: &[u8], dice: &mut Dice) {
    let at = dice.below(bytes.len());

    match dice.below(16) {
        0 | 1 => {
            if let Some(byte) = bytes.get_mut(at) {
                *byte ^= 1 << dice.below(8);
            }
        }

        2 => {
            if let Some(byte) = bytes.get_mut(at) {
                *byte = dice.roll().to_le_bytes()[0];
            }
        }

        3..=6 => whole_number_over(bytes, dice),
        7 => fraction_over(bytes, dice),
        8 => nudged(bytes, dice),
        9 => bytes.truncate(at),

        10 => {
            bytes.drain(run(at, bytes.len(), dice));
        }

        11 => {
            let copied = bytes[run(at, bytes.len(), dice)].to_vec();
            let copies = dice.few(COPIES_AT_MOST);

            bytes.splice(at..at, copied.repeat(copies));
        }

        12 => {
            let from = dice.below(other.len());
            let taken = other[run(from, other.len(), dice)].to_vec();

            bytes.splice(at..at, taken);
        }

        13 => {
            let from = dice.below(other.len());
            let taken = &other[run(from, other.len(), dice)];
            let over = at + taken.len().min(bytes.len() - at);

            bytes[at..over].copy_from_slice(&taken[..over - at]);
        }

        14 => {
            let from = dice.below(other.len());

            bytes.truncate(at);
            bytes.extend_from_slice(&other[from..]);
        }

        _ => {
            let over = run(at, bytes.len(), dice);
            let filling = if dice.one_in(2) { 0 } else { 0xFF };

            bytes[over].fill(filling);
        }
    }
}

fn run(at: usize, length: usize, dice: &mut Dice) -> std::ops::Range<usize> {
    let longest = (length - at).min(RUN_AT_MOST);

    if longest == 0 {
        at..at
    } else {
        at..at + dice.few(longest)
    }
}

fn placed(length: usize, width: usize, dice: &mut Dice) -> Option<usize> {
    let last = length.checked_sub(width)?;
    let at = dice.between(0, last);

    Some(if dice.one_in(4) { at } else { at & !3 })
}

fn written_over(bytes: &mut [u8], value: u64, width: usize, at: usize, dice: &mut Dice) {
    let little = value.to_le_bytes();
    let over = &mut bytes[at..at + width];

    over.copy_from_slice(&little[..width]);

    if dice.one_in(5) {
        over.reverse();
    }
}

fn whole_number_over(bytes: &mut [u8], dice: &mut Dice) {
    let width = [1, 2, 4, 4, 4, 8][dice.below(6)];
    let nudge = [0, 0, 0, 1, u64::MAX][dice.below(5)];

    let value = match dice.below(4) {
        0 => bytes.len() as u64,
        _ => WHOLE_NUMBERS[dice.below(WHOLE_NUMBERS.len())],
    };

    if let Some(at) = placed(bytes.len(), width, dice) {
        written_over(bytes, value.wrapping_add(nudge), width, at, dice);
    }
}

fn fraction_over(bytes: &mut [u8], dice: &mut Dice) {
    let fraction = FRACTIONS[dice.below(FRACTIONS.len())];

    if let Some(at) = placed(bytes.len(), size_of::<f32>(), dice) {
        bytes[at..at + size_of::<f32>()].copy_from_slice(&fraction.to_le_bytes());
    }
}

fn nudged(bytes: &mut [u8], dice: &mut Dice) {
    let Some(at) = placed(bytes.len(), size_of::<u32>(), dice) else {
        return;
    };

    let over = &mut bytes[at..at + size_of::<u32>()];
    let held = u32::from_le_bytes([over[0], over[1], over[2], over[3]]);
    let by = u32::try_from(dice.between(1, 16)).unwrap_or(1);

    let nudged = if dice.one_in(2) {
        held.wrapping_add(by)
    } else {
        held.wrapping_sub(by)
    };

    over.copy_from_slice(&nudged.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::broken;
    use crate::dice::Dice;

    #[test]
    fn whatever_is_broken_stays_within_the_most_and_is_seldom_left_whole() {
        let whole: Vec<u8> = (0..200).collect();
        let mut dice = Dice::new(3, "bytes");

        let left_whole = (0..5000)
            .map(|_| broken(&whole, &[1, 2, 3], &mut dice, 300))
            .inspect(|bytes| assert!(bytes.len() <= 300))
            .filter(|bytes| *bytes == whole)
            .count();

        assert!(left_whole < 250, "{left_whole}");
    }

    #[test]
    fn nothing_at_all_can_be_broken_too() {
        let mut dice = Dice::new(3, "nothing");

        for _ in 0..5000 {
            broken(&[], &[], &mut dice, 64);
            broken(&[1], &[], &mut dice, 64);
            broken(&[], &[1], &mut dice, 64);
        }
    }
}
