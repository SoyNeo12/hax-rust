use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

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
    let script = concat!(
        "[Console]::InputEncoding=[System.Text.UTF8Encoding]::new($false); ",
        "$s=[Console]::In.ReadToEnd(); Set-Clipboard -Value $s"
    );
    let mut command = Command::new("powershell");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut command);
    let Ok(mut child) = command.spawn() else {
        return;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let _ = child.wait();
}

pub fn clipboard_get() -> Option<String> {
    let script = concat!(
        "[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new(); ",
        "$s=Get-Clipboard -Raw; if ($null -ne $s) { [Console]::Out.Write($s) }"
    );
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    hide_window(&mut command);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn open_url(url: &str) -> io::Result<()> {
    let mut command = Command::new("cmd");
    command.args(["/C", "start", "", url]);
    hide_window(&mut command);
    command.spawn()?;
    Ok(())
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
    )
}

pub fn pick_stadium_file() -> Option<PathBuf> {
    dialog(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d=New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Filter='Stadium|*.hbs;*.json;*.json5'; \
         if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){Write-Output $d.FileName}",
        "Abrir estadio",
    )
}

pub fn pick_file(title: &str) -> Option<PathBuf> {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Title='{title}'; \
         if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){{Write-Output $d.FileName}}"
    );
    dialog(&script, title)
}

pub fn save_file(title: &str, default_name: &str) -> Option<PathBuf> {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.SaveFileDialog; \
         $d.Title='{}'; $d.FileName='{}'; \
         if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){{Write-Output $d.FileName}}",
        escape(title),
        escape(default_name)
    );
    dialog(&script, title)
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

fn dialog(script: &str, _title: &str) -> Option<PathBuf> {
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

fn escape(value: &str) -> String {
    value.replace('\'', "''")
}
