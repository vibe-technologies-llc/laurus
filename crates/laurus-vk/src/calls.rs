use std::{
    ffi::{CStr, CString, c_void},
    ptr,
};

use ash::{khr, vk};

const SPELLED_BY_AN_EXTENSION: [&[u8]; 2] = [b"KHR", b"EXT"];

pub struct Calls {
    maintained: khr::maintenance5::DeviceFn,
}

fn as_the_core_spells_it(name: &CStr) -> CString {
    let spelled = name.to_bytes();
    let of_the_core = SPELLED_BY_AN_EXTENSION
        .into_iter()
        .find_map(|ending| spelled.strip_suffix(ending))
        .unwrap_or(spelled);

    CString::new(of_the_core).unwrap_or_default()
}

impl Calls {
    pub fn of(instance: &ash::Instance, device: &ash::Device) -> Self {
        let call = |name: &CStr| {
            let name = as_the_core_spells_it(name);

            unsafe { instance.get_device_proc_addr(device.handle(), name.as_ptr()) }
                .map_or(ptr::null(), |call| call as *const c_void)
        };

        Self {
            maintained: khr::maintenance5::DeviceFn::load(call),
        }
    }

    pub fn binds_indices(
        &self,
        commands: vk::CommandBuffer,
        indices: vk::Buffer,
        bytes: vk::DeviceSize,
    ) {
        unsafe {
            (self.maintained.cmd_bind_index_buffer2_khr)(
                commands,
                indices,
                0,
                bytes,
                vk::IndexType::UINT32,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::as_the_core_spells_it;

    #[test]
    fn a_call_is_spelled_without_the_extension_it_came_from() {
        let spelled = [
            c"vkCmdBindIndexBuffer2KHR",
            c"vkCopyMemoryToImageEXT",
            c"vkCmdDraw",
        ]
        .map(as_the_core_spells_it);

        assert_eq!(
            spelled.each_ref().map(|name| name.as_c_str()),
            [
                c"vkCmdBindIndexBuffer2",
                c"vkCopyMemoryToImage",
                c"vkCmdDraw"
            ]
        );
    }
}
