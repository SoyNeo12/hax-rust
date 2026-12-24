use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, OnceLock};

use std::sync::atomic::{AtomicU64, Ordering};

static IMAGE_REV: AtomicU64 = AtomicU64::new(0);
pub fn match_image_revision() -> u64 {
    IMAGE_REV.load(Ordering::Acquire)
}

static PROFILE_IMG_REV: AtomicU64 = AtomicU64::new(0);
pub fn profile_media_revision() -> u64 {
    PROFILE_IMG_REV.load(Ordering::Acquire)
}
fn note_change(key: &str) {
    if matches!(
        key,
        "pandaBanner"
            | "pandaProfileImg"
            | "pandaAvatar"
            | "pandaAvatarZoom"
            | "pandaAvatarOx"
            | "pandaAvatarOy"
    ) {
        PROFILE_IMG_REV.fetch_add(1, Ordering::Release);
    }
    if matches!(
        key,
        "pandaAvatar"
            | "pandaAvatarZoom"
            | "pandaAvatarOx"
            | "pandaAvatarOy"
            | "pandaBallMode"
            | "pandaBallColor"
            | "pandaBallTexture"
            | "pandaBallZoom"
            | "pandaBallOx"
            | "pandaBallOy"
            | "pandaAuraCustom"
            | "pandaRemoteCache"
    ) {
        IMAGE_REV.fetch_add(1, Ordering::Release);
    }
}

static CACHE: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new();

pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("PANDA_CONFIG_DIR") {
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    let dir = PathBuf::from(home).join(".panda-hb");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn path() -> PathBuf {
    config_dir().join("localStorage.json")
}

fn map() -> &'static Mutex<BTreeMap<String, String>> {
    CACHE.get_or_init(|| {
        let mut entries = BTreeMap::new();
        if let Ok(file) = std::fs::File::open(path()) {
            if let Ok(Value::Object(object)) = serde_json::from_reader(BufReader::new(file)) {
                for (key, value) in object {
                    if let Value::String(text) = value {
                        entries.insert(key, text);
                    }
                }
            }
        }
        Mutex::new(entries)
    })
}

type Snapshot = BTreeMap<String, String>;

#[derive(Default)]
struct Writer {
    queued: Option<Snapshot>,
    writing: bool,
}

static WRITER: (Mutex<Writer>, Condvar) = (
    Mutex::new(Writer {
        queued: None,
        writing: false,
    }),
    Condvar::new(),
);

/// Queues the store for a background write so disk I/O never stalls a frame.
/// Consecutive changes are coalesced into a single write.
fn flush(entries: &Snapshot) {
    static THREAD: OnceLock<bool> = OnceLock::new();
    let threaded = *THREAD.get_or_init(|| {
        std::thread::Builder::new()
            .name("storage-writer".into())
            .spawn(write_loop)
            .is_ok()
    });
    if !threaded {
        write_file(entries);
        return;
    }
    let (lock, signal) = &WRITER;
    lock.lock().unwrap_or_else(|e| e.into_inner()).queued = Some(entries.clone());
    signal.notify_all();
}

fn write_loop() {
    let (lock, signal) = &WRITER;
    let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let Some(entries) = state.queued.take() else {
            state = signal.wait(state).unwrap_or_else(|e| e.into_inner());
            continue;
        };
        state.writing = true;
        drop(state);
        write_file(&entries);
        state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.writing = false;
        signal.notify_all();
    }
}

/// Blocks until every queued change is on disk. Call before exiting or restarting.
pub fn flush_pending() {
    let (lock, signal) = &WRITER;
    let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
    while state.queued.is_some() || state.writing {
        state = signal.wait(state).unwrap_or_else(|e| e.into_inner());
    }
}

fn write_file(entries: &Snapshot) {

    let target = path();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temporary = target.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    let Ok(file) = options.open(&temporary) else {
        return;
    };
    let mut writer = BufWriter::new(file);
    let ok = serde_json::to_writer_pretty(&mut writer, entries).is_ok() && writer.flush().is_ok();
    drop(writer);
    if !ok || std::fs::rename(&temporary, target).is_err() {
        let _ = std::fs::remove_file(temporary);
    }
}

pub(crate) fn with_value<T>(key: &str, f: impl FnOnce(Option<&str>) -> T) -> T {
    let entries = map().lock().unwrap_or_else(|e| e.into_inner());
    f(entries.get(key).map(String::as_str))
}

pub fn get(key: &str) -> Option<String> {
    map().lock().ok()?.get(key).cloned()
}

pub struct Edit<'a> {
    entries: &'a mut BTreeMap<String, String>,
    dirty: bool,
}

impl Edit<'_> {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        if self.entries.get(key) != Some(&value) {
            self.entries.insert(key.to_owned(), value);
            note_change(key);
            self.dirty = true;
        }
    }

    pub fn remove(&mut self, key: &str) {
        if self.entries.remove(key).is_some() {
            note_change(key);
            self.dirty = true;
        }
    }
}

pub fn edit(f: impl FnOnce(&mut Edit<'_>)) {
    let Ok(mut entries) = map().lock() else {
        return;
    };
    let mut edit = Edit {
        entries: &mut entries,
        dirty: false,
    };
    f(&mut edit);
    if edit.dirty {
        flush(edit.entries);
    }
}

pub fn set(key: &str, value: impl Into<String>) {
    edit(|e| e.set(key, value));
}
pub fn remove(key: &str) {
    edit(|e| e.remove(key));
}

pub fn keys_with_prefix(prefix: &str) -> Vec<String> {
    map()
        .lock()
        .map(|entries| {
            entries
                .keys()
                .filter(|key| key.starts_with(prefix))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

pub fn is_obsolete_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    let compact: String = lower.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    key.starts_with("pandaCard")
        || key.starts_with("pandaFut")
        || compact.contains("playercard")
        || compact.contains("positiondisc")
        || compact.contains("posdisc")
        || compact.contains("discposition")
        || matches!(
            key,
            "pandaUseBallImage"
                | "pandaBallDesign"
                | "pandaNativeUnlockHz"
                | "panda-opt-no-msaa"
                | "pandaReduceMotion"
        )
}

pub fn sanitize_obsolete_keys() {
    edit(|e| {
        let keys: Vec<String> = e
            .entries
            .keys()
            .filter(|k| is_obsolete_key(k))
            .cloned()
            .collect();
        for key in keys {
            e.remove(&key);
        }
    });
}
