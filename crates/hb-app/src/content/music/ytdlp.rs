use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use std::io::Read;

use super::media_file::{active, cached_path, MediaFile};

const UPDATE_CHECK_SECS: u64 = 60 * 60 * 24;

fn tools_dir() -> PathBuf {
    crate::ui::theme::config_dir().join("tools")
}

fn bin_name() -> &'static str {
    #[cfg(windows)]
    {
        "yt-dlp.exe"
    }
    #[cfg(not(windows))]
    {
        "yt-dlp"
    }
}

fn release_asset_name() -> Option<&'static str> {
    #[cfg(windows)]
    {
        if cfg!(target_arch = "x86_64") {
            Some("yt-dlp.exe")
        } else {
            Some("yt-dlp_x86.exe")
        }
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Some("yt-dlp_linux")
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        Some("yt-dlp_linux_aarch64")
    }
    #[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
    {
        None
    }
}

fn managed_path() -> PathBuf {
    crate::content::bootstrap::ytdlp_path()
}

fn path_binary() -> Option<PathBuf> {
    #[cfg(windows)]
    let names: &[&str] = &["yt-dlp.exe", "yt-dlp"];
    #[cfg(not(windows))]
    let names: &[&str] = &["yt-dlp"];
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn download_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn download_to(url: &str, dest: &Path) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .redirects(5)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(180))
        .timeout_write(Duration::from_secs(10))
        .user_agent(super::http::USER_AGENT_PUBLIC)
        .build();
    let resp = agent.get(url).call().map_err(|e| e.to_string())?;
    let tmp = dest.with_extension("download");
    let result = (|| -> Result<u64, String> {
        let mut reader = resp.into_reader();
        let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let bytes = std::io::copy(&mut reader, &mut file).map_err(|e| e.to_string())?;
        std::io::Write::flush(&mut file).map_err(|e| e.to_string())?;
        Ok(bytes)
    })();
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    if bytes < 1024 * 256 {
        let _ = std::fs::remove_file(&tmp);
        return Err("descarga de yt-dlp demasiado pequeña".into());
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

fn latest_release_url() -> Result<String, String> {
    let asset = release_asset_name().ok_or_else(|| "plataforma no soportada para yt-dlp".to_string())?;
    Ok(format!("https://github.com/yt-dlp/yt-dlp/releases/latest/download/{asset}"))
}

fn ensure_managed(cancel: &AtomicBool) -> Result<PathBuf, String> {
    let dest = managed_path();
    if dest.is_file() {
        return Ok(dest);
    }
    let _guard = download_lock().lock().map_err(|_| "lock yt-dlp".to_string())?;
    if dest.is_file() {
        return Ok(dest);
    }
    active(cancel)?;
    std::fs::create_dir_all(tools_dir()).map_err(|e| e.to_string())?;
    let url = latest_release_url()?;
    super::http::audio_debug_pub(|| format!("yt-dlp: descargando {url}"));
    download_to(&url, &dest)?;
    Ok(dest)
}

fn should_update() -> bool {
    let meta = std::fs::metadata(managed_path()).ok();
    let Some(meta) = meta else { return false; };
    let modified = meta.modified().ok();
    let Some(modified) = modified else { return true; };
    modified.elapsed().unwrap_or_default() > Duration::from_secs(UPDATE_CHECK_SECS)
}

pub fn ensure_ytdlp(cancel: &AtomicBool) -> Result<PathBuf, String> {
    if crate::content::bootstrap::ytdlp_ready() {
        spawn_background_update();
        return Ok(managed_path());
    }
    if let Some(path) = path_binary() {
        return Ok(path);
    }
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("cancelado".into());
    }
    Err("yt-dlp no está instalado. Reiniciá PandaRust para instalar los componentes necesarios.".into())
}

pub fn spawn_background_update() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        std::thread::spawn(|| {
            let dest = managed_path();
            if !dest.is_file() || !should_update() {
                return;
            }
            let _guard = match download_lock().lock() { Ok(g) => g, Err(_) => return };
            if !dest.is_file() || !should_update() {
                return;
            }
            let Ok(url) = latest_release_url() else { return };
            super::http::audio_debug_pub(|| "yt-dlp: actualización en segundo plano".to_string());
            match download_to(&url, &dest) {
                Ok(()) => super::http::audio_debug_pub(|| "yt-dlp: listo en segundo plano".to_string()),
                Err(e) => super::http::audio_debug_pub(|| {
                    format!("yt-dlp: actualización en segundo plano falló: {e}")
                }),
            }
        });
    });
}

fn run_ytdlp(ytdlp: &Path, args: &[&str], cancel: &AtomicBool) -> Result<String, String> {
    let mut cmd = Command::new(ytdlp);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| format!("no se pudo ejecutar yt-dlp: {e}"))?;

    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cancelado".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = String::new();
                let mut err = String::new();
                if let Some(mut s) = child.stdout.take() { let _ = s.read_to_string(&mut out); }
                if let Some(mut s) = child.stderr.take() { let _ = s.read_to_string(&mut err); }
                if status.success() {
                    return Ok(out);
                }
                let msg = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("yt-dlp falló").trim();
                return Err(msg.to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(80)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

pub fn resolve_audio_url(video_id: &str, cancel: &AtomicBool) -> Result<(String, Option<f64>), String> {
    let ytdlp = ensure_ytdlp(cancel)?;
    active(cancel)?;
    super::http::audio_debug_pub(|| format!("yt-dlp: resolviendo {video_id}"));
    let url = format!("https://www.youtube.com/watch?v={video_id}");
    let out = run_ytdlp(&ytdlp, &[
        "-f", "bestaudio[ext=m4a]/bestaudio[ext=webm]/bestaudio/best",
        "--no-playlist",
        "--no-warnings",
        "--get-url",
        "--get-duration",
        &url,
    ], cancel)?;
    let mut lines = out.lines().map(str::trim).filter(|l| !l.is_empty());
    let a = lines.next().unwrap_or_default().to_string();
    let b = lines.next().unwrap_or_default().to_string();
    let (duration_s, media_url) = if a.starts_with("http://") || a.starts_with("https://") {
        (parse_duration(&b), a)
    } else {
        (parse_duration(&a), b)
    };
    if !(media_url.starts_with("http://") || media_url.starts_with("https://")) {
        return Err("yt-dlp no devolvió URL de audio".into());
    }
    Ok((media_url, duration_s))
}

fn parse_duration(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    let nums: Option<Vec<f64>> = parts.iter().map(|p| p.parse::<f64>().ok()).collect();
    let nums = nums?;
    match nums.as_slice() {
        [s] => Some(*s),
        [m, s] => Some(m * 60.0 + s),
        [h, m, s] => Some(h * 3600.0 + m * 60.0 + s),
        _ => None,
    }
}

fn find_downloaded_file(tmp: &Path) -> Option<PathBuf> {
    if std::fs::metadata(tmp).map(|m| m.len()).unwrap_or(0) >= 16 * 1024 {
        return Some(tmp.to_path_buf());
    }
    let parent = tmp.parent()?;
    let stem = tmp.file_stem()?.to_string_lossy().to_string();
    let mut best: Option<(PathBuf, u64)> = None;
    for entry in std::fs::read_dir(parent).ok()? {
        let Ok(entry) = entry else { continue; };
        let p = entry.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if !name.starts_with(&stem) { continue; }
        if name.ends_with(".part") || name.ends_with(".ytdl") { continue; }
        let len = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        if len < 16 * 1024 { continue; }
        if best.as_ref().map(|(_, b)| len > *b).unwrap_or(true) {
            best = Some((p, len));
        }
    }
    best.map(|(p, _)| p)
}

pub fn download_audio(
    video_id: &str,
    cancel: &AtomicBool,
    mut opening: impl FnMut(&Path),
) -> Result<MediaFile, String> {
    let ytdlp = ensure_ytdlp(cancel)?;
    active(cancel)?;
    let dest = cached_path(video_id);
    if let Some(parent) = dest.parent() { let _ = std::fs::create_dir_all(parent); }

    let tmp = dest.with_extension("download");
    let _ = std::fs::remove_file(&tmp);

    if let Some(parent) = dest.parent() {
        if let Ok(rd) = std::fs::read_dir(parent) {
            let stem = tmp.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            for e in rd.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if !stem.is_empty() && name.starts_with(&stem) && p != tmp {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }

    let url = format!("https://www.youtube.com/watch?v={video_id}");
    let mut cmd = Command::new(&ytdlp);
    cmd.arg("-f").arg("bestaudio[ext=m4a]/bestaudio[ext=webm]/bestaudio[acodec^=mp4a]/bestaudio/best")
        .arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--no-progress")
        .arg("--newline")
        .arg("--no-part")
        .arg("-o").arg(&tmp)
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| format!("no se pudo ejecutar yt-dlp: {e}"))?;
    super::http::audio_debug_pub(|| format!("yt-dlp: descargando audio {video_id}"));

    let mut sent_opening = false;
    let mut last_opening: u64 = 0;
    let mut last_size: u64 = 0;
    let mut last_growth = std::time::Instant::now();
    let mut preview_path: Option<PathBuf> = None;
    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(p) = &preview_path { let _ = std::fs::remove_file(p); }
            let _ = std::fs::remove_file(&tmp);
            return Err("cancelado".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    let found = find_downloaded_file(&tmp)
                        .or_else(|| preview_path.clone().filter(|p| p.exists()));
                    let Some(found) = found else {
                        let _ = std::fs::remove_file(&tmp);
                        return Err("yt-dlp no generó audio".into());
                    };
                    let size = std::fs::metadata(&found).map(|m| m.len()).unwrap_or(0);
                    if size < 16 * 1024 {
                        let _ = std::fs::remove_file(&found);
                        return Err("yt-dlp no generó audio".into());
                    }
                    let _ = std::fs::remove_file(&dest);
                    if found != dest {
                        if std::fs::rename(&found, &dest).is_err() {
                            std::fs::copy(&found, &dest).map_err(|e| e.to_string())?;
                            let _ = std::fs::remove_file(&found);
                        }
                    }

                    if let Some(parent) = dest.parent() {
                        if let Ok(rd) = std::fs::read_dir(parent) {
                            let stem = tmp.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                            for e in rd.flatten() {
                                let p = e.path();
                                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                                if !stem.is_empty() && name.starts_with(&stem) && p != dest {
                                    let _ = std::fs::remove_file(p);
                                }
                            }
                        }
                    }
                    return Ok(MediaFile::from_cached(dest));
                } else {
                    let mut err = String::new();
                    if let Some(mut s) = child.stderr.take() { let _ = s.read_to_string(&mut err); }
                    if let Some(p) = &preview_path { let _ = std::fs::remove_file(p); }
                    let _ = std::fs::remove_file(&tmp);
                    let msg = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("yt-dlp falló").trim();
                    return Err(msg.to_string());
                }
            }
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(p) = &preview_path { let _ = std::fs::remove_file(p); }
                let _ = std::fs::remove_file(&tmp);
                return Err(e.to_string());
            }
        }

        let current = find_downloaded_file(&tmp).or_else(|| preview_path.clone().filter(|p| p.exists()));
        if let Some(p) = current {
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            if size != last_size {
                last_size = size;
                last_growth = std::time::Instant::now();
            } else if last_growth.elapsed() > Duration::from_secs(25) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&p);
                let _ = std::fs::remove_file(&tmp);
                return Err("yt-dlp se quedó sin descargar datos".into());
            }
            let milestone = if !sent_opening { 512 * 1024 } else { last_opening.saturating_add(96 * 1024 * 1024) };
            if size >= milestone && size >= 256 * 1024 {
                sent_opening = true;
                last_opening = size;
                preview_path = Some(p.clone());
                opening(&p);
            }
        } else if last_growth.elapsed() > Duration::from_secs(25) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&tmp);
            return Err("yt-dlp se quedó sin descargar datos".into());
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}
