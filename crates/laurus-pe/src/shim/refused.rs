use super::Group;

fn refuse(name: &'static str) -> ! {
    tracing::error!(
        function = name,
        "a library called what laurus never provides, and the process ends"
    );

    std::process::abort()
}

macro_rules! refused {
    ($group:ident: $($name:literal)*) => {
        [$((Group::$group, $name, {
            unsafe extern "win64" fn refused() -> ! {
                refuse($name)
            }

            refused as *const () as usize
        })),*]
    };
}

pub fn symbols() -> Vec<(Group, &'static str, usize)> {
    let kernel = refused!(Kernel32:
        "RaiseException"
        "CreateDirectoryW" "CreateDirectoryExW" "CreateFileW" "CreateHardLinkW"
        "CreateSymbolicLinkW" "CopyFileW" "MoveFileExW" "FindClose" "FindFirstFileExW"
        "FindNextFileW" "GetDiskFreeSpaceExW" "GetFileAttributesExW" "GetFileAttributesW"
        "GetFileInformationByHandle" "GetFileInformationByHandleEx" "GetFinalPathNameByHandleW"
        "GetFullPathNameW" "GetTempPathW" "SetEndOfFile" "SetFileAttributesW"
        "SetFileInformationByHandle" "SetFilePointerEx" "SetFileTime" "DeviceIoControl"
        "VirtualProtect" "VirtualQuery" "GetCurrentDirectoryW" "SetCurrentDirectoryW"
        "GetStartupInfoW"
    );
    let crt = refused!(Ucrt:
        "fclose" "fgetc" "fgetpos" "fopen" "fread" "_fseeki64" "fsetpos"
        "_get_stream_buffer_pointers" "setvbuf" "ungetc" "_lock_file" "_unlock_file" "_waccess"
        "__stdio_common_vsprintf_s"
    );
    let runtime = refused!(VcRuntime:
        "__current_exception" "__current_exception_context"
    );
    let library = refused!(Msvcp:
        "??0?$codecvt@_WDU_Mbstatet@@@std@@QEAA@_K@Z"
        "??1?$codecvt@_WDU_Mbstatet@@@std@@MEAA@XZ"
        "??4?$_Yarn@D@std@@QEAAAEAV01@PEBD@Z"
        "?always_noconv@codecvt_base@std@@QEBA_NXZ"
        "??Bid@locale@std@@QEAA_KXZ"
        "?_CallInContext@_ContextCallback@details@Concurrency@@QEBAXV?$function@$$A6AXXZ@std@@_N@Z"
        "_Cnd_register_at_thread_exit"
        "_Cnd_unregister_at_thread_exit"
        "?_Fiopen@std@@YAPEAU_iobuf@@PEBDHH@Z"
        "?_Fiopen@std@@YAPEAU_iobuf@@PEB_WHH@Z"
        "?_Getcat@?$codecvt@DDU_Mbstatet@@@std@@SA_KPEAPEBVfacet@locale@2@PEBV42@@Z"
        "?id@?$codecvt@DDU_Mbstatet@@@std@@2V0locale@2@A"
        "?id@?$codecvt@_WDU_Mbstatet@@@std@@2V0locale@2@A"
        "?in@?$codecvt@DDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEBD1AEAPEBDPEAD3AEAPEAD@Z"
        "?in@?$codecvt@_WDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEBD1AEAPEBDPEA_W3AEAPEA_W@Z"
        "?_Locimp_Addfac@_Locimp@locale@std@@CAXPEAV123@PEAVfacet@23@_K@Z"
        "?_New_Locimp@_Locimp@locale@std@@CAPEAV123@AEBV123@@Z"
        "?out@?$codecvt@DDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEBD1AEAPEBDPEAD3AEAPEAD@Z"
        "?out@?$codecvt@_WDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEB_W1AEAPEB_WPEAD3AEAPEAD@Z"
        "?unshift@?$codecvt@DDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEAD1AEAPEAD@Z"
        "?_W_Getdays@_Locinfo@std@@QEBAPEBGXZ"
        "?_W_Getmonths@_Locinfo@std@@QEBAPEBGXZ"
        "?ReportUnhandledError@_ExceptionHolder@details@Concurrency@@AEAAXXZ"
        "?_Rethrow_future_exception@std@@YAXVexception_ptr@1@@Z"
        "?_Throw_C_error@std@@YAXH@Z"
        "?_Throw_future_error@std@@YAXAEBVerror_code@1@@Z"
        "?_Xbad_function_call@std@@YAXXZ"
    );
    let direct = refused!(D3d12:
        "D3D12SerializeRootSignature" "D3D12SerializeVersionedRootSignature"
    );

    kernel
        .into_iter()
        .chain(crt)
        .chain(runtime)
        .chain(library)
        .chain(direct)
        .collect()
}
