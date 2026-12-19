use laurus_color::Primaries;

fn seen_in(from: Primaries, to: Primaries, colour: [f64; 3]) -> [f64; 3] {
    from.to(to)
        .map_or(colour, |to| to * colour)
        .map(|part| part.clamp(0.0, 1.0))
}

pub fn shown(reflected: [f64; 3]) -> [f32; 3] {
    seen_in(Primaries::WORKING, Primaries::BT709, reflected).map(|part| part as f32)
}

pub fn reflecting(seen: [f32; 3]) -> [f64; 3] {
    seen_in(Primaries::BT709, Primaries::WORKING, seen.map(f64::from))
        .map(|part| (part * 1e4).round() / 1e4)
}

#[cfg(test)]
mod tests {
    use super::{reflecting, shown};

    #[test]
    fn a_colour_picked_is_the_colour_kept() {
        let picked = [0.8, 0.2, 0.05];
        let again = shown(reflecting(picked));

        for (one, other) in picked.into_iter().zip(again) {
            assert!((one - other).abs() < 1e-3, "{again:?}");
        }

        assert_eq!(reflecting([1.0; 3]), [1.0; 3]);
    }
}
