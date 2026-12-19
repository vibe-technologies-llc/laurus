use std::time::Duration;

pub const A_SIXTIETH: Duration = Duration::from_nanos(16_666_667);
const ROUNDING: f64 = 1.02;

pub fn left_to_wait(limit: Option<Duration>, refresh: Duration, passed: Duration) -> Duration {
    limit
        .filter(|limit| *limit > refresh.mul_f64(ROUNDING))
        .map_or(Duration::ZERO, |limit| limit.saturating_sub(passed))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{A_SIXTIETH, left_to_wait};

    const A_THIRTIETH: Duration = Duration::from_nanos(33_333_333);
    const A_WHILE: Duration = Duration::from_millis(10);

    #[test]
    fn frames_wait_for_nothing_but_the_display_unless_they_are_limited() {
        assert_eq!(left_to_wait(None, A_SIXTIETH, A_WHILE), Duration::ZERO);
        assert_eq!(
            left_to_wait(Some(A_SIXTIETH), A_SIXTIETH, A_WHILE),
            Duration::ZERO
        );
        assert_eq!(
            left_to_wait(Some(A_WHILE / 2), A_SIXTIETH, Duration::ZERO),
            Duration::ZERO
        );
    }

    #[test]
    fn a_frame_that_is_limited_waits_for_what_is_left_of_its_time() {
        let left = left_to_wait(Some(A_THIRTIETH), A_SIXTIETH, A_WHILE);

        assert_eq!(left, A_THIRTIETH - A_WHILE);
        assert_eq!(
            left_to_wait(Some(A_THIRTIETH), A_SIXTIETH, A_THIRTIETH * 2),
            Duration::ZERO
        );
    }
}
