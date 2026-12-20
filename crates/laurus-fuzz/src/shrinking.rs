use std::time::{Duration, Instant};

const SIMPLEST: [u8; 2] = [0, b'a'];

pub fn shrunk(
    broken: Vec<u8>,
    within: Duration,
    mut still_fails: impl FnMut(&[u8]) -> bool,
) -> Vec<u8> {
    let until = Instant::now() + within;
    let mut smallest = broken;

    loop {
        let before = smallest.clone();

        shortened(&mut smallest, until, &mut still_fails);
        simplified(&mut smallest, until, &mut still_fails);

        if smallest == before || Instant::now() >= until {
            return smallest;
        }
    }
}

fn shortened(smallest: &mut Vec<u8>, until: Instant, still_fails: &mut impl FnMut(&[u8]) -> bool) {
    let mut width = smallest.len().div_ceil(2);

    while width > 0 {
        let mut at = 0;

        while at < smallest.len() {
            if Instant::now() >= until {
                return;
            }

            let cut = (at + width).min(smallest.len());
            let without = [&smallest[..at], &smallest[cut..]].concat();

            if still_fails(&without) {
                *smallest = without;
            } else {
                at += width;
            }
        }

        width /= 2;
    }
}

fn simplified(smallest: &mut Vec<u8>, until: Instant, still_fails: &mut impl FnMut(&[u8]) -> bool) {
    for at in 0..smallest.len() {
        for simple in SIMPLEST {
            if Instant::now() >= until {
                return;
            }

            if SIMPLEST.contains(&smallest[at]) {
                break;
            }

            let mut simpler = smallest.clone();

            simpler[at] = simple;

            if still_fails(&simpler) {
                *smallest = simpler;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::shrunk;

    const LONG_ENOUGH: Duration = Duration::from_secs(30);

    #[test]
    fn what_breaks_is_cut_down_to_what_it_takes() {
        let broken: Vec<u8> = (0..=255).cycle().take(3000).collect();

        let smallest = shrunk(broken, LONG_ENOUGH, |bytes| {
            bytes.contains(&200) && bytes.contains(&17)
        });

        assert_eq!(smallest, [200, 17]);
    }

    #[test]
    fn bytes_that_do_not_matter_are_made_plain() {
        let smallest = shrunk(vec![9; 6], LONG_ENOUGH, |bytes| bytes.len() >= 6);

        assert_eq!(smallest, [0; 6]);
    }

    #[test]
    fn what_only_breaks_whole_is_left_as_it_is() {
        let whole = vec![3, 1, 2];

        let smallest = shrunk(whole.clone(), LONG_ENOUGH, |bytes| bytes == [3, 1, 2]);

        assert_eq!(smallest, whole);
    }

    #[test]
    fn no_time_is_no_try() {
        let smallest = shrunk(vec![1, 2], Duration::ZERO, |_| panic!("tried"));

        assert_eq!(smallest, [1, 2]);
    }
}
