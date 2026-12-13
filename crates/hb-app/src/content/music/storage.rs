use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

use super::types::*;
use crate::content::plugins::js;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn dir() -> std::path::PathBuf {
    crate::ui::theme::config_dir().join("music")
}

fn path(key: &str) -> std::path::PathBuf {
    dir().join(key)
}

fn read(key: &str) -> Option<String> {
    std::fs::read_to_string(path(key)).ok()
}

fn write(key: &str, value: String) {
    let _ = std::fs::create_dir_all(dir());
    let _ = std::fs::write(path(key), value);
}

fn remove(key: &str) {
    let _ = std::fs::remove_file(path(key));
}

fn read_json(key: &str) -> Option<Value> {
    let raw = read(key)?;
    serde_json::from_str(&raw).ok()
}

fn write_json(key: &str, value: impl Serialize) {
    if let Ok(text) = serde_json::to_string(&value) {
        write(key, text);
    }
}

fn as_nonempty_string(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn finite(value: Option<&Value>) -> Option<f64> {
    let n = value?.as_f64()?;
    if n.is_finite() {
        Some(n)
    } else {
        None
    }
}

pub fn sanitize_tracks(value: Option<&Value>) -> Vec<Track> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let Some(video_id) = as_nonempty_string(item.get("videoId")) else {
            continue;
        };
        if seen.contains(&video_id) {
            continue;
        }
        let Some(title) = item.get("title").and_then(Value::as_str).map(str::to_string) else {
            continue;
        };
        seen.insert(video_id.clone());
        out.push(Track {
            video_id,
            title,
            artist: item
                .get("artist")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            art: item
                .get("art")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            album: as_nonempty_string(item.get("album")),
            album_browse_id: as_nonempty_string(item.get("albumBrowseId")),
            duration: finite(item.get("duration")),
        });
    }
    out
}

pub fn load_library() -> Vec<LibraryPlaylist> {
    let Some(Value::Array(items)) = read_json("pandaMusicPlaylists") else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.to_string();
            Some(LibraryPlaylist {
                name,
                tracks: sanitize_tracks(item.get("tracks")),
            })
        })
        .collect()
}

pub fn save_library(library: &[LibraryPlaylist]) {
    write_json("pandaMusicPlaylists", library);
}

fn load_tracks(key: &str) -> Vec<Track> {
    let value = read_json(key);
    sanitize_tracks(value.as_ref())
}

fn save_tracks(key: &str, tracks: &[Track]) {
    write_json(key, tracks);
}

pub fn load_liked() -> Vec<Track> {
    load_tracks("pandaMusicLiked")
}

pub fn save_liked(tracks: &[Track]) {
    save_tracks("pandaMusicLiked", tracks);
}

pub fn load_recent() -> Vec<Track> {
    load_tracks("pandaMusicRecent")
}

pub fn save_recent(tracks: &[Track]) {
    save_tracks("pandaMusicRecent", &tracks[..tracks.len().min(30)]);
}

pub fn load_stats() -> MusicStats {
    parse_stats(
        &read_json("pandaMusicStats").unwrap_or(Value::Null),
        now_ms(),
    )
}
fn parse_stats(value: &Value, now: i64) -> MusicStats {
    let mut artist_plays = std::collections::BTreeMap::new();
    let mut add = |artist: &str, v: &Value| {
        if !artist.is_empty() && artist != "__proto__" {
            if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n > 0.) {
                artist_plays.insert(artist.to_owned(), n.floor() as usize);
            }
        }
    };
    match value.get("artistPlays") {
        Some(Value::Object(map)) => {
            for (artist, v) in map {
                add(artist, v);
            }
        }
        Some(Value::Array(a)) => {
            for (i, v) in a.iter().enumerate() {
                add(&i.to_string(), v);
            }
        }
        _ => {}
    }
    let number = |key| value.get(key).and_then(js::number).unwrap_or(0.);
    let ts = number("updatedAt");
    MusicStats {
        listened_seconds: number("listenedSeconds").max(0.),
        played_tracks: number("playedTracks").max(0.).floor() as usize,
        updated_at: if ts != 0. { ts } else { now as f64 },
        artist_plays,
    }
}

pub fn save_stats(stats: &MusicStats) {
    write_json("pandaMusicStats", stats);
}

pub fn load_searches() -> Vec<String> {
    parse_searches(read_json("pandaMusicSearches").as_ref())
}
fn parse_searches(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .take(8)
        .map(str::to_string)
        .collect()
}

pub fn save_searches(list: &[String]) {
    write_json("pandaMusicSearches", &list[..list.len().min(8)]);
}

pub fn load_last() -> Option<SavedPlayback> {
    parse_last(&read_json("pandaMusicLast")?, now_ms())
}
fn parse_last(value: &Value, now: i64) -> Option<SavedPlayback> {
    let video_id = value.get("videoId")?.as_str()?.to_owned();
    let title = value.get("title")?.as_str()?.to_string();
    Some(SavedPlayback {
        video_id,
        title,
        artist: value
            .get("artist")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        art: value
            .get("art")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        album: value
            .get("album")
            .and_then(Value::as_str)
            .map(str::to_owned),
        duration: finite(value.get("duration")),
        pos: finite(value.get("pos")).unwrap_or(0.0),
        playing: js::truthy(value.get("playing")),
        ts: finite(value.get("ts")).unwrap_or(now as f64),
    })
}

pub fn save_last(track: &Track, pos: f64, playing: bool) {
    write_json(
        "pandaMusicLast",
        &SavedPlayback {
            video_id: track.video_id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            art: track.art.clone(),
            album: track.album.clone(),
            duration: track.duration,
            pos,
            playing,
            ts: now_ms() as f64,
        },
    );
}

pub fn clear_last() {
    remove("pandaMusicLast");
}

pub fn load_volume() -> f64 {
    parse_volume(read("pandaMusicVolume").as_deref())
}
fn parse_volume(raw: Option<&str>) -> f64 {
    match raw.and_then(js::parse_number) {
        Some(n) if n.is_finite() => n.clamp(0.0, 100.0),
        _ => 80.0,
    }
}

pub fn save_volume(value: f64) {
    write("pandaMusicVolume", (js::round(value) as i64).to_string());
}

pub fn load_scale() -> f64 {
    parse_scale(read("pandaMusicScale").as_deref())
}
fn parse_scale(raw: Option<&str>) -> f64 {
    match raw.and_then(js::parse_number) {
        Some(n) if n.is_finite() && (0.7..=4.0).contains(&n) => n,
        _ => 1.0,
    }
}

pub fn save_scale(value: f64) {
    write("pandaMusicScale", value.to_string());
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WidgetPos {
    pub left: f64,
    pub top: f64,
}

pub fn load_pos() -> Option<WidgetPos> {
    let value = read_json("pandaMusicPos")?;
    Some(WidgetPos {
        left: finite(value.get("left"))?,
        top: finite(value.get("top"))?,
    })
}

pub fn save_pos(pos: WidgetPos) {
    write_json("pandaMusicPos", pos);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolKey {
    Shuffle,
    Autoplay,
    Lyrics,
}

impl BoolKey {
    fn key(self) -> &'static str {
        match self {
            Self::Shuffle => "pandaMusicShuffle",
            Self::Autoplay => "pandaMusicAutoplay",
            Self::Lyrics => "pandaMusicLyrics",
        }
    }
}

pub fn load_bool(key: BoolKey, fallback: bool) -> bool {
    read(key.key()).map(|s| s == "1").unwrap_or(fallback)
}

pub fn save_bool(key: BoolKey, value: bool) {
    write(key.key(), if value { "1" } else { "0" }.into());
}

pub fn load_repeat() -> RepeatMode {
    parse_repeat(
        read("pandaMusicRepeat").as_deref(),
        read("pandaMusicLoop").as_deref(),
    )
}
fn parse_repeat(raw: Option<&str>, legacy: Option<&str>) -> RepeatMode {
    match raw {
        Some("one") => RepeatMode::One,
        Some("all") => RepeatMode::All,
        _ if legacy == Some("1") => RepeatMode::All,
        _ => RepeatMode::Off,
    }
}

pub fn save_repeat(mode: RepeatMode) {
    write("pandaMusicRepeat", mode.as_str().into());
    write(
        "pandaMusicLoop",
        if mode == RepeatMode::One { "1" } else { "0" }.into(),
    );
}

pub fn migrate() {
    for key in ["pandaMusicPlaylist", "pandaMusicSize", "pandaMusicEq"] {
        remove(key);
    }
    if read("pandaMusicPlaylists").as_deref() == Some("[]") {
        remove("pandaMusicPlaylists");
    }
}

