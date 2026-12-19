use super::*;

#[test]
fn every_crt_api_set_folds_into_the_one_ucrt_group() {
    assert_eq!(
        Group::of("api-ms-win-crt-math-l1-1-0.dll"),
        Some(Group::Ucrt)
    );
    assert_eq!(
        Group::of("API-MS-WIN-CRT-HEAP-L1-1-0.DLL"),
        Some(Group::Ucrt)
    );
    assert_eq!(Group::of("ucrtbase.dll"), Some(Group::Ucrt));
}

#[test]
fn a_library_nothing_shims_is_left_for_the_loader_to_find() {
    assert_eq!(Group::of("amd_fidelityfx_upscaler_vk.dll"), None);
}

#[test]
fn every_shim_handle_reads_back_as_the_group_it_was_minted_for() {
    for group in Group::ALL {
        assert_eq!(Group::from_handle(group.handle()), Some(group));
    }
}

#[test]
fn every_symbol_the_signed_dlls_import_from_a_shimmed_library_is_served() {
    let wanted = [
        (Group::Kernel32, "SleepConditionVariableSRW"),
        (Group::Kernel32, "LoadLibraryExW"),
        (Group::Ucrt, "__stdio_common_vsprintf"),
        (Group::Ucrt, "_initterm_e"),
        (Group::VcRuntime, "__CxxFrameHandler4"),
        (
            Group::Msvcp,
            "?_Getgloballocale@locale@std@@CAPEAV_Locimp@12@XZ",
        ),
        (Group::Msvcp, "?id@?$numpunct@_W@std@@2V0locale@2@A"),
        (Group::Version, "VerQueryValueA"),
    ];

    for (group, name) in wanted {
        assert!(resolve(group, name).is_some(), "{group:?} serves no {name}");
    }
}

#[test]
fn a_linux_path_round_trips_through_its_windows_spelling() {
    let path = Path::new("/opt/game/amd_fidelityfx_loader_vk.dll");

    assert_eq!(
        to_windows(path),
        "Z:\\opt\\game\\amd_fidelityfx_loader_vk.dll"
    );
    assert_eq!(from_windows(&to_windows(path)), path);
}

#[test]
fn a_bare_file_name_stays_relative_once_its_separators_are_turned() {
    assert_eq!(
        from_windows("amd_fidelityfx_upscaler_vk.dll"),
        Path::new("amd_fidelityfx_upscaler_vk.dll")
    );
}
