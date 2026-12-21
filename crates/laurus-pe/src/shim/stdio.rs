use std::ffi::c_char;

use super::printf;

const CONSOLE_STREAMS: usize = 3;
const INPUT: usize = 0;
const EOF: i32 = -1;

static CONSOLE: [u64; CONSOLE_STREAMS] = [0; CONSOLE_STREAMS];

fn console(stream: usize) -> Option<usize> {
    (0..CONSOLE_STREAMS).find(|&index| &raw const CONSOLE[index] as usize == stream)
}

fn said(stream: usize, text: &[u8]) -> bool {
    match console(stream) {
        Some(INPUT) | None => false,

        Some(_) => {
            let text = String::from_utf8_lossy(text);
            let text = text.trim_end();

            if !text.is_empty() {
                tracing::info!("{text}");
            }

            true
        }
    }
}

unsafe extern "win64" fn iob_func(index: u32) -> usize {
    match (index as usize) < CONSOLE_STREAMS {
        true => &raw const CONSOLE[index as usize] as usize,
        false => 0,
    }
}

unsafe extern "win64" fn vfprintf(
    _options: u64,
    stream: usize,
    format: *const c_char,
    _locale: usize,
    arguments: *const u64,
) -> i32 {
    let text = printf::narrow_printed(format, arguments);

    match said(stream, &text) {
        true => text.len() as i32,
        false => EOF,
    }
}

unsafe extern "win64" fn fwrite(
    from: *const u8,
    size: usize,
    count: usize,
    stream: usize,
) -> usize {
    let bytes = unsafe { std::slice::from_raw_parts(from, size.saturating_mul(count)) };

    match said(stream, bytes) {
        true => count,
        false => 0,
    }
}

unsafe extern "win64" fn fputc(byte: i32, stream: usize) -> i32 {
    match said(stream, &[byte as u8]) {
        true => byte & 0xff,
        false => EOF,
    }
}

unsafe extern "win64" fn fflush(stream: usize) -> i32 {
    match stream == 0 || console(stream).is_some() {
        true => 0,
        false => EOF,
    }
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        ("__acrt_iob_func", iob_func as *const () as usize),
        ("__stdio_common_vfprintf", vfprintf as *const () as usize),
        ("fwrite", fwrite as *const () as usize),
        ("fputc", fputc as *const () as usize),
        ("fflush", fflush as *const () as usize),
    ]
}
