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
fn the_libraries_xess_asks_of_windows_about_its_devices_fold_into_one_group() {
    for library in [
        "advapi32.dll",
        "SETUPAPI.dll",
        "CFGMGR32.dll",
        "ole32.dll",
        "SHLWAPI.dll",
        "dxgi.dll",
        "api-ms-win-devices-config-l1-1-1.dll",
    ] {
        assert_eq!(Group::of(library), Some(Group::Devices), "{library}");
    }

    assert_eq!(
        Group::of("api-ms-win-core-synch-l1-2-0.dll"),
        Some(Group::Kernel32)
    );
    assert_eq!(Group::of("d3d12.dll"), Some(Group::D3d12));
}

#[test]
fn user32_is_served_by_a_group_of_its_own() {
    assert_eq!(Group::of("USER32.dll"), Some(Group::User32));
    assert_eq!(Group::of("user32"), Some(Group::User32));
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
        (Group::Kernel32, "InitializeCriticalSectionAndSpinCount"),
        (Group::Kernel32, "CreateEventW"),
        (Group::Kernel32, "GetModuleHandleExA"),
        (Group::Ucrt, "_dupenv_s"),
        (Group::Ucrt, "wcstol"),
        (Group::VcRuntime, "__RTDynamicCast"),
        (Group::Devices, "CM_Locate_DevNodeW"),
        (Group::Devices, "StringFromGUID2"),
        (Group::Devices, "CreateDXGIFactory1"),
        (Group::Kernel32, "CreateThread"),
        (Group::Kernel32, "WaitForSingleObject"),
        (Group::Kernel32, "EnterCriticalSection"),
        (Group::Ucrt, "_wgetenv_s"),
        (Group::Ucrt, "sqrtf"),
        (Group::VcRuntime, "__current_exception"),
        (Group::User32, "EnumWindows"),
        (Group::User32, "OffsetRect"),
    ];

    for (group, name) in wanted {
        assert!(resolve(group, name).is_some(), "{group:?} serves no {name}");
    }
}

#[test]
fn nothing_refused_is_also_served() {
    let served: Vec<(Group, &str)> = served()
        .into_iter()
        .flat_map(|(group, entries)| entries.into_iter().map(move |(name, _)| (group, name)))
        .collect();

    let both: Vec<(Group, &str)> = refused::symbols()
        .into_iter()
        .map(|(group, name, _)| (group, name))
        .filter(|refused| served.contains(refused))
        .collect();

    assert_eq!(both, []);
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
