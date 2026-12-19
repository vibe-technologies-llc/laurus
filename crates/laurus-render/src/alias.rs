#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub share: f32,
    pub chance: f32,
    pub otherwise: u32,
}

pub fn picks(weights: &[f32]) -> Vec<Pick> {
    let sum: f64 = weights.iter().map(|weight| f64::from(*weight)).sum();

    if sum <= 0.0 || !sum.is_finite() {
        return Vec::new();
    }

    let count = weights.len() as f64;
    let mut scaled: Vec<f64> = weights
        .iter()
        .map(|weight| f64::from(*weight) / sum * count)
        .collect();
    let mut picks: Vec<Pick> = (0..)
        .zip(weights)
        .map(|(index, weight)| Pick {
            share: (f64::from(*weight) / sum) as f32,
            chance: 1.0,
            otherwise: index,
        })
        .collect();
    let (mut poor, mut rich): (Vec<usize>, Vec<usize>) =
        (0..weights.len()).partition(|index| scaled[*index] < 1.0);

    while let (Some(lacking), Some(giving)) = (poor.pop(), rich.last().copied()) {
        picks[lacking].chance = scaled[lacking] as f32;
        picks[lacking].otherwise = giving as u32;
        scaled[giving] -= 1.0 - scaled[lacking];

        if scaled[giving] < 1.0 {
            rich.pop();
            poor.push(giving);
        }
    }

    picks
}

#[cfg(test)]
mod tests {
    use super::picks;

    #[test]
    fn each_is_picked_as_often_as_its_weight_says() {
        let weights = [3.0, 0.0, 1.0, 12.5, 0.25, 7.0, 1.0];
        let sum: f32 = weights.iter().sum();
        let picks = picks(&weights);
        let mut often = vec![0.0; weights.len()];

        for (index, pick) in picks.iter().enumerate() {
            often[index] += pick.chance / weights.len() as f32;
            often[pick.otherwise as usize] += (1.0 - pick.chance) / weights.len() as f32;
        }

        for (index, weight) in weights.iter().enumerate() {
            assert!((often[index] - weight / sum).abs() < 1e-6, "{often:?}");
            assert!((picks[index].share - weight / sum).abs() < 1e-6);
        }
    }

    #[test]
    fn nothing_is_picked_from_what_weighs_nothing() {
        assert!(picks(&[]).is_empty());
        assert!(picks(&[0.0, 0.0]).is_empty());
        assert!(picks(&[f32::INFINITY]).is_empty());
    }
}
