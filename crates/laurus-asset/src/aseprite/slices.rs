const FARTHEST_PIVOT_IN_FRAMES: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliceKey {
    pub frame: u32,
    pub pivot: Option<[i64; 2]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slice {
    pub name: String,
    pub keys: Vec<SliceKey>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slices {
    pub size: [u32; 2],
    pub each: Vec<Slice>,
}

impl Slice {
    pub fn pivot_at(&self, frame: u32) -> Option<[i64; 2]> {
        let held = self.keys.partition_point(|key| key.frame <= frame);

        self.keys[..held].last()?.pivot
    }
}

impl Slices {
    pub fn named(&self, name: &str) -> Option<&Slice> {
        self.each.iter().find(|slice| slice.name == name)
    }

    pub fn pivot(&self, name: &str, frame: u32) -> Option<[f32; 2]> {
        let [across, down] = self.named(name)?.pivot_at(frame)?;
        let [wide, high] = self.size.map(|side| side.max(1) as f32);

        let shares = [across as f32 / wide, 1.0 - down as f32 / high];

        Some(shares.map(|share| share.clamp(-FARTHEST_PIVOT_IN_FRAMES, FARTHEST_PIVOT_IN_FRAMES)))
    }
}
