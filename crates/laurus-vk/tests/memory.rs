use laurus_vk::{Device, Instance, MemoryUse, Validation};

use crate::gpu_is_skipped;

#[test]
fn a_device_that_holds_nothing_has_reserved_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let instance =
        Instance::new(c"laurus-vk tests", Validation::Required).expect("a validated instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    assert_eq!(device.memory(), MemoryUse::default());
    assert_eq!(instance.complaints().heard, 0);
}
