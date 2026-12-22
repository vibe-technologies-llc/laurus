use egui::Rect;

pub const POINTS_BETWEEN_TICKS: f32 = 72.0;
pub const ZOOM_A_POINT_SCROLLED: f32 = 0.004;
const MOST_TIMES_THE_WHOLE: f64 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub from: f64,
    pub seconds_a_point: f64,
    left: f32,
}

impl Scale {
    pub fn of(across: [f64; 2], rect: Rect) -> Self {
        Self {
            from: across[0],
            seconds_a_point: (across[1] - across[0]) / f64::from(rect.width().max(1.0)),
            left: rect.left(),
        }
    }

    pub fn at(self, seconds: f64) -> f32 {
        self.left + ((seconds - self.from) / self.seconds_a_point) as f32
    }

    pub fn seconds(self, x: f32) -> f64 {
        self.from + f64::from(x - self.left) * self.seconds_a_point
    }

    pub fn seconds_between_ticks(self) -> f64 {
        let least = self.seconds_a_point * f64::from(POINTS_BETWEEN_TICKS);
        let ten = 10.0_f64.powf(least.log10().floor());

        [1.0, 2.0, 5.0, 10.0]
            .map(|times| times * ten)
            .into_iter()
            .find(|between| *between >= least)
            .unwrap_or(10.0 * ten)
    }
}

pub fn held_within(across: [f64; 2], whole: [f64; 2], least: f64) -> [f64; 2] {
    let long = whole[1] - whole[0];
    let wide = (across[1] - across[0]).clamp(least, (long * MOST_TIMES_THE_WHOLE).max(least));
    let from = across[0].clamp(whole[0] - wide * 0.5, whole[1] - wide * 0.5);

    [from, from + wide]
}

pub fn zoomed(
    now: [f64; 2],
    whole: [f64; 2],
    least: f64,
    (about, times): (f64, f64),
) -> Option<[f64; 2]> {
    let across = now.map(|end| about + (end - about) / times);

    (across[1] - across[0] >= least).then(|| held_within(across, whole, least))
}
