use laurus_vk::{Device, Instance, MemoryUse, Validation};

use crate::gpu_is_skipped;

const MOST_OF_A_SMALL_TEXTURE: u64 = 1 << 16;
const ONE_BLOCK: u64 = 64 << 20;

#[test]
fn a_device_just_opened_holds_one_small_texture_and_one_block() {
    if gpu_is_skipped() {
        return;
    }

    let instance =
        Instance::new(c"laurus-vk tests", Validation::Required).expect("a validated instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    let MemoryUse { reserved, used } = device.memory();

    assert!(used <= MOST_OF_A_SMALL_TEXTURE, "{used}");
    assert_eq!(reserved, ONE_BLOCK);
    assert_eq!(instance.complaints().heard, 0);
}
