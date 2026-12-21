const MOST_A_HALF_HOLDS: f32 = 65_504.0;
const BITS_A_HALF_DROPS: u32 = 13;
const SMALLEST_NORMAL_HALF: f32 = 6.103_515_6e-5;
const BIAS_BETWEEN_THE_TWO: u32 = (127 - 15) << 23;

pub fn half_of(value: f32) -> u16 {
    let value = if value.is_nan() {
        0.0
    } else {
        value.clamp(-MOST_A_HALF_HOLDS, MOST_A_HALF_HOLDS)
    };
    let sign = ((value.to_bits() >> 16) & 0x8000) as u16;
    let far = value.abs();

    if far < SMALLEST_NORMAL_HALF {
        let steps = (far * (1u32 << 24) as f32).round_ties_even() as u16;

        return sign | steps;
    }

    let bits = far.to_bits() - BIAS_BETWEEN_THE_TWO;
    let dropped = bits & ((1 << BITS_A_HALF_DROPS) - 1);
    let kept = bits >> BITS_A_HALF_DROPS;
    let halfway = 1 << (BITS_A_HALF_DROPS - 1);

    let rounded = if dropped > halfway || dropped == halfway && kept & 1 == 1 {
        kept + 1
    } else {
        kept
    };

    sign | rounded as u16
}

#[cfg(test)]
mod tests {
    use super::half_of;

    #[test]
    fn a_half_is_the_nearest_one_and_ties_go_to_the_even() {
        assert_eq!(half_of(0.0), 0x0000);
        assert_eq!(half_of(-0.0), 0x8000);
        assert_eq!(half_of(1.0), 0x3c00);
        assert_eq!(half_of(-2.0), 0xc000);
        assert_eq!(half_of(0.333_333_34), 0x3555);
        assert_eq!(half_of(65_504.0), 0x7bff);
        assert_eq!(half_of(1.0 + 1.0 / 2048.0), 0x3c00);
        assert_eq!(half_of(1.0 + 3.0 / 2048.0), 0x3c02);
        assert_eq!(half_of(5.960_464_5e-8), 0x0001);
        assert_eq!(half_of(6.097_555e-5), 0x03ff);
    }

    #[test]
    fn what_a_half_cannot_hold_is_held_to_its_most_and_nothing_is_no_number() {
        assert_eq!(half_of(1e9), 0x7bff);
        assert_eq!(half_of(f32::NEG_INFINITY), 0xfbff);
        assert_eq!(half_of(f32::NAN), 0x0000);
    }
}
