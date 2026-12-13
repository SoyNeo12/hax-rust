use std::sync::OnceLock;

pub(crate) fn init() -> Result<(), String> {
    static READY: OnceLock<Result<(), String>> = OnceLock::new();
    let result = READY
        .get_or_init(|| {
            #[cfg(all(windows, target_env = "gnu", target_arch = "x86_64"))]
            preload()?;
            ffmpeg_next::init().map_err(|e| e.to_string())
        })
        .clone();
    if result.is_ok() && crate::app::process_memory::enabled() {
        crate::app::process_memory::sample("ffmpeg_ready");
    }
    result
}

#[cfg(all(windows, target_env = "gnu", target_arch = "x86_64"))]
fn preload() -> Result<(), String> {
    use std::path::PathBuf;
    use windows::{
        core::HSTRING,
        Win32::{
            Foundation::FreeLibrary,
            System::LibraryLoader::{
                LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
            },
        },
    };
    const LIBS: &[&str] = &[
        "avutil-58.dll",
        "swresample-4.dll",
        "avcodec-60.dll",
        "avformat-60.dll",
    ];
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from));
    let sdk = std::env::var_os("FFMPEG_DIR").map(|p| PathBuf::from(p).join("bin"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let root = exe.into_iter().chain(sdk).chain(std::env::split_paths(&path))
        .find(|p| p.is_absolute() && LIBS.iter().all(|dll| p.join(dll).is_file()))
        .ok_or("La conversión de audio y la exportación necesitan las DLL Win64 shared de FFmpeg 6.1 junto a Panda o en FFMPEG_DIR/bin. El juego no las necesita.")?;

    let mut loaded = Vec::new();
    for dll in LIBS {
        let name = HSTRING::from(root.join(dll).as_os_str());
        match unsafe {
            LoadLibraryExW(
                &name,
                None,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        } {
            Ok(module) => loaded.push(module),
            Err(e) => {
                for module in loaded.into_iter().rev() {
                    let _ = unsafe { FreeLibrary(module) };
                }
                return Err(format!("No se pudo cargar {dll} de FFmpeg 6.1: {e}"));
            }
        }
    }
    Ok(())
}

