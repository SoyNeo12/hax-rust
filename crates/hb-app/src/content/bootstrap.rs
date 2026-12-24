use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

pub const TOTAL_STEPS: u8 = 2;

#[derive(Clone, Debug)]
pub struct Progress {
    pub step: u8,
    pub name: &'static str,
    pub detail: String,
    pub bytes: u64,
    pub total: Option<u64>,
    pub done: bool,
    pub error: Option<String>,
}

impl Progress {
    fn step(step: u8, name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            step,
            name,
            detail: detail.into(),
            bytes: 0,
            total: None,
            done: false,
            error: None,
        }
    }
}

pub struct Bootstrap {
    rx: Receiver<Progress>,
    retry_tx: Sender<()>,
    pub state: Progress,
}

impl Bootstrap {
    pub fn start() -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let (retry_tx, retry_rx) = mpsc::channel::<()>();
        let need_ff = needs_ffmpeg();
        let need_yt = needs_ytdlp();
        if !need_ff && !need_yt {
            return None;
        }
        std::thread::Builder::new()
            .name("bootstrap".into())
            .spawn(move || run(tx, retry_rx))
            .ok()?;
        let (step, name, detail) = if need_ff {
            (1, "FFmpeg", "Comprobando FFmpeg…")
        } else {
            (2, "yt-dlp", "Comprobando yt-dlp…")
        };
        Some(Self {
            rx,
            retry_tx,
            state: Progress::step(step, name, detail),
        })
    }

    pub fn poll(&mut self) {
        while let Ok(p) = self.rx.try_recv() {
            self.state = p;
        }
    }

    pub fn retry(&mut self) {
        self.state.error = None;
        self.state.detail = "Reintentando…".into();
        let _ = self.retry_tx.send(());
    }

    pub fn done(&self) -> bool {
        self.state.done
    }

    pub fn failed(&self) -> bool {
        self.state.error.is_some()
    }
}

fn tools_dir() -> PathBuf {
    crate::ui::theme::config_dir().join("tools")
}

fn ffmpeg_dir() -> PathBuf {
    tools_dir().join("ffmpeg")
}

pub fn ffmpeg_bin_dir() -> PathBuf {
    ffmpeg_dir().join("bin")
}

#[cfg(windows)]
fn ffmpeg_dlls() -> &'static [&'static str] {
    &["avutil-58.dll", "swresample-4.dll", "avcodec-60.dll", "avformat-60.dll"]
}

pub fn ffmpeg_ready() -> bool {
    #[cfg(windows)]
    {
        if ffmpeg_present(&ffmpeg_bin_dir()) {
            return true;
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if ffmpeg_present(dir) {
                    return true;
                }
            }
        }
        if let Some(dir) = std::env::var_os("FFMPEG_DIR").map(|p| PathBuf::from(p).join("bin")) {
            if ffmpeg_present(&dir) {
                return true;
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        if ffmpeg_bin_dir().join("ffmpeg").is_file() {
            return true;
        }
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) {
                if dir.join("ffmpeg").is_file() {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(windows)]
fn ffmpeg_present(dir: &Path) -> bool {
    ffmpeg_dlls().iter().all(|dll| dir.join(dll).is_file())
}

fn needs_ffmpeg() -> bool {
    !ffmpeg_ready()
}

pub fn ytdlp_path() -> PathBuf {
    tools_dir().join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" })
}

pub fn ytdlp_ready() -> bool {
    ytdlp_path().is_file()
}

fn needs_ytdlp() -> bool {
    !ytdlp_ready()
}

fn send(tx: &Sender<Progress>, p: Progress) {
    let _ = tx.send(p);
}

static LAST_STEP: AtomicU64 = AtomicU64::new(1);

fn run(tx: Sender<Progress>, retry_rx: Receiver<()>) {
    loop {
        let result = install_all(&tx);
        match result {
            Ok(()) => {
                send(&tx, Progress {
                    step: TOTAL_STEPS,
                    name: "Listo",
                    detail: "Todo preparado.".into(),
                    bytes: 0,
                    total: None,
                    done: true,
                    error: None,
                });
                return;
            }
            Err(e) => {
                let step = LAST_STEP.load(Ordering::Relaxed).max(1) as u8;
                let name = if step == 1 { "FFmpeg" } else { "yt-dlp" };
                send(&tx, Progress {
                    step,
                    name,
                    detail: "No se pudo completar la instalación.".into(),
                    bytes: 0,
                    total: None,
                    done: false,
                    error: Some(e),
                });
                while retry_rx.recv().is_err() {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }
}

fn install_all(tx: &Sender<Progress>) -> Result<(), String> {
    std::fs::create_dir_all(tools_dir()).map_err(|e| e.to_string())?;

    if needs_ffmpeg() {
        LAST_STEP.store(1, Ordering::Relaxed);
        install_ffmpeg(tx)?;
    }

    if needs_ytdlp() {
        LAST_STEP.store(2, Ordering::Relaxed);
        install_ytdlp(tx)?;
    }

    Ok(())
}

fn install_ytdlp(tx: &Sender<Progress>) -> Result<(), String> {
    let asset = ytdlp_asset().ok_or_else(|| "Plataforma no soportada para yt-dlp".to_string())?;
    let url = format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset}");
    let dest = ytdlp_path();
    send(tx, Progress::step(2, "yt-dlp", "Descargando yt-dlp…"));
    download_file(&url, &dest, 2, "yt-dlp", tx)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755));
    }
    send(tx, Progress {
        step: 2,
        name: "yt-dlp",
        detail: "yt-dlp instalado.".into(),
        bytes: 0,
        total: None,
        done: false,
        error: None,
    });
    Ok(())
}

fn ytdlp_asset() -> Option<&'static str> {
    #[cfg(windows)]
    {
        if cfg!(target_arch = "x86_64") { Some("yt-dlp.exe") } else { Some("yt-dlp_x86.exe") }
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    { Some("yt-dlp_linux") }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    { Some("yt-dlp_linux_aarch64") }
    #[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
    { None }
}

fn install_ffmpeg(tx: &Sender<Progress>) -> Result<(), String> {
    #[cfg(not(windows))]
    {
        let url = ffmpeg_linux_url().ok_or_else(|| "Plataforma no soportada para FFmpeg".to_string())?;
        let archive = tools_dir().join("ffmpeg.bin.gz");
        let bin = ffmpeg_bin_dir().join("ffmpeg");
        send(tx, Progress::step(1, "FFmpeg", "Descargando FFmpeg…"));
        download_file(url, &archive, 1, "FFmpeg", tx)?;
        send(tx, Progress::step(1, "FFmpeg", "Instalando FFmpeg…"));
        if let Some(parent) = bin.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let result = (|| -> Result<(), String> {
            let file = std::fs::File::open(&archive).map_err(|e| e.to_string())?;
            let mut decoder = flate2::read::GzDecoder::new(file);
            let mut out = std::fs::File::create(&bin).map_err(|e| e.to_string())?;
            std::io::copy(&mut decoder, &mut out).map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())
        })();
        let _ = std::fs::remove_file(&archive);
        result?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755));
        }
        if !bin.is_file() {
            return Err("FFmpeg no quedó instalado correctamente.".into());
        }
        send(tx, Progress {
            step: 1,
            name: "FFmpeg",
            detail: "FFmpeg instalado.".into(),
            bytes: 0,
            total: None,
            done: false,
            error: None,
        });
        Ok(())
    }
    #[cfg(windows)]
    {
        let url = ffmpeg_windows_url().ok_or_else(|| "Plataforma no soportada para FFmpeg".to_string())?;
        let zip_path = tools_dir().join("ffmpeg-download.zip");
        let out_dir = ffmpeg_dir();
        send(tx, Progress::step(1, "FFmpeg", "Descargando FFmpeg…"));
        download_file(url, &zip_path, 1, "FFmpeg", tx)?;
        send(tx, Progress::step(1, "FFmpeg", "Extrayendo FFmpeg…"));
        extract_ffmpeg_zip(&zip_path, &out_dir)?;
        let _ = std::fs::remove_file(&zip_path);
        if !ffmpeg_present(&ffmpeg_bin_dir()) {
            return Err("FFmpeg se descargó pero no se encontraron las DLL necesarias.".into());
        }
        send(tx, Progress {
            step: 1,
            name: "FFmpeg",
            detail: "FFmpeg instalado.".into(),
            bytes: 0,
            total: None,
            done: false,
            error: None,
        });
        Ok(())
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn ffmpeg_linux_url() -> Option<&'static str> {
    Some("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.0/ffmpeg-linux-x64.gz")
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn ffmpeg_linux_url() -> Option<&'static str> {
    Some("https://github.com/eugeneware/ffmpeg-static/releases/download/b6.0/ffmpeg-linux-arm64.gz")
}

#[cfg(all(not(windows), not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "linux", target_arch = "aarch64")))))]
fn ffmpeg_linux_url() -> Option<&'static str> {
    None
}

#[cfg(windows)]
fn ffmpeg_windows_url() -> Option<&'static str> {
    if cfg!(target_arch = "x86_64") {
        Some("https://github.com/GyanD/codexffmpeg/releases/download/6.1.1/ffmpeg-6.1.1-full_build-shared.zip")
    } else {
        None
    }
}

#[cfg(windows)]
fn extract_ffmpeg_zip(zip: &Path, out_dir: &Path) -> Result<(), String> {
    if out_dir.exists() {
        let _ = std::fs::remove_dir_all(out_dir);
    }
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let tar_ok = std::process::Command::new("tar")
        .args(["-xf"])
        .arg(zip)
        .arg("-C")
        .arg(out_dir)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !tar_ok {
        let status = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Expand-Archive -LiteralPath $args[0] -DestinationPath $args[1] -Force",
            ])
            .arg(zip)
            .arg(out_dir)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("No se pudo extraer FFmpeg.".into());
        }
    }
    if ffmpeg_present(&out_dir.join("bin")) {
        return Ok(());
    }
    let entries = std::fs::read_dir(out_dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() && ffmpeg_present(&p.join("bin")) {
            let tmp = out_dir.with_extension("tmp_extract");
            let _ = std::fs::remove_dir_all(&tmp);
            if std::fs::rename(&p, &tmp).is_ok() {
                for e in std::fs::read_dir(out_dir).into_iter().flatten().flatten() {
                    let _ = std::fs::remove_dir_all(e.path());
                    let _ = std::fs::remove_file(e.path());
                }
                if let Ok(inner) = std::fs::read_dir(&tmp) {
                    for e in inner.flatten() {
                        let _ = std::fs::rename(e.path(), out_dir.join(e.file_name()));
                    }
                }
                let _ = std::fs::remove_dir_all(&tmp);
            }
            break;
        }
    }
    Ok(())
}

fn download_file(url: &str, dest: &Path, step: u8, name: &'static str, tx: &Sender<Progress>) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .redirects(5)
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(300))
        .timeout_write(Duration::from_secs(30))
        .user_agent(crate::content::music::http::USER_AGENT_PUBLIC)
        .build();
    let resp = agent.get(url).call().map_err(|e| format!("No se pudo descargar {name}: {e}"))?;
    let total = resp.header("content-length").and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.into_reader();
    let tmp = dest.with_extension("download");
    if let Some(parent) = dest.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    let mut bytes: u64 = 0;
    let mut last_report = std::time::Instant::now();
    loop {
        let n = reader.read(&mut buf).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Error descargando {name}: {e}")
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })?;
        bytes += n as u64;
        if last_report.elapsed() >= Duration::from_millis(120) {
            last_report = std::time::Instant::now();
            send(tx, Progress {
                step,
                name,
                detail: format!("Descargando {name}…"),
                bytes,
                total,
                done: false,
                error: None,
            });
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    Ok(())
}
