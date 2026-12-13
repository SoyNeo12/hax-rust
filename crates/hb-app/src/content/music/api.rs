use serde::{Deserialize, Serialize};

use super::types::{BrowseResult, LyricsResult, SearchResults, Track};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MusicRequest {
    YtmSearch { term: String },
    YtmSuggest { term: String },
    YtmBrowse { browse_id: String },
    YtmQueue {
        video_id: Option<String>,
        playlist_id: Option<String>,
    },
    YtmResolve {
        title: String,
        artist: String,
        duration: Option<f64>,
    },
    SpotifyPlaylist { spotify_url: String },
    MusicLyrics {
        video_id: Option<String>,
        title: Option<String>,
        artist: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MusicData {
    Search(SearchResults),
    Browse(BrowseResult),
    Tracks(Vec<Track>),
    Track(Option<Track>),
    Suggestions(Vec<String>),
    Lyrics(LyricsResult),
    SpotifyPlaylist(SpotifyPlaylist),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpotifyTrackRef {
    pub title: String,
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpotifyPlaylist {
    pub name: String,
    pub tracks: Vec<SpotifyTrackRef>,
}

pub const ERR_TIMEOUT: &str = "Tiempo de espera agotado";
pub const ERR_NO_WORKER: &str = "Sin respuesta del service worker";
pub const ERR_UNKNOWN: &str = "Error desconocido";
pub const ERR_EMPTY: &str = "Respuesta vacía";
pub const ERR_EMPTY_SPOTIFY: &str = "Respuesta vacía de Spotify";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope<T> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl<T> Envelope<T> {

    pub fn into_result(self, empty: T) -> Result<T, String> {
        if self.ok == Some(false) {
            return Err(self.error.unwrap_or_else(|| ERR_UNKNOWN.to_string()));
        }
        Ok(self.data.unwrap_or(empty))
    }
}

pub fn search_request(term: &str) -> MusicRequest {
    MusicRequest::YtmSearch {
        term: term.to_string(),
    }
}

pub fn radio_request(video_id: &str) -> MusicRequest {
    MusicRequest::YtmQueue {
        video_id: Some(video_id.to_string()),
        playlist_id: Some(format!("RDAMVM{video_id}")),
    }
}

