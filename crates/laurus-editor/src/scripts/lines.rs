const MOST_COMPARED: usize = 1 << 20;

pub fn place_of(text: &str, typed: &str) -> Option<usize> {
    let mut parts = typed.trim().split(':');

    let line: usize = parts.next()?.trim().parse().ok()?;
    let column: usize = match parts.next() {
        Some(column) => column.trim().parse().ok()?,
        None => 1,
    };

    if parts.next().is_some() {
        return None;
    }

    let begins = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .filter(|at| *at < text.len() || text.is_empty())
        .take(line.max(1))
        .last()
        .unwrap_or(0);
    let held = text[begins..].split('\n').next().unwrap_or_default();
    let along = held
        .char_indices()
        .nth(column.saturating_sub(1))
        .map_or(held.len(), |(at, _)| at);

    Some(begins + along)
}

fn along(before: &[&str], after: &[&str]) -> Vec<Option<usize>> {
    let [deep, wide] = [before.len(), after.len()];

    if deep * wide > MOST_COMPARED {
        return vec![None; deep];
    }

    let row = wide + 1;
    let mut alike = vec![0_u32; (deep + 1) * row];

    for one in (0..deep).rev() {
        for other in (0..wide).rev() {
            alike[one * row + other] = if before[one] == after[other] {
                alike[(one + 1) * row + other + 1] + 1
            } else {
                alike[(one + 1) * row + other].max(alike[one * row + other + 1])
            };
        }
    }

    let mut led = vec![None; deep];
    let [mut one, mut other] = [0, 0];

    while one < deep && other < wide {
        if before[one] == after[other] {
            led[one] = Some(other);
            one += 1;
            other += 1;
        } else if alike[(one + 1) * row + other] >= alike[one * row + other + 1] {
            one += 1;
        } else {
            other += 1;
        }
    }

    led
}

fn written_anew(led: &mut [Option<usize>], wide: usize) {
    let mut at = 0;

    while at < led.len() {
        if led[at].is_some() {
            at += 1;

            continue;
        }

        let from = at;

        while at < led.len() && led[at].is_none() {
            at += 1;
        }

        let begins = from
            .checked_sub(1)
            .and_then(|last| led[last])
            .map_or(0, |last| last + 1);
        let ends = led.get(at).copied().flatten().unwrap_or(wide);

        if let Some(last) = (begins..ends).next_back() {
            for (place, line) in led[from..at].iter_mut().enumerate() {
                *line = Some((begins + place).min(last));
            }
        }
    }
}

pub fn lines_led(before: &str, after: &str) -> Vec<Option<usize>> {
    let before: Vec<&str> = before.split('\n').map(str::trim).collect();
    let after: Vec<&str> = after.split('\n').map(str::trim).collect();

    let shorter = before.len().min(after.len());

    let first = before
        .iter()
        .zip(&after)
        .take_while(|(one, other)| one == other)
        .count();
    let last = before
        .iter()
        .rev()
        .zip(after.iter().rev())
        .take(shorter - first)
        .take_while(|(one, other)| one == other)
        .count();

    let after_ends = after.len() - last;
    let mut between = along(
        &before[first..before.len() - last],
        &after[first..after_ends],
    );

    written_anew(&mut between, after_ends - first);

    (0..first)
        .map(Some)
        .chain(between.into_iter().map(|line| Some(line? + first)))
        .chain((after_ends..after.len()).map(Some))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_line_and_a_column_are_found_and_past_the_end_is_the_last_line() {
        let text = "ab\ncd\néf\n";

        assert_eq!(super::place_of(text, "1"), Some(0));
        assert_eq!(super::place_of(text, "2"), Some(3));
        assert_eq!(super::place_of(text, " 3:2 "), Some(8));
        assert_eq!(super::place_of(text, "99"), Some(6));
        assert_eq!(super::place_of(text, "2:99"), Some(5));
        assert_eq!(super::place_of(text, "0"), Some(0));
        assert_eq!(super::place_of(text, "two"), None);
        assert_eq!(super::place_of(text, "1:2:3"), None);
    }

    use super::lines_led;

    #[test]
    fn a_line_is_led_past_what_is_written_and_taken_away_above_it() {
        assert_eq!(
            lines_led("a\nb\nc", "new\na\nb\nc"),
            [Some(1), Some(2), Some(3)]
        );
        assert_eq!(lines_led("a\nb\nc", "b\nc"), [None, Some(0), Some(1)]);
        assert_eq!(lines_led("a\nb", "a\n\nb"), [Some(0), Some(2)]);
        assert_eq!(lines_led("a\nb", "a\nb"), [Some(0), Some(1)]);
    }

    #[test]
    fn a_line_written_anew_stays_and_one_parted_in_two_stays_with_its_beginning() {
        assert_eq!(
            lines_led("a\nb = 1;\nc", "a\nb = 2;\nc"),
            [Some(0), Some(1), Some(2)]
        );
        assert_eq!(
            lines_led("a\nb; c;\nd", "a\nb;\nc;\nd"),
            [Some(0), Some(1), Some(3)]
        );
        assert_eq!(lines_led("    a", "        a"), [Some(0)]);
    }

    #[test]
    fn lines_moved_among_several_changes_are_each_found() {
        assert_eq!(
            lines_led("a\nb\nc\nd\ne", "x\na\nc\ny\nz\nd\nw\ne"),
            [Some(1), None, Some(2), Some(5), Some(7)]
        );
    }

    #[test]
    fn a_line_with_nothing_left_of_it_is_gone() {
        assert_eq!(
            lines_led("a\nb\nc\nd", "a\nd"),
            [Some(0), None, None, Some(1)]
        );
        assert_eq!(lines_led("a", ""), [Some(0)]);
    }

    #[test]
    fn texts_too_large_to_compare_whole_lead_their_lines_in_order() {
        let before: String = (0..2_000).map(|line| format!("a{line}\n")).collect();
        let after: String = (0..2_000).map(|line| format!("b{line}\n")).collect();

        let led = lines_led(&before, &after);

        assert_eq!(led.len(), 2_001);
        assert!(led.iter().enumerate().all(|(at, line)| *line == Some(at)));
    }
}
