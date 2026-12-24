use crate::geometry::Size;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointerPicture {
    size: Size,
    covered: Vec<[u8; 4]>,
    points: [u32; 2],
    hot: [u32; 2],
}

impl PointerPicture {
    pub const LONGEST_SIDE: u32 = 1024;
    pub const MOST_POINTS: u32 = 256;

    pub fn of(size: Size, covered: Vec<[u8; 4]>, points: [u32; 2], hot: [u32; 2]) -> Option<Self> {
        let sides = [size.width, size.height];

        let is_whole = covered.len() == size.width as usize * size.height as usize;
        let is_of_a_size = sides
            .iter()
            .all(|side| (1..=Self::LONGEST_SIDE).contains(side))
            && points
                .iter()
                .all(|side| (1..=Self::MOST_POINTS).contains(side));
        let points_within = hot[0] < points[0] && hot[1] < points[1];

        (is_whole && is_of_a_size && points_within).then_some(Self {
            size,
            covered,
            points,
            hot,
        })
    }

    pub const fn size(&self) -> Size {
        self.size
    }

    pub fn covered(&self) -> &[[u8; 4]] {
        &self.covered
    }

    pub const fn points(&self) -> [u32; 2] {
        self.points
    }

    pub const fn hot(&self) -> [u32; 2] {
        self.hot
    }
}

#[cfg(test)]
mod tests {
    use super::PointerPicture;
    use crate::geometry::Size;

    const CLEAR: [u8; 4] = [0; 4];

    #[test]
    fn a_picture_of_a_pointer_is_whole_neither_empty_nor_too_large_and_points_within_itself() {
        let of = |[width, height]: [u32; 2], pixels: usize, points, hot| {
            PointerPicture::of(Size { width, height }, vec![CLEAR; pixels], points, hot).is_some()
        };
        let past = PointerPicture::LONGEST_SIDE + 1;

        assert!(of([48, 32], 48 * 32, [24, 16], [23, 15]));

        assert!(!of([48, 32], 48 * 31, [24, 16], [0, 0]));
        assert!(!of([0, 0], 0, [1, 1], [0, 0]));
        assert!(!of([past, 1], past as usize, [1, 1], [0, 0]));
        assert!(!of([1, 1], 1, [0, 1], [0, 0]));
        assert!(!of([1, 1], 1, [PointerPicture::MOST_POINTS + 1, 1], [0, 0]));
        assert!(!of([48, 32], 48 * 32, [24, 16], [24, 0]));
    }
}
