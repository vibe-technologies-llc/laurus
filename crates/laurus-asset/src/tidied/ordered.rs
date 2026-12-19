const REMEMBERED: usize = 16;

pub struct Renumbered {
    numbers: Vec<Option<u32>>,
    met: Vec<u32>,
}

struct Around {
    first: Vec<u32>,
    triangles: Vec<u32>,
}

struct Remembers {
    asked_at: Vec<u64>,
    now: u64,
}

impl Renumbered {
    pub fn among(corners: usize) -> Self {
        Self {
            numbers: vec![None; corners],
            met: Vec::new(),
        }
    }

    pub fn forgets(&mut self) {
        for corner in self.met.drain(..) {
            self.numbers[corner as usize] = None;
        }
    }

    pub fn of(&mut self, corner: u32) -> u32 {
        *self.numbers[corner as usize].get_or_insert_with(|| {
            self.met.push(corner);

            self.met.len() as u32 - 1
        })
    }

    pub fn met(&self) -> &[u32] {
        &self.met
    }
}

impl Around {
    fn each_corner(triangles: &[[u32; 3]], corners: usize) -> Self {
        let mut first = vec![0; corners + 1];

        for corner in triangles.iter().flatten() {
            first[*corner as usize + 1] += 1;
        }

        for corner in 0..corners {
            first[corner + 1] += first[corner];
        }

        let mut next = first.clone();
        let mut around = vec![0; triangles.len() * 3];

        for (triangle, number) in triangles.iter().zip(0..) {
            for corner in triangle {
                let next = &mut next[*corner as usize];

                around[*next as usize] = number;
                *next += 1;
            }
        }

        Self {
            first,
            triangles: around,
        }
    }

    fn of(&self, corner: u32) -> &[u32] {
        let corner = corner as usize;

        &self.triangles[self.first[corner] as usize..self.first[corner + 1] as usize]
    }

    fn how_many(&self) -> Vec<u32> {
        self.first
            .windows(2)
            .map(|reach| reach[1] - reach[0])
            .collect()
    }
}

impl Remembers {
    fn nothing_of(corners: usize) -> Self {
        Self {
            asked_at: vec![0; corners],
            now: REMEMBERED as u64 + 1,
        }
    }

    fn since(&self, corner: u32) -> u64 {
        self.now - self.asked_at[corner as usize]
    }

    fn is_asked(&mut self, corner: u32) -> bool {
        let is_missed = self.since(corner) > REMEMBERED as u64;

        if is_missed {
            self.asked_at[corner as usize] = self.now;
            self.now += 1;
        }

        is_missed
    }
}

pub fn misses(indices: &[u32], corners: usize) -> u64 {
    let mut cache = Remembers::nothing_of(corners);

    indices
        .iter()
        .map(|corner| u64::from(cache.is_asked(*corner)))
        .sum()
}

pub fn for_the_cache(triangles: &[[u32; 3]], corners: usize) -> Vec<[u32; 3]> {
    let around = Around::each_corner(triangles, corners);
    let mut left = around.how_many();
    let mut cache = Remembers::nothing_of(corners);
    let mut is_laid = vec![false; triangles.len()];
    let mut laid = Vec::with_capacity(triangles.len());
    let mut lately = Vec::new();
    let mut untouched = 0..corners as u32;

    let mut turns_about = untouched.next();

    while let Some(centre) = turns_about {
        let begins = laid.len();

        for number in around.of(centre) {
            let number = *number as usize;

            if std::mem::replace(&mut is_laid[number], true) {
                continue;
            }

            for corner in triangles[number] {
                cache.is_asked(corner);
                left[corner as usize] -= 1;
            }

            lately.extend(triangles[number]);
            laid.push(triangles[number]);
        }

        let stays_remembered = |corner: u32| {
            let asked_while_turning = 2 * u64::from(left[corner as usize]);
            let since = cache.since(corner);

            if since + asked_while_turning <= REMEMBERED as u64 {
                since
            } else {
                0
            }
        };

        let mut beside: Option<(u64, u32)> = None;

        for corner in laid[begins..].iter().flatten() {
            let stays = stays_remembered(*corner);

            if left[*corner as usize] > 0 && beside.is_none_or(|(most, _)| stays > most) {
                beside = Some((stays, *corner));
            }
        }

        turns_about = beside.map(|(_, corner)| corner).or_else(|| {
            while let Some(corner) = lately.pop() {
                if left[corner as usize] > 0 {
                    return Some(corner);
                }
            }

            untouched.find(|corner| left[*corner as usize] > 0)
        });
    }

    laid
}
