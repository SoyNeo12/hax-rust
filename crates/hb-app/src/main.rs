#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod captcha;
mod content;
mod host;
mod platform;
mod recorder;
mod render;
mod replay_files;
use hb_proto::simulation as sim;
mod ui;
mod video_export;

fn main() {
    prepare_console();
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    if command
        .as_ref()
        .is_some_and(|a| a == "--version" || a == "-V")
    {
        println!("PandaRust {}", content::version::current());
        return;
    }
    if command.as_ref().is_some_and(|a| a == "--apply-update") {
        let result = match (args.next(), args.next(), args.next()) {
            (Some(stage), Some(install), Some(pid)) => {
                let pid = pid.to_string_lossy().parse().unwrap_or(0);
                content::updater::run_update_helper(
                    std::path::Path::new(&stage),
                    std::path::Path::new(&install),
                    pid,
                )
            }
            _ => Err("Uso: panda-hb --apply-update <nuevo> <instalacion> <pid>".into()),
        };
        if let Err(error) = result {
            eprintln!("PandaRust: {error}");
            std::process::exit(1);
        }
        return;
    }
    let result = if command.as_ref().is_some_and(|a| a == "--bench-replay") {
        match (args.next(), args.next()) {
            (Some(path), None) => app::bench_replay(std::path::Path::new(&path)),
            _ => Err("Uso: panda-hb --bench-replay <partido.hbr2>".into()),
        }
    } else if command.as_ref().is_some_and(|a| a == "--bench-memory") {
        ui::memory_bench::run()
    } else {
        app::run(
            command.as_ref().is_some_and(|a| a == "--profile-room"),
            command.as_ref().is_some_and(|a| a == "--profile-memory"),
        )
    };
    if let Err(error) = result {
        eprintln!("PandaRust: {error}");
        std::process::exit(1);
    }
}

#[cfg(all(windows, not(debug_assertions)))]
fn prepare_console() {
    use std::ffi::c_void;
    use std::ptr;

    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attributes: *mut c_void,
            creation_disposition: u32,
            flags_and_attributes: u32,
            template_file: *mut c_void,
        ) -> *mut c_void;
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn SetStdHandle(std_handle: u32, handle: *mut c_void) -> i32;
    }

    const ATTACH_PARENT_PROCESS: u32 = 0xffff_ffff;
    const STD_INPUT_HANDLE: u32 = 0xffff_fff6;
    const STD_OUTPUT_HANDLE: u32 = 0xffff_fff5;
    const STD_ERROR_HANDLE: u32 = 0xffff_fff4;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

    fn is_missing(handle: *mut c_void) -> bool {
        handle.is_null() || handle == INVALID_HANDLE_VALUE
    }

    fn open(name: &str, access: u32) -> *mut c_void {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        unsafe {
            CreateFileW(
                wide.as_ptr(),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null_mut(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            )
        }
    }

    unsafe {
        let stdin = GetStdHandle(STD_INPUT_HANDLE);
        let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
        let stderr = GetStdHandle(STD_ERROR_HANDLE);
        if !is_missing(stdin) && !is_missing(stdout) && !is_missing(stderr) {
            return;
        }
        let attached = AttachConsole(ATTACH_PARENT_PROCESS) != 0;
        if is_missing(stdout) {
            let handle = if attached {
                open("CONOUT$", GENERIC_READ | GENERIC_WRITE)
            } else {
                open("NUL", GENERIC_WRITE)
            };
            if !is_missing(handle) {
                SetStdHandle(STD_OUTPUT_HANDLE, handle);
            }
        }
        if is_missing(stderr) {
            let handle = if attached {
                open("CONOUT$", GENERIC_WRITE)
            } else {
                open("NUL", GENERIC_WRITE)
            };
            if !is_missing(handle) {
                SetStdHandle(STD_ERROR_HANDLE, handle);
            }
        }
        if is_missing(stdin) {
            let handle = if attached {
                open("CONIN$", GENERIC_READ | GENERIC_WRITE)
            } else {
                open("NUL", GENERIC_READ)
            };
            if !is_missing(handle) {
                SetStdHandle(STD_INPUT_HANDLE, handle);
            }
        }
    }
}

#[cfg(not(all(windows, not(debug_assertions))))]
fn prepare_console() {}
