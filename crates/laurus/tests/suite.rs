#![cfg(target_os = "linux")]

mod documents;
mod guide;
#[expect(dead_code)]
#[path = "../../laurus-wayland/tests/hosted.rs"]
mod hosted;
mod modded;
mod packed;
#[path = "../src/guide.rs"]
mod pages;
mod scratch;
mod serving;
mod tested;
mod worded;
