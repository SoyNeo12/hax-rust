use super::media_file::{active, MediaFile};
use std::cell::Cell;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use super::api::{self, SpotifyTrackRef as ApiSpotifyTrackRef};
use super::catalog;
use super::types::{
    Album, Artist, BrowseKind, BrowseResult, MediaItem, MediaSection, PlaylistSummary,
    SearchResults, Track,
};
use super::view_model::format_lrc;
use crate::content::net_policy::{request_action, request_headers, RequestAction, ResourceType};

pub const YTM_KEY: &str = catalog::YTM_KEY;

pub(super) const USER_AGENT_PUBLIC: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
     (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";
const USER_AGENT: &str = USER_AGENT_PUBLIC;

const PLAYER_USER_AGENT: &str = "com.google.android.youtube/20.10.38 (Linux; U; Android 14) gzip";
const PLAYER_CLIENT_VERSION: &str = "20.10.38";

type PlayerClient = (&'static str, &'static str, Option<u64>, &'static str);

const PLAYER_CLIENTS: &[PlayerClient] = &[
    (
        "ANDROID",
        PLAYER_CLIENT_VERSION,
        Some(35),
        PLAYER_USER_AGENT,
    ),
    (
        "IOS",
        "20.10.4",
        None,
        "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3 like Mac OS X;)",
    ),
];

const INVIDIOUS_INDEX: &str = "https://api.invidious.io/instances.json";

const FALLBACK_ENDPOINTS: &[(&str, &str)] = &[
    ("https://yt.chocolatemoo53.com", "/api/v1/videos/"),
    ("https://inv.nadeko.net", "/api/v1/videos/"),
    ("https://yewtu.be", "/api/v1/videos/"),
    ("https://invidious.nerdvpn.de", "/api/v1/videos/"),
    ("https://pipedapi.kavin.rocks", "/streams/"),
    ("https://pipedapi.reallyaweso.me", "/streams/"),
];

const MAX_CANDIDATES: usize = 6;

const FALLBACK_BUDGET: Duration = Duration::from_secs(15);

static PREFERRED_CLIENT: AtomicUsize = AtomicUsize::new(0);

fn ordered_player_clients() -> Vec<PlayerClient> {
    let first = PREFERRED_CLIENT
        .load(Ordering::Relaxed)
        .min(PLAYER_CLIENTS.len() - 1);
    let mut ordered = Vec::with_capacity(PLAYER_CLIENTS.len());
    ordered.push(PLAYER_CLIENTS[first]);
    ordered.extend(
        PLAYER_CLIENTS
            .iter()
            .copied()
            .enumerate()
            .filter(|(index, _)| *index != first)
            .map(|(_, client)| client),
    );
    ordered
}

fn audio_debug(message: impl FnOnce() -> String) {
    static ON: OnceLock<bool> = OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("PANDA_AUDIO_DEBUG").is_some()) {
        eprintln!("[audio] {}", message());
    }
}

pub(super) fn audio_debug_pub(message: impl FnOnce() -> String) {
    audio_debug(message);
}

const HEADER_SETS: &[&[(&str, &str)]] = &[
    &[],
    &[
        ("origin", "https://www.youtube.com"),
        ("referer", "https://www.youtube.com/"),
    ],
    &[("user-agent", PLAYER_USER_AGENT)],
];

pub fn ytm_context() -> Value {
    catalog::ytm_context()
}

pub fn ytm_url(endpoint: &str) -> String {
    format!("https://music.youtube.com/youtubei/v1/{endpoint}?key={YTM_KEY}&prettyPrint=false")
}

pub fn ytm_body(payload: Value) -> Value {
    let mut body = Map::new();
    body.insert("context".to_string(), ytm_context());
    if let Some(fields) = payload.as_object() {
        for (key, value) in fields {
            body.insert(key.clone(), value.clone());
        }
    }
    Value::Object(body)
}

fn agent_builder() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(25))
        .timeout_write(Duration::from_secs(25))
        .user_agent(USER_AGENT)
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| agent_builder().build())
}

fn media_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .redirects(0)
            .timeout_connect(Duration::from_secs(5))
            .timeout_read(Duration::from_secs(10))
            .timeout_write(Duration::from_secs(10))
            .user_agent(USER_AGENT)
            .build()
    })
}

fn ensure_allowed(url: &url::Url, resource: ResourceType) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err("Destino HTTP no válido".into());
    }
    if request_action(url.as_str(), resource) == RequestAction::BlockAd {
        return Err(format!(
            "Petición bloqueada por las reglas de anuncios: {}",
            url.host_str().unwrap_or_default()
        ));
    }
    Ok(())
}

fn with_policy_headers(url: &str, mut request: ureq::Request) -> ureq::Request {
    for (name, value) in request_headers(url) {
        request = request.set(*name, *value);
    }

    let host = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = host.split('/').next().unwrap_or(host);
    if host.ends_with("youtube.com") {
        request = request
            .set("accept", "application/json,text/plain,*/*")
            .set("accept-language", "es-ES,es;q=0.9,en;q=0.8")
            .set("referer", "https://music.youtube.com/");
    }
    request
}

fn http_error(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, _) => format!("HTTP {code}"),
        ureq::Error::Transport(transport) => format!("Error de red: {transport}"),
    }
}

fn parse_json(text: &str, url: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| format!("JSON inválido en {url}: {error}"))
}

fn checked_get(
    target: &mut url::Url,
    resource: ResourceType,
    mut send: impl FnMut(&str) -> Result<ureq::Response, String>,
) -> Result<ureq::Response, String> {
    for _ in 0..=4 {
        ensure_allowed(target, resource)?;
        let res = send(target.as_str())?;
        match res.status() {
            301 | 302 | 303 | 307 | 308 => {
                *target = target
                    .join(res.header("location").ok_or("Redirección sin destino")?)
                    .map_err(|e| e.to_string())?;
            }
            300..=399 => return Err(format!("HTTP {}", res.status())),
            _ => return Ok(res),
        }
    }
    Err("Demasiadas redirecciones".into())
}

fn parse_url(url: &str) -> Result<url::Url, String> {
    url::Url::parse(url).map_err(|e| e.to_string())
}

fn get_string(url: &str) -> Result<String, String> {
    let response = checked_get(&mut parse_url(url)?, ResourceType::XmlHttpRequest, |u| {
        with_policy_headers(u, agent().get(u))
            .call()
            .map_err(http_error)
    })?;
    response
        .into_string()
        .map_err(|error| format!("No se pudo leer la respuesta de {url}: {error}"))
}

pub(crate) fn artwork(url: &str) -> Result<impl Read, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let response = checked_get(&mut parse_url(url)?, ResourceType::Image, |u| {
        let left = deadline
            .checked_duration_since(Instant::now())
            .ok_or("Carátula agotó el tiempo de espera")?;
        agent().get(u).timeout(left).call().map_err(http_error)
    })?;
    Ok(response.into_reader())
}

fn get_json(url: &str) -> Result<Value, String> {
    let text = get_string(url)?;
    parse_json(&text, url)
}

fn post_json(url: &str, body: Value) -> Result<Value, String> {
    post_json_as(url, body, USER_AGENT)
}

fn post_json_as(url: &str, body: Value, user_agent: &str) -> Result<Value, String> {
    let target = parse_url(url)?;
    ensure_allowed(&target, ResourceType::XmlHttpRequest)?;
    let url = target.as_str();
    let body = serde_json::to_string(&body)
        .map_err(|error| format!("No se pudo serializar la petición: {error}"))?;
    let response = with_policy_headers(
        url,
        agent()
            .post(url)
            .set("content-type", "application/json")
            .set("accept", "application/json")
            .set("user-agent", user_agent),
    )
    .send_string(&body)
    .map_err(http_error)?;

    if (300..400).contains(&response.status()) {
        return Err(format!("HTTP {}", response.status()));
    }
    let text = response
        .into_string()
        .map_err(|error| format!("No se pudo leer la respuesta de {url}: {error}"))?;
    parse_json(&text, url)
}

fn ytm_api(endpoint: &str, payload: Value) -> Result<Value, String> {
    ytm_api_using(endpoint, payload, post_json)
}

pub(crate) fn ytm_api_using(
    endpoint: &str,
    payload: Value,
    post: impl FnOnce(&str, Value) -> Result<Value, String>,
) -> Result<Value, String> {
    post(&ytm_url(endpoint), ytm_body(payload)).map_err(|e| {
        if e.starts_with("HTTP ") {
            format!("YTM {endpoint} {e}")
        } else {
            e
        }
    })
}

fn url_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(*byte as char)
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn map_track(track: catalog::Track) -> Track {
    Track {
        video_id: track.video_id,
        title: track.title,
        artist: track.artist,
        art: track.art,
        album: track.album,
        album_browse_id: track.album_browse_id,
        duration: track.duration,
    }
}

fn map_item(item: catalog::YtmItem) -> MediaItem {
    match item {
        catalog::YtmItem::Track { track } => MediaItem::Track {
            track: map_track(track),
        },
        catalog::YtmItem::Album { album } => MediaItem::Album {
            album: Album {
                browse_id: album.browse_id,
                title: album.title,
                artist: album.artist,
                art: album.art,
                year: album.year,
            },
        },
        catalog::YtmItem::Artist { artist } => MediaItem::Artist {
            artist: Artist {
                browse_id: artist.browse_id,
                name: artist.name,
                art: artist.art,
            },
        },
        catalog::YtmItem::Playlist { playlist } => MediaItem::Playlist {
            playlist: PlaylistSummary {
                browse_id: playlist.browse_id,
                playlist_id: playlist.playlist_id,
                title: playlist.title,
                artist: playlist.artist,
                art: playlist.art,
            },
        },
    }
}

fn map_search(result: catalog::YtmSearch) -> SearchResults {
    SearchResults {
        songs: result.songs.into_iter().map(map_track).collect(),
        albums: result
            .albums
            .into_iter()
            .map(|album| Album {
                browse_id: album.browse_id,
                title: album.title,
                artist: album.artist,
                art: album.art,
                year: album.year,
            })
            .collect(),
        artists: result
            .artists
            .into_iter()
            .map(|artist| Artist {
                browse_id: artist.browse_id,
                name: artist.name,
                art: artist.art,
            })
            .collect(),
        playlists: result
            .playlists
            .into_iter()
            .map(|playlist| PlaylistSummary {
                browse_id: playlist.browse_id,
                playlist_id: playlist.playlist_id,
                title: playlist.title,
                artist: playlist.artist,
                art: playlist.art,
            })
            .collect(),
    }
}

fn map_browse_kind(kind: catalog::BrowseKind) -> BrowseKind {
    match kind {
        catalog::BrowseKind::Home => BrowseKind::Home,
        catalog::BrowseKind::Album => BrowseKind::Album,
        catalog::BrowseKind::Artist => BrowseKind::Artist,
        catalog::BrowseKind::Playlist => BrowseKind::Playlist,
        catalog::BrowseKind::Unknown => BrowseKind::Unknown,
    }
}

fn map_browse(result: catalog::YtmBrowse) -> BrowseResult {
    BrowseResult {
        kind: map_browse_kind(result.kind),
        title: result.title,
        subtitle: result.subtitle,
        artist: result.artist,
        art: result.art,
        tracks: result.tracks.into_iter().map(map_track).collect(),
        sections: result
            .sections
            .into_iter()
            .map(|section| MediaSection {
                title: section.title,
                items: section.items.into_iter().map(map_item).collect(),
            })
            .collect(),
    }
}

fn lyrics_result(payload: &catalog::LyricsPayload) -> super::types::LyricsResult {
    let mut result = format_lrc(&payload.synced_lyrics, &payload.plain_lyrics);
    result.instrumental = payload.instrumental;
    result
}

pub fn search(term: &str) -> Result<SearchResults, String> {
    if term.trim().is_empty() {
        return Ok(SearchResults::default());
    }
    let json = ytm_api("search", json!({ "query": term }))?;
    Ok(map_search(catalog::parse_search(&json)))
}

pub fn suggest(term: &str) -> Result<Vec<String>, String> {
    if term.trim().is_empty() {
        return Ok(Vec::new());
    }
    let json = ytm_api("music/get_search_suggestions", json!({ "input": term }))?;
    Ok(catalog::parse_suggestions(&json))
}

pub fn browse(browse_id: &str) -> Result<BrowseResult, String> {
    if browse_id.trim().is_empty() {
        return Err("browseId vacío".to_string());
    }
    let json = ytm_api("browse", json!({ "browseId": browse_id }))?;
    Ok(map_browse(catalog::parse_browse(&json, browse_id)))
}

pub fn queue(video_id: Option<&str>, playlist_id: Option<&str>) -> Result<Vec<Track>, String> {
    let mut payload = Map::new();
    if let Some(id) = video_id.filter(|id| !id.is_empty()) {
        payload.insert("videoId".to_string(), json!(id));
    }
    if let Some(id) = playlist_id.filter(|id| !id.is_empty()) {
        payload.insert("playlistId".to_string(), json!(id));
    }
    if payload.is_empty() {
        return Ok(Vec::new());
    }
    let request = catalog::YtmQueuePayload {
        video_id: video_id.filter(|id| !id.is_empty()).map(str::to_string),
        playlist_id: playlist_id.filter(|id| !id.is_empty()).map(str::to_string),
    };
    let json = ytm_api("next", Value::Object(payload))?;
    Ok(catalog::parse_queue(&json, &request)
        .into_iter()
        .map(map_track)
        .collect())
}

pub fn resolve(title: &str, artist: &str, duration: Option<f64>) -> Result<Option<Track>, String> {
    let reference = catalog::SpotifyTrackRef {
        title: title.trim().to_string(),
        artist: artist.trim().to_string(),
        duration: duration.filter(|value| value.is_finite() && *value > 0.0),
    };
    if reference.title.is_empty() {
        return Ok(None);
    }

    let mut seen = std::collections::HashSet::new();

    let mut audio: Option<(catalog::Track, f64, f64)> = None;
    let mut video: Option<(catalog::Track, f64)> = None;

    for (index, query) in catalog::spotify_queries(&reference).into_iter().enumerate() {
        let json = ytm_api("search", json!({ "query": query }))?;
        for candidate in catalog::parse_candidates(&json) {
            if !seen.insert(candidate.track.video_id.clone()) {
                continue;
            }
            let score = catalog::candidate_score(&reference, &candidate);
            let title_score = catalog::text_score(&reference.title, &candidate.track.title);
            let kind = candidate.r#type.as_str();
            let is_video = !kind.is_empty() && kind != "MUSIC_VIDEO_TYPE_ATV";
            if is_video {
                if video.as_ref().map_or(true, |(_, best)| score > *best) {
                    video = Some((candidate.track, score));
                }
            } else if audio.as_ref().map_or(true, |(_, best, _)| score > *best) {
                audio = Some((candidate.track, score, title_score));
            }
        }
        if let Some((track, score, title_score)) = audio.as_ref() {
            let accepted = catalog::acceptable_match(&reference, track);
            if *score >= 120.0 && *title_score >= 0.9 && accepted {
                break;
            }
            if *score >= 55.0 && *title_score >= 0.5 && accepted && index >= 1 {
                break;
            }
        }
    }

    if let Some((track, score, title_score)) = audio.as_ref() {
        if *title_score >= 0.5 && *score >= 45.0 && catalog::acceptable_match(&reference, track) {
            return Ok(Some(map_track(track.clone())));
        }
    }
    if video.as_ref().map_or(false, |(_, score)| *score >= 130.0) {
        return Ok(None);
    }
    if let Some((track, _, title_score)) = audio {
        if title_score >= 0.5 && catalog::acceptable_match(&reference, &track) {
            return Ok(Some(map_track(track)));
        }
    }
    Ok(None)
}

fn lrclib_get_params(query: &catalog::LyricsTrackQuery) -> String {
    let mut params = vec![
        format!("track_name={}", url_encode(query.title.trim())),
        format!("artist_name={}", url_encode(query.artist.trim())),
    ];
    if let Some(album) = query.album.as_deref().filter(|s| !s.is_empty()) {
        params.push(format!("album_name={}", url_encode(album)));
    }
    if let Some(duration) = query
        .duration
        .filter(|value| value.is_finite() && *value != 0.0)
    {
        params.push(format!("duration={}", (duration + 0.5).floor() as i64));
    }
    params.join("&")
}

fn lrclib_lyrics(
    query: &catalog::LyricsTrackQuery,
    fetch: &mut JsonFetch,
) -> Result<Option<catalog::LyricsPayload>, String> {
    let title = query.title.trim();
    if title.is_empty() {
        return Ok(None);
    }
    let artist = query.artist.trim();
    if !artist.is_empty() {
        let url = format!("https://lrclib.net/api/get?{}", lrclib_get_params(query));

        ensure_allowed(&parse_url(&url)?, ResourceType::XmlHttpRequest)?;
        if let Ok(json) = fetch(&url, None) {
            if let Some(payload) = catalog::lyrics_payload_from(&json) {
                return Ok(Some(payload));
            }
        }
    }
    let term = format!("{title} {artist}").trim().to_string();
    let url = format!("https://lrclib.net/api/search?q={}", url_encode(&term));

    ensure_allowed(&parse_url(&url)?, ResourceType::XmlHttpRequest)?;
    let Ok(json) = fetch(&url, None) else {
        return Ok(None);
    };
    let Some(list) = json.as_array() else {
        return Ok(None);
    };
    Ok(catalog::pick_lyrics(query, list))
}

fn caption_lyrics(
    video_id: &str,
    fetch: &mut JsonFetch,
) -> Result<Option<catalog::LyricsPayload>, String> {
    if video_id.is_empty() {
        return Ok(None);
    }
    let url = format!("https://www.youtube.com/youtubei/v1/player?key={YTM_KEY}");

    let body = ytm_body(json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": "2.20240101.00.00",
                "hl": "es",
                "gl": "ES"
            }
        },
        "videoId": video_id
    }));
    ensure_allowed(&parse_url(&url)?, ResourceType::XmlHttpRequest)?;
    let Ok(player) = fetch(&url, Some(body)) else {
        return Ok(None);
    };
    let Some(caption_url) = catalog::caption_base_url(&player) else {
        return Ok(None);
    };
    ensure_allowed(&parse_url(&caption_url)?, ResourceType::XmlHttpRequest)?;
    let Ok(captions) = fetch(&caption_url, None) else {
        return Ok(None);
    };
    Ok(catalog::parse_caption_events(&captions))
}

pub fn lyrics(
    video_id: Option<&str>,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    duration: Option<f64>,
) -> Result<super::types::LyricsResult, String> {
    Ok(lyrics_result(&lyrics_payload(
        video_id, title, artist, album, duration,
    )?))
}

pub fn lyrics_payload(
    video_id: Option<&str>,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    duration: Option<f64>,
) -> Result<catalog::LyricsPayload, String> {
    lyrics_using(
        video_id,
        title,
        artist,
        album,
        duration,
        &mut |url, body| match body {
            Some(body) => post_json(url, body),
            None => get_json(url),
        },
    )
}
type JsonFetch<'a> = dyn FnMut(&str, Option<Value>) -> Result<Value, String> + 'a;
pub(crate) fn lyrics_using(
    video_id: Option<&str>,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    duration: Option<f64>,
    fetch: &mut JsonFetch,
) -> Result<catalog::LyricsPayload, String> {
    let query = catalog::LyricsTrackQuery {
        title: title.unwrap_or("").trim().to_string(),
        artist: artist.unwrap_or("").trim().to_string(),
        album: album.filter(|s| !s.is_empty()).map(str::to_string),
        duration,
    };
    if let Some(found) = lrclib_lyrics(&query, fetch)? {
        return Ok(found);
    }
    Ok(catalog::select_lyrics(None, caption_lyrics(video_id.unwrap_or(""), fetch)?).data)
}

fn spotify_fetch_error(error: String) -> String {
    if error.starts_with("HTTP ") {
        "No se pudo abrir la playlist de Spotify.".to_string()
    } else {
        error
    }
}

pub fn spotify_playlist(spotify_url: &str) -> Result<super::api::SpotifyPlaylist, String> {
    let id = catalog::spotify_playlist_id(spotify_url)
        .ok_or_else(|| "Pega el enlace de una playlist pública de Spotify.".to_string())?;
    let url = format!("https://open.spotify.com/embed/playlist/{id}");
    let html = get_string(&url).map_err(spotify_fetch_error)?;
    let found = catalog::parse_spotify_playlist_html(&html)?;

    if found.name.is_empty() && found.tracks.is_empty() {
        return Err(api::ERR_EMPTY_SPOTIFY.to_string());
    }
    Ok(super::api::SpotifyPlaylist {
        name: found.name,
        tracks: found
            .tracks
            .into_iter()
            .map(|track| ApiSpotifyTrackRef {
                title: track.title,
                artist: track.artist,
                duration: track.duration,
            })
            .collect(),
    })
}

fn stream_score(stream: &Value) -> u8 {
    let mut text = String::new();
    for key in [
        "quality",
        "mimeType",
        "codec",
        "format",
        "type",
        "audioQuality",
        "container",
    ] {
        if let Some(value) = stream.get(key).and_then(Value::as_str) {
            text.push(' ');
            text.push_str(value);
        }
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("mp3")
        || lower.contains("mpeg")
        || lower.contains("ogg")
        || lower.contains("opus")
        || lower.contains("wav")
        || lower.contains("flac")
    {
        3
    } else if lower.contains("m4a") || lower.contains("mp4a") || lower.contains("audio/mp4") {
        1
    } else {
        2
    }
}

fn json_u64(value: Option<&Value>) -> Option<u64> {
    match value {
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.parse::<u64>().ok(),
        _ => None,
    }
}

fn media_duration(json: &Value) -> Option<f64> {
    [
        json.pointer("/videoDetails/lengthSeconds"),
        json.get("lengthSeconds"),
        json.get("duration"),
    ]
    .into_iter()
    .flatten()
    .filter_map(|value| match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse::<f64>().ok(),
        _ => None,
    })
    .find(|seconds| seconds.is_finite() && *seconds > 0.0)
}

fn is_absolute_http(url: &str) -> bool {
    url.split_once("://").is_some_and(|(scheme, rest)| {
        (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            && !rest.is_empty()
            && !rest.starts_with('/')
    })
}

fn allowed_media_url(url: &str) -> bool {
    is_absolute_http(url)
        && parse_url(url).is_ok_and(|u| ensure_allowed(&u, ResourceType::Media).is_ok())
}

fn requested_video(data: Value, id: &str) -> Result<Value, String> {
    if [data.pointer("/videoDetails/videoId"), data.get("videoId")]
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|found| found != id)
    {
        return Err("La fuente devolvió otro vídeo".into());
    }
    Ok(data)
}

fn pick_stream_urls(json: &Value) -> Vec<String> {
    let mut ranked: Vec<(u8, String)> = Vec::new();
    for key in ["audioStreams", "adaptiveFormats", "formatStreams"] {
        let Some(streams) = json.get(key).and_then(Value::as_array) else {
            continue;
        };
        for stream in streams {

            let mime = stream
                .get("mimeType")
                .and_then(Value::as_str)
                .or_else(|| stream.get("type").and_then(Value::as_str));
            if !mime.map_or(key == "audioStreams", |v| {
                v.eq_ignore_ascii_case("audio")
                    || v.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("audio/"))
            }) {
                continue;
            }
            let Some(url) = stream.get("url").and_then(Value::as_str) else {
                continue;
            };
            if !allowed_media_url(url) {
                continue;
            }
            ranked.push((stream_score(stream), url.to_string()));
        }
    }
    ranked.sort_by(|left, right| right.0.cmp(&left.0));
    let mut seen = HashSet::new();
    ranked
        .into_iter()
        .filter_map(|(_, url)| seen.insert(url.clone()).then_some(url))
        .collect()
}

fn pick_stream_url(json: &Value) -> Option<String> {
    pick_stream_urls(json).into_iter().next()
}

fn player_body_for(video_id: &str, name: &str, version: &str, sdk: Option<u64>) -> Value {
    let mut client = Map::new();
    client.insert("clientName".to_string(), json!(name));
    client.insert("clientVersion".to_string(), json!(version));
    if let Some(sdk) = sdk {
        client.insert("androidSdkVersion".to_string(), json!(sdk));
    }
    client.insert("hl".to_string(), json!("es"));
    client.insert("gl".to_string(), json!("ES"));
    let mut context = Map::new();
    context.insert("client".to_string(), Value::Object(client));
    json!({
        "context": Value::Object(context),
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true
    })
}

fn pick_youtube_audios(json: &Value) -> Vec<String> {
    let mut ranked: Vec<(u64, String)> = Vec::new();
    for key in ["adaptiveFormats", "formats"] {
        let Some(formats) = json
            .get("streamingData")
            .and_then(|data| data.get(key))
            .and_then(Value::as_array)
        else {
            continue;
        };
        for format in formats {
            let mime = format
                .get("mimeType")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !mime.starts_with("audio/") {
                continue;
            }
            let Some(url) = format.get("url").and_then(Value::as_str) else {
                continue;
            };
            if !allowed_media_url(url) {
                continue;
            }
            let bitrate = format
                .get("averageBitrate")
                .and_then(Value::as_u64)
                .or_else(|| format.get("bitsPerSecond").and_then(Value::as_u64))
                .unwrap_or(0);
            let codec_bonus = if mime.contains("mp4") { 1_000_000 } else { 0 };
            ranked.push((codec_bonus + bitrate, url.to_string()));
        }
    }
    ranked.sort_by(|left, right| right.0.cmp(&left.0));
    let mut seen = HashSet::new();
    ranked
        .into_iter()
        .filter_map(|(_, url)| seen.insert(url.clone()).then_some(url))
        .collect()
}

fn pick_youtube_audio(json: &Value) -> Option<String> {
    pick_youtube_audios(json).into_iter().next()
}

fn playability_reason(json: &Value) -> Option<String> {
    json.get("playabilityStatus")
        .and_then(|status| status.get("reason"))
        .and_then(Value::as_str)
        .filter(|reason| !reason.is_empty())
        .map(str::to_string)
}

fn push_candidates(candidates: &mut Vec<String>, urls: Vec<String>) {
    for url in urls {
        if !candidates.contains(&url) {
            candidates.push(url);
        }
        if candidates.len() >= MAX_CANDIDATES {
            break;
        }
    }
}

fn parse_invidious_instances(json: &Value) -> Vec<String> {
    let Some(list) = json.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| entry.get(1))
        .filter(|info| info.get("api").and_then(Value::as_bool) == Some(true))
        .filter(|info| info.get("type").and_then(Value::as_str) == Some("https"))
        .filter_map(|info| info.get("uri").and_then(Value::as_str))
        .filter(|uri| is_absolute_http(uri))
        .map(|uri| uri.trim_end_matches('/').to_string())
        .collect()
}

fn invidious_instances() -> Vec<String> {
    static CACHE: OnceLock<Mutex<(Instant, Vec<String>)>> = OnceLock::new();
    let cache =
        CACHE.get_or_init(|| Mutex::new((Instant::now() - Duration::from_secs(3600), Vec::new())));
    if let Ok(guard) = cache.lock() {
        if guard.0.elapsed() < Duration::from_secs(900) && !guard.1.is_empty() {
            return guard.1.clone();
        }
    }
    let found = get_json(INVIDIOUS_INDEX)
        .map(|json| parse_invidious_instances(&json))
        .unwrap_or_default();
    if let Ok(mut guard) = cache.lock() {
        if !found.is_empty() {
            *guard = (Instant::now(), found.clone());
        }
    }
    found
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlayerCandidate {
    url: String,
    user_agent: &'static str,
}

fn push_player_candidates(
    candidates: &mut Vec<PlayerCandidate>,
    urls: Vec<String>,
    user_agent: &'static str,
) {

    let mut kept = 0;
    for url in urls {
        if candidates.len() >= MAX_CANDIDATES {
            break;
        }
        if !candidates.iter().any(|candidate| candidate.url == url) {
            candidates.push(PlayerCandidate { url, user_agent });
            kept += 1;
            if kept == 2 {
                break;
            }
        }
    }
}

fn player_candidates(
    video_id: &str,
    cancel: &AtomicBool,
    client: &'static str,
    version: &'static str,
    sdk: Option<u64>,
    user_agent: &'static str,
    report_duration: &mut dyn FnMut(f64),
) -> Result<Vec<PlayerCandidate>, String> {
    active(cancel)?;
    let player_url =
        format!("https://www.youtube.com/youtubei/v1/player?key={YTM_KEY}&prettyPrint=false");
    let json = post_json_as(
        &player_url,
        player_body_for(video_id, client, version, sdk),
        user_agent,
    )
    .and_then(|data| requested_video(data, video_id))?;
    if let Some(duration) = media_duration(&json) {
        report_duration(duration);
    }
    let found = pick_youtube_audios(&json);
    if found.is_empty() {
        return Err(playability_reason(&json)
            .unwrap_or_else(|| "ningún formato incluía una URL de audio".to_string()));
    }
    let mut candidates = Vec::new();
    push_player_candidates(&mut candidates, found, user_agent);
    if candidates.is_empty() {
        Err("ningún formato incluía una URL de audio".into())
    } else {
        Ok(candidates)
    }
}

fn try_player_candidates<T>(
    clients: &[PlayerClient],
    cancel: &AtomicBool,
    mut resolve: impl FnMut(PlayerClient) -> Result<Vec<PlayerCandidate>, String>,
    mut transfer: impl FnMut(&PlayerCandidate) -> Result<T, String>,
) -> Result<T, String> {
    let mut last_error = String::from("No hay fuentes directas disponibles");
    let mut tried = HashSet::new();
    let mut attempts = 0;

    for refresh in 0..2 {
        let mut denied = false;
        for client in clients.iter().copied() {
            if attempts >= MAX_CANDIDATES {
                break;
            }
            active(cancel)?;
            let candidates = match resolve(client) {
                Ok(candidates) => candidates,
                Err(error) => {

                    denied |= is_http_denial(&error);
                    last_error = error;
                    continue;
                }
            };
            for candidate in candidates {
                if attempts >= MAX_CANDIDATES {
                    break;
                }
                active(cancel)?;
                if !tried.insert(candidate.url.clone()) {
                    continue;
                }
                attempts += 1;
                match transfer(&candidate) {
                    Ok(file) => return Ok(file),
                    Err(error) => {
                        let denial = is_http_denial(&error);
                        denied |= denial;
                        last_error = error;

                        if denial {
                            break;
                        }
                    }
                }
            }
        }

        if !denied || refresh == 1 || attempts >= MAX_CANDIDATES {
            break;
        }
    }
    Err(last_error)
}

fn is_http_denial(error: &str) -> bool {
    error.contains("HTTP 403") || error.contains("HTTP 429")
}

fn invidious_local_urls(instance: &str, video_id: &str, json: &Value) -> Vec<String> {
    let mut ranked: Vec<(u8, u64, String)> = Vec::new();
    for key in ["adaptiveFormats", "formatStreams"] {
        let Some(formats) = json.get(key).and_then(Value::as_array) else {
            continue;
        };
        for format in formats {
            let mime = format
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !mime.starts_with("audio/") {
                continue;
            }
            let Some(itag) = json_u64(format.get("itag")) else {
                continue;
            };

            let score = if mime.contains("mp4") { 2 } else { 1 };
            let bitrate = json_u64(format.get("bitrate"))
                .or_else(|| json_u64(format.get("clen")))
                .unwrap_or(0);
            ranked.push((
                score,
                bitrate,
                format!(
                    "{instance}/latest_version?id={}&itag={itag}&local=true",
                    url_encode(video_id)
                ),
            ));
        }
    }
    ranked.sort_by(|left, right| right.0.cmp(&left.0).then(right.1.cmp(&left.1)));
    let mut seen = HashSet::new();
    ranked
        .into_iter()
        .filter_map(|(_, _, url)| seen.insert(url.clone()).then_some(url))
        .collect()
}

fn proxy_endpoints(video_id: &str) -> impl Iterator<Item = (Option<String>, String)> + '_ {
    let fixed = FALLBACK_ENDPOINTS.iter().map(move |(base, prefix)| {
        let proxy = prefix.starts_with("/api/v1/videos/");
        (
            proxy.then(|| (*base).to_string()),
            format!("{base}{prefix}{video_id}"),
        )
    });
    let discovered = std::iter::once_with(invidious_instances)
        .flatten()
        .take(6)
        .map(move |uri| (Some(uri.clone()), format!("{uri}/api/v1/videos/{video_id}")));
    fixed.chain(discovered)
}

fn try_endpoints<T>(
    endpoints: impl Iterator<Item = (Option<String>, String)>,
    video_id: &str,
    cancel: &AtomicBool,
    mut resolve: impl FnMut(&str) -> Result<Value, String>,
    mut fetch: impl FnMut(&str) -> Result<T, String>,
) -> Result<T, String> {
    let mut tried = HashSet::new();
    let mut last = String::from("No hay fuentes disponibles");
    for (instance, endpoint) in endpoints {
        active(cancel)?;
        let data = match resolve(&endpoint).and_then(|data| requested_video(data, video_id)) {
            Ok(v) => v,
            Err(e) => {
                audio_debug(|| format!("fallback {endpoint}: {e}"));
                last = e;
                continue;
            }
        };
        let mut urls = instance.as_ref().map_or_else(Vec::new, |base| {
            invidious_local_urls(base, video_id, &data)
        });

        if instance.is_none() {
            push_candidates(&mut urls, pick_stream_urls(&data));
        }
        audio_debug(|| format!("fallback {endpoint}: {} url(s)", urls.len()));
        for url in urls.into_iter().take(3) {
            active(cancel)?;
            if tried.insert(url.clone()) {
                audio_debug(|| format!("fallback probando: {url}"));
                match fetch(&url) {
                    Ok(value) => return Ok(value),
                    Err(e) => {
                        audio_debug(|| format!("fallback descarga fallida: {e}"));
                        let budget_hit = e.contains("se agotó el tiempo de los respaldos");
                        last = e;
                        if budget_hit {

                            break;
                        }
                    }
                }
            }
        }
    }
    Err(last)
}

fn is_cancel_error(err: &str) -> bool {
    let e = err.to_ascii_lowercase();
    e.contains("cancelad") || e.contains("cancelled")
}

pub(super) fn fetch_audio(
    video_id: &str,
    cancel: &AtomicBool,
    mut report_duration: impl FnMut(f64),
    mut opening: impl FnMut(&std::path::Path),
) -> Result<MediaFile, String> {
    active(cancel)?;

    if let Some(path) = super::media_file::cached_complete(video_id) {
        audio_debug(|| format!("cache hit: {video_id}"));
        return Ok(MediaFile::from_cached(path));
    }

    super::ytdlp::spawn_background_update();
    let mut ytdlp_err: Option<String>;
    match super::ytdlp::resolve_audio_url(video_id, cancel) {
        Ok((url, duration)) => {
            if let Some(d) = duration {
                report_duration(d);
            }
            audio_debug(|| format!("yt-dlp: URL directa obtenida, descargando stream"));
            match download(&url, &[], 512 * 1024, cancel, &mut opening) {
                Ok(file) => {
                    return Ok(file.persist_as_cache(video_id));
                }
                Err(e) => {
                    if is_cancel_error(&e) { return Err(e); }
                    audio_debug(|| format!("yt-dlp: descarga de URL directa falló ({e}), probando yt-dlp download"));
                    ytdlp_err = Some(e);
                }
            }
        }
        Err(e) => {
            if is_cancel_error(&e) { return Err(e); }
            audio_debug(|| format!("yt-dlp no disponible/falló: {e}"));
            ytdlp_err = Some(e);
        }
    }

    match super::ytdlp::download_audio(video_id, cancel, &mut opening) {
        Ok(file) => return Ok(file),
        Err(e) => {
            if is_cancel_error(&e) { return Err(e); }
            audio_debug(|| format!("yt-dlp download falló: {e}"));
            ytdlp_err = Some(match ytdlp_err { Some(prev) => format!("{prev}; download: {e}"), None => e });
        }
    }

    let clients = ordered_player_clients();
    let current = Cell::new(0usize);
    let last_error = match try_player_candidates(
        &clients,
        cancel,
        |(client, version, sdk, user_agent)| {
            current.set(
                PLAYER_CLIENTS
                    .iter()
                    .position(|known| known.0 == client)
                    .unwrap_or(0),
            );
            let result = player_candidates(
                video_id,
                cancel,
                client,
                version,
                sdk,
                user_agent,
                &mut report_duration,
            );
            audio_debug(|| match &result {
                Ok(found) => format!("{client}: {} enlace(s) de audio", found.len()),
                Err(error) => format!("{client}: {error}"),
            });
            result
        },
        |candidate| {
            let began = Instant::now();
            let mut last = String::new();
            let mut result = Err("sin intento".to_string());

            let mut header_sets: Vec<Vec<(&str, &str)>> = Vec::new();
            header_sets.push(vec![("user-agent", candidate.user_agent)]);
            for h in HEADER_SETS {
                let set = h.to_vec();
                if !set.is_empty() {
                    header_sets.push(set);
                }
            }
            header_sets.push(Vec::new());
            for headers in &header_sets {
                result = download(&candidate.url, headers, 512 * 1024, cancel, &mut opening);
                match &result {
                    Ok(_) => break,
                    Err(e) => {
                        last = e.clone();
                        if !is_http_denial(e) {
                            break;
                        }
                    }
                }
            }
            audio_debug(|| {
                format!(
                    "{}: descarga {} en {:.1}s",
                    PLAYER_CLIENTS[current.get()].0,
                    match &result {
                        Ok(_) => "completa".to_string(),
                        Err(error) => format!("fallida ({error})"),
                    },
                    began.elapsed().as_secs_f64()
                )
            });
            result.map_err(|_| last)
        },
    ) {
        Ok(file) => {
            PREFERRED_CLIENT.store(current.get(), Ordering::Relaxed);
            return Ok(file);
        }
        Err(error) => error,
    };

    active(cancel)?;
    let fallback_started = Instant::now();
    let over_budget = || fallback_started.elapsed() > FALLBACK_BUDGET;
    try_endpoints(
        proxy_endpoints(video_id),
        video_id,
        cancel,
        |endpoint| {
            if over_budget() {
                return Err("se agotó el tiempo de los respaldos".to_string());
            }
            let data = requested_video(get_json(endpoint)?, video_id)?;
            if let Some(duration) = media_duration(&data) {
                report_duration(duration);
            }
            Ok(data)
        },
        |url| {
            let chunk = if url.contains("local=true") {
                2 * 1024 * 1024
            } else {
                512 * 1024
            };
            active(cancel)?;
            if over_budget() {
                return Err("se agotó el tiempo de los respaldos".to_string());
            }

            download(url, &[], chunk, cancel, &mut opening)
        },
    )
    .map_err(|e| {
        if let Some(y) = ytdlp_err {
            format!("No se pudo obtener el audio (yt-dlp: {y}; extractor: {last_error}; respaldos: {e}).")
        } else {
            format!("No se pudo obtener el audio ({last_error}; respaldos: {e}).")
        }
    })
}

const MAX_MEDIA: u64 = 96 * 1024 * 1024;

const OPENING_MIN_BYTES: u64 = 2 * 1024 * 1024;
const OPENING_REFRESH_BYTES: u64 = 96 * 1024 * 1024;

fn range_request(
    target: &mut url::Url,
    range: &str,
    headers: &[(&str, &str)],
    cancel: &AtomicBool,
) -> Result<ureq::Response, String> {
    checked_get(target, ResourceType::Media, |u| {
        active(cancel)?;
        let mut req = with_policy_headers(
            u,
            media_agent()
                .get(u)
                .set("range", range)
                .set("accept-encoding", "identity"),
        );
        for (name, value) in headers {
            req = req.set(name, value);
        }
        match req.call() {
            Ok(r) | Err(ureq::Error::Status(416, r)) => Ok(r),
            Err(e) => Err(http_error(e)),
        }
    })
}

fn plain_request(
    target: &mut url::Url,
    headers: &[(&str, &str)],
    cancel: &AtomicBool,
) -> Result<ureq::Response, String> {
    checked_get(target, ResourceType::Media, |u| {
        active(cancel)?;
        let mut req = with_policy_headers(
            u,
            media_agent().get(u).set("accept-encoding", "identity"),
        );
        for (name, value) in headers {
            req = req.set(name, value);
        }
        req.call().map_err(http_error)
    })
}

fn partial_length(
    header: Option<&str>,
    start: u64,
    chunk: u64,
) -> Result<(u64, Option<u64>), String> {
    let (span, size) = header
        .and_then(|r| r.strip_prefix("bytes "))
        .and_then(|s| s.split_once('/'))
        .ok_or("Rango de audio inválido")?;
    let (a, b) = span.split_once('-').ok_or("Rango de audio inválido")?;
    let end = b.parse::<u64>().map_err(|e| e.to_string())?;
    let total = if size == "*" {
        None
    } else {
        Some(size.parse::<u64>().map_err(|e| e.to_string())?)
    };
    if a.parse::<u64>() != Ok(start)
        || !(start..start + chunk).contains(&end)
        || total.is_some_and(|n| end >= n)
    {
        return Err("Rango de audio discontinuo".into());
    }
    Ok((end - start + 1, total))
}

pub(super) fn download(
    url: &str,
    headers: &[(&str, &str)],
    chunk: u64,
    cancel: &AtomicBool,
    opening: &mut impl FnMut(&std::path::Path),
) -> Result<MediaFile, String> {
    let mut sent_opening = false;
    let mut last_opening_bytes = 0u64;
    let mut target = parse_url(url)?;
    let (spool, mut file) = MediaFile::create().map_err(|e| e.to_string())?;
    let mut start = 0u64;
    let mut total = None;
    let mut buffer = [0u8; 32 * 1024];
    for _ in 0..4096 {
        let range = format!("bytes={start}-{}", start + chunk - 1);
        let res = match range_request(&mut target, &range, headers, cancel) {
            Ok(res) => res,

            Err(err) if start == 0 && is_http_denial(&err) => {
                audio_debug(|| format!("Range denegado, probando GET completo: {err}"));
                plain_request(&mut target, headers, cancel)?
            }
            Err(err) => return Err(err),
        };
        let full = res.status() == 200;
        let expected = match res.status() {
            200 => {
                if start != 0 {
                    file.set_len(0)
                        .and_then(|_| file.seek(SeekFrom::Start(0)))
                        .map_err(|e| e.to_string())?;
                    start = 0;
                }
                total = res
                    .header("content-length")
                    .and_then(|v| v.parse::<u64>().ok());
                total
            }
            206 => {
                let (n, size) = partial_length(res.header("content-range"), start, chunk)?;
                if matches!((total,size),(Some(old),Some(new)) if old!=new) {
                    return Err("El tamaño del audio cambió durante la descarga".into());
                }
                total = total.or(size);
                Some(n)
            }
            416 if start > 0
                && total.is_none()
                && res
                    .header("content-range")
                    .and_then(|r| r.strip_prefix("bytes */"))
                    .and_then(|n| n.parse().ok())
                    == Some(start) =>
            {
                return Ok(spool)
            }
            status => return Err(format!("Respuesta de audio HTTP {status}")),
        };
        let limit = total.unwrap_or(MAX_MEDIA);
        if limit > MAX_MEDIA {
            return Err("El audio supera el límite de descarga".into());
        }
        let mut body = res.into_reader();
        let mut received = 0u64;
        loop {
            active(cancel)?;
            let n = body.read(&mut buffer).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            received += n as u64;
            if start + received > limit || expected.is_some_and(|n| received > n) {
                return Err("Respuesta de audio demasiado grande".into());
            }
            file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;

            let downloaded = start + received;
            let has_more = total.map_or(true, |size| size > downloaded + 64 * 1024);
            let milestone = if !sent_opening {
                OPENING_MIN_BYTES
            } else {

                last_opening_bytes.saturating_add(OPENING_REFRESH_BYTES).max(OPENING_MIN_BYTES)
            };
            if has_more && downloaded >= milestone {
                sent_opening = true;
                last_opening_bytes = downloaded;
                opening(spool.path());
                active(cancel)?;
            }
        }
        if received == 0 || expected.is_some_and(|n| n != received) {
            return Err("Descarga de audio incompleta".into());
        }
        start += received;
        if full || total == Some(start) {
            return Ok(spool);
        }
    }
    Err("Demasiados fragmentos de audio".into())
}

