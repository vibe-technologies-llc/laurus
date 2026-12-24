use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
};

const CELLS_ALONG_A_PATCH: u32 = 16;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Patches {
    whole: u64,
    of: BTreeMap<[u32; 2], u64>,
    changes: u64,
}

fn patches_over(least: [u32; 2], most: [u32; 2]) -> impl Iterator<Item = [u32; 2]> {
    let [across, down] =
        [0, 1].map(|axis| least[axis] / CELLS_ALONG_A_PATCH..=most[axis] / CELLS_ALONG_A_PATCH);

    down.flat_map(move |down| across.clone().map(move |across| [across, down]))
}

impl Patches {
    pub fn turned_whole(&mut self) {
        self.changes += 1;
        self.whole = self.changes;
        self.of.clear();
    }

    pub fn turned_within(&mut self, least: [u32; 2], most: [u32; 2]) {
        self.changes += 1;

        for patch in patches_over(least, most) {
            self.of.insert(patch, self.changes);
        }
    }

    pub fn sign(&self, least: [u32; 2], most: [u32; 2], hasher: &mut impl Hasher) {
        self.whole.hash(hasher);

        for patch in patches_over(least, most) {
            self.of.get(&patch).hash(hasher);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{DefaultHasher, Hasher};

    use super::Patches;

    fn signed(patches: &Patches, at: [u32; 2]) -> u64 {
        let mut hasher = DefaultHasher::new();

        patches.sign(at, at.map(|cell| cell + 15), &mut hasher);
        hasher.finish()
    }

    #[test]
    fn what_turns_in_one_place_is_signed_anew_there_and_nowhere_else() {
        let mut patches = Patches::default();

        let before = [[0, 0], [100, 40]].map(|at| signed(&patches, at));

        patches.turned_within([110, 50], [112, 50]);

        let after = [[0, 0], [100, 40]].map(|at| signed(&patches, at));

        patches.turned_whole();

        let at_last = [[0, 0], [100, 40]].map(|at| signed(&patches, at));

        assert_eq!(before[0], after[0]);
        assert_ne!(before[1], after[1]);
        assert!((0..2).all(|at| at_last[at] != after[at]));
    }
}
