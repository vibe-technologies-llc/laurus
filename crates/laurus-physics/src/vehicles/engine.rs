use std::f64::consts::TAU;

use super::{Driving, Vehicle};

const SECONDS_A_MINUTE: f64 = 60.0;
const DROOP_OF_THE_CURVE: f64 = 1.0;
const SHARE_PAST_THE_PEAK_A_LAUNCH_REVS: f64 = 0.5;
const SECONDS_TO_REV_FREELY: f64 = 0.3;
const SHARE_OF_ITS_TORQUE_THAT_BRAKES: f64 = 0.15;
const SHARE_BELOW_THE_REDLINE_SHIFTED_UP_AT: f64 = 0.05;
const SHARE_OF_THE_SHIFT_UP_SHIFTED_DOWN_AT: f64 = 0.6;
const LEAST_THROTTLE_HEEDED: f32 = 0.05;
const SLOW_ENOUGH_TO_TURN_BACK: f64 = 1.0;
const MOST_OF_A_RATIO: f64 = 100.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    pub drives: f64,
    pub brakes: f64,
    pub holds: bool,
}

pub fn rpm_of(radians_a_second: f64) -> f64 {
    radians_a_second * SECONDS_A_MINUTE / TAU
}

impl Vehicle {
    pub fn torque_at(&self, rpm: f64) -> f64 {
        let [idle, peak, redline] = [self.idle, self.peak_at, self.redline].map(f64::from);

        if rpm >= redline {
            return 0.0;
        }

        let away = (rpm - peak) / (redline - idle).max(1.0);

        f64::from(self.torque) * (1.0 - DROOP_OF_THE_CURVE * away * away).max(0.0)
    }

    pub fn ratios(&self) -> Vec<f64> {
        let ratios: Vec<f64> = self
            .gears
            .split(',')
            .filter_map(|ratio| ratio.trim().parse::<f64>().ok())
            .filter(|ratio| *ratio > 0.0 && *ratio <= MOST_OF_A_RATIO)
            .collect();

        if ratios.is_empty() { vec![1.0] } else { ratios }
    }

    pub fn ratio_of(&self, gear: i32) -> f64 {
        let ratios = self.ratios();

        let ratio = match gear {
            ..0 => -f64::from(self.reverse),
            0 => 0.0,
            ahead => ratios
                .get(usize::try_from(ahead - 1).unwrap_or_default())
                .copied()
                .unwrap_or_default(),
        };

        ratio * f64::from(self.final_drive)
    }

    pub fn gears(&self) -> i32 {
        i32::try_from(self.ratios().len()).unwrap_or(i32::MAX)
    }

    fn shifts_up_at(&self) -> f64 {
        let [idle, redline] = [self.idle, self.redline].map(f64::from);

        redline - SHARE_BELOW_THE_REDLINE_SHIFTED_UP_AT * (redline - idle)
    }
}

impl Driving {
    pub fn shifts_to(&mut self, vehicle: &Vehicle, gear: i32) {
        let gear = gear.clamp(-1, vehicle.gears());

        if gear != self.gear {
            self.gear = gear;
            self.shifting = f64::from(vehicle.shifts_in);
        }
    }

    pub(crate) fn steers_toward(&mut self, steers_in: f32, seconds: f64) {
        let wanted = f64::from(self.steer.clamp(-1.0, 1.0));
        let by = seconds / f64::from(steers_in).max(1e-3);

        self.steered += (wanted - self.steered).clamp(-by, by);
    }

    fn chooses_a_way(&mut self, speed: f64) {
        if self.throttle > LEAST_THROTTLE_HEEDED
            && self.gear <= 0
            && speed > -SLOW_ENOUGH_TO_TURN_BACK
        {
            self.gear = 1;
            self.shifting = 0.0;
        } else if self.throttle < -LEAST_THROTTLE_HEEDED
            && self.gear >= 0
            && speed < SLOW_ENOUGH_TO_TURN_BACK
        {
            self.gear = -1;
            self.shifting = 0.0;
        }
    }

    fn pedals(&self, vehicle: &Vehicle) -> (f64, f64) {
        let throttle = f64::from(self.throttle.clamp(-1.0, 1.0));
        let brake = f64::from(self.brake.clamp(0.0, 1.0));

        let goes_against =
            vehicle.shifts_by_hand || (self.gear > 0) != (throttle > 0.0) || self.gear == 0;

        if throttle < 0.0 && goes_against {
            (0.0, brake.max(-throttle))
        } else if throttle > 0.0 && self.gear < 0 && !vehicle.shifts_by_hand {
            (0.0, brake.max(throttle))
        } else {
            (throttle.abs(), brake)
        }
    }

    fn shifts(&mut self, vehicle: &Vehicle, turns: f64) {
        if vehicle.shifts_by_hand || self.gear < 1 || self.shifting > 0.0 {
            return;
        }

        let up_at = vehicle.shifts_up_at();

        if turns >= up_at && self.gear < vehicle.gears() {
            self.gear += 1;
            self.shifting = f64::from(vehicle.shifts_in);
        } else if self.gear > 1 {
            let lower = turns * vehicle.ratio_of(self.gear - 1) / vehicle.ratio_of(self.gear);

            if lower < SHARE_OF_THE_SHIFT_UP_SHIFTED_DOWN_AT * up_at {
                self.gear -= 1;
                self.shifting = f64::from(vehicle.shifts_in);
            }
        }
    }

    pub(crate) fn works(
        &mut self,
        vehicle: &Vehicle,
        spins: Option<[f64; 2]>,
        speed: f64,
        seconds: f64,
    ) -> Asked {
        self.steers_toward(vehicle.steers_in, seconds);

        if !vehicle.shifts_by_hand {
            self.chooses_a_way(speed);
        }

        let (pedal, brakes) = self.pedals(vehicle);
        let [idle, peak, redline] = [vehicle.idle, vehicle.peak_at, vehicle.redline].map(f64::from);
        let ratio = vehicle.ratio_of(self.gear);
        let [turns, rolls] =
            spins.map_or([0.0; 2], |spins| spins.map(|spins| rpm_of(spins * ratio)));

        self.shifting = (self.shifting - seconds).max(0.0);

        let is_coupled = spins.is_some() && ratio != 0.0 && self.shifting <= 0.0;

        let drives = if is_coupled {
            let launch = idle + pedal * (peak - idle) * SHARE_PAST_THE_PEAK_A_LAUNCH_REVS;
            let rpm = turns.max(launch);

            self.rpm = rpm as f32;

            let torque = if pedal > 0.0 {
                vehicle.torque_at(rpm) * pedal
            } else if turns > idle {
                -SHARE_OF_ITS_TORQUE_THAT_BRAKES
                    * f64::from(vehicle.torque)
                    * ((turns - idle) / (redline - idle).max(1.0)).min(1.0)
            } else {
                0.0
            };

            torque * ratio
        } else {
            let free = idle + pedal * (redline - idle);
            let rpm = f64::from(self.rpm);

            self.rpm = (rpm + (free - rpm) * (seconds / SECONDS_TO_REV_FREELY).min(1.0)) as f32;

            0.0
        };

        self.shifts(vehicle, rolls);

        Asked {
            drives,
            brakes,
            holds: self.handbrake,
        }
    }
}
