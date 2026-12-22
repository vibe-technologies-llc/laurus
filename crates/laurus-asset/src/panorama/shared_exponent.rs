const BITS_OF_A_PART: i32 = 9;
const BIAS: i32 = 15;
const STEPS: f32 = 512.0;
const MOST: f32 = 65_408.0;

pub fn packed(light: [f32; 3]) -> [u8; 4] {
    let [red, green, blue] = light.map(|part| part.clamp(0.0, MOST));

    let brightest = red.max(green).max(blue);

    let two_to = |exponent: i32| 2.0_f32.powi(exponent);
    let held_by = |exponent: i32| two_to(exponent - BIAS - BITS_OF_A_PART);
    let above = if brightest > 0.0 {
        brightest.log2().floor() as i32 + 1
    } else {
        -BIAS
    };

    let mut exponent = (above + BIAS).max(0);

    if (brightest / held_by(exponent)).round() >= STEPS {
        exponent += 1;
    }

    let part = |part: f32| (part / held_by(exponent)).round().min(STEPS - 1.0) as u32;
    let bits = part(red) | part(green) << 9 | part(blue) << 18 | (exponent as u32) << 27;

    bits.to_le_bytes()
}

#[cfg(test)]
pub fn unpacked(bytes: [u8; 4]) -> [f32; 3] {
    let bits = u32::from_le_bytes(bytes);
    let step = 2.0_f32.powi((bits >> 27) as i32 - BIAS - BITS_OF_A_PART);

    [bits & 511, bits >> 9 & 511, bits >> 18 & 511].map(|part| part as f32 * step)
}

#[cfg(test)]
mod tests {
    use super::{MOST, packed, unpacked};

    #[test]
    fn light_is_kept_to_a_part_in_five_hundred_of_its_brightest() {
        for light in [
            [1.0, 0.5, 0.25],
            [0.0, 0.0, 3e-5],
            [511.7, 2.0, 60.0],
            [1023.9, 1.0, 1.0],
            [60_000.0, 30_000.0, 0.0],
            [0.999_999, 0.1, 0.0],
        ] {
            let brightest = light.into_iter().fold(0.0, f32::max);
            let found = unpacked(packed(light));

            for (found, light) in found.into_iter().zip(light) {
                assert!(
                    (found - light).abs() <= brightest / 500.0,
                    "{found} {light}"
                );
            }
        }
    }

    #[test]
    fn darkness_is_kept_dark_and_what_is_too_bright_as_bright_as_can_be() {
        assert_eq!(unpacked(packed([0.0; 3])), [0.0; 3]);
        assert_eq!(unpacked(packed([1e9, 0.0, 0.0])), [MOST, 0.0, 0.0]);
    }
}
