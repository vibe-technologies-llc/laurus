const HOLDS_BY_THE_SINE_OF_ITS_ANGLE: f64 = 3.0;
const HOLDS_ONCE_STALLED: f64 = 1.2;
const SINE_IT_STALLS_FROM: f64 = 0.42;
const SINE_IT_IS_STALLED_AT: f64 = 0.6;

pub fn holds(sine: f64) -> f64 {
    let stalled = ((sine - SINE_IT_STALLS_FROM) / (SINE_IT_IS_STALLED_AT - SINE_IT_STALLS_FROM))
        .clamp(0.0, 1.0);

    HOLDS_BY_THE_SINE_OF_ITS_ANGLE + (HOLDS_ONCE_STALLED - HOLDS_BY_THE_SINE_OF_ITS_ANGLE) * stalled
}
