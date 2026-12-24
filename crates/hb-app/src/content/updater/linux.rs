use super::{download, release_asset_name, set, Progress, Release, Status};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

const INSTALL_ROOT: &str = "/opt/app-panda";
const LAUNCHER: &str = "/usr/bin/panda-hb";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Package {
    Zip,
    AppImage,
    Flatpak,
    Deb,
    Rpm,
    Pacman,
}

impl Package {
    pub(super) fn current() -> Self {
        static CURRENT: OnceLock<Package> = OnceLock::new();
        *CURRENT.get_or_init(detect)
    }

    pub(super) fn asset_suffix(self) -> &'static str {
        match self {
            Self::Zip => release_asset_name(),
            Self::AppImage => "x86_64.appimage",
            Self::Flatpak => "x86_64.flatpak",
            Self::Deb => "_amd64.deb",
            Self::Rpm => ".x86_64.rpm",
            Self::Pacman => "-x86_64.pkg.tar.zst",
        }
    }
}

fn detect() -> Package {
    if Path::new("/.flatpak-info").exists() {
        return Package::Flatpak;
    }
    let Ok(exe) = std::env::current_exe() else {
        return Package::Zip;
    };
    let inside_appdir = std::env::var_os("APPDIR")
        .and_then(|dir| fs::canonicalize(dir).ok())
        .is_some_and(|dir| exe.starts_with(dir));
    if inside_appdir && std::env::var_os("APPIMAGE").is_some() {
        return Package::AppImage;
    }
    if !exe.starts_with(INSTALL_ROOT) {
        return Package::Zip;
    }
    [
        ("dpkg", "-S", Package::Deb),
        ("rpm", "-qf", Package::Rpm),
        ("pacman", "-Qo", Package::Pacman),
    ]
    .into_iter()
    .find(|(program, flag, _)| run(Command::new(program).arg(flag).arg(&exe)).is_ok())
    .map_or(Package::Zip, |(_, _, package)| package)
}

pub(super) fn install(
    package: Package,
    release: &Release,
    progress: &Arc<Mutex<Progress>>,
) -> Result<(), String> {
    match package {
        Package::AppImage => appimage(release, progress),
        Package::Flatpak => flatpak(release, progress),
        _ => system(package, release, progress),
    }?;
    set(progress, Status::Ready, 100, "");
    Ok(())
}

fn fetch(release: &Release, target: &Path, progress: &Arc<Mutex<Progress>>) -> Result<(), String> {
    download(&release.url, release.size, target, progress)?;
    let received = fs::metadata(target)
        .map_err(|error| error.to_string())?
        .len();
    if release.size > 0 && received != release.size {
        let _ = fs::remove_file(target);
        return Err("la descarga quedó incompleta".to_string());
    }
    set(progress, Status::Installing, 95, "");
    Ok(())
}

fn appimage(release: &Release, progress: &Arc<Mutex<Progress>>) -> Result<(), String> {
    let current = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .ok_or_else(|| "no se encontró el AppImage".to_string())?;
    let mut partial = current.clone().into_os_string();
    partial.push(".new");
    let partial = PathBuf::from(partial);
    fetch(release, &partial, progress)?;
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o755))
        .and_then(|()| fs::rename(&partial, &current))
        .map_err(|error| {
            let _ = fs::remove_file(&partial);
            format!("no se pudo reemplazar el AppImage: {error}")
        })?;
    relaunch(&current)
}

fn flatpak(release: &Release, progress: &Arc<Mutex<Progress>>) -> Result<(), String> {
    let id = std::env::var("FLATPAK_ID").map_err(|_| "no se encontró el id de Flatpak")?;
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "no se encontró la caché de Flatpak".to_string())?;
    let bundle = cache.join("update.flatpak");
    fetch(release, &bundle, progress)?;
    let installed = run(Command::new("flatpak-spawn")
        .args(["--host", "flatpak", "install", "--user", "--noninteractive"])
        .args(["--reinstall", "--bundle"])
        .arg(&bundle));
    let _ = fs::remove_file(&bundle);
    installed?;
    Command::new("flatpak-spawn")
        .args([
            "--host",
            "sh",
            "-c",
            "sleep 3; exec flatpak run \"$1\"",
            "sh",
        ])
        .arg(id)
        .stdin(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|error| format!("no se pudo reabrir el juego: {error}"))
}

fn system(
    package: Package,
    release: &Release,
    progress: &Arc<Mutex<Progress>>,
) -> Result<(), String> {
    let (name, install): (&str, &[&str]) = match package {
        Package::Deb => ("update.deb", &["apt-get", "install", "-y"]),
        Package::Pacman => ("update.pkg.tar.zst", &["pacman", "-U", "--noconfirm"]),
        Package::Rpm if has("dnf") => ("update.rpm", &["dnf", "install", "-y"]),
        Package::Rpm if has("zypper") => (
            "update.rpm",
            &[
                "zypper",
                "--non-interactive",
                "install",
                "--allow-unsigned-rpm",
            ],
        ),
        Package::Rpm => ("update.rpm", &["rpm", "-U"]),
        _ => return Err("formato de instalación desconocido".to_string()),
    };
    let dir = crate::content::local_storage::config_dir().join("update");
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let file = dir.join(name);
    fetch(release, &file, progress)?;
    let installed = run(Command::new("pkexec").args(install).arg(&file));
    let _ = fs::remove_file(&file);
    installed?;
    relaunch(Path::new(LAUNCHER))
}

fn has(program: &str) -> bool {
    run(Command::new(program).arg("--version")).is_ok()
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("no se pudo ejecutar el instalador: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(stderr
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("la instalación falló")
        .to_string())
}

fn relaunch(program: &Path) -> Result<(), String> {
    Command::new("sh")
        .args([
            "-c",
            "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec \"$2\"",
            "sh",
        ])
        .arg(std::process::id().to_string())
        .arg(program)
        .env_remove("APPIMAGE")
        .env_remove("APPDIR")
        .env_remove("ARGV0")
        .env_remove("OWD")
        .stdin(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|error| format!("no se pudo reabrir el juego: {error}"))
}
