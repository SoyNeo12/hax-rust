use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

#[cfg(windows)]
fn system_downloads() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DONT_VERIFY},
    };

    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DONT_VERIFY, None).ok()?;
        let owned = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.0.cast()));
        Some(owned.into())
    }
}

#[cfg(not(windows))]
fn system_downloads() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let xdg = std::env::var_os("XDG_DOWNLOAD_DIR").map(PathBuf::from);
    Some(xdg.unwrap_or_else(|| home.join("Descargas")))
}

fn downloads(known: Option<PathBuf>, home: Option<PathBuf>) -> io::Result<PathBuf> {
    if let Some(path) = known.filter(|p| p.is_absolute()) {
        return Ok(path);
    }
    let home = home.filter(|p| p.is_absolute()).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "No se encontró la carpeta Descargas",
        )
    })?;
    let spanish = home.join("Descargas");
    Ok(if spanish.is_dir() {
        spanish
    } else {
        home.join("Downloads")
    })
}

pub(crate) fn event_spool() -> io::Result<File> {
    let mut random = [0u8; 16];
    getrandom::getrandom(&mut random).map_err(|_| io::Error::other("no random filename"))?;
    let path =
        std::env::temp_dir().join(format!("panda-{:032x}.events", u128::from_be_bytes(random)));
    let mut opts = File::options();
    opts.read(true).write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0).custom_flags(0x04000000);
    }
    Ok(opts.open(&path)?)
}

pub(crate) fn reserve(stem: &str, extension: &str) -> Result<(PathBuf, File), String> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    let base = downloads(system_downloads(), home).map_err(|e| e.to_string())?;
    reserve_in(&base, stem, extension)
        .map_err(|e| format!("{}: {e}", base.join("panda-replays").display()))
}

fn reserve_in(downloads: &Path, stem: &str, extension: &str) -> io::Result<(PathBuf, File)> {
    let dir = downloads.join("panda-replays");
    fs::create_dir_all(&dir)?;
    for n in 0..=u32::MAX {
        let name = if n == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}-{n}.{extension}")
        };
        let path = dir.join(name);
        match File::options().write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "No quedan nombres disponibles",
    ))
}
