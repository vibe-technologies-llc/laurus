use std::ffi::c_char;

use super::{from_windows, narrow};
use crate::{image, module};

const TEXT: u16 = 1;

struct Node {
    key: String,
    value: std::ops::Range<usize>,
    text: bool,
    children: std::ops::Range<usize>,
}

fn align(offset: usize) -> usize {
    (offset + 3) & !3
}

fn node(block: &[u8], at: usize) -> Option<Node> {
    let len = image::u16_at(block, at).ok()? as usize;
    let value_len = image::u16_at(block, at + 2).ok()? as usize;
    let kind = image::u16_at(block, at + 4).ok()?;

    let mut key = Vec::new();
    let mut cursor = at + 6;

    loop {
        let unit = image::u16_at(block, cursor).ok()?;

        cursor += 2;

        if unit == 0 {
            break;
        }

        key.push(unit);
    }

    let value_start = align(cursor);
    let value_bytes = match kind {
        TEXT => value_len * 2,
        _ => value_len,
    };

    let end = (at + len).min(block.len());

    Some(Node {
        key: String::from_utf16_lossy(&key),
        value: value_start..(value_start + value_bytes).min(end),
        text: kind == TEXT,
        children: align(value_start + value_bytes).min(end)..end,
    })
}

fn find(block: &[u8], path: &str) -> Option<Node> {
    let mut current = node(block, 0)?;

    for part in path.split('\\').filter(|part| !part.is_empty()) {
        let mut at = current.children.start;
        let mut found = None;

        while at < current.children.end {
            let child = node(block, at)?;
            let len = image::u16_at(block, at).ok()? as usize;

            if child.key.eq_ignore_ascii_case(part) {
                found = Some(child);
                break;
            }

            at = align(at + len.max(1));
        }

        current = found?;
    }

    Some(current)
}

pub fn query(block: &[u8], path: &str) -> Option<(std::ops::Range<usize>, bool)> {
    find(block, path).map(|node| (node.value, node.text))
}

fn resource(path: &str) -> Option<Vec<u8>> {
    let path = from_windows(path);

    if let Some(module) = module::loaded()
        .into_iter()
        .find(|module| module.path == path || module.name == module_name(&path))
    {
        return module.version.clone();
    }

    let bytes = std::fs::read(&path).ok()?;
    let (headers, flat) = image::flatten(&bytes).ok()?;
    let directory = headers.directory(image::DirectoryKind::Resource)?;

    image::version_resource(&flat, directory).map(<[u8]>::to_vec)
}

fn module_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

unsafe extern "win64" fn get_file_version_info_size_a(
    path: *const c_char,
    handle: *mut u32,
) -> u32 {
    if !handle.is_null() {
        unsafe { *handle = 0 };
    }

    let path = unsafe { narrow(path) };

    match resource(&path) {
        Some(block) => (block.len() * 2) as u32,

        None => {
            tracing::debug!("GetFileVersionInfoSizeA({path}) found no version resource");
            0
        }
    }
}

unsafe extern "win64" fn get_file_version_info_a(
    path: *const c_char,
    _handle: u32,
    len: u32,
    data: *mut u8,
) -> i32 {
    let Some(block) = resource(&unsafe { narrow(path) }) else {
        return 0;
    };

    let copied = block.len().min(len as usize);

    unsafe {
        std::ptr::write_bytes(data, 0, len as usize);
        std::ptr::copy_nonoverlapping(block.as_ptr(), data, copied);
    }

    1
}

unsafe extern "win64" fn ver_query_value_a(
    block: *const u8,
    path: *const c_char,
    buffer: *mut usize,
    len: *mut u32,
) -> i32 {
    let total = unsafe { std::ptr::read_unaligned(block as *const u16) } as usize;
    let bytes = unsafe { std::slice::from_raw_parts(block, total) };
    let path = unsafe { narrow(path) };

    let Some((value, text)) = query(bytes, &path) else {
        tracing::debug!("VerQueryValueA({path}) found nothing");
        return 0;
    };

    match text {
        false => unsafe {
            *buffer = block as usize + value.start;
            *len = value.len() as u32;
        },

        true => {
            let units: Vec<u16> = bytes[value.clone()]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&pair| u16::from_le_bytes(pair))
                .take_while(|&unit| unit != 0)
                .collect();

            let converted = String::from_utf16_lossy(&units);
            let scratch = (block as *mut u8).wrapping_add(align(total) + value.start / 2);

            unsafe {
                std::ptr::copy_nonoverlapping(converted.as_ptr(), scratch, converted.len());
                *scratch.add(converted.len()) = 0;
                *buffer = scratch as usize;
                *len = converted.len() as u32 + 1;
            }
        }
    }

    1
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        (
            "GetFileVersionInfoSizeA",
            get_file_version_info_size_a as *const () as usize,
        ),
        (
            "GetFileVersionInfoA",
            get_file_version_info_a as *const () as usize,
        ),
        ("VerQueryValueA", ver_query_value_a as *const () as usize),
    ]
}
