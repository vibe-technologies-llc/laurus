use std::collections::{BTreeMap, BTreeSet};

const MAGIC: u32 = 0x0723_0203;
const WORDS_OF_THE_HEADER: usize = 5;
const OP_ENTRY_POINT: u32 = 15;
const OP_EXECUTION_MODE: u32 = 16;
const LOCAL_SIZE: u32 = 17;
const OP_DECORATE: u32 = 71;
const BINDING: u32 = 33;
const DESCRIPTOR_SET: u32 = 34;
const WORDS_BEFORE_AN_ENTRY_NAME: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryPoint {
    pub model: u32,
    pub name: String,
    pub group: Option<[u32; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    pub set: u32,
    pub binding: u32,
}

struct Sized {
    entry: u32,
    group: [u32; 3],
}

pub fn words(bytes: &[u8]) -> Option<Vec<u32>> {
    let (whole, rest) = bytes.as_chunks::<4>();
    let words: Vec<u32> = whole.iter().copied().map(u32::from_le_bytes).collect();

    (rest.is_empty() && words.len() >= WORDS_OF_THE_HEADER && words[0] == MAGIC).then_some(words)
}

fn name(packed: &[u32]) -> Option<String> {
    let bytes: Vec<u8> = packed
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .take_while(|byte| *byte != 0)
        .collect();

    (bytes.len() < packed.len() * 4)
        .then(|| String::from_utf8(bytes).ok())
        .flatten()
}

fn sized(instruction: &[u32]) -> Option<Sized> {
    match *instruction {
        [_, entry, LOCAL_SIZE, x, y, z] => Some(Sized {
            entry,
            group: [x, y, z],
        }),
        _ => None,
    }
}

fn instructions(words: &[u32]) -> Option<Vec<(u32, &[u32])>> {
    let mut instructions = Vec::new();
    let mut rest = words.get(WORDS_OF_THE_HEADER..)?;

    while let Some(first) = rest.first() {
        let length = (first >> 16) as usize;
        let instruction = rest.get(..length).filter(|_| length > 0)?;

        instructions.push((first & 0xffff, instruction));
        rest = &rest[length..];
    }

    Some(instructions)
}

pub fn slots(words: &[u32]) -> Option<BTreeSet<Slot>> {
    let mut sets = BTreeMap::new();
    let mut bindings = BTreeMap::new();

    for (opcode, instruction) in instructions(words)? {
        match *instruction {
            [_, of, DESCRIPTOR_SET, set] if opcode == OP_DECORATE => {
                sets.insert(of, set);
            }

            [_, of, BINDING, binding] if opcode == OP_DECORATE => {
                bindings.insert(of, binding);
            }

            _ => {}
        }
    }

    Some(
        bindings
            .into_iter()
            .filter_map(|(of, binding)| sets.get(&of).map(|set| Slot { set: *set, binding }))
            .collect(),
    )
}

pub fn entry_points(words: &[u32]) -> Option<Vec<EntryPoint>> {
    let mut entries = Vec::new();
    let mut groups = Vec::new();

    for (opcode, instruction) in instructions(words)? {
        match opcode {
            OP_ENTRY_POINT => entries.push((
                *instruction.get(2)?,
                EntryPoint {
                    model: *instruction.get(1)?,
                    name: name(instruction.get(WORDS_BEFORE_AN_ENTRY_NAME..)?)?,
                    group: None,
                },
            )),
            OP_EXECUTION_MODE => groups.extend(sized(instruction)),
            _ => {}
        }
    }

    Some(
        entries
            .into_iter()
            .map(|(id, entry)| EntryPoint {
                group: groups
                    .iter()
                    .find(|sized| sized.entry == id)
                    .map(|sized| sized.group),
                ..entry
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        BINDING, DESCRIPTOR_SET, EntryPoint, LOCAL_SIZE, MAGIC, OP_DECORATE, OP_ENTRY_POINT,
        OP_EXECUTION_MODE, Slot, entry_points, slots, words,
    };

    const HEADER: [u32; 5] = [MAGIC, 0x0001_0600, 0, 8, 0];

    fn packed(name: &str) -> Vec<u32> {
        let mut bytes = name.as_bytes().to_vec();

        bytes.push(0);
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect()
    }

    fn entry(model: u32, name: &str, interface: &[u32]) -> Vec<u32> {
        let name = packed(name);
        let length = 3 + name.len() + interface.len();
        let mut instruction = vec![
            (u32::try_from(length).expect("a short instruction") << 16) | OP_ENTRY_POINT,
            model,
            1,
        ];

        instruction.extend(name);
        instruction.extend(interface);
        instruction
    }

    #[test]
    fn bytes_that_do_not_open_with_the_magic_number_are_not_spirv() {
        assert_eq!(words(&[0; 20]), None);
        assert_eq!(words(&[]), None);
    }

    #[test]
    fn bytes_that_do_not_fill_whole_words_are_not_spirv() {
        let mut bytes: Vec<u8> = HEADER.iter().flat_map(|word| word.to_le_bytes()).collect();

        assert_eq!(words(&bytes), Some(HEADER.to_vec()));

        bytes.push(0);

        assert_eq!(words(&bytes), None);
    }

    #[test]
    fn every_entry_point_is_read_with_its_model_and_name() {
        let mut module = HEADER.to_vec();

        module.extend([(2 << 16) | 17, 1]);
        module.extend(entry(0, "vertexMain", &[5, 6]));
        module.extend(entry(4, "fragmentMain", &[]));
        module.extend(entry(5313, "abc", &[7]));
        module.extend([(1 << 16) | 253]);

        assert_eq!(
            entry_points(&module),
            Some(vec![
                EntryPoint {
                    model: 0,
                    name: "vertexMain".to_owned(),
                    group: None,
                },
                EntryPoint {
                    model: 4,
                    name: "fragmentMain".to_owned(),
                    group: None,
                },
                EntryPoint {
                    model: 5313,
                    name: "abc".to_owned(),
                    group: None,
                },
            ])
        );
    }

    #[test]
    fn a_group_size_belongs_to_the_entry_point_it_names() {
        let mut other = entry(5, "other", &[]);
        let mut module = HEADER.to_vec();

        other[2] = 2;
        module.extend(other);
        module.extend(entry(5, "computeMain", &[]));
        module.extend([(6 << 16) | OP_EXECUTION_MODE, 1, LOCAL_SIZE, 8, 4, 1]);

        let groups: Vec<_> = entry_points(&module)
            .expect("entry points")
            .into_iter()
            .map(|entry| entry.group)
            .collect();

        assert_eq!(groups, [None, Some([8, 4, 1])]);
    }

    #[test]
    fn a_slot_is_read_where_a_variable_carries_both_its_set_and_its_binding() {
        let decorated = |of, with, value| [(4 << 16) | OP_DECORATE, of, with, value];
        let mut module = HEADER.to_vec();

        module.extend(decorated(7, BINDING, 3));
        module.extend(decorated(9, BINDING, 5));
        module.extend(decorated(7, DESCRIPTOR_SET, 1));

        assert_eq!(
            slots(&module),
            Some(BTreeSet::from([Slot { set: 1, binding: 3 }]))
        );
    }

    #[test]
    fn an_instruction_that_claims_more_words_than_there_are_is_refused() {
        let mut module = HEADER.to_vec();

        module.extend([(9 << 16) | OP_ENTRY_POINT, 0, 1]);

        assert_eq!(entry_points(&module), None);
    }

    #[test]
    fn an_instruction_of_no_words_is_refused_and_does_not_loop_for_ever() {
        let mut module = HEADER.to_vec();

        module.extend([OP_ENTRY_POINT, 0, 1]);

        assert_eq!(entry_points(&module), None);
    }

    #[test]
    fn a_name_that_never_ends_is_refused() {
        let mut module = HEADER.to_vec();

        module.extend([
            (4 << 16) | OP_ENTRY_POINT,
            0,
            1,
            u32::from_le_bytes(*b"abcd"),
        ]);

        assert_eq!(entry_points(&module), None);
    }
}
