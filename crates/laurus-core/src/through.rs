use glam::{DVec3, Vec3};

const STEPS: f32 = 1024.0;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Through([i16; 3]);

impl Through {
    pub fn along(way: Vec3) -> Option<Self> {
        Self::written_as(way.try_normalize()?.to_array())
    }

    pub fn written_as(way: [f32; 3]) -> Option<Self> {
        if way.iter().any(|part| !(-1.0..=1.0).contains(part)) {
            return None;
        }

        let steps = way.map(|part| (part * STEPS).round() as i16);
        let first = steps.iter().rev().find(|step| **step != 0)?;

        Some(Self(if *first < 0 {
            steps.map(|step| -step)
        } else {
            steps
        }))
    }

    pub const fn is_straight_on(self) -> bool {
        self.0[0] == 0 && self.0[1] == 0
    }

    pub fn written(self) -> [f32; 3] {
        self.0.map(|step| f32::from(step) / STEPS)
    }

    pub fn way(self) -> DVec3 {
        DVec3::from(self.0.map(f64::from)).normalize()
    }

    pub fn bytes(self) -> [u8; 6] {
        let [x, y, z] = self.0.map(i16::to_le_bytes);

        [x[0], x[1], y[0], y[1], z[0], z[1]]
    }
}

#[cfg(test)]
mod tests {
    use glam::{Mat3, Vec3};

    use super::Through;

    #[test]
    fn a_way_and_the_way_back_are_one_and_a_hair_off_it_is_the_same() {
        let straight = Through::along(Vec3::Z);

        assert!(straight.is_some());
        assert_eq!(Through::along(Vec3::NEG_Z), straight);
        assert_eq!(Through::along(Vec3::new(1e-6, -1e-6, 3.0)), straight);
        assert_eq!(
            Through::along(Vec3::new(-1.0, 0.0, 4e-8)),
            Through::along(Vec3::new(1.0, 0.0, 4e-8))
        );
        assert_ne!(Through::along(Vec3::X), straight);
        assert!(straight.is_some_and(Through::is_straight_on));
        assert!(!Through::along(Vec3::new(0.0, 2e-3, 1.0)).is_some_and(Through::is_straight_on));
    }

    #[test]
    fn a_way_written_and_read_again_is_the_same() {
        for degrees in 0..360 {
            let turned = Mat3::from_rotation_y((degrees as f32).to_radians())
                * Mat3::from_rotation_x((degrees as f32 * 0.7).to_radians());
            let way = turned * Vec3::Z;
            let through = Through::along(way).expect("a way");

            assert_eq!(Through::written_as(through.written()), Some(through));
            assert!(through.way().cross(way.as_dvec3()).length() < 1e-3);
        }
    }

    #[test]
    fn what_leads_nowhere_is_no_way() {
        for way in [[0.0; 3], [1e-5; 3], [2.0, 0.0, 0.0], [f32::NAN, 0.0, 1.0]] {
            assert_eq!(Through::written_as(way), None, "{way:?}");
        }

        assert_eq!(Through::along(Vec3::ZERO), None);
    }
}
