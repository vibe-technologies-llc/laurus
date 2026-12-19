use laurus_platform::Size;
use laurus_vk::{Device, Error, Instance, MemoryUse, Target, Validation};

use crate::gpu_is_skipped;

const SMALL: Size = Size {
    width: 64,
    height: 64,
};
const BYTES_OF_A_SMALL_PICTURE: u64 = 64 * 64 * 16;
const LARGER_THAN_A_BLOCK: Size = Size {
    width: 2200,
    height: 2000,
};
const BYTES_OF_THE_LARGER_PICTURE: u64 = 2200 * 2000 * 16;

fn opened() -> (Instance, Device) {
    let instance =
        Instance::new(c"laurus-vk tests", Validation::Required).expect("a validated instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    (instance, device)
}

fn heard_nothing(instance: &Instance) {
    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn a_device_that_holds_nothing_has_reserved_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();

    assert_eq!(device.memory(), MemoryUse::default());

    heard_nothing(&instance);
}

#[test]
fn what_is_dropped_gives_its_memory_back_and_the_blocks_with_it() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();

    let target = Target::new(&device, SMALL).expect("a target");
    let held = device.memory();

    assert!(held.used >= 2 * BYTES_OF_A_SMALL_PICTURE, "{held:?}");
    assert!(held.reserved >= held.used);

    drop(target);

    assert_eq!(device.memory(), MemoryUse::default());

    heard_nothing(&instance);
}

#[test]
fn small_things_share_the_blocks_already_reserved() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();

    let first = Target::new(&device, SMALL).expect("a target");
    let with_one = device.memory();
    let others: Vec<Target> = (0..8)
        .map(|_| Target::new(&device, SMALL).expect("a target"))
        .collect();
    let with_nine = device.memory();

    assert_eq!(with_nine.reserved, with_one.reserved);
    assert_eq!(with_nine.used, 9 * with_one.used);

    drop(first);

    let with_eight = device.memory();

    assert_eq!(with_eight.reserved, with_one.reserved);
    assert_eq!(with_eight.used, 8 * with_one.used);

    drop(others);

    assert_eq!(device.memory(), MemoryUse::default());

    heard_nothing(&instance);
}

#[test]
fn what_is_larger_than_a_block_is_given_one_of_its_own() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();

    let small = Target::new(&device, SMALL).expect("a target");
    let before = device.memory();
    let large = Target::new(&device, LARGER_THAN_A_BLOCK).expect("a target");
    let after = device.memory();

    assert!(
        after.reserved - before.reserved >= 2 * BYTES_OF_THE_LARGER_PICTURE,
        "{before:?} {after:?}"
    );
    assert!(after.used - before.used >= 2 * BYTES_OF_THE_LARGER_PICTURE);

    drop(large);

    assert_eq!(device.memory(), before);

    drop(small);

    heard_nothing(&instance);
}

#[test]
fn a_target_with_no_pixels_is_refused_before_anything_is_reserved() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();
    let empty = Target::new(
        &device,
        Size {
            width: 0,
            height: 64,
        },
    );

    assert!(
        matches!(
            empty,
            Err(Error::EmptyTarget {
                width: 0,
                height: 64
            })
        ),
        "{:?}",
        empty.err()
    );
    assert_eq!(device.memory(), MemoryUse::default());

    heard_nothing(&instance);
}
