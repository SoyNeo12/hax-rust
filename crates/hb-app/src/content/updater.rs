use crate::content::version;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
mod linux;

const API: &str = "https://api.github.com/repos/SoyNeo12/hax-rust/releases/latest";
const USER_AGENT: &str = "hax-rust-updater";
const CHECK_RETRY: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
const READY_DELAY: Duration = Duration::from_millis(1200);
const ERROR_DELAY: Duration = Duration::from_secs(6);
const TEMP_DIR: &str = "hax-rust-update";

pub const UPDATE_BUTTON_LABEL: &str = "Actualizar";
const PREPARING: &str = "Preparando...";

#[derive(Clone, Debug)]
struct Release {
    version: String,
    url: String,
    size: u64,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Status {
    #[default]
    Idle,
    Downloading,
    Extracting,
    Installing,
    Ready,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Progress {
    status: Status,
    percent: i64,
    error: String,
}

pub struct UpdaterState {
    pub visible: bool,
    pub title: String,
    pub status: String,
    pub percent: i64,
    pub error_bar: bool,
    pub applying: bool,
    close_at: Option<Instant>,
    dismiss_at: Option<Instant>,
    check_rx: Option<Receiver<Result<Release, String>>>,
    retry_at: Option<Instant>,
    release: Option<Release>,
    progress: Option<Arc<Mutex<Progress>>>,
    last_progress: Progress,
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self {
            visible: false,
            title: "PandaRust".to_string(),
            status: String::new(),
            percent: 0,
            error_bar: false,
            applying: false,
            close_at: None,
            dismiss_at: None,
            check_rx: None,
            retry_at: None,
            release: None,
            progress: None,
            last_progress: Progress::default(),
        }
    }
}

impl UpdaterState {

    pub fn start_check(&mut self) {
        self.retry_at = None;
        self.check_now();
    }

    fn check_now(&mut self) {
        if self.check_rx.is_some() || self.visible {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.check_rx = Some(receiver);
        thread::spawn(move || {
            let _ = sender.send(fetch_release());
        });
    }

    pub fn apply(&mut self) {
        if !self.visible || self.applying {
            return;
        }
        let Some(release) = self.release.clone() else {
            return;
        };
        self.applying = true;
        self.status = PREPARING.to_string();
        self.percent = 0;
        self.error_bar = false;
        self.close_at = None;
        let progress = Arc::new(Mutex::new(Progress {
            status: Status::Downloading,
            percent: 0,
            error: String::new(),
        }));
        self.progress = Some(Arc::clone(&progress));
        self.last_progress = Progress::default();
        thread::spawn(move || {
            if let Err(error) = install(&release, &progress) {
                set(&progress, Status::Error, 0, &error);
            }
        });
    }

    pub fn poll(&mut self) -> bool {
        let now = Instant::now();
        self.poll_check(now);
        self.poll_progress(now);
        if self.dismiss_at.is_some_and(|at| now >= at) {
            self.dismiss_at = None;
            self.visible = false;
            self.applying = false;
            self.progress = None;
        }
        self.close_due(now)
    }

    fn poll_check(&mut self, now: Instant) {
        if let Some(receiver) = self.check_rx.take() {
            match receiver.try_recv() {
                Ok(Ok(release)) => {
                    self.retry_at = Some(now + CHECK_EVERY);
                    if version::is_newer(&release.version, version::current()) {
                        self.title = format!(
                            "Actualización disponible: v{} a v{}",
                            version::current(),
                            release.version
                        );
                        self.percent = 0;
                        self.error_bar = false;
                        self.applying = false;
                        self.visible = true;
                        self.release = Some(release);
                    }
                }
                Ok(Err(_)) => self.retry_at = Some(now + CHECK_RETRY),
                Err(mpsc::TryRecvError::Empty) => {
                    self.check_rx = Some(receiver);
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.retry_at = Some(now + CHECK_RETRY)
                }
            }
        }
        if !self.visible && self.retry_at.is_some_and(|at| now >= at) {
            self.retry_at = None;
            self.check_now();
        }
    }

    fn poll_progress(&mut self, now: Instant) {
        let Some(shared) = self.progress.as_ref() else {
            return;
        };
        let current = match shared.lock() {
            Ok(progress) => progress.clone(),
            Err(error) => error.into_inner().clone(),
        };
        if current == self.last_progress {
            return;
        }
        self.last_progress = current.clone();
        self.percent = current.percent.clamp(0, 100);
        self.error_bar = current.status == Status::Error;
        self.status = match current.status {
            Status::Idle => String::new(),
            Status::Downloading => format!("Descargando... {}%", self.percent),
            Status::Extracting => "Extrayendo archivos...".to_string(),
            Status::Installing => "Instalando...".to_string(),
            Status::Ready => "Listo. Reiniciando...".to_string(),
            Status::Error => format!("Error: {}", current.error),
        };
        if current.status == Status::Ready {
            self.close_at = Some(now + READY_DELAY);
        }
        if current.status == Status::Error {
            self.dismiss_at = Some(now + ERROR_DELAY);
        }
    }

    fn close_due(&mut self, now: Instant) -> bool {
        let due = self.close_at.is_some_and(|at| now >= at);
        if due {
            self.close_at = None;
        }
        due
    }
}

fn release_asset_name() -> &'static str {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "linux-x86_64.zip"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "linux-aarch64.zip"
    }
    #[cfg(windows)]
    {
        ".zip"
    }
    #[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
    {
        ".zip"
    }
}

fn fetch_release() -> Result<Release, String> {
    let agent = agent(Duration::from_secs(20));
    let response = agent
        .get(API)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(describe)?;
    let body = response
        .into_string()
        .map_err(|error| format!("respuesta ilegible: {error}"))?;
    let release: GithubRelease =
        serde_json::from_str(&body).map_err(|error| format!("respuesta inválida: {error}"))?;
    let asset = find_asset(&release.assets)
        .ok_or_else(|| "la release no tiene un paquete compatible".to_string())?;
    Ok(Release {
        version: version::normalize(&release.tag_name),
        url: asset.browser_download_url.clone(),
        size: asset.size,
    })
}

#[cfg(target_os = "linux")]
fn find_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    let suffix = linux::Package::current().asset_suffix();
    assets
        .iter()
        .find(|asset| asset.name.to_ascii_lowercase().ends_with(suffix))
}

#[cfg(not(target_os = "linux"))]
fn find_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    let wanted = release_asset_name();
    assets
        .iter()
        .find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            if cfg!(windows) {
                name.ends_with(".zip") && !name.contains("linux")
            } else {
                name.contains(wanted) || (wanted == ".zip" && name.ends_with(".zip"))
            }
        })
        .or_else(|| {
            assets
                .iter()
                .find(|asset| asset.name.to_ascii_lowercase().ends_with(".zip"))
        })
}

fn app_exe_name() -> &'static str {
    #[cfg(windows)]
    {
        "panda-hb.exe"
    }
    #[cfg(not(windows))]
    {
        "panda-hb"
    }
}

fn helper_name() -> &'static str {
    #[cfg(windows)]
    {
        "hax-rust-helper.exe"
    }
    #[cfg(not(windows))]
    {
        "hax-rust-helper"
    }
}

fn install(release: &Release, progress: &Arc<Mutex<Progress>>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let package = linux::Package::current();
        if package != linux::Package::Zip {
            return linux::install(package, release, progress);
        }
    }
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let install_dir = exe
        .parent()
        .ok_or_else(|| "no se encontró la carpeta del juego".to_string())?
        .to_path_buf();

    let temp = std::env::temp_dir().join(TEMP_DIR);
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).map_err(|error| error.to_string())?;
    let package = temp.join("update.zip");
    let stage = temp.join("stage");
    fs::create_dir_all(&stage).map_err(|error| error.to_string())?;

    download(&release.url, release.size, &package, progress)?;
    set(progress, Status::Extracting, 92, "");
    extract(&package, &stage)?;

    let root = find_exe(&stage)
        .ok_or_else(|| format!("el zip no contiene {}", app_exe_name()))?;
    let _ = fs::write(root.join("version.txt"), format!("{}\n", release.version));
    set(progress, Status::Installing, 100, "");

    let helper = temp.join(helper_name());
    fs::copy(&exe, &helper).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&helper, fs::Permissions::from_mode(0o755));
    }
    #[cfg(windows)]
    {
        let loader = install_dir.join("WebView2Loader.dll");
        if loader.is_file() {
            let _ = fs::copy(loader, temp.join("WebView2Loader.dll"));
        }
    }

    let mut command = Command::new(&helper);
    command
        .arg("--apply-update")
        .arg(&root)
        .arg(&install_dir)
        .arg(std::process::id().to_string());
    crate::platform::hide_window(&mut command);
    command
        .spawn()
        .map_err(|error| format!("no se pudo iniciar el instalador: {error}"))?;

    set(progress, Status::Ready, 100, "");
    Ok(())
}

fn download(
    url: &str,
    expected: u64,
    target: &Path,
    progress: &Arc<Mutex<Progress>>,
) -> Result<(), String> {
    let agent = agent(Duration::from_secs(30));
    let response = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(describe)?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(expected);

    let mut reader = response.into_reader();
    let mut file = File::create(target).map_err(|error| error.to_string())?;
    let mut buffer = vec![0u8; 64 * 1024];
    let mut received = 0u64;
    loop {
        let read = reader.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .map_err(|error| error.to_string())?;
        received += read as u64;
        if total > 0 {
            let percent = (received.saturating_mul(90) / total).min(90) as i64;
            set(progress, Status::Downloading, percent, "");
        }
    }
    file.flush().map_err(|error| error.to_string())?;
    set(progress, Status::Downloading, 90, "");
    Ok(())
}

fn extract(package: &Path, stage: &Path) -> Result<(), String> {
    let mut tar = Command::new("tar");
    tar.arg("-xf").arg(package).arg("-C").arg(stage);
    crate::platform::hide_window(&mut tar);
    if tar.output().is_ok_and(|output| output.status.success()) {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            quote(package),
            quote(stage)
        );
        let mut powershell = Command::new("powershell");
        powershell.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        crate::platform::hide_window(&mut powershell);
        match powershell.output() {
            Ok(output) if output.status.success() => return Ok(()),
            _ => {}
        }
    }
    #[cfg(not(windows))]
    {
        let mut unzip = Command::new("unzip");
        unzip.arg("-oq").arg(package).arg("-d").arg(stage);
        crate::platform::hide_window(&mut unzip);
        if unzip.output().is_ok_and(|output| output.status.success()) {
            return Ok(());
        }
    }
    Err("no se pudo extraer el zip".to_string())
}

fn find_exe(dir: &Path) -> Option<PathBuf> {
    let name = app_exe_name();
    if dir.join(name).is_file() {
        return Some(dir.to_path_buf());
    }
    for entry in fs::read_dir(dir).ok()? {
        let path = entry.ok()?.path();
        if path.is_dir() {
            if let Some(found) = find_exe(&path) {
                return Some(found);
            }
        }
    }
    None
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(timeout)
        .redirects(5)
        .build()
}

fn describe(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, _) => format!("GitHub respondió {code}"),
        other => other.to_string(),
    }
}

fn set(progress: &Arc<Mutex<Progress>>, status: Status, percent: i64, error: &str) {
    if let Ok(mut progress) = progress.lock() {
        *progress = Progress {
            status,
            percent: percent.clamp(0, 100),
            error: error.to_string(),
        };
    }
}

fn quote(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

pub fn run_update_helper(stage: &Path, install: &Path, pid: u32) -> Result<(), String> {
    wait_for(pid);
    copy_tree(stage, install)?;
    let exe = install.join(app_exe_name());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&exe, fs::Permissions::from_mode(0o755));
    }
    let mut command = Command::new(&exe);
    command.current_dir(install);
    crate::platform::hide_window(&mut command);
    command
        .spawn()
        .map_err(|error| format!("no se pudo abrir el juego: {error}"))?;
    let _ = fs::remove_dir_all(stage);
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|error| error.to_string())?;
    for entry in fs::read_dir(from).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            copy_file(&source, &target)?;
        }
    }
    Ok(())
}

fn copy_file(source: &Path, target: &Path) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 0..20 {
        match fs::copy(source, target) {
            Ok(_) => return Ok(()),
            Err(error) => {
                last = error.to_string();
                if attempt < 19 {
                    thread::sleep(Duration::from_millis(250));
                }
            }
        }
    }
    Err(format!("{}: {last}", source.display()))
}

fn wait_for(pid: u32) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
            fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
            fn CloseHandle(handle: *mut c_void) -> i32;
        }
        const SYNCHRONIZE: u32 = 0x0010_0000;
        const INFINITE: u32 = 0xffff_ffff;

        unsafe {
            let handle = OpenProcess(SYNCHRONIZE, 0, pid);
            if !handle.is_null() {
                WaitForSingleObject(handle, INFINITE);
                CloseHandle(handle);
                return;
            }
        }
    }
    for _ in 0..180 {
        if !process_running(pid) {
            return;
        }
        thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(windows)]
fn process_running(pid: u32) -> bool {
    let mut command = Command::new("tasklist");
    command.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
    crate::platform::hide_window(&mut command);
    let output = command.output();
    output.is_ok_and(|output| {
        String::from_utf8_lossy(&output.stdout).contains(&pid.to_string())
    })
}

#[cfg(not(windows))]
fn process_running(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}
