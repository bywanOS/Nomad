#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
fn ensure_single_instance() -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn CreateMutexW(
                lp_mutex_attributes: *mut std::ffi::c_void,
                b_initial_owner: i32,
                lp_name: *const u16,
            ) -> *mut std::ffi::c_void;
            fn GetLastError() -> u32;
            fn SetLastError(dwErrCode: u32);
        }

        SetLastError(0);
        let name: Vec<u16> = OsStr::new("Local\\NOMAD_SINGLE_INSTANCE_MUTEX")
            .encode_wide()
            .chain(Some(0))
            .collect();

        let handle = CreateMutexW(std::ptr::null_mut(), 1, name.as_ptr());
        if handle.is_null() || GetLastError() == 183 {
            // 183 = ERROR_ALREADY_EXISTS
            return false;
        }
    }
    true
}

fn main() {
    #[cfg(target_os = "windows")]
    if !ensure_single_instance() {
        // Another instance is already running; exit gracefully without fighting for webview lock
        std::process::exit(0);
    }

    std::panic::set_hook(Box::new(|info| {
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            format!("{:?}", info)
        };
        let loc = if let Some(loc) = info.location() {
            format!("{}:{}:{}", loc.file(), loc.line(), loc.column())
        } else {
            "unknown".to_string()
        };
        let err = format!("PANIC: {}\nat {}\n", msg, loc);
        let _ = std::fs::write("nomad_crash.log", &err);
        let _ = std::fs::write("C:\\Users\\Pongo\\AppData\\Local\\com.nomad.notch\\nomad_crash.log", &err);
    }));
    nomad_lib::run();
}
