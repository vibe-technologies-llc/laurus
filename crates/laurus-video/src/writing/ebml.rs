const MOST_BYTES_OF_A_SIZE: u32 = 8;
const BITS_A_BYTE_OF_A_SIZE_HOLDS: u32 = 7;

fn told_by_an_id(id: u32) -> impl Iterator<Item = u8> {
    id.to_be_bytes().into_iter().skip_while(|byte| *byte == 0)
}

fn sized(bytes: u64) -> impl Iterator<Item = u8> {
    let count = (1..MOST_BYTES_OF_A_SIZE)
        .find(|count| bytes < (1 << (BITS_A_BYTE_OF_A_SIZE_HOLDS * count)) - 1)
        .unwrap_or(MOST_BYTES_OF_A_SIZE);

    in_as_many(bytes, count)
}

fn in_as_many(bytes: u64, count: u32) -> impl Iterator<Item = u8> {
    let marked = bytes | 1 << (BITS_A_BYTE_OF_A_SIZE_HOLDS * count);

    marked
        .to_be_bytes()
        .into_iter()
        .skip((MOST_BYTES_OF_A_SIZE - count) as usize)
}

pub fn size_in_eight_bytes(bytes: u64) -> impl Iterator<Item = u8> {
    in_as_many(bytes, MOST_BYTES_OF_A_SIZE)
}

pub fn bytes_of(id: u32, payload: &[u8]) -> Vec<u8> {
    told_by_an_id(id)
        .chain(sized(payload.len() as u64))
        .chain(payload.iter().copied())
        .collect()
}

pub fn holding<const PARTS: usize>(id: u32, parts: [Vec<u8>; PARTS]) -> Vec<u8> {
    bytes_of(id, &parts.concat())
}

pub fn count_of(id: u32, count: u64) -> Vec<u8> {
    let bytes = count.to_be_bytes();
    let empty = bytes
        .iter()
        .take_while(|byte| **byte == 0)
        .count()
        .min(bytes.len() - 1);

    bytes_of(id, &bytes[empty..])
}

pub fn count_in_eight_bytes(id: u32, count: u64) -> Vec<u8> {
    bytes_of(id, &count.to_be_bytes())
}

pub fn signed_in_eight_bytes(id: u32, count: i64) -> Vec<u8> {
    bytes_of(id, &count.to_be_bytes())
}

pub fn number_of(id: u32, number: f64) -> Vec<u8> {
    bytes_of(id, &number.to_be_bytes())
}

pub fn words_of(id: u32, words: &str) -> Vec<u8> {
    bytes_of(id, words.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::{bytes_of, count_of, size_in_eight_bytes, sized};

    #[test]
    fn a_size_takes_no_more_bytes_than_it_needs_and_never_the_one_kept_for_what_is_unknown() {
        let of = |bytes| sized(bytes).collect::<Vec<_>>();

        assert_eq!(of(0), [0x80]);
        assert_eq!(of(126), [0xfe]);
        assert_eq!(of(127), [0x40, 0x7f]);
        assert_eq!(of(16_382), [0x7f, 0xfe]);
        assert_eq!(of(16_383), [0x20, 0x3f, 0xff]);
    }

    #[test]
    fn a_size_filled_in_later_always_takes_eight_bytes() {
        assert_eq!(
            size_in_eight_bytes(5).collect::<Vec<_>>(),
            [1, 0, 0, 0, 0, 0, 0, 5]
        );
    }

    #[test]
    fn an_element_is_its_id_its_size_and_what_it_holds() {
        assert_eq!(count_of(0xd7, 1), [0xd7, 0x81, 1]);
        assert_eq!(count_of(0x4286, 0), [0x42, 0x86, 0x81, 0]);
        assert_eq!(
            count_of(0x2a_d7b1, 1_000_000),
            [0x2a, 0xd7, 0xb1, 0x83, 0x0f, 0x42, 0x40]
        );
        assert_eq!(bytes_of(0xa3, b"abc"), [0xa3, 0x83, b'a', b'b', b'c']);
    }
}
