pub const BYTES_OF_A_HOLD: usize = 16;

const WHOLE: f32 = u16::MAX as f32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub joints: [u16; 4],
    pub shares: [f32; 4],
}

impl Hold {
    pub const FIRST: Self = Self {
        joints: [0; 4],
        shares: [1.0, 0.0, 0.0, 0.0],
    };

    pub fn strongest(of: impl IntoIterator<Item = (u16, f32)>) -> Self {
        let mut pulls: Vec<(u16, f32)> = of
            .into_iter()
            .filter(|(_, share)| share.is_finite() && *share > 0.0)
            .collect();

        pulls.sort_by(|(_, one), (_, other)| other.total_cmp(one));
        pulls.truncate(4);

        let whole: f32 = pulls.iter().map(|(_, share)| share).sum();

        if whole <= 0.0 || !whole.is_finite() {
            return Self::FIRST;
        }

        let mut hold = Self {
            joints: [0; 4],
            shares: [0.0; 4],
        };

        for (index, (joint, share)) in pulls.into_iter().enumerate() {
            hold.joints[index] = joint;
            hold.shares[index] = share / whole;
        }

        hold
    }

    pub fn packed(&self) -> [u8; BYTES_OF_A_HOLD] {
        let mut steps = self
            .shares
            .map(|share| (share.clamp(0.0, 1.0) * WHOLE).round() as u16);

        let others: u32 = steps[1..].iter().map(|step| u32::from(*step)).sum();

        steps[0] = u32::from(u16::MAX).saturating_sub(others) as u16;

        let mut bytes = [0; BYTES_OF_A_HOLD];

        for (into, part) in bytes
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(self.joints.into_iter().chain(steps))
        {
            *into = part.to_le_bytes();
        }

        bytes
    }

    pub fn unpacked(bytes: &[u8; BYTES_OF_A_HOLD]) -> Self {
        let part = |index: usize| u16::from_le_bytes([bytes[index * 2], bytes[index * 2 + 1]]);

        Self {
            joints: [0, 1, 2, 3].map(part),
            shares: [4, 5, 6, 7].map(|index| f32::from(part(index)) / WHOLE),
        }
    }

    pub fn pulls(&self) -> impl Iterator<Item = (u16, f32)> {
        self.joints
            .into_iter()
            .zip(self.shares)
            .filter(|(_, share)| *share > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Hold;

    #[test]
    fn the_four_that_pull_hardest_are_kept_and_share_the_whole_between_them() {
        let hold = Hold::strongest([
            (9, 0.05),
            (1, 0.4),
            (2, 0.0),
            (3, 0.2),
            (4, f32::NAN),
            (5, 0.1),
            (6, 0.3),
        ]);

        assert_eq!(hold.joints, [1, 6, 3, 5]);
        assert!((hold.shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!((hold.shares[0] - 0.4).abs() < 1e-6);
    }

    #[test]
    fn what_nothing_pulls_is_held_by_the_first_joint() {
        assert_eq!(Hold::strongest([]), Hold::FIRST);
        assert_eq!(Hold::strongest([(3, 0.0), (4, -1.0)]), Hold::FIRST);
    }

    #[test]
    fn shares_come_back_and_still_make_a_whole() {
        for shares in [
            [1.0, 0.0, 0.0, 0.0],
            [0.5, 0.5, 0.0, 0.0],
            [0.34, 0.33, 0.33, 0.0],
            [0.25, 0.25, 0.25, 0.25],
        ] {
            let hold = Hold {
                joints: [7, 300, 2, 65535],
                shares,
            };

            let back = Hold::unpacked(&hold.packed());

            assert_eq!(back.joints, hold.joints);
            assert!((back.shares.iter().sum::<f32>() - 1.0).abs() < 1e-6);
            assert!(
                back.shares
                    .iter()
                    .zip(shares)
                    .all(|(back, share)| (back - share).abs() < 1e-4)
            );
        }
    }
}
