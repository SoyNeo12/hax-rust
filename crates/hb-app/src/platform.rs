use std::io;
#[cfg(not(windows))]
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
#[cfg(not(windows))]
use std::process::Stdio;

/// Process-wide settings that reduce latency and stutter.
pub(crate) fn tune_process() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{
            GetCurrentProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
            ABOVE_NORMAL_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        };
        let process = GetCurrentProcess();
        let _ = SetPriorityClass(process, ABOVE_NORMAL_PRIORITY_CLASS);
        // Opt out of EcoQoS so Windows does not park the game on slow cores or clocks.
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
        // Mesa and NVIDIA: no forced vsync and no frames queued ahead.
        // Anything the user already exported wins.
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
            GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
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
        for (program, args) in [
            ("wl-copy", [].as_slice()),
            ("xclip", ["-selection", "clipboard"].as_slice()),
            ("xsel", ["--clipboard", "--input"].as_slice()),
        ] {
            let mut command = Command::new(program);
            command
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let Ok(mut child) = command.spawn() else {
                continue;
            };
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return;
            }
        }
    }
}

pub fn clipboard_get() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HGLOBAL;
        use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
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
            let units = slice.iter().position(|&u| u == 0).map_or(slice, |p| &slice[..p]);
            let text = String::from_utf16_lossy(units);
            let _ = GlobalUnlock(mem);
            let _ = CloseClipboard();
            Some(text)
        }
    }
    #[cfg(not(windows))]
    {
        for (program, args) in [
            ("wl-paste", ["--no-newline"].as_slice()),
            ("xclip", ["-selection", "clipboard", "-o"].as_slice()),
            ("xsel", ["--clipboard", "--output"].as_slice()),
        ] {
            let output = Command::new(program)
                .args(args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            let Ok(output) = output else {
                continue;
            };
            if output.status.success() {
                return Some(String::from_utf8_lossy(&output.stdout).into_owned());
            }
        }
        None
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

pub fn pick_color(seed: &str) -> Option<String> {
    let rgb = u32::from_str_radix(seed.strip_prefix('#')?, 16).ok()? & 0xffffff;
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
    let text = String::from_utf8_lossy(&output.stdout);
    let text = text.trim();
    let text = text
        .strip_prefix("rgb(")
        .and_then(|value| value.strip_suffix(')'))
        .unwrap_or(text);
    let mut parts = text.split(',');
    let mut component = || parts.next()?.trim().parse::<u8>().ok();
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        component()?,
        component()?,
        component()?
    ))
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
    zenity.arg("--file-selection").arg(format!("--title={title}"));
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
