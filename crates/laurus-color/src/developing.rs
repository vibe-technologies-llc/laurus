pub const GAIN: f64 = 1.7;
pub const CONTRAST: f64 = 1.12;
pub const MIDDLE_GREY: f64 = 0.18;

pub(crate) const CONSTANTS: [(&str, f64); 3] = [
    ("DEVELOPED_GAIN", GAIN),
    ("DEVELOPED_CONTRAST", CONTRAST),
    ("DEVELOPED_MIDDLE_GREY", MIDDLE_GREY),
];
