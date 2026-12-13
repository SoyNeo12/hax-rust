use std::{
    fs::{File, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

fn session_cache_dir() -> PathBuf {
    std::env::temp_dir().join("panda-hb-music-cache")
}

pub(crate) fn clear_session_cache() {
    let dir = session_cache_dir();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
}

fn sanitize_id(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for ch in id.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() { "_".to_string() } else { out }
}

pub(super) fn cached_path(video_id: &str) -> PathBuf {
    session_cache_dir().join(format!("{}.audio", sanitize_id(video_id)))
}

pub(super) fn cached_complete(video_id: &str) -> Option<PathBuf> {
    let p = cached_path(video_id);
    let meta = std::fs::metadata(&p).ok()?;
    if meta.is_file() && meta.len() >= 16 * 1024 {
        Some(p)
    } else {
        None
    }
}

pub(super) fn remove_cached(video_id: &str) {
    let _ = std::fs::remove_file(cached_path(video_id));
}

pub(super) struct MediaFile {
    path: PathBuf,
    delete_on_drop: bool,
}

impl MediaFile {
    pub fn create_temp() -> io::Result<(Self, File)> {
        let mut id = [0u8; 16];
        getrandom::getrandom(&mut id).map_err(|_| io::Error::other("no random filename"))?;
        let dir = session_cache_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("tmp-{:032x}.audio", u128::from_be_bytes(id)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        let file = options.open(&path)?;
        Ok((Self { path, delete_on_drop: true }, file))
    }

    pub fn create() -> io::Result<(Self, File)> {
        Self::create_temp()
    }

    pub fn from_cached(path: PathBuf) -> Self {
        Self { path, delete_on_drop: false }
    }

    pub fn persist_as_cache(mut self, video_id: &str) -> Self {
        let dest = cached_path(video_id);
        if self.path == dest {
            self.delete_on_drop = false;
            return self;
        }
        if std::fs::create_dir_all(session_cache_dir()).is_err() {
            return self;
        }
        let tmp = dest.with_extension("tmp");
        if std::fs::copy(&self.path, &tmp).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return self;
        }
        let _ = std::fs::remove_file(&dest);
        if std::fs::rename(&tmp, &dest).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return self;
        }

        Self { path: dest, delete_on_drop: false }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}
impl Drop for MediaFile {
    fn drop(&mut self) {
        if self.delete_on_drop {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
pub(super) fn active(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Carga de pista cancelada".into())
    } else {
        Ok(())
    }
}
