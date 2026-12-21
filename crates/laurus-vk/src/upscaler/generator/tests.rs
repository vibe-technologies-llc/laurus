use ash::vk;

use super::{Version, newest_not_refused};
use crate::error::{Crash, Error};

fn offered(names: &[&str]) -> Vec<Version> {
    (1..)
        .zip(names)
        .map(|(id, name)| Version {
            id,
            name: (*name).to_owned(),
        })
        .collect()
}

#[test]
fn the_newest_frame_generation_is_taken_where_the_driver_runs_it() {
    let taken = newest_not_refused(offered(&["3.1.6", "4.0.2"]), vk::DriverId::AMD_PROPRIETARY);

    assert_eq!(taken.expect("a version").name, "4.0.2");
}

#[test]
fn a_version_that_crashes_radv_gives_way_to_the_newest_that_does_not() {
    let taken = newest_not_refused(
        offered(&["3.1.6", "4.0.2", "3.1.10"]),
        vk::DriverId::MESA_RADV,
    );

    assert_eq!(taken.expect("a version").name, "3.1.10");
}

#[test]
fn radv_offered_only_a_version_that_crashes_it_is_told_why() {
    let refused = newest_not_refused(offered(&["4.0.2"]), vk::DriverId::MESA_RADV);

    assert!(matches!(
        refused,
        Err(Error::GenerationRefused {
            version,
            crash: Crash::RadvOnHalfFloatImages,
        }) if version == "4.0.2"
    ));
}

#[test]
fn a_device_offered_no_frame_generation_is_given_none() {
    assert!(matches!(
        newest_not_refused(Vec::new(), vk::DriverId::MESA_RADV),
        Err(Error::NoGenerator)
    ));
}
