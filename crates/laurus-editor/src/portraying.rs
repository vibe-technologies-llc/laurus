const FRAMES_ALL_STANDS_STILL: u32 = 30;
const MOST_FRAMES_WAITED: u32 = 600;

#[derive(Debug)]
pub struct Portraying<Then> {
    waited: u32,
    still: u32,
    is_asked: bool,
    then: Then,
}

impl<Then: Clone> Portraying<Then> {
    pub const fn before(then: Then) -> Self {
        Self {
            waited: 0,
            still: 0,
            is_asked: false,
            then,
        }
    }

    pub fn goes_on(&mut self, is_bringing: bool) -> Option<Then> {
        if self.is_asked {
            return None;
        }

        self.waited += 1;
        self.still = if is_bringing { 0 } else { self.still + 1 };

        let is_time = self.still >= FRAMES_ALL_STANDS_STILL || self.waited >= MOST_FRAMES_WAITED;

        self.is_asked = is_time;
        is_time.then(|| self.then.clone())
    }

    pub const fn is_ready(&self) -> bool {
        self.is_asked
    }
}

#[cfg(test)]
mod tests {
    use super::{FRAMES_ALL_STANDS_STILL, MOST_FRAMES_WAITED, Portraying};

    fn asked_after(is_bringing: impl Fn(u32) -> bool) -> u32 {
        let mut portraying = Portraying::before("leave");

        (1..=2 * MOST_FRAMES_WAITED)
            .find(|frame| portraying.goes_on(is_bringing(*frame)).is_some())
            .expect("it is asked")
    }

    #[test]
    fn the_picture_waits_until_nothing_has_been_brought_for_a_while_and_not_for_ever() {
        assert_eq!(asked_after(|_| false), FRAMES_ALL_STANDS_STILL);
        assert_eq!(
            asked_after(|frame| frame == 10),
            10 + FRAMES_ALL_STANDS_STILL
        );
        assert_eq!(asked_after(|_| true), MOST_FRAMES_WAITED);
    }

    #[test]
    fn what_waits_is_asked_once() {
        let mut portraying = Portraying::before("leave");

        let asked = (0..MOST_FRAMES_WAITED * 2)
            .filter_map(|_| portraying.goes_on(false))
            .count();

        assert_eq!(asked, 1);
        assert!(portraying.is_ready());
    }
}
