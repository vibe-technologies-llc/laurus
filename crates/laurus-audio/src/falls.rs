const SHARE_OF_THE_WAY_BEFORE_IT_EASES: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Falls {
    Naturally { carries: f32 },
    Evenly { across: f32, carries: f32 },
}

impl Falls {
    pub fn gain_at(self, metres: f32) -> f32 {
        match self {
            Self::Naturally { .. } => self.kept_at(metres) / metres.max(f32::MIN_POSITIVE),
            Self::Evenly { .. } => self.kept_at(metres),
        }
    }

    pub fn kept_at(self, metres: f32) -> f32 {
        match self {
            Self::Naturally { carries } => {
                let left =
                    left_of_the_way(metres, carries * SHARE_OF_THE_WAY_BEFORE_IT_EASES, carries);

                left * left * (3.0 - 2.0 * left)
            }

            Self::Evenly { across, carries } => {
                let whole = across.min(carries * SHARE_OF_THE_WAY_BEFORE_IT_EASES);

                left_of_the_way(metres, whole, carries)
            }
        }
    }
}

fn left_of_the_way(metres: f32, from: f32, carries: f32) -> f32 {
    if metres >= carries {
        return 0.0;
    }

    ((carries - metres) / (carries - from)).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::Falls;

    const NATURALLY: Falls = Falls::Naturally { carries: 100.0 };
    const EVENLY: Falls = Falls::Evenly {
        across: 10.0,
        carries: 110.0,
    };

    #[test]
    fn a_natural_fall_is_the_inverse_of_the_way_until_it_eases_over_the_last_fifth() {
        for metres in [1.0, 2.0, 40.0, 80.0] {
            assert!((NATURALLY.gain_at(metres) - 1.0 / metres).abs() < 1e-7);
        }

        assert!((NATURALLY.gain_at(90.0) - 0.5 / 90.0).abs() < 1e-7);
        assert!(NATURALLY.gain_at(99.99) < 1e-6);
        assert!(NATURALLY.gain_at(100.0) == 0.0 && NATURALLY.gain_at(1000.0) == 0.0);
    }

    #[test]
    fn an_even_fall_is_whole_as_far_as_across_and_straight_to_nothing() {
        assert!((EVENLY.gain_at(1.0) - 1.0).abs() < 1e-7);
        assert!((EVENLY.gain_at(10.0) - 1.0).abs() < 1e-7);
        assert!((EVENLY.gain_at(35.0) - 0.75).abs() < 1e-7);
        assert!((EVENLY.gain_at(60.0) - 0.5).abs() < 1e-7);
        assert!(EVENLY.gain_at(110.0) == 0.0 && EVENLY.gain_at(200.0) == 0.0);
    }

    #[test]
    fn neither_fall_jumps_anywhere_along_its_way() {
        let wide = Falls::Evenly {
            across: 50.0,
            carries: 10.0,
        };

        for falls in [NATURALLY, EVENLY, wide] {
            let kept: Vec<f32> = (0..12_000)
                .map(|step| falls.kept_at(step as f32 * 0.01))
                .collect();

            assert!(kept.windows(2).all(|two| (two[0] - two[1]).abs() < 0.01));
        }
    }
}
