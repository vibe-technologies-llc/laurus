mod concurrency;
mod d3d12;
mod devices;
mod iostream;
mod kernel32;
mod msvcp;
mod printf;
mod refused;
mod stdio;
mod synch;
mod threads;
mod ucrt;
mod user32;
mod vcruntime;
pub mod version;
mod vulkan;

use std::{
    collections::HashMap,
    ffi::{CStr, c_char},
    path::{Path, PathBuf},
    sync::LazyLock,
};

pub use ucrt::forget_exit_handlers;
pub use vulkan::{GetProcAddr, VulkanError, device_proc_addr};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Group {
    Kernel32,
    Ucrt,
    VcRuntime,
    Msvcp,
    Version,
    User32,
    Vulkan,
    D3d12,
    Devices,
}

impl Group {
    const ALL: [Group; 9] = [
        Group::Kernel32,
        Group::Ucrt,
        Group::VcRuntime,
        Group::Msvcp,
        Group::Version,
        Group::User32,
        Group::Vulkan,
        Group::D3d12,
        Group::Devices,
    ];

    pub fn of(library: &str) -> Option<Group> {
        let name = library.to_ascii_lowercase();
        let stem = name.strip_suffix(".dll").unwrap_or(&name);

        match stem {
            "kernel32" | "kernelbase" => Some(Group::Kernel32),
            "ucrtbase" => Some(Group::Ucrt),
            "vcruntime140" | "vcruntime140_1" => Some(Group::VcRuntime),
            "msvcp140" => Some(Group::Msvcp),
            "version" => Some(Group::Version),
            "user32" => Some(Group::User32),
            "vulkan-1" => Some(Group::Vulkan),
            "d3d12" => Some(Group::D3d12),

            "advapi32" | "setupapi" | "cfgmgr32" | "ole32" | "shlwapi" | "dxgi" => {
                Some(Group::Devices)
            }

            _ if stem.starts_with("api-ms-win-crt-") => Some(Group::Ucrt),
            _ if stem.starts_with("api-ms-win-core-") => Some(Group::Kernel32),
            _ if stem.starts_with("api-ms-win-devices-") => Some(Group::Devices),
            _ => None,
        }
    }

    pub fn handle(self) -> usize {
        SHIM_HANDLE_BASE
            + Group::ALL
                .iter()
                .position(|&group| group == self)
                .unwrap_or(0)
                * 0x1_0000
    }

    pub fn from_handle(handle: usize) -> Option<Group> {
        Group::ALL
            .into_iter()
            .find(|group| group.handle() == handle)
    }
}

const SHIM_HANDLE_BASE: usize = 0x7ffe_0000_0000;

type Symbols = HashMap<(Group, &'static str), usize>;

fn served() -> [(Group, Vec<(&'static str, usize)>); 13] {
    [
        (Group::Kernel32, kernel32::symbols()),
        (Group::Kernel32, synch::symbols()),
        (Group::Kernel32, threads::symbols()),
        (Group::Ucrt, ucrt::symbols()),
        (Group::Ucrt, stdio::symbols()),
        (Group::VcRuntime, vcruntime::symbols()),
        (Group::Msvcp, msvcp::symbols()),
        (Group::Msvcp, concurrency::symbols()),
        (Group::Msvcp, iostream::symbols()),
        (Group::Version, version::symbols()),
        (Group::D3d12, d3d12::symbols()),
        (Group::Devices, devices::symbols()),
        (Group::User32, user32::symbols()),
    ]
}

static SYMBOLS: LazyLock<Symbols> = LazyLock::new(|| {
    let mut symbols = Symbols::new();

    for (group, entries) in served() {
        for (name, address) in entries {
            symbols.insert((group, name), address);
        }
    }

    for (group, name, address) in refused::symbols() {
        symbols.entry((group, name)).or_insert(address);
    }

    symbols
});

pub fn resolve(group: Group, name: &str) -> Option<usize> {
    match group {
        Group::Vulkan => vulkan::resolve(name),
        group => SYMBOLS.get(&(group, name)).copied(),
    }
}

pub unsafe fn narrow(text: *const c_char) -> String {
    match text.is_null() {
        true => String::new(),
        false => unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned(),
    }
}

pub unsafe fn wide(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }

    let len = (0..).take_while(|&i| unsafe { *text.add(i) } != 0).count();

    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) })
}

pub fn to_windows(path: &Path) -> String {
    format!("Z:{}", path.display()).replace('/', "\\")
}

pub fn from_windows(path: &str) -> PathBuf {
    let path = path.replace('\\', "/");

    let path = match path.as_bytes() {
        [drive, b':', ..] if drive.is_ascii_alphabetic() => &path[2..],
        _ => &path[..],
    };

    PathBuf::from(path)
}

#[cfg(test)]
mod tests;
