use std::{
    ffi::{c_char, c_void},
    mem::{offset_of, size_of},
    path::{Path, PathBuf},
};

use ash::vk;
use laurus_platform::Size;

use super::{
    Common, Core, Discovery, FAILED, Introduced, Mapped, Picture, Requirement, Table, Value, done,
    faked::{self, Kept, Scene},
    mapped_among,
};
use crate::error::Error;

const VOUCHED_FOR: &str = "/home/someone/.local/share/laurus/dlss/libnvidia-ngx-dlss.so.310.9.16";

unsafe extern "C" fn told(_: *const c_char, _: i32, _: i32) {}

#[test]
fn what_is_handed_to_ngx_is_laid_out_as_its_headers_say() {
    let pointer = size_of::<*const c_void>();

    assert_eq!(size_of::<Table>(), 17 * pointer);
    assert_eq!(offset_of!(Table, set_u32), 3 * pointer);
    assert_eq!(offset_of!(Table, set_pointer), 7 * pointer);
    assert_eq!(offset_of!(Table, get_u32), 11 * pointer);
    assert_eq!(offset_of!(Table, get_pointer), 15 * pointer);

    assert_eq!(size_of::<Common>(), 40);
    assert_eq!(offset_of!(Common, logging), 24);
    assert_eq!(size_of::<Discovery>(), 56);
    assert_eq!(offset_of!(Discovery, data), 40);
    assert_eq!(size_of::<Requirement>(), 264);
    assert_eq!(size_of::<Picture>(), 56);
    assert_eq!(offset_of!(Picture, kind), 48);
    assert_eq!(offset_of!(Picture, is_written), 52);
}

#[test]
fn an_answer_of_ngx_is_a_failure_by_its_family_alone() {
    assert_eq!(done(1), Ok(()));
    assert_eq!(done(0), Ok(()));
    assert_eq!(done(FAILED | 11), Err(FAILED | 11));
}

#[test]
fn what_is_told_by_name_is_kept_as_what_it_was_told_as() {
    let core = faked::core();
    let parameters = core.parameters().expect("a map");
    let picture = Picture::of(
        vk::Image::null(),
        vk::ImageView::null(),
        vk::Format::R32_SFLOAT,
        Size {
            width: 3,
            height: 2,
        },
    );

    parameters.set((c"a count", Value::Count(7)));
    parameters.set((c"a whole", Value::Whole(-7)));
    parameters.set((c"a real", Value::Real(0.5)));
    parameters.set((c"a picture", Value::Picture(&raw const picture)));

    assert_eq!(parameters.count(c"a count"), Some(7));
    assert_eq!(parameters.whole(c"a whole"), Some(-7));
    assert_eq!(parameters.count(c"a whole"), None);
    assert_eq!(parameters.whole(c"nothing"), None);
    assert!(parameters.tells_the_sizes_of_a_mode().is_some());

    let handle = core
        .create(vk::Device::null(), vk::CommandBuffer::null(), &parameters)
        .expect("a feature");

    core.release(handle).expect("it is let go");
    drop(parameters);

    let scene = faked::scene();

    assert_eq!(scene.made[0]["a real"], Kept::Real(0.5));
    assert_eq!(scene.made[0]["a picture"], faked::pointer_to(&picture));
    assert_eq!((scene.maps_out, scene.released), (0, 1));
}

#[test]
fn ngx_is_told_of_the_engine_and_the_folder_and_of_nobody() {
    faked::set(Scene::default());

    let introduced = Introduced::looking_in(Path::new("/tmp/où dlss est"), told).expect("a folder");

    faked::core()
        .init(&faked::nobody(), &introduced)
        .expect("it starts");

    assert_eq!(
        faked::scene().told_of,
        [
            "6f1c2a58-93d4-4b7e-8a05-d27be94c163f",
            "0",
            env!("CARGO_PKG_VERSION"),
            "/tmp/où dlss est",
            "21",
            "1",
            "/tmp/où dlss est",
        ]
    );
}

#[test]
fn a_core_without_one_of_the_functions_is_refused_by_its_name() {
    let core = Core::of(|name| {
        (name != c"NVSDK_NGX_VULKAN_EvaluateFeature").then_some(faked::core as *mut c_void)
    });

    assert!(matches!(
        core.err(),
        Some(Error::UpscalerLacks {
            function: "NVSDK_NGX_VULKAN_EvaluateFeature",
            ..
        })
    ));
}

fn a_line_of(path: &str) -> String {
    format!("7f0a3c000000-7f0a3f8b9000 r-xp 00000000 00:2d 1048601                    {path}")
}

#[test]
fn the_library_that_runs_is_told_from_what_the_process_maps() {
    let vouched_for = Path::new(VOUCHED_FOR);
    let another = "/usr/share/nvidia/ngx/libnvidia-ngx-dlss.so.310.12.0";
    let of_others = [
        a_line_of("/usr/lib/libnvidia-ngx.so.1"),
        a_line_of("/usr/share/nvidia/ngx/libnvidia-ngx-dlssg.so.310.9.16"),
        "7ffd1c9e2000-7ffd1ca03000 rw-p 00000000 00:00 0                    [stack]".to_owned(),
    ]
    .join("\n");

    let ours = format!(
        "{of_others}\n{}\n{}",
        a_line_of(VOUCHED_FOR),
        a_line_of(VOUCHED_FOR)
    );
    let both = format!("{ours}\n{}", a_line_of(another));
    let gone = a_line_of(&format!("{VOUCHED_FOR} (deleted)"));

    assert_eq!(mapped_among(&of_others, vouched_for), Mapped::NoneSeen);
    assert_eq!(mapped_among(&ours, vouched_for), Mapped::TheOneVouchedFor);
    assert_eq!(mapped_among(&gone, vouched_for), Mapped::TheOneVouchedFor);
    assert_eq!(
        mapped_among(&both, vouched_for),
        Mapped::Another(PathBuf::from(another))
    );
}

#[test]
fn a_folder_with_a_space_in_its_name_is_read_whole_from_what_is_mapped() {
    let spaced = "/home/some one/dlss/libnvidia-ngx-dlss.so.310.9.16";

    assert_eq!(
        mapped_among(&a_line_of(spaced), Path::new(spaced)),
        Mapped::TheOneVouchedFor
    );
}
