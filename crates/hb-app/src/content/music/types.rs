use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
pub struct Album {
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub art: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub browse_id: String,
    pub name: String,
    pub art: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browse_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub art: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum MediaItem {
    Track { track: Track },
    Album { album: Album },
    Artist { artist: Artist },
    Playlist { playlist: PlaylistSummary },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaSection {
    pub title: String,
    pub items: Vec<MediaItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchResults {
    pub songs: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<PlaylistSummary>,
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
pub struct BrowseResult {
    pub kind: BrowseKind,
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    pub art: String,
    pub tracks: Vec<Track>,
    pub sections: Vec<MediaSection>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LyricCue {
    pub t: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub cues: Vec<LyricCue>,
    pub instrumental: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryPlaylist {
    pub name: String,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicStats {
    pub listened_seconds: f64,
    pub played_tracks: usize,
    pub updated_at: f64,
    pub artist_plays: BTreeMap<String, usize>,
}

impl Default for MusicStats {
    fn default() -> Self {
        Self {
            listened_seconds: 0.0,
            played_tracks: 0,
            updated_at: super::storage::now_ms() as f64,
            artist_plays: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Home,
    Search,
    Album,
    Artist,
    Playlist,
    Library,
    Queue,
    Lyrics,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "all" => Self::All,
            "one" => Self::One,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchTab {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarSheet {
    pub open: bool,
    pub seed: Option<Track>,
    pub tracks: Vec<Track>,
    pub loading: bool,
    pub error: String,
    pub basis: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub view: View,
    pub history: Vec<View>,
    pub rev: usize,
    pub search_tab: SearchTab,
    pub search_term: String,
    pub search: Option<SearchResults>,
    pub search_loading: bool,
    pub browse: Option<BrowseResult>,
    pub browse_loading: bool,
    pub home: Option<BrowseResult>,
    pub home_loading: bool,
    pub home_error: String,
    pub similar: Vec<MediaSection>,
    pub sheet: SimilarSheet,
    pub library: Vec<LibraryPlaylist>,
    pub active_library_index: Option<usize>,
    pub liked: Vec<Track>,
    pub recent: Vec<Track>,
    pub stats: MusicStats,
    pub queue: Vec<Track>,
    pub queue_index: usize,
    pub order: Vec<Track>,
    pub order_pos: usize,
    pub current: Option<Track>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub autoplay: bool,
    pub lyrics_on: bool,
    pub lyrics: Vec<LyricCue>,
    pub lyrics_loading: bool,
    pub lyrics_error: String,
    pub active_lyric: usize,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            view: View::Home,
            history: Vec::new(),
            rev: 0,
            search_tab: SearchTab::All,
            search_term: String::new(),
            search: None,
            search_loading: false,
            browse: None,
            browse_loading: false,
            home: None,
            home_loading: false,
            home_error: String::new(),
            similar: Vec::new(),
            sheet: SimilarSheet::default(),
            library: Vec::new(),
            active_library_index: None,
            liked: Vec::new(),
            recent: Vec::new(),
            stats: MusicStats::default(),
            queue: Vec::new(),
            queue_index: 0,
            order: Vec::new(),
            order_pos: 0,
            current: None,
            playing: false,
            position: 0.0,
            duration: 0.0,
            volume: 80.0,
            shuffle: false,
            repeat: RepeatMode::Off,
            autoplay: false,
            lyrics_on: false,
            lyrics: Vec::new(),
            lyrics_loading: false,
            lyrics_error: String::new(),
            active_lyric: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlayback {
    pub video_id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub art: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    pub pos: f64,
    pub playing: bool,
    pub ts: f64,
}

