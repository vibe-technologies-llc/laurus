use std::f64::consts::FRAC_PI_2;

use glam::{DQuat, Quat};

use crate::{parts::Sky, value::Kind};

const HOURS_A_DAY: f64 = 24.0;
const DAYS_A_YEAR: f64 = 365.0;
const DAYS_A_MONTH_OF_THE_MOON: f64 = 29.530_588;
const DEGREES_AN_HOUR: f64 = 15.0;
const TILT_OF_THE_AXIS: f64 = 23.439;
const MEAN_LONGITUDE_AT_THE_FIRST_NOON: f64 = 280.459;
const MEAN_LONGITUDE_A_DAY: f64 = 0.985_647_36;
const ANOMALY_AT_THE_FIRST_NOON: f64 = 357.529;
const ANOMALY_A_DAY: f64 = 0.985_600_28;
const CENTRE_OF_THE_ORBIT: f64 = 1.915;
const TWICE_THE_CENTRE_OF_THE_ORBIT: f64 = 0.02;
const SECONDS_A_MINUTE: f64 = 60.0;
const LEAST_MINUTES_A_DAY: f64 = 0.01;
const FARTHEST_HOURS: f64 = 1e9;

crate::part! {
    "day" => Day says "A clock for the day beside a sky: by the hour, the day of the year and the latitude it places the sun of the sky, and with an age the moon, and turns its stars about the celestial pole." {
        hour: f64 = 12.0, Kind::number(-FARTHEST_HOURS, FARTHEST_HOURS, "h"), "The hour of local solar time, from 0 to 24. What goes past either end goes on into the days before or after.";
        date: u32 = 80, Kind::number(1.0, 366.0, ""), "The day of the year, from 1 to 366; 80 is the spring equinox.";
        latitude: f32 = 45.0, Kind::number(-90.0, 90.0, "°"), "How far north of the equator the scene is, in degrees; south is less than 0.";
        north: f32 = 0.0, Kind::number(-360.0, 360.0, "°"), "The bearing of the scene that true north lies at, in degrees.";
        minutes_a_day: f32 = 0.0, Kind::number(0.0, 1e6, "min"), "How many minutes of the game's clock a whole day takes; 0 stands still.";
        moon_age: Option<f64> = None, Kind::number(0.0, 29.530588, "days"), "How many days it is since the new moon; nothing leaves the moon of the sky as it is.";
    },
    shown: {
        "" [
            hour as "Hour" in 0.0 .. 24.0,
            date as "Day of year" in 1.0 .. 365.0,
            minutes_a_day as "Minutes a day" in 0.0 .. 60.0,
        ]
        "Place" [
            latitude,
            north as "North turned" in -180.0 .. 180.0,
        ]
        "Moon" folded [
            moon_age as "Age" in 0.0 .. 29.53,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub height: f32,
    pub bearing: f32,
}

struct Equatorial {
    declination: f64,
    right_ascension: f64,
}

fn longitude_of_the_sun(day_of_the_year: f64) -> f64 {
    let since = day_of_the_year - 1.0;
    let anomaly = (ANOMALY_AT_THE_FIRST_NOON + ANOMALY_A_DAY * since).to_radians();
    let mean = MEAN_LONGITUDE_AT_THE_FIRST_NOON + MEAN_LONGITUDE_A_DAY * since;

    mean + CENTRE_OF_THE_ORBIT * anomaly.sin()
        + TWICE_THE_CENTRE_OF_THE_ORBIT * (2.0 * anomaly).sin()
}

fn on_the_ecliptic(longitude: f64) -> Equatorial {
    let (sine, cosine) = longitude.to_radians().sin_cos();
    let (tilt_sine, tilt_cosine) = TILT_OF_THE_AXIS.to_radians().sin_cos();

    Equatorial {
        declination: (tilt_sine * sine).clamp(-1.0, 1.0).asin(),
        right_ascension: (tilt_cosine * sine).atan2(cosine),
    }
}

impl Day {
    pub fn goes_on(&mut self, seconds: f64) {
        self.settles();

        if self.minutes_a_day <= 0.0 {
            return;
        }

        let minutes = f64::from(self.minutes_a_day).max(LEAST_MINUTES_A_DAY);
        let hours = seconds / (minutes * SECONDS_A_MINUTE) * HOURS_A_DAY;

        self.hour += hours;
        self.ages_by(hours / HOURS_A_DAY);

        let days = (self.hour / HOURS_A_DAY).floor();

        self.hour = self.hour.rem_euclid(HOURS_A_DAY);
        self.passes(days);
    }

    pub fn settles(&mut self) {
        if (0.0..HOURS_A_DAY).contains(&self.hour) {
            return;
        }

        let days = (self.hour / HOURS_A_DAY).floor();

        self.hour = self.hour.rem_euclid(HOURS_A_DAY);
        self.passes(days);
        self.ages_by(days);
    }

    fn passes(&mut self, days: f64) {
        if days == 0.0 {
            return;
        }

        let from = if days > 0.0 {
            f64::from(self.date).min(DAYS_A_YEAR)
        } else {
            f64::from(self.date)
        };
        let since_the_first = from - 1.0 + days;

        self.date = since_the_first.rem_euclid(DAYS_A_YEAR) as u32 + 1;
    }

    fn ages_by(&mut self, days: f64) {
        self.moon_age = self
            .moon_age
            .map(|age| (age + days).rem_euclid(DAYS_A_MONTH_OF_THE_MOON));
    }

    fn since_the_start_of_the_year(&self) -> f64 {
        f64::from(self.date) + self.hour / HOURS_A_DAY - 0.5
    }

    fn hour_angle(&self) -> f64 {
        ((self.hour - 12.0) * DEGREES_AN_HOUR).to_radians()
    }

    fn seen(&self, declination: f64, hour_angle: f64) -> Stands {
        let (latitude_sine, latitude_cosine) = f64::from(self.latitude).to_radians().sin_cos();
        let (declination_sine, declination_cosine) = declination.sin_cos();
        let (angle_sine, angle_cosine) = hour_angle.sin_cos();

        let up =
            latitude_sine * declination_sine + latitude_cosine * declination_cosine * angle_cosine;
        let east = -declination_cosine * angle_sine;
        let north =
            latitude_cosine * declination_sine - latitude_sine * declination_cosine * angle_cosine;

        let bearing = east.atan2(north).to_degrees() + f64::from(self.north);

        Stands {
            height: up.clamp(-1.0, 1.0).asin().to_degrees() as f32,
            bearing: bearing.rem_euclid(360.0) as f32,
        }
    }

    fn the_sun_among_the_stars(&self) -> Equatorial {
        on_the_ecliptic(longitude_of_the_sun(self.since_the_start_of_the_year()))
    }

    fn sidereal_time(&self) -> f64 {
        self.the_sun_among_the_stars().right_ascension + self.hour_angle()
    }

    fn turns_the_stars(&self, bearing: f64) -> DQuat {
        let about_the_pole = DQuat::from_rotation_y(self.sidereal_time() - bearing);
        let stood_up_to_the_pole =
            DQuat::from_rotation_x(FRAC_PI_2 - f64::from(self.latitude).to_radians());
        let onto_true_north = DQuat::from_rotation_y(f64::from(self.north).to_radians());

        about_the_pole * stood_up_to_the_pole * onto_true_north
    }

    pub fn sun(&self) -> Stands {
        let sun = self.the_sun_among_the_stars();

        self.seen(sun.declination, self.hour_angle())
    }

    pub fn moon(&self) -> Option<Stands> {
        let age = self.moon_age?;
        let longitude = longitude_of_the_sun(self.since_the_start_of_the_year());

        let sun = on_the_ecliptic(longitude);
        let moon = on_the_ecliptic(longitude + age / DAYS_A_MONTH_OF_THE_MOON * 360.0);

        let hour_angle = self.hour_angle() - (moon.right_ascension - sun.right_ascension);

        Some(self.seen(moon.declination, hour_angle))
    }

    fn settled(&self) -> Self {
        let mut settled = self.clone();

        settled.settles();
        settled
    }
}

impl Sky {
    #[must_use]
    pub fn stars_turned(&self, day: Option<&Day>) -> Quat {
        let bearing = f64::from(self.stars_bearing).to_radians();
        let turned = day.map(Day::settled).map_or_else(
            || DQuat::from_rotation_y(-bearing),
            |day| day.turns_the_stars(bearing),
        );

        turned.as_quat()
    }

    #[must_use]
    pub fn led_by_the_day(&self, day: Option<&Day>) -> Self {
        let Some(day) = day.map(Day::settled) else {
            return self.clone();
        };

        let sun = day.sun();
        let moon = day.moon();

        Self {
            sun_height: sun.height,
            sun_bearing: sun.bearing,
            moon_height: moon.map_or(self.moon_height, |moon| Some(moon.height)),
            moon_bearing: moon.map_or(self.moon_bearing, |moon| moon.bearing),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests;
