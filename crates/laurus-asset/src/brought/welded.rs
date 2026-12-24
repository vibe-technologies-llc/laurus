const NONE: u32 = u32::MAX;
const TIMES_AS_WIDE_AS_FULL: usize = 4;
const MOST_COMPARED: usize = 64;

pub enum Numbered {
    Widely { first: u32, numbers: Vec<u32> },
    Sparsely(Vec<u32>),
}

pub struct Welded<K> {
    numbered: Numbered,
    first: Vec<u32>,
    next: Vec<u32>,
    pub corners: Vec<K>,
}

impl Numbered {
    pub fn over(places: impl Iterator<Item = u32> + Clone) -> Self {
        let (least, most, count) = places
            .clone()
            .fold((u32::MAX, 0, 0_usize), |(least, most, count), place| {
                (least.min(place), most.max(place), count + 1)
            });

        let width = most.saturating_sub(least) as usize + 1;

        if width <= count.saturating_mul(TIMES_AS_WIDE_AS_FULL) {
            let mut numbers = vec![0; width];
            let mut next = 0;

            for place in places.clone() {
                numbers[(place - least) as usize] = 1;
            }

            for number in &mut numbers {
                let is_used = *number == 1;

                *number = next;
                next += u32::from(is_used);
            }

            return Self::Widely {
                first: least,
                numbers,
            };
        }

        let mut sorted: Vec<u32> = places.collect();

        sorted.sort_unstable();
        sorted.dedup();

        Self::Sparsely(sorted)
    }

    pub fn of(&self, place: u32) -> u32 {
        match self {
            Self::Widely { first, numbers } => numbers[(place - first) as usize],
            Self::Sparsely(sorted) => sorted.binary_search(&place).unwrap_or(0) as u32,
        }
    }

    pub fn count(&self) -> usize {
        match self {
            Self::Widely { numbers, .. } => numbers.last().map_or(0, |last| *last as usize + 1),
            Self::Sparsely(sorted) => sorted.len(),
        }
    }
}

impl<K: Copy + PartialEq> Welded<K> {
    pub fn over(places: impl Iterator<Item = u32> + Clone) -> Self {
        let numbered = Numbered::over(places);

        Self {
            first: vec![NONE; numbered.count()],
            next: Vec::new(),
            corners: Vec::new(),
            numbered,
        }
    }

    pub fn corner(&mut self, place: u32, corner: K) -> u32 {
        let number = self.numbered.of(place) as usize;
        let mut at = self.first[number];
        let mut compared = 0;

        while at != NONE && compared < MOST_COMPARED {
            if self.corners[at as usize] == corner {
                return at;
            }

            at = self.next[at as usize];
            compared += 1;
        }

        let made = self.corners.len() as u32;

        self.next.push(self.first[number]);
        self.first[number] = made;
        self.corners.push(corner);

        made
    }
}
