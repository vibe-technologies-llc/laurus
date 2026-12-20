#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    side: u32,
    covered: Vec<[u8; 4]>,
}

impl Icon {
    pub const LONGEST_SIDE: u32 = 512;

    pub fn of(side: u32, covered: Vec<[u8; 4]>) -> Option<Self> {
        let is_whole = covered.len() == side as usize * side as usize;

        (is_whole && (1..=Self::LONGEST_SIDE).contains(&side)).then_some(Self { side, covered })
    }

    pub const fn side(&self) -> u32 {
        self.side
    }

    pub fn covered(&self) -> &[[u8; 4]] {
        &self.covered
    }
}

#[cfg(test)]
mod tests {
    use super::Icon;

    const CLEAR: [u8; 4] = [0; 4];

    #[test]
    fn an_icon_is_a_square_of_pixels_neither_empty_nor_too_large() {
        let of = |side: u32, pixels: usize| Icon::of(side, vec![CLEAR; pixels]);
        let past = Icon::LONGEST_SIDE + 1;

        assert!(of(16, 256).is_some_and(|icon| icon.side() == 16 && icon.covered().len() == 256));
        assert!(of(Icon::LONGEST_SIDE, 512 * 512).is_some());

        assert_eq!(of(16, 255), None);
        assert_eq!(of(0, 0), None);
        assert_eq!(of(past, past as usize * past as usize), None);
    }
}
