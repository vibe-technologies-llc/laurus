use assert_no_alloc::AllocDisabler;

mod costs;
mod music;
#[path = "../src/ogg.rs"]
mod ogg;
mod streams;
#[path = "../src/wave.rs"]
mod wave;

#[global_allocator]
static COUNTS_ON_THE_SOUND_THREAD: AllocDisabler = AllocDisabler;
