use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use laurus_platform::Size;
use laurus_vk::{Device, Format, Instance, Load, MemoryUse, Pixels, Texture, Validation};

use crate::gpu_is_skipped;

const MOST_OF_A_SMALL_TEXTURE: u64 = 1 << 16;
const ONE_BLOCK: u64 = 64 << 20;
const NEARLY_A_BLOCK_ACROSS: u32 = 3800;
const OVER_HALF_A_BLOCK_ACROSS: u32 = 3000;
const UNDER_A_QUARTER_OF_A_BLOCK_ACROSS: u32 = 1600;
const ACROSS_A_COPY_THAT_LASTS: u32 = 1024;
const LOADED_MEANWHILE: usize = 60;

#[test]
fn a_device_just_opened_holds_one_small_texture_and_one_block() {
    if gpu_is_skipped() {
        return;
    }

    let instance = Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
        .expect("a validated instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    let MemoryUse { reserved, used } = device.memory();

    assert!(used <= MOST_OF_A_SMALL_TEXTURE, "{used}");
    assert_eq!(reserved, ONE_BLOCK);
    assert_eq!(instance.complaints().heard, 0);
}

fn opened() -> (Instance, Device) {
    let instance = Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
        .expect("a validated instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    (instance, device)
}

fn loaded(device: &Device, across: u32) -> Texture {
    let mut load = Load::new(device);

    let texture = load
        .texture(&Pixels {
            format: Format::FourBytes,
            size: Size {
                width: across,
                height: across,
            },
            levels: &[&vec![0; (across * across * 4) as usize]],
        })
        .expect("a texture");

    load.finish().expect("a load that landed");

    texture
}

#[test]
fn the_room_left_is_told_and_shrinks_by_what_is_loaded() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();

    let before = device.room();
    let texture = loaded(&device, 4096);
    let after = device.room();

    assert!(before.most > ONE_BLOCK && before.used < before.most);
    assert!(
        after.used >= before.used + texture.bytes() / 2,
        "{before:?} {after:?}"
    );

    device.hold_to(after.used + ONE_BLOCK);

    let held = device.room();

    assert!(held.most <= after.used + ONE_BLOCK);
    assert!(held.spare() < before.spare());
    assert_eq!(instance.complaints().heard, 0);
}

#[test]
fn a_block_that_empties_is_kept_a_while_for_what_comes_next() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();

    let beside_the_white_texel = loaded(&device, NEARLY_A_BLOCK_ACROSS);
    let one = loaded(&device, NEARLY_A_BLOCK_ACROSS);
    let with_one = device.memory();

    drop(one);
    device.wait_until_idle().expect("an idle device");

    let with_none = device.memory();
    let kept = device.memory_kept_empty();
    let again = loaded(&device, NEARLY_A_BLOCK_ACROSS);

    assert!(with_none.used < with_one.used);
    assert!(kept >= ONE_BLOCK);
    assert!(device.memory_kept_empty() < kept);

    drop((beside_the_white_texel, again));
    device.wait_until_idle().expect("an idle device");
    thread::sleep(Duration::from_millis(2100));
    device.wait_until_idle().expect("an idle device");

    assert_eq!(device.memory_kept_empty(), 0);
    assert_eq!(instance.complaints().heard, 0);
}

#[test]
fn a_texture_left_alone_in_a_block_mostly_empty_is_moved_and_the_block_given_back() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();

    let beside_the_white_texel = loaded(&device, NEARLY_A_BLOCK_ACROSS);
    let freed_beside_the_small = loaded(&device, OVER_HALF_A_BLOCK_ACROSS);
    let small = loaded(&device, UNDER_A_QUARTER_OF_A_BLOCK_ACROSS);
    let in_the_last_block = loaded(&device, OVER_HALF_A_BLOCK_ACROSS);
    let in_three_blocks = device.memory();
    let freed = freed_beside_the_small.bytes();

    drop(freed_beside_the_small);
    device.wait_until_idle().expect("an idle device");

    let copied: Vec<Option<Texture>> = device
        .coarser(&[
            (&beside_the_white_texel, 0),
            (&small, 0),
            (&in_the_last_block, 0),
        ])
        .expect("what was moved");

    let [None, Some(moved), None] = copied.as_slice() else {
        panic!("only the small texture should have moved");
    };

    assert_ne!(moved.slot(), small.slot());
    assert_eq!(
        (moved.size(), moved.levels(), moved.bytes()),
        (small.size(), small.levels(), small.bytes())
    );

    drop(small);
    device.wait_until_idle().expect("an idle device");

    let in_two_blocks = device.memory();
    let kept = device.memory_kept_empty();

    assert_eq!(in_three_blocks.reserved, 3 * ONE_BLOCK);
    assert_eq!(in_two_blocks.reserved, 2 * ONE_BLOCK);
    assert_eq!(in_two_blocks.used, in_three_blocks.used - freed);
    assert!(kept >= ONE_BLOCK);

    thread::sleep(Duration::from_millis(2100));
    device.wait_until_idle().expect("an idle device");

    assert_eq!(device.memory_kept_empty(), 0);
    assert_eq!(device.memory().reserved, 2 * ONE_BLOCK);

    drop((beside_the_white_texel, in_the_last_block, copied));

    assert_eq!(instance.complaints().heard, 0);
}

#[test]
fn what_another_thread_lets_go_meanwhile_outlives_a_wait_for_the_device() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, device) = opened();
    let is_loading = AtomicBool::new(true);

    thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..LOADED_MEANWHILE {
                drop(loaded(&device, ACROSS_A_COPY_THAT_LASTS));
            }

            is_loading.store(false, Ordering::Release);
        });

        while is_loading.load(Ordering::Acquire) {
            device.wait_until_idle().expect("an idle device");
        }
    });

    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}
