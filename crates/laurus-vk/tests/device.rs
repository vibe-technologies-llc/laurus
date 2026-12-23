use laurus_vk::{BASELINE, Device, Instance, Validation};

use crate::gpu_is_skipped;

fn send_and_sync<T: Send + Sync>() {}

#[test]
fn a_device_opens_under_validation_without_a_complaint() {
    if gpu_is_skipped() {
        return;
    }

    let instance = Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
        .expect("a validated instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    assert!(!device.description().name.is_empty());
    assert!(device.description().vulkan >= BASELINE);
    assert!(!device.description().driver.is_empty());

    device.wait_until_idle().expect("an idle device");
    drop(device);

    assert_eq!(
        instance.complaints().heard,
        0,
        "{:?}",
        instance.complaints().kept
    );
}

#[test]
fn a_device_outlives_the_instance_it_was_opened_from() {
    if gpu_is_skipped() {
        return;
    }

    let instance = Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
        .expect("a validated instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    drop(instance);

    device.wait_until_idle().expect("an idle device");
}

#[test]
fn the_instance_and_the_device_cross_threads() {
    send_and_sync::<Instance>();
    send_and_sync::<Device>();
}
