use std::io;
use std::path::PathBuf;
use std::process::Command;
#[cfg(not(windows))]
use std::process::Stdio;

pub(crate) fn tune_process() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{
            ABOVE_NORMAL_PRIORITY_CLASS, GetCurrentProcess,
            PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetPriorityClass,
            SetProcessInformation,
        };
        let process = GetCurrentProcess();
        let _ = SetPriorityClass(process, ABOVE_NORMAL_PRIORITY_CLASS);
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        let _ = SetProcessInformation(
            process,
            ProcessPowerThrottling,
            (&raw const state).cast(),
            std::mem::size_of_val(&state) as u32,
        );
    }
    #[cfg(target_os = "linux")]
    {
        for (name, value) in [
            ("vblank_mode", "0"),
            ("__GL_SYNC_TO_VBLANK", "0"),
            ("__GL_MaxFramesAllowed", "1"),
        ] {
            if std::env::var_os(name).is_none() {
                std::env::set_var(name, value);
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn install_x11_error_handler() {
    use std::ffi::{c_char, c_int, c_void};
    use std::os::raw::c_ulong;
    use std::sync::OnceLock;

    #[repr(C)]
    struct ErrorEvent {
        _type: c_int,
        _display: *mut c_void,
        _resourceid: c_ulong,
        _serial: c_ulong,
        error_code: u8,
        _request_code: u8,
        _minor_code: u8,
    }

    type ErrorHandler = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;

    static DEFAULT: OnceLock<Option<ErrorHandler>> = OnceLock::new();

    unsafe extern "C" fn handler(display: *mut c_void, event: *mut c_void) -> c_int {
        let error = &*(event as *const ErrorEvent);
        if error.error_code == 3 || error.error_code == 9 {
            return 0;
        }
        if let Some(default) = DEFAULT.get().copied().flatten() {
            return default(display, event);
        }
        0
    }

    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    unsafe {
        let lib = dlopen(b"libX11.so.6\0".as_ptr().cast(), 1);
        if lib.is_null() {
            return;
        }
        let set = dlsym(lib, b"XSetErrorHandler\0".as_ptr().cast());
        let default = dlsym(lib, b"_XDefaultError\0".as_ptr().cast());
        if set.is_null() {
            return;
        }
        DEFAULT.get_or_init(|| {
            if default.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, ErrorHandler>(default))
            }
        });
        let set: unsafe extern "C" fn(Option<ErrorHandler>) -> ErrorHandler =
            std::mem::transmute(set);
        set(Some(handler));
    }
}

pub(crate) fn hide_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

pub fn clipboard_set(text: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows::Win32::System::Memory::{
            GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
        };

        const CF_UNICODETEXT: u32 = 13;
        unsafe {
            let mut opened = false;
            for _ in 0..6 {
                if OpenClipboard(None).is_ok() {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            if !opened {
                return;
            }
            let _ = EmptyClipboard();
            let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) else {
                let _ = CloseClipboard();
                return;
            };
            let ptr = GlobalLock(mem);
            if ptr.is_null() {
                let _ = CloseClipboard();
                return;
            }
            std::ptr::copy_nonoverlapping(units.as_ptr(), ptr.cast::<u16>(), units.len());
            let _ = GlobalUnlock(mem);
            let _ = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0)));
            let _ = CloseClipboard();
        }
    }
    #[cfg(not(windows))]
    {
        clipboard::set(text);
    }
}

pub fn clipboard_get() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HGLOBAL;
        use windows::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, OpenClipboard,
        };
        use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

        const CF_UNICODETEXT: u32 = 13;
        unsafe {
            let mut opened = false;
            for _ in 0..6 {
                if OpenClipboard(None).is_ok() {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            if !opened {
                return None;
            }
            let Ok(handle) = GetClipboardData(CF_UNICODETEXT) else {
                let _ = CloseClipboard();
                return None;
            };
            let mem = HGLOBAL(handle.0);
            let ptr = GlobalLock(mem);
            if ptr.is_null() {
                let _ = CloseClipboard();
                return None;
            }
            let len = GlobalSize(mem) / 2;
            let slice = std::slice::from_raw_parts(ptr.cast::<u16>(), len);
            let units = slice
                .iter()
                .position(|&u| u == 0)
                .map_or(slice, |p| &slice[..p]);
            let text = String::from_utf16_lossy(units);
            let _ = GlobalUnlock(mem);
            let _ = CloseClipboard();
            Some(text)
        }
    }
    #[cfg(not(windows))]
    clipboard::get()
}

#[cfg(not(windows))]
mod clipboard {
    use std::io::Read;
    use std::process::{Child, Command, Stdio};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    const CHILD_TIMEOUT: Duration = Duration::from_millis(800);

    static CACHE: OnceLock<Mutex<String>> = OnceLock::new();

    fn cache() -> &'static Mutex<String> {
        CACHE.get_or_init(|| Mutex::new(String::new()))
    }

    fn init() {
        static START: OnceLock<()> = OnceLock::new();
        START.get_or_init(|| {
            std::thread::Builder::new()
                .name("hb-clipboard".into())
                .spawn(|| loop {
                    if let Some(text) = read_system() {
                        if let Ok(mut slot) = cache().lock() {
                            if *slot != text {
                                *slot = text;
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(250));
                })
                .expect("spawn clipboard thread");
        });
    }

    pub fn get() -> Option<String> {
        init();
        cache().lock().ok().and_then(|s| {
            if s.is_empty() {
                None
            } else {
                Some(s.clone())
            }
        })
    }

    pub fn set(text: &str) {
        init();
        if let Ok(mut slot) = cache().lock() {
            slot.clear();
            slot.push_str(text);
        }
        macroquad::miniquad::window::clipboard_set(text);
    }


    fn wayland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
    }

    fn read_system() -> Option<String> {
        let commands: &[(&str, &[&str])] = if wayland() {
            &[
                ("wl-paste", &["--no-newline"]),
                ("xclip", &["-selection", "clipboard", "-o"]),
                ("xsel", &["--clipboard", "--output"]),
            ]
        } else {
            &[
                ("xclip", &["-selection", "clipboard", "-o"]),
                ("xsel", &["--clipboard", "--output"]),
            ]
        };
        for &(program, args) in commands {
            let mut command = Command::new(program);
            command
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            if let Some(output) = output_limited(&mut command, CHILD_TIMEOUT) {
                return Some(String::from_utf8_lossy(&output).into_owned());
            }
        }
        None
    }

    fn output_limited(command: &mut Command, timeout: Duration) -> Option<Vec<u8>> {
        let mut child = command.spawn().ok()?;
        let stdout = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut pipe) = stdout {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        });
        if !wait_limited(&mut child, timeout) {
            let _ = reader.join();
            return None;
        }
        let ok = child.wait().ok().is_some_and(|s| s.success());
        let buf = reader.join().ok()?;
        if ok { Some(buf) } else { None }
    }

    fn wait_limited(child: &mut Child, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => return true,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
            }
        }
    }
}

pub fn open_url(url: &str) -> io::Result<()> {
    #[cfg(windows)]
    {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", "", url]);
        hide_window(&mut command);
        command.spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(())
    }
}

pub fn restart_app() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let mut command = Command::new(exe);
    command.args(args);
    command.current_dir(std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    hide_window(&mut command);
    command.spawn()?;
    Ok(())
}

pub fn pick_image() -> Option<PathBuf> {
    dialog(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d=New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Filter='Images|*.png;*.jpg;*.jpeg;*.webp;*.gif'; \
         if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){Write-Output $d.FileName}",
        "Seleccionar imagen",
        None,
    )
}

pub fn pick_stadium_file() -> Option<PathBuf> {
    dialog(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d=New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Filter='Stadium|*.hbs;*.json;*.json5'; \
         if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){Write-Output $d.FileName}",
        "Abrir estadio",
        None,
    )
}

pub fn pick_file(title: &str) -> Option<PathBuf> {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Title='{title}'; \
         if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){{Write-Output $d.FileName}}"
    );
    dialog(&script, title, None)
}

pub fn save_file(title: &str, default_name: &str) -> Option<PathBuf> {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.SaveFileDialog; \
         $d.Title='{}'; $d.FileName='{}'; \
         if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){{Write-Output $d.FileName}}",
        escape(title),
        escape(default_name)
    );
    dialog(&script, title, Some(default_name))
}

fn parse_seed(seed: &str) -> Option<u32> {
    let digits = seed.trim().trim_start_matches('#');
    if !digits.is_ascii() {
        return None;
    }
    match digits.len() {
        3 => {
            let v = u32::from_str_radix(digits, 16).ok()?;
            let expand = |n: u32| (n & 0xf) * 0x11;
            Some(expand(v >> 8) << 16 | expand(v >> 4) << 8 | expand(v))
        }
        6 => u32::from_str_radix(digits, 16).ok(),
        _ => None,
    }
}

fn parse_dialog_color(output: &str) -> Option<String> {
    let text = output.trim();
    let text = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))
        .map(|rest| rest.trim_end_matches(')'))
        .unwrap_or(text);
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }
        let channel = |i: usize, width: usize| {
            u8::from_str_radix(hex.get(i * width..i * width + 2)?, 16).ok()
        };
        let (r, g, b) = match hex.len() {
            6 | 8 => (channel(0, 2)?, channel(1, 2)?, channel(2, 2)?),
            12 => (channel(0, 4)?, channel(1, 4)?, channel(2, 4)?),
            _ => return None,
        };
        return Some(format!("#{r:02x}{g:02x}{b:02x}"));
    }
    let mut parts = text.split(',');
    let mut component = || {
        let value = parts.next()?.trim().parse::<f32>().ok()?;
        Some(value.round().clamp(0., 255.) as u8)
    };
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        component()?,
        component()?,
        component()?
    ))
}

pub fn color_dialog_available() -> bool {
    #[cfg(windows)]
    {
        true
    }
    #[cfg(not(windows))]
    {
        static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *AVAILABLE.get_or_init(|| ["zenity", "kdialog"].iter().any(|name| in_path(name)))
    }
}

#[cfg(not(windows))]
fn in_path(program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            std::fs::metadata(dir.join(program))
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
    })
}

pub fn pick_color(seed: &str) -> Option<String> {
    let rgb = parse_seed(seed).unwrap_or(0xffffff) & 0xffffff;
    #[cfg(windows)]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d=New-Object System.Windows.Forms.ColorDialog; $d.FullOpen=$true; \
             $d.Color=[Drawing.ColorTranslator]::FromHtml('#{rgb:06x}'); \
             if($d.ShowDialog() -eq 'OK'){{ Write-Output ($d.Color.R.ToString() + ',' + $d.Color.G + ',' + $d.Color.B) }}"
        );
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-STA", "-Command", &script]);
        hide_window(&mut command);
        let output = command.output().ok()?;
        if !output.status.success() {
            return None;
        }
        parse_dialog_color(&String::from_utf8_lossy(&output.stdout))
    }
    #[cfg(not(windows))]
    {
        let hex = format!("#{rgb:06x}");
        let mut zenity = Command::new("zenity");
        zenity
            .arg("--color-selection")
            .arg("--title=Color")
            .arg(format!("--color={hex}"));
        let mut kdialog = Command::new("kdialog");
        kdialog
            .arg("--title")
            .arg("Color")
            .arg("--getcolor")
            .arg("--default")
            .arg(&hex);
        for mut command in [zenity, kdialog] {
            let Ok(output) = command.stdin(Stdio::null()).stderr(Stdio::null()).output() else {
                continue;
            };
            if !output.status.success() {
                return None;
            }
            return parse_dialog_color(&String::from_utf8_lossy(&output.stdout));
        }
        eprintln!("Instal\u{e1} zenity o kdialog para elegir colores.");
        None
    }
}

#[cfg(windows)]
fn dialog(script: &str, _title: &str, _save: Option<&str>) -> Option<PathBuf> {
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-STA", "-Command", script]);
    hide_window(&mut command);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

#[cfg(not(windows))]
fn dialog(_script: &str, title: &str, save: Option<&str>) -> Option<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());

    let mut zenity = Command::new("zenity");
    zenity
        .arg("--file-selection")
        .arg(format!("--title={title}"));
    if let Some(name) = save {
        zenity
            .arg("--save")
            .arg(format!("--filename={home}/{name}"));
    }

    let mut kdialog = Command::new("kdialog");
    kdialog.arg("--title").arg(title);
    match save {
        Some(name) => kdialog
            .arg("--getsavefilename")
            .arg(format!("{home}/{name}")),
        None => kdialog.arg("--getopenfilename").arg(&home),
    };

    for mut command in [zenity, kdialog] {
        let Ok(output) = command.stderr(Stdio::null()).output() else {
            continue;
        };
        if !output.status.success() {
            return None;
        }
        let path = String::from_utf8_lossy(&output.stdout);
        let path = path.trim_end_matches('\n');
        return (!path.is_empty()).then(|| PathBuf::from(path));
    }
    eprintln!("Instalá zenity o kdialog para elegir archivos.");
    None
}

fn escape(value: &str) -> String {
    value.replace('\'', "''")
}
