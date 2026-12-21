use crate::teb;

const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_NO_MORE_ITEMS: i32 = 259;
const CR_NO_SUCH_DEVNODE: u32 = 0x0d;
const CR_FAILURE: u32 = 0x13;
const CR_NO_SUCH_VALUE: u32 = 0x25;
const DXGI_ERROR_UNSUPPORTED: u32 = 0x887a_0004;
const DIGITS_OF_A_GUID: usize = 39;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid {
    first: u32,
    second: u16,
    third: u16,
    last: [u8; 8],
}

unsafe extern "win64" fn reg_open_key_ex_a(
    _key: usize,
    _under: usize,
    _options: u32,
    _access: u32,
    opened: *mut usize,
) -> i32 {
    if !opened.is_null() {
        unsafe { opened.write(0) };
    }

    ERROR_FILE_NOT_FOUND
}

unsafe extern "win64" fn reg_close_key(_key: usize) -> i32 {
    0
}

unsafe extern "win64" fn reg_not_found() -> i32 {
    ERROR_FILE_NOT_FOUND
}

unsafe extern "win64" fn reg_enum_key_ex_a() -> i32 {
    ERROR_NO_MORE_ITEMS
}

unsafe extern "win64" fn cm_locate_dev_node_w(node: *mut u32, _id: usize, _flags: u32) -> u32 {
    if !node.is_null() {
        unsafe { node.write(0) };
    }

    CR_NO_SUCH_DEVNODE
}

unsafe extern "win64" fn cm_get_device_id_list_size_w(
    length: *mut u32,
    _filter: usize,
    _flags: u32,
) -> u32 {
    if !length.is_null() {
        unsafe { length.write(0) };
    }

    CR_FAILURE
}

unsafe extern "win64" fn cm_get_device_id_list_w(
    _filter: usize,
    list: *mut u16,
    length: u32,
    _flags: u32,
) -> u32 {
    if !list.is_null() && length >= 2 {
        unsafe { list.write_bytes(0, 2) };
    }

    CR_FAILURE
}

unsafe extern "win64" fn cm_get_dev_node_property_w() -> u32 {
    CR_NO_SUCH_VALUE
}

unsafe extern "win64" fn cm_map_cr_to_win32_err(_answer: u32, otherwise: u32) -> u32 {
    otherwise
}

unsafe extern "win64" fn setup_get_inf_driver_store_location_w() -> i32 {
    teb::set_last_error(ERROR_FILE_NOT_FOUND as u32);

    0
}

unsafe extern "win64" fn create_dxgi_factory_1(_interface: usize, factory: *mut usize) -> u32 {
    if !factory.is_null() {
        unsafe { factory.write(0) };
    }

    DXGI_ERROR_UNSUPPORTED
}

pub fn guid_spelt(guid: &Guid) -> String {
    let [a, b, c, d, e, f, g, h] = guid.last;

    format!(
        "{{{:08X}-{:04X}-{:04X}-{a:02X}{b:02X}-{c:02X}{d:02X}{e:02X}{f:02X}{g:02X}{h:02X}}}",
        guid.first, guid.second, guid.third
    )
}

unsafe extern "win64" fn string_from_guid_2(guid: *const Guid, into: *mut u16, room: i32) -> i32 {
    let room = usize::try_from(room).unwrap_or(0);

    if guid.is_null() || into.is_null() || room < DIGITS_OF_A_GUID {
        return 0;
    }

    let spelt: Vec<u16> = guid_spelt(&unsafe { guid.read_unaligned() })
        .encode_utf16()
        .chain([0])
        .collect();

    unsafe { into.copy_from_nonoverlapping(spelt.as_ptr(), spelt.len()) };

    spelt.len() as i32
}

pub fn without_the_last_part(path: &[u16]) -> usize {
    let is_a_separator = |unit: &u16| *unit == u16::from(b'\\') || *unit == u16::from(b'/');

    match path.iter().rposition(is_a_separator) {
        Some(0) => 1,
        Some(2) if path.get(1) == Some(&u16::from(b':')) => 3,
        Some(at) => at,
        None => 0,
    }
}

const LONGEST_PATH: usize = 32_768;

unsafe extern "win64" fn path_remove_file_spec_w(path: *mut u16) -> i32 {
    if path.is_null() {
        return 0;
    }

    let length = (0..LONGEST_PATH)
        .find(|at| unsafe { path.add(*at).read() } == 0)
        .unwrap_or(LONGEST_PATH);
    let kept = without_the_last_part(unsafe { std::slice::from_raw_parts(path, length) });

    if kept == length {
        return 0;
    }

    unsafe { path.add(kept).write(0) };

    1
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        ("RegOpenKeyExA", reg_open_key_ex_a as *const () as usize),
        ("RegCloseKey", reg_close_key as *const () as usize),
        ("RegGetValueA", reg_not_found as *const () as usize),
        ("RegQueryInfoKeyA", reg_not_found as *const () as usize),
        ("RegEnumKeyExA", reg_enum_key_ex_a as *const () as usize),
        (
            "CM_Locate_DevNodeW",
            cm_locate_dev_node_w as *const () as usize,
        ),
        (
            "CM_Get_Device_ID_List_SizeW",
            cm_get_device_id_list_size_w as *const () as usize,
        ),
        (
            "CM_Get_Device_ID_ListW",
            cm_get_device_id_list_w as *const () as usize,
        ),
        (
            "CM_Get_DevNode_PropertyW",
            cm_get_dev_node_property_w as *const () as usize,
        ),
        (
            "CM_MapCrToWin32Err",
            cm_map_cr_to_win32_err as *const () as usize,
        ),
        (
            "SetupGetInfDriverStoreLocationW",
            setup_get_inf_driver_store_location_w as *const () as usize,
        ),
        (
            "CreateDXGIFactory1",
            create_dxgi_factory_1 as *const () as usize,
        ),
        ("StringFromGUID2", string_from_guid_2 as *const () as usize),
        (
            "PathRemoveFileSpecW",
            path_remove_file_spec_w as *const () as usize,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::{Guid, guid_spelt, without_the_last_part};

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn a_guid_is_spelt_as_windows_spells_it() {
        let guid = Guid {
            first: 0x34ab_647b,
            second: 0x3cc8,
            third: 0x46ac,
            last: [0x84, 0x1b, 0xc0, 0x96, 0x56, 0x45, 0xc0, 0x46],
        };

        assert_eq!(guid_spelt(&guid), "{34AB647B-3CC8-46AC-841B-C0965645C046}");
        assert_eq!(guid_spelt(&guid).len() + 1, super::DIGITS_OF_A_GUID);
    }

    #[test]
    fn a_path_loses_its_last_part_and_keeps_its_root() {
        assert_eq!(without_the_last_part(&units("C:\\drivers\\x.dll")), 10);
        assert_eq!(without_the_last_part(&units("C:\\x.dll")), 3);
        assert_eq!(without_the_last_part(&units("\\x.dll")), 1);
        assert_eq!(without_the_last_part(&units("x.dll")), 0);
    }
}
