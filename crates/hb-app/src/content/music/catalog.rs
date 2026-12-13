use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

static NULL: Value = Value::Null;

pub const YTM_KEY: &str = "AIzaSyAO_FJ2SlqU8Q4STEHLGCilw_Y9_11qcW8";

pub const YTM_CONTEXT: &str = r#"{"client":{"clientName":"WEB_REMIX","clientVersion":"1.20240101.01.00","hl":"es","gl":"ES"}}"#;

pub fn ytm_context() -> Value {
    serde_json::from_str(YTM_CONTEXT).unwrap_or(Value::Null)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub video_id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub art: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_browse_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmAlbum {
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub art: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmArtist {
    pub browse_id: String,
    pub name: String,
    pub art: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmPlaylist {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browse_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub art: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum YtmItem {
    Track { track: Track },
    Album { album: YtmAlbum },
    Artist { artist: YtmArtist },
    Playlist { playlist: YtmPlaylist },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct YtmSection {
    pub title: String,
    pub items: Vec<YtmItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct YtmSearch {
    pub songs: Vec<Track>,
    pub albums: Vec<YtmAlbum>,
    pub artists: Vec<YtmArtist>,
    pub playlists: Vec<YtmPlaylist>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmCandidate {
    pub track: Track,
    #[serde(rename = "type")]
    pub r#type: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowseKind {
    #[default]
    Home,
    Album,
    Artist,
    Playlist,
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmBrowse {
    pub kind: BrowseKind,
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    pub art: String,
    pub tracks: Vec<Track>,
    pub sections: Vec<YtmSection>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyTrackRef {
    pub title: String,
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpotifyEntity {
    pub name: String,
    pub tracks: Vec<SpotifyTrackRef>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpotifyPlaylist {
    pub name: String,
    pub tracks: Vec<SpotifyTrackRef>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavBrowseId {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavInfo {
    pub browse_ids: Vec<NavBrowseId>,
    pub playlist_id: String,
    pub video_id: String,
}

impl NavInfo {

    pub fn browse_id_of(&self, kind: &str) -> Option<&str> {
        self.browse_ids
            .iter()
            .find(|item| item.kind == kind)
            .map(|item| item.id.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmQueuePayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsPayload {
    pub synced_lyrics: String,
    pub plain_lyrics: String,
    pub instrumental: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTrackQuery {
    pub title: String,
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicLyricsQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicLyricsResponse {
    pub ok: bool,
    pub data: LyricsPayload,
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key)
}

fn or_null(value: Option<&Value>) -> &Value {
    value.unwrap_or(&NULL)
}

fn nth<'a>(value: &'a Value, index: usize) -> Option<&'a Value> {
    value.as_array()?.get(index)
}

fn str_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    get(value, key).and_then(Value::as_str)
}

fn number_field(value: &Value, key: &str) -> Option<f64> {
    get(value, key).and_then(Value::as_f64)
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Number(number)) => number.as_f64().map(|n| n != 0.0).unwrap_or(true),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
    }
}

fn path<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    for key in keys {
        current = get(current, key)?;
    }
    Some(current)
}

fn flex_column_runs<'a>(row: &'a Value, column: usize) -> Option<&'a Value> {
    let columns = get(row, "flexColumns")?;
    path(
        nth(columns, column)?,
        &["musicResponsiveListItemFlexColumnRenderer", "text", "runs"],
    )
}

fn is_ad_branch(key: &str, value: &Value) -> bool {
    matches!(
        key,
        "adPlacements"
            | "adSlots"
            | "playerAds"
            | "adPlacementRenderer"
            | "adSlotRenderer"
            | "displayAdRenderer"
            | "inFeedAdLayoutRenderer"
            | "inPlayerAdLayoutRenderer"
            | "instreamVideoAdRenderer"
    ) || (key.ends_with("Renderer") && (key.starts_with("promoted") || has_ad_marker(value)))
}

fn has_ad_marker(row: &Value) -> bool {
    row.get("isAd").and_then(Value::as_bool) == Some(true)
        || row
            .get("badges")
            .and_then(Value::as_array)
            .is_some_and(|badges| {
                badges.iter().any(|badge| {
                    badge.get("adBadgeRenderer").is_some_and(Value::is_object)
                        || str_field(&badge["metadataBadgeRenderer"], "style")
                            == Some("BADGE_STYLE_TYPE_AD")
                })
            })
}

pub fn walk_json<'a>(root: &'a Value, name: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    walk_json_into(root, name, &mut out, 0);
    out
}

pub fn walk_json_into<'a>(root: &'a Value, name: &str, out: &mut Vec<&'a Value>, depth: usize) {
    if depth > 26 {
        return;
    }
    if let Some(items) = root.as_array() {
        for item in items {
            walk_json_into(item, name, out, depth + 1);
        }
        return;
    }
    if let Some(map) = root.as_object() {
        for (key, value) in map {
            if is_ad_branch(key, value) {
                continue;
            }
            if key == name {
                out.push(value);
            }
            walk_json_into(value, name, out, depth + 1);
        }
    }
}

pub fn first_of<'a>(root: &'a Value, name: &str) -> Option<&'a Value> {
    walk_json(root, name).into_iter().next()
}

pub fn runs_text(runs: &Value) -> String {
    match runs.as_array() {
        Some(items) => items
            .iter()
            .map(|item| str_field(item, "text").unwrap_or(""))
            .collect(),
        None => String::new(),
    }
}

fn replace_wh(url: &str) -> String {
    let bytes = url.as_bytes();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'=' && bytes[i + 1] == b'w' {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 2 && j + 1 < bytes.len() && bytes[j] == b'-' && bytes[j + 1] == b'h' {
                let mut k = j + 2;
                while k < bytes.len() && bytes[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 2 {
                    let mut out = String::with_capacity(url.len() + 10);
                    out.push_str(&url[..i]);
                    out.push_str("=w320-h320");
                    out.push_str(&url[k..]);
                    return out;
                }
            }
        }
        i += 1;
    }
    url.to_string()
}

fn replace_s_suffix(url: &str) -> String {
    let bytes = url.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i + 1 < len {
        if bytes[i] == b'=' && bytes[i + 1] == b's' {
            let mut j = i + 2;
            while j < len && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 2 {
                let group_start = j;
                let mut valid = true;
                if j < len && bytes[j] == b'-' {
                    j += 1;
                    let mut count = 0;
                    while j < len && (bytes[j].is_ascii_lowercase() || bytes[j] == b'-') {
                        j += 1;
                        count += 1;
                    }
                    if count == 0 {
                        valid = false;
                    }
                }
                if valid && j == len {
                    let mut out = String::with_capacity(len + 4);
                    out.push_str(&url[..i]);
                    out.push_str("=s320");
                    out.push_str(&url[group_start..j]);
                    return out;
                }
            }
        }
        i += 1;
    }
    url.to_string()
}

pub fn upscale_art(url: &str) -> String {
    replace_s_suffix(&replace_wh(url))
}

pub fn ytm_art(obj: &Value) -> String {
    const PATHS: &[&[&str]] = &[
        &[
            "thumbnail",
            "musicThumbnailRenderer",
            "thumbnail",
            "thumbnails",
        ],
        &[
            "thumbnailRenderer",
            "musicThumbnailRenderer",
            "thumbnail",
            "thumbnails",
        ],
        &[
            "thumbnail",
            "croppedSquareThumbnailRenderer",
            "thumbnail",
            "thumbnails",
        ],
        &["thumbnail", "thumbnails"],
        &[
            "thumbnail",
            "musicThumbnailRenderer",
            "thumbnail",
            "thumbnails",
        ],
    ];
    for keys in PATHS {
        if let Some(list) = path(obj, keys).and_then(Value::as_array) {
            if let Some(last) = list.last() {
                if let Some(url) = str_field(last, "url") {
                    if !url.is_empty() {
                        return upscale_art(url);
                    }
                }
            }
        }
    }
    String::new()
}

pub fn collect_nav(obj: &Value) -> NavInfo {
    let mut info = NavInfo::default();
    collect_nav_into(obj, 0, &mut info);
    info
}

fn collect_nav_into(obj: &Value, depth: usize, info: &mut NavInfo) {
    if depth > 26 {
        return;
    }
    if let Some(items) = obj.as_array() {
        for item in items {
            collect_nav_into(item, depth + 1, info);
        }
        return;
    }
    let Some(map) = obj.as_object() else { return };
    for (key, value) in map {
        if is_ad_branch(key, value) {
            continue;
        }
        if key == "browseEndpoint" {
            if let Some(id) = str_field(value, "browseId") {
                let kind = path(
                    value,
                    &[
                        "browseEndpointContextSupportedConfigs",
                        "browseEndpointContextMusicConfig",
                        "pageType",
                    ],
                )
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
                if !info.browse_ids.iter().any(|item| item.id == id) {
                    info.browse_ids.push(NavBrowseId {
                        id: id.to_string(),
                        kind,
                    });
                }
            }
        }
        if key == "watchPlaylistEndpoint" && info.playlist_id.is_empty() {
            if let Some(id) = str_field(value, "playlistId") {
                info.playlist_id = id.to_string();
            }
        }
        if key == "watchEndpoint" && info.video_id.is_empty() {
            if let Some(id) = str_field(value, "videoId") {
                info.video_id = id.to_string();
            }
        }
        collect_nav_into(value, depth + 1, info);
    }
}

fn digits(text: &str, min: usize, max: usize) -> Option<u32> {
    let bytes = text.as_bytes();
    if bytes.len() < min || bytes.len() > max || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    text.parse().ok()
}

pub fn parse_duration(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    match parts.as_slice() {
        [minutes, seconds] => {
            Some(digits(minutes, 1, 2)? as f64 * 60.0 + digits(seconds, 2, 2)? as f64)
        }
        [hours, minutes, seconds] => Some(
            digits(hours, 1, 2)? as f64 * 3600.0
                + digits(minutes, 2, 2)? as f64 * 60.0
                + digits(seconds, 2, 2)? as f64,
        ),
        _ => None,
    }
}

pub const NOISE: &[&str] = &[
    "canción",
    "canción",
    "vídeo",
    "video",
    "álbum",
    "album",
    "artista",
    "lista de reproducción",
    "single",
    "ep",
    "sencillo",
];

pub const VIEWS: &[&str] = &[
    "reproducciones",
    "visualizaciones",
    "usuarios mensuales",
    "me gusta",
    "likes",
];

fn is_noise(text: &str) -> bool {
    let lower = text.to_lowercase();
    NOISE.iter().any(|word| lower == *word)
}

fn is_views(text: &str) -> bool {
    let lower = text.to_lowercase();
    VIEWS.iter().any(|word| lower.ends_with(word))
}

pub fn split_parts(text: &str) -> Vec<String> {
    text.split(" • ")
        .map(str::trim)
        .filter(|part| !part.is_empty() && !is_noise(part) && !is_views(part))
        .map(str::to_string)
        .collect()
}

fn starts_with_mm_ss(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && i < 2 && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= bytes.len() || bytes[i] != b':' {
        return false;
    }
    i += 1;
    i + 1 < bytes.len() && bytes[i].is_ascii_digit() && bytes[i + 1].is_ascii_digit()
}

fn overlay_watch_endpoint<'a>(row: &'a Value) -> Option<&'a Value> {
    path(
        row,
        &[
            "overlay",
            "musicItemThumbnailOverlayRenderer",
            "content",
            "musicPlayButtonRenderer",
            "playNavigationEndpoint",
            "watchEndpoint",
        ],
    )
}

fn title_watch_endpoint<'a>(row: &'a Value) -> Option<&'a Value> {
    let runs = flex_column_runs(row, 0)?;
    let run = nth(runs, 0)?;
    path(run, &["navigationEndpoint", "watchEndpoint"])
}

fn direct_watch_endpoint<'a>(row: &'a Value) -> Option<&'a Value> {
    path(row, &["navigationEndpoint", "watchEndpoint"])
}

fn watch_endpoint_type(endpoint: Option<&Value>) -> Option<&str> {
    path(
        endpoint?,
        &[
            "watchEndpointMusicSupportedConfigs",
            "watchEndpointMusicConfig",
            "musicVideoType",
        ],
    )
    .and_then(Value::as_str)
}

pub fn row_video_id(row: &Value) -> String {
    let overlay = path(
        row,
        &[
            "overlay",
            "musicItemThumbnailOverlayRenderer",
            "content",
            "musicPlayButtonRenderer",
            "playNavigationEndpoint",
            "watchEndpoint",
            "videoId",
        ],
    )
    .and_then(Value::as_str);
    let item = path(row, &["playlistItemData", "videoId"]).and_then(Value::as_str);
    let title = title_watch_endpoint(row).and_then(|endpoint| str_field(endpoint, "videoId"));
    let direct = direct_watch_endpoint(row).and_then(|endpoint| str_field(endpoint, "videoId"));
    [overlay, item, title, direct]
        .into_iter()
        .flatten()
        .find(|id| !id.is_empty())
        .unwrap_or("")
        .to_string()
}

pub fn row_video_type(row: &Value) -> String {
    [
        watch_endpoint_type(overlay_watch_endpoint(row)),
        watch_endpoint_type(title_watch_endpoint(row)),
        watch_endpoint_type(direct_watch_endpoint(row)),
    ]
    .into_iter()
    .flatten()
    .find(|kind| !kind.is_empty())
    .unwrap_or("")
    .to_string()
}

pub fn is_video_result(row: &Value) -> bool {
    if row_video_id(row).is_empty() {
        return false;
    }
    let kind = row_video_type(row);
    !kind.is_empty() && kind != "MUSIC_VIDEO_TYPE_ATV"
}

pub fn parse_track_row(row: &Value) -> Option<Track> {
    let title = runs_text(or_null(flex_column_runs(row, 0)))
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let video_id = row_video_id(row);
    if video_id.is_empty() {
        return None;
    }

    let mut parts = split_parts(&runs_text(or_null(flex_column_runs(row, 1))));
    let mut duration = None;
    if parts
        .last()
        .map(|last| parse_duration(last).is_some())
        .unwrap_or(false)
    {
        duration = parse_duration(&parts.pop().unwrap());
    }
    let artist = parts.first().cloned().unwrap_or_default();
    let mut album = parts.get(1).cloned().unwrap_or_default();
    if album.is_empty() {
        let third = split_parts(&runs_text(or_null(flex_column_runs(row, 2))));
        if let Some(candidate) = third.first() {
            if !candidate.is_empty() && !starts_with_mm_ss(candidate) {
                album = candidate.clone();
            }
        }
    }
    let album_browse_id = collect_nav(row)
        .browse_id_of("MUSIC_PAGE_TYPE_ALBUM")
        .map(str::to_string);
    Some(Track {
        video_id,
        title,
        artist,
        art: ytm_art(row),
        album: if album.is_empty() { None } else { Some(album) },
        album_browse_id,
        duration,
    })
}

fn js_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(other) => other.to_string(),
    }
}

pub fn spotify_entity(value: &Value) -> Option<SpotifyEntity> {
    let entity = path(value, &["props", "pageProps", "state", "data", "entity"])?;
    if !entity.is_object() {
        return None;
    }
    let mut tracks: Vec<SpotifyTrackRef> = Vec::new();
    if let Some(list) = get(entity, "trackList").and_then(Value::as_array) {
        for item in list {
            let title = str_field(item, "title").unwrap_or("").trim().to_string();
            if title.is_empty() {
                continue;
            }
            let artist = str_field(item, "subtitle").unwrap_or("").trim().to_string();
            let duration = number_field(item, "duration").filter(|value| *value > 0.0);
            if tracks
                .iter()
                .any(|track| track.title == title && track.artist == artist)
            {
                continue;
            }
            tracks.push(SpotifyTrackRef {
                title,
                artist,
                duration,
            });
        }
    }
    Some(SpotifyEntity {
        name: str_field(entity, "name").unwrap_or("").trim().to_string(),
        tracks,
    })
}

pub fn spotify_tracks(value: &Value) -> Vec<SpotifyTrackRef> {
    let mut found = Vec::new();
    spotify_tracks_into(value, &mut found, 0);
    found
}

fn spotify_tracks_into(value: &Value, found: &mut Vec<SpotifyTrackRef>, depth: usize) {
    if (!value.is_object() && !value.is_array()) || depth > 18 || found.len() >= 200 {
        return;
    }
    if let Some(items) = value.as_array() {
        for item in items {
            spotify_tracks_into(item, found, depth + 1);
        }
        return;
    }
    let name = str_field(value, "name").unwrap_or("").trim().to_string();
    let artists: Vec<String> = get(value, "artists")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|artist| js_string(get(artist, "name")).trim().to_string())
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if !name.is_empty()
        && !artists.is_empty()
        && (truthy(get(value, "uri")) || str_field(value, "type") == Some("track"))
    {
        let artist = artists.join(", ");
        if !found
            .iter()
            .any(|track| track.title == name && track.artist == artist)
        {
            found.push(SpotifyTrackRef {
                title: name,
                artist,
                duration: number_field(value, "duration").filter(|value| *value > 0.0),
            });
        }
    }
    if let Some(map) = value.as_object() {
        for child in map.values() {
            spotify_tracks_into(child, found, depth + 1);
        }
    }
}

pub fn item_title(row: &Value) -> String {
    let direct = runs_text(or_null(path(row, &["title", "runs"])));
    if !direct.trim().is_empty() {
        return direct.trim().to_string();
    }
    runs_text(or_null(flex_column_runs(row, 0)))
        .trim()
        .to_string()
}

pub fn item_parts(row: &Value) -> Vec<String> {
    let runs = path(row, &["subtitle", "runs"]).or_else(|| flex_column_runs(row, 1));
    split_parts(&runs_text(or_null(runs)))
}

pub fn unwrap_item<'a>(node: &'a Value) -> &'a Value {
    if !node.is_object() {
        return node;
    }
    const KEYS: &[&str] = &[
        "musicResponsiveListItemRenderer",
        "musicTwoRowItemRenderer",
        "musicCardShelfRenderer",
        "musicMultiRowListItemRenderer",
    ];
    for key in KEYS {
        if let Some(child) = get(node, key) {
            if child.is_object() {
                return child;
            }
        }
    }
    node
}

pub fn parse_two_row_track(row: &Value, video_id: &str) -> Option<Track> {
    let title = runs_text(or_null(path(row, &["title", "runs"])))
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let parts = split_parts(&runs_text(or_null(path(row, &["subtitle", "runs"]))));
    Some(Track {
        video_id: video_id.to_string(),
        title,
        artist: parts.first().cloned().unwrap_or_default(),
        art: ytm_art(row),
        album: parts.get(1).cloned(),
        ..Default::default()
    })
}

pub fn parse_item(raw: &Value) -> Option<YtmItem> {
    let row = unwrap_item(raw);
    if !row.is_object() || has_ad_marker(row) {
        return None;
    }
    let video_id = row_video_id(row);
    if !video_id.is_empty() {
        let track = parse_track_row(row).or_else(|| parse_two_row_track(row, &video_id))?;
        return Some(YtmItem::Track { track });
    }

    let title = item_title(row);
    if title.is_empty() {
        return None;
    }
    let nav = collect_nav(row);
    let album_nav = nav
        .browse_id_of("MUSIC_PAGE_TYPE_ALBUM")
        .map(str::to_string);
    let artist_nav = nav
        .browse_id_of("MUSIC_PAGE_TYPE_ARTIST")
        .map(str::to_string);
    let playlist_nav = nav
        .browse_id_of("MUSIC_PAGE_TYPE_PLAYLIST")
        .map(str::to_string);
    let parts = item_parts(row);

    if let Some(browse_id) = album_nav {
        let year = parts
            .iter()
            .find(|part| digits(part.as_str(), 4, 4).is_some())
            .cloned();
        let artist = parts
            .iter()
            .find(|part| {
                Some(part.as_str()) != year.as_deref()
                    && part.as_str() != "Álbum"
                    && part.as_str() != "Album"
            })
            .cloned()
            .unwrap_or_default();
        return Some(YtmItem::Album {
            album: YtmAlbum {
                browse_id,
                title,
                artist,
                art: ytm_art(row),
                year,
            },
        });
    }
    if let Some(browse_id) = artist_nav {
        return Some(YtmItem::Artist {
            artist: YtmArtist {
                browse_id,
                name: title,
                art: ytm_art(row),
            },
        });
    }
    if let Some(browse_id) = playlist_nav {
        return Some(YtmItem::Playlist {
            playlist: YtmPlaylist {
                browse_id: Some(browse_id),
                playlist_id: if nav.playlist_id.is_empty() {
                    None
                } else {
                    Some(nav.playlist_id)
                },
                title,
                artist: parts.first().cloned().unwrap_or_default(),
                art: ytm_art(row),
            },
        });
    }
    if !nav.playlist_id.is_empty() {
        return Some(YtmItem::Playlist {
            playlist: YtmPlaylist {
                browse_id: None,
                playlist_id: Some(nav.playlist_id),
                title,
                artist: parts.first().cloned().unwrap_or_default(),
                art: ytm_art(row),
            },
        });
    }
    None
}

pub fn dedupe_by<T, F>(items: Vec<T>, key: F) -> Vec<T>
where
    F: Fn(&T) -> String,
{
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let id = key(&item);
        if id.is_empty() || !seen.insert(id) {
            continue;
        }
        out.push(item);
    }
    out
}

fn collect_artist_hints(json: &Value) -> HashMap<String, String> {
    let mut hints = HashMap::new();
    for card in walk_json(json, "musicCardShelfRenderer") {
        let card_title = runs_text(or_null(path(card, &["title", "runs"])))
            .trim()
            .to_string();
        let raw_sub = runs_text(or_null(path(card, &["subtitle", "runs"])));
        let artist = if raw_sub.to_lowercase().starts_with("artista") {
            card_title
        } else {
            split_parts(&raw_sub).into_iter().next().unwrap_or_default()
        };
        if artist.is_empty() {
            continue;
        }
        for row in walk_json(card, "musicResponsiveListItemRenderer") {
            let video_id = row_video_id(row);
            if !video_id.is_empty() {
                hints.insert(video_id, artist.clone());
            }
        }
    }
    hints
}

pub fn parse_search(json: &Value) -> YtmSearch {
    let hints = collect_artist_hints(json);
    let mut items = Vec::new();
    for name in ["musicTwoRowItemRenderer", "musicResponsiveListItemRenderer"] {
        for row in walk_json(json, name) {
            if is_video_result(row) {
                continue;
            }
            if let Some(item) = parse_item(row) {
                items.push(item);
            }
        }
    }

    let mut songs: Vec<(String, Track)> = Vec::new();
    for item in &items {
        let YtmItem::Track { track } = item else {
            continue;
        };
        let mut track = (*track).clone();
        if track.artist.is_empty() {
            if let Some(artist) = hints.get(&track.video_id) {
                track.artist = artist.clone();
            }
        }
        if let Some((_, previous)) = songs.iter_mut().find(|(id, _)| id == &track.video_id) {
            if previous.artist.is_empty() {
                previous.artist = track.artist;
            }
            if previous.album.is_none() {
                previous.album = track.album;
            }
            if previous.art.is_empty() {
                previous.art = track.art;
            }
            if previous.duration.is_none() {
                previous.duration = track.duration;
            }
        } else {
            songs.push((track.video_id.clone(), track));
        }
    }

    let albums = dedupe_by(
        items
            .iter()
            .filter_map(|item| match item {
                YtmItem::Album { album } => Some(album.clone()),
                _ => None,
            })
            .collect(),
        |album| album.browse_id.clone(),
    );
    let artists = dedupe_by(
        items
            .iter()
            .filter_map(|item| match item {
                YtmItem::Artist { artist } => Some(artist.clone()),
                _ => None,
            })
            .collect(),
        |artist| artist.browse_id.clone(),
    );
    let playlists = dedupe_by(
        items
            .iter()
            .filter_map(|item| match item {
                YtmItem::Playlist { playlist } => Some(playlist.clone()),
                _ => None,
            })
            .collect(),
        |playlist| {
            playlist
                .browse_id
                .clone()
                .or_else(|| playlist.playlist_id.clone())
                .unwrap_or_else(|| playlist.title.clone())
        },
    );

    YtmSearch {
        songs: songs.into_iter().map(|(_, track)| track).collect(),
        albums,
        artists,
        playlists,
    }
}

pub fn parse_candidates(json: &Value) -> Vec<YtmCandidate> {
    let hints = collect_artist_hints(json);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for name in ["musicTwoRowItemRenderer", "musicResponsiveListItemRenderer"] {
        for row in walk_json(json, name) {
            let Some(YtmItem::Track { track }) = parse_item(row) else {
                continue;
            };
            if !seen.insert(track.video_id.clone()) {
                continue;
            }
            let mut track = track;
            if track.artist.is_empty() {
                if let Some(artist) = hints.get(&track.video_id) {
                    track.artist = artist.clone();
                }
            }
            out.push(YtmCandidate {
                track,
                r#type: row_video_type(row),
            });
        }
    }
    out
}

fn decompose_base(c: char) -> Option<char> {
    let base = match c {
        '\u{00C0}'..='\u{00C5}' => 'A',
        '\u{00E0}'..='\u{00E5}' => 'a',
        '\u{00C7}' => 'C',
        '\u{00E7}' => 'c',
        '\u{00C8}'..='\u{00CB}' => 'E',
        '\u{00E8}'..='\u{00EB}' => 'e',
        '\u{00CC}'..='\u{00CF}' => 'I',
        '\u{00EC}'..='\u{00EF}' => 'i',
        '\u{00D1}' => 'N',
        '\u{00F1}' => 'n',
        '\u{00D2}'..='\u{00D6}' => 'O',
        '\u{00F2}'..='\u{00F6}' => 'o',
        '\u{00D9}'..='\u{00DC}' => 'U',
        '\u{00F9}'..='\u{00FC}' => 'u',
        '\u{00DD}' | '\u{0178}' => 'Y',
        '\u{00FD}' | '\u{00FF}' => 'y',
        'Ā' | 'Ă' | 'Ą' => 'A',
        'ā' | 'ă' | 'ą' => 'a',
        'Ć' | 'Ĉ' | 'Ċ' | 'Č' => 'C',
        'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'Ď' => 'D',
        'ď' => 'd',
        'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => 'E',
        'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => 'G',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'Ĥ' => 'H',
        'ĥ' => 'h',
        'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => 'I',
        'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'Ĵ' => 'J',
        'ĵ' => 'j',
        'Ķ' => 'K',
        'ķ' => 'k',
        'Ĺ' | 'Ļ' | 'Ľ' => 'L',
        'ĺ' | 'ļ' | 'ľ' => 'l',
        'Ń' | 'Ņ' | 'Ň' => 'N',
        'ń' | 'ņ' | 'ň' => 'n',
        'Ō' | 'Ŏ' | 'Ő' => 'O',
        'ō' | 'ŏ' | 'ő' => 'o',
        'Ŕ' | 'Ŗ' | 'Ř' => 'R',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'Ś' | 'Ŝ' | 'Ş' | 'Š' => 'S',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'Ţ' | 'Ť' => 'T',
        'ţ' | 'ť' => 't',
        'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => 'U',
        'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'Ŵ' => 'W',
        'ŵ' => 'w',
        'ŷ' => 'y',
        'Ź' | 'Ż' | 'Ž' => 'Z',
        'ź' | 'ż' | 'ž' => 'z',
        _ => return None,
    };
    Some(base)
}

fn strip_noise_words(text: &str) -> String {
    const WORDS: &[&str] = &[
        "feat",
        "ft",
        "featuring",
        "prod",
        "remaster",
        "remastered",
        "version",
        "audio",
        "video",
        "official",
        "lyrics",
        "letra",
    ];
    let is_word = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    let bytes = text.as_bytes();
    for i in 0..bytes.len() {
        if !is_word(bytes[i]) || (i > 0 && is_word(bytes[i - 1])) {
            continue;
        }
        for word in WORDS {
            if bytes[i..].starts_with(word.as_bytes()) {
                let end = i + word.len();
                if end == bytes.len() || !is_word(bytes[end]) {
                    return format!("{} ", &text[..i]);
                }
            }
        }
    }
    text.to_string()
}

fn collapse_words(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

pub fn norm_text(value: &str) -> String {
    let mut decomposed = String::with_capacity(value.len());
    for c in value.chars() {
        decomposed.push(decompose_base(c).unwrap_or(c));
    }
    let stripped: String = decomposed
        .chars()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .collect();
    collapse_words(&strip_noise_words(&stripped.to_lowercase()))
}

pub fn text_score(expected: &str, actual: &str) -> f64 {
    let a = norm_text(expected);
    let b = norm_text(actual);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if b.contains(&a) || a.contains(&b) {
        return 0.9;
    }
    let want: Vec<&str> = a.split(' ').filter(|token| !token.is_empty()).collect();
    let have: HashSet<&str> = b.split(' ').filter(|token| !token.is_empty()).collect();
    if want.is_empty() {
        return 0.0;
    }
    let hits = want.iter().filter(|token| have.contains(*token)).count();
    (hits as f64 / want.len() as f64) * 0.75
}

pub fn duration_score(expected: Option<f64>, actual: Option<f64>) -> f64 {
    let (Some(expected), Some(actual)) = (expected, actual) else {
        return 0.0;
    };
    if expected == 0.0 || actual == 0.0 {
        return 0.0;
    }
    let diff = (expected / 1000.0 - actual).abs();
    if diff <= 2.0 {
        1.0
    } else if diff <= 5.0 {
        0.75
    } else if diff <= 10.0 {
        0.4
    } else if diff <= 20.0 {
        0.1
    } else {
        -0.75
    }
}

pub fn candidate_score(reference: &SpotifyTrackRef, candidate: &YtmCandidate) -> f64 {
    let title = text_score(&reference.title, &candidate.track.title);
    let artist = text_score(&reference.artist, &candidate.track.artist);
    let duration = duration_score(reference.duration, candidate.track.duration);
    let mut score = title * 100.0 + artist * 40.0 + duration * 40.0;
    if candidate.r#type == "MUSIC_VIDEO_TYPE_ATV" {
        score += 15.0;
    } else if !candidate.r#type.is_empty() {
        score -= 40.0;
    }
    score
}

fn strip_bracketed(text: &str) -> String {
    let mut out = String::new();
    let mut iter = text.char_indices().peekable();
    while let Some((index, c)) = iter.next() {
        let close = match c {
            '(' => ')',
            '[' => ']',
            _ => {
                out.push(c);
                continue;
            }
        };
        let after_open = index + c.len_utf8();
        if let Some(offset) = text[after_open..].find(close) {
            let end = after_open + offset + close.len_utf8();
            while let Some(&(next, _)) = iter.peek() {
                if next < end {
                    iter.next();
                } else {
                    break;
                }
            }
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

fn collapse_whitespace(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn split_artists(text: &str) -> Vec<String> {
    fn push(out: &mut Vec<String>, piece: &str) {
        let trimmed = piece.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
    }
    const PATTERNS: &[&str] = &[" feat ", " feat. ", " ft ", " ft. "];
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b',' || bytes[i] == b'&' {
            push(&mut out, &text[start..i]);
            start = i + 1;
            i = start;
            continue;
        }
        let mut matched = None;
        if bytes[i] == b' ' {
            for pattern in PATTERNS {
                if i + pattern.len() <= bytes.len()
                    && bytes[i..i + pattern.len()].eq_ignore_ascii_case(pattern.as_bytes())
                {
                    matched = Some(i + pattern.len());
                    break;
                }
            }
        }
        if let Some(end) = matched {
            push(&mut out, &text[start..i]);
            start = end;
            i = end;
            continue;
        }
        i += 1;
    }
    push(&mut out, &text[start..]);
    out
}

pub fn spotify_queries(reference: &SpotifyTrackRef) -> Vec<String> {
    let clean = collapse_whitespace(&strip_bracketed(&reference.title));
    let artists = split_artists(&reference.artist);
    let first = artists
        .first()
        .cloned()
        .unwrap_or_else(|| reference.artist.clone());
    let cleaned = if clean.is_empty() {
        reference.title.as_str()
    } else {
        clean.as_str()
    };
    let raw = [
        format!("{} {}", reference.title, reference.artist)
            .trim()
            .to_string(),
        format!("{} {}", cleaned, first).trim().to_string(),
        format!("{} {} audio", reference.title, first)
            .trim()
            .to_string(),
        format!("{} audio", cleaned).trim().to_string(),
    ];
    let mut out = Vec::new();
    for query in raw {
        if !query.is_empty() && !out.contains(&query) {
            out.push(query);
        }
    }
    out.truncate(4);
    out
}

pub fn acceptable_match(reference: &SpotifyTrackRef, track: &Track) -> bool {
    if reference.artist.is_empty() {
        return true;
    }
    if track.artist.is_empty() {
        return duration_score(reference.duration, track.duration) >= 0.4;
    }
    text_score(&reference.artist, &track.artist) >= 0.34
}

pub fn browse_kind(browse_id: &str) -> BrowseKind {
    if browse_id == "FEmusic_home" || browse_id.starts_with("FEmusic_") {
        BrowseKind::Home
    } else if browse_id.starts_with("MPREb_") {
        BrowseKind::Album
    } else if browse_id.starts_with("UC") {
        BrowseKind::Artist
    } else if browse_id.starts_with("VL")
        || browse_id.starts_with("PL")
        || browse_id.starts_with("OLAK5uy")
    {
        BrowseKind::Playlist
    } else {
        BrowseKind::Unknown
    }
}

pub fn parse_browse(json: &Value, browse_id: &str) -> YtmBrowse {
    let header = first_of(json, "musicResponsiveHeaderRenderer")
        .or_else(|| first_of(json, "musicImmersiveHeaderRenderer"))
        .or_else(|| first_of(json, "musicDetailHeaderRenderer"))
        .or_else(|| first_of(json, "musicEditablePlaylistDetailHeaderRenderer"))
        .unwrap_or(&NULL);

    let title = {
        let direct = runs_text(or_null(path(header, &["title", "runs"])));
        if !direct.is_empty() {
            direct
        } else {
            let immersive = first_of(json, "musicImmersiveHeaderRenderer").unwrap_or(&NULL);
            let detail = first_of(json, "musicDetailHeaderRenderer").unwrap_or(&NULL);
            let second = runs_text(or_null(path(immersive, &["title", "runs"])));
            if !second.is_empty() {
                second
            } else {
                runs_text(or_null(path(detail, &["title", "runs"])))
            }
        }
    };
    let subtitle = {
        let direct = runs_text(or_null(path(header, &["subtitle", "runs"])));
        if !direct.is_empty() {
            direct
        } else {
            let description = runs_text(or_null(path(header, &["description", "runs"])));
            if !description.is_empty() {
                description
            } else {
                runs_text(or_null(path(header, &["secondSubtitle", "runs"])))
            }
        }
    };
    let artist = {
        let direct = runs_text(or_null(path(header, &["straplineTextOne", "runs"])));
        if !direct.is_empty() {
            direct
        } else {
            runs_text(or_null(path(header, &["straplineTextTwo", "runs"])))
        }
    };
    let art = {
        let direct = ytm_art(header);
        if !direct.is_empty() {
            direct
        } else {
            let two_row = first_of(json, "musicTwoRowItemRenderer").unwrap_or(&NULL);
            let second = ytm_art(two_row);
            if !second.is_empty() {
                second
            } else {
                ytm_art(first_of(json, "musicResponsiveListItemRenderer").unwrap_or(&NULL))
            }
        }
    };

    let kind = browse_kind(browse_id);
    let mut tracks = dedupe_by(
        walk_json(json, "musicResponsiveListItemRenderer")
            .into_iter()
            .filter_map(parse_track_row)
            .collect::<Vec<_>>(),
        |track| track.video_id.clone(),
    );
    if kind == BrowseKind::Album {
        for track in &mut tracks {
            if track.art.is_empty() {
                track.art = art.clone();
            }
            if track.album.is_none() {
                track.album = Some(title.clone());
            }
            if track.artist.is_empty() {
                track.artist = artist.clone();
            }
        }
    }

    let mut sections: Vec<YtmSection> = Vec::new();
    let mut seen_titles = HashSet::new();
    let mut push_section = |name: &str, raw: &[&Value]| {
        let items: Vec<YtmItem> = raw
            .iter()
            .map(|node| unwrap_item(node))
            .filter_map(parse_item)
            .collect();
        if items.is_empty() {
            return;
        }
        let clean = if name.is_empty() {
            "Más para ti"
        } else {
            name
        };
        let key = format!("{}:{}", clean, items.len());
        if !seen_titles.insert(key) {
            return;
        }
        sections.push(YtmSection {
            title: clean.to_string(),
            items,
        });
    };

    for carousel in walk_json(json, "musicCarouselShelfRenderer") {
        let name = runs_text(or_null(path(
            carousel,
            &[
                "header",
                "musicCarouselShelfBasicHeaderRenderer",
                "title",
                "runs",
            ],
        )));
        let contents: Vec<&Value> = get(carousel, "contents")
            .and_then(Value::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_default();
        push_section(&name, &contents);
    }
    for shelf in walk_json(json, "musicShelfRenderer") {
        let name = runs_text(or_null(path(shelf, &["title", "runs"])));
        let contents: Vec<&Value> = get(shelf, "contents")
            .and_then(Value::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_default();
        push_section(&name, &contents);
    }

    YtmBrowse {
        kind,
        title,
        subtitle,
        artist,
        art,
        tracks,
        sections,
    }
}

pub fn parse_queue(json: &Value, payload: &YtmQueuePayload) -> Vec<Track> {
    let playlist_id = payload.playlist_id.as_deref().unwrap_or("");
    let is_radio =
        playlist_id.starts_with("RDAMVM") || (playlist_id.is_empty() && payload.video_id.is_some());
    const MUSIC_TYPE: &[&str] = &[
        "watchEndpointMusicSupportedConfigs",
        "watchEndpointMusicConfig",
        "musicVideoType",
    ];
    let mut tracks = Vec::new();
    for item in walk_json(json, "playlistPanelVideoRenderer") {
        let video_id = str_field(item, "videoId").unwrap_or("");
        if video_id.is_empty() {
            continue;
        }
        if is_radio {
            let direct = path(
                item,
                &[
                    "navigationEndpoint",
                    "watchEndpoint",
                    MUSIC_TYPE[0],
                    MUSIC_TYPE[1],
                    MUSIC_TYPE[2],
                ],
            )
            .and_then(Value::as_str);
            let menu = get(item, "menu")
                .and_then(|menu| get(menu, "menuRenderer"))
                .and_then(|renderer| get(renderer, "items"))
                .and_then(|items| nth(items, 0))
                .and_then(|entry| {
                    path(
                        entry,
                        &[
                            "menuNavigationItemRenderer",
                            "navigationEndpoint",
                            "watchEndpoint",
                            MUSIC_TYPE[0],
                            MUSIC_TYPE[1],
                            MUSIC_TYPE[2],
                        ],
                    )
                })
                .and_then(Value::as_str);
            if let Some(kind) = direct.or(menu) {
                if !kind.is_empty() && kind != "MUSIC_VIDEO_TYPE_ATV" {
                    continue;
                }
            }
        }
        let byline_text = runs_text(or_null(path(item, &["longBylineText", "runs"])));
        let byline: Vec<&str> = byline_text
            .split(" • ")
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        let length_text = get(item, "lengthText")
            .and_then(|value| str_field(value, "simpleText"))
            .map(str::to_string)
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| {
                runs_text(or_null(
                    get(item, "lengthText").and_then(|v| get(v, "runs")),
                ))
            });
        let title = runs_text(or_null(path(item, &["title", "runs"])));
        tracks.push(Track {
            video_id: video_id.to_string(),
            title: if title.is_empty() {
                "Sin título".to_string()
            } else {
                title
            },
            artist: byline.first().copied().unwrap_or("").to_string(),
            art: ytm_art(item),
            album: byline.get(1).map(|album| album.to_string()),
            album_browse_id: None,
            duration: parse_duration(&length_text),
        });
    }
    dedupe_by(tracks, |track| track.video_id.clone())
}

pub fn parse_suggestions(json: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for item in walk_json(json, "searchSuggestionRenderer") {
        let text = runs_text(or_null(path(item, &["suggestion", "runs"])))
            .trim()
            .to_string();
        if !text.is_empty() && !out.contains(&text) {
            out.push(text);
        }
    }
    out.truncate(6);
    out
}

pub fn spotify_playlist_id(url: &str) -> Option<String> {
    const MARKER: &str = "open.spotify.com/";
    let after_host = &url[url.find(MARKER)? + MARKER.len()..];
    let after_embed = after_host.strip_prefix("embed/").unwrap_or(after_host);
    let id: String = after_embed
        .strip_prefix("playlist/")?
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

fn extract_json_scripts(html: &str) -> Vec<&str> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut position = 0;
    while let Some(offset) = lower[position..].find("<script") {
        let start = position + offset;
        let Some(tag_end_offset) = lower[start..].find('>') else {
            break;
        };
        let tag_end = start + tag_end_offset + 1;
        let tag = &html[start..tag_end];
        if tag.contains("type=\"application/json\"") {
            let Some(body_end_offset) = html[tag_end..].find("</script") else {
                break;
            };
            out.push(&html[tag_end..tag_end + body_end_offset]);
            position = tag_end + body_end_offset + 8;
        } else {
            position = tag_end;
        }
    }
    out
}

pub fn parse_spotify_playlist_html(html: &str) -> Result<SpotifyPlaylist, String> {
    let mut tracks: Vec<SpotifyTrackRef> = Vec::new();
    let mut name = "Playlist importada de Spotify".to_string();
    for script in extract_json_scripts(html) {
        let Ok(parsed) = serde_json::from_str::<Value>(script.trim()) else {
            continue;
        };
        if let Some(entity) = spotify_entity(&parsed) {
            if !entity.tracks.is_empty() {
                tracks.extend(entity.tracks);
                if !entity.name.is_empty() {
                    name = entity.name;
                }
                continue;
            }
        }
        tracks.extend(spotify_tracks(&parsed));
        if let Some(found) = str_field(&parsed, "name") {
            name = found.to_string();
        }
    }
    if tracks.is_empty() {
        return Err("Spotify no entregó canciones para esta lista pública.".to_string());
    }
    Ok(SpotifyPlaylist { name, tracks })
}

pub fn music_clean_query(query: &MusicLyricsQuery) -> LyricsTrackQuery {
    LyricsTrackQuery {
        title: query.title.clone().unwrap_or_default(),
        artist: query.artist.clone().unwrap_or_default(),
        album: query.album.clone(),
        duration: query.duration.filter(|value| value.is_finite()),
    }
}

pub fn lyrics_payload_from(data: &Value) -> Option<LyricsPayload> {
    let synced = get(data, "syncedLyrics");
    let plain = get(data, "plainLyrics");
    if !truthy(synced) && !truthy(plain) {
        return None;
    }
    Some(LyricsPayload {
        synced_lyrics: js_string(synced),
        plain_lyrics: js_string(plain),
        instrumental: truthy(get(data, "instrumental")),
    })
}

fn normalize_lyrics(text: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for c in text.to_lowercase().chars() {
        if c.is_alphanumeric() {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(c);
        } else {
            pending_space = true;
        }
    }
    out.trim().to_string()
}

pub fn pick_lyrics(query: &LyricsTrackQuery, list: &[Value]) -> Option<LyricsPayload> {
    let title = query.title.trim();
    if title.is_empty() {
        return None;
    }
    let artist = query.artist.trim();
    let wanted = normalize_lyrics(title);
    let wanted_artist = normalize_lyrics(artist);
    let mut scored: Vec<(i32, &Value)> = list
        .iter()
        .map(|item| {
            let mut score = 0;
            let track_name = normalize_lyrics(&js_string(get(item, "trackName")));
            if track_name == wanted {
                score += 8;
            } else if track_name.contains(&wanted) || wanted.contains(&track_name) {
                score += 4;
            }
            if !artist.is_empty()
                && normalize_lyrics(&js_string(get(item, "artistName"))).contains(&wanted_artist)
            {
                score += 3;
            }
            if truthy(get(item, "syncedLyrics")) {
                score += 4;
            }
            if let (Some(expected), Some(actual)) = (query.duration, number_field(item, "duration"))
            {
                if (actual - expected).abs() < 3.0 {
                    score += 2;
                }
            }
            (score, item)
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    let best = scored.first()?.1;
    Some(LyricsPayload {
        synced_lyrics: js_string(get(best, "syncedLyrics")),
        plain_lyrics: js_string(get(best, "plainLyrics")),
        instrumental: truthy(get(best, "instrumental")),
    })
}

pub fn caption_base_url(json: &Value) -> Option<String> {
    let tracks = path(
        json,
        &[
            "captions",
            "playerCaptionsTracklistRenderer",
            "captionTracks",
        ],
    )
    .and_then(Value::as_array)?;
    let chosen = tracks
        .iter()
        .find(|track| {
            str_field(track, "languageCode")
                .unwrap_or("")
                .to_ascii_lowercase()
                .starts_with("es")
                || str_field(track, "languageCode")
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .starts_with("en")
        })
        .or_else(|| tracks.first())?;
    let base = str_field(chosen, "baseUrl")?;
    if base.is_empty() {
        return None;
    }
    let separator = if base.contains('?') { '&' } else { '?' };
    Some(format!("{}{}fmt=json3", base, separator))
}

fn strip_lrc_prefix(line: &str) -> String {
    if let Some(rest) = line.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            return rest[end + 1..].trim_start().to_string();
        }
    }
    line.to_string()
}

pub fn lrc_time_raw(seconds: f64) -> String {
    let safe = seconds.max(0.0);
    let minutes = (safe / 60.0).floor() as u64;
    let secs = (safe % 60.0).floor() as u64;
    let centis = ((safe - safe.floor()) * 100.0).floor() as u64;
    format!("{:02}:{:02}.{:02}", minutes, secs, centis)
}

pub fn lrc_time(seconds: f64) -> String {
    format!("[{}]", lrc_time_raw(seconds))
}

pub fn parse_caption_events(json: &Value) -> Option<LyricsPayload> {
    let events = get(json, "events")?.as_array()?;
    let mut lines = Vec::new();
    for event in events {
        let Some(segments) = get(event, "segs").and_then(Value::as_array) else {
            continue;
        };
        let text: String = segments
            .iter()
            .map(|segment| str_field(segment, "utf8").unwrap_or(""))
            .collect::<String>()
            .replace('\n', " ")
            .trim()
            .to_string();
        if text.is_empty() {
            continue;
        }
        let start = get(event, "tStartMs")
            .and_then(crate::content::plugins::js::number)
            .unwrap_or(0.)
            / 1000.;
        lines.push(format!("{} {}", lrc_time(start), text));
    }
    if lines.is_empty() {
        return None;
    }
    Some(LyricsPayload {
        plain_lyrics: lines
            .iter()
            .map(|line| strip_lrc_prefix(line))
            .collect::<Vec<_>>()
            .join("\n"),
        synced_lyrics: lines.join("\n"),
        instrumental: false,
    })
}

pub fn select_lyrics(
    primary: Option<LyricsPayload>,
    fallback: Option<LyricsPayload>,
) -> MusicLyricsResponse {
    MusicLyricsResponse {
        ok: true,
        data: primary.or(fallback).unwrap_or_default(),
    }
}

