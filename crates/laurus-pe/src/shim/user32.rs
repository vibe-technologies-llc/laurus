use crate::teb;

const ERROR_INVALID_WINDOW_HANDLE: u32 = 1400;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn no_such_window() -> i32 {
    teb::set_last_error(ERROR_INVALID_WINDOW_HANDLE);

    0
}

unsafe extern "win64" fn enum_windows(_callback: usize, _argument: isize) -> i32 {
    1
}

unsafe extern "win64" fn get_client_rect(_window: usize, _rect: *mut Rect) -> i32 {
    no_such_window()
}

unsafe extern "win64" fn client_to_screen(_window: usize, _point: *mut [i32; 2]) -> i32 {
    no_such_window()
}

unsafe extern "win64" fn get_window_thread_process_id(_window: usize, process: *mut u32) -> u32 {
    if !process.is_null() {
        unsafe { *process = 0 };
    }

    no_such_window() as u32
}

unsafe extern "win64" fn is_window_visible(_window: usize) -> i32 {
    0
}

unsafe extern "win64" fn monitor_from_window(_window: usize, _flags: u32) -> usize {
    0
}

unsafe extern "win64" fn get_monitor_info_w(_monitor: usize, _info: usize) -> i32 {
    0
}

unsafe extern "win64" fn equal_rect(one: *const Rect, other: *const Rect) -> i32 {
    if one.is_null() || other.is_null() {
        return 0;
    }

    i32::from(unsafe { *one == *other })
}

unsafe extern "win64" fn offset_rect(rect: *mut Rect, across: i32, down: i32) -> i32 {
    if rect.is_null() {
        return 0;
    }

    let rect = unsafe { &mut *rect };

    rect.left = rect.left.wrapping_add(across);
    rect.right = rect.right.wrapping_add(across);
    rect.top = rect.top.wrapping_add(down);
    rect.bottom = rect.bottom.wrapping_add(down);

    1
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        ("EnumWindows", enum_windows as *const () as usize),
        ("GetClientRect", get_client_rect as *const () as usize),
        ("ClientToScreen", client_to_screen as *const () as usize),
        (
            "GetWindowThreadProcessId",
            get_window_thread_process_id as *const () as usize,
        ),
        ("IsWindowVisible", is_window_visible as *const () as usize),
        (
            "MonitorFromWindow",
            monitor_from_window as *const () as usize,
        ),
        ("GetMonitorInfoW", get_monitor_info_w as *const () as usize),
        ("EqualRect", equal_rect as *const () as usize),
        ("OffsetRect", offset_rect as *const () as usize),
    ]
}

#[cfg(test)]
mod tests;
