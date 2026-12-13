use serde::{Deserialize, Serialize};
use serde_json::Value;

fn js_value_string(value: &Value) -> String {

    fn string(v: &Value) -> String {
        match v {
            Value::String(s) => s.clone(),
            Value::Object(_) => "[object Object]".into(),
            Value::Array(a) => a
                .iter()
                .map(|v| {
                    if v.is_null() {
                        String::new()
                    } else {
                        string(v)
                    }
                })
                .collect::<Vec<_>>()
                .join(","),
            Value::Number(n) => n
                .as_f64()
                .map(|f| f.to_string())
                .unwrap_or_else(|| n.to_string()),
            other => other.to_string(),
        }
    }
    if value.is_null() || value == &Value::Bool(false) || value.as_f64() == Some(0.) {
        String::new()
    } else {
        string(value)
    }
}

fn js_string(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("").to_owned()
}

fn js_trimmed(value: &Option<String>) -> String {
    js_string(value).trim().to_owned()
}

fn js_truthy_string(value: &Option<String>) -> Option<String> {
    value.as_ref().filter(|v| !v.is_empty()).cloned()
}

mod js_opt_string {
    use serde::{Deserialize, Deserializer};
    use serde_json::Value;

    pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Option::<Value>::deserialize(deserializer)?;
        Ok(value.as_ref().map(super::js_value_string))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PandaMessage {

    Ping,

    YtmSearch {
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        term: Option<String>,
    },

    YtmResolve {
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        title: Option<String>,
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        artist: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration: Option<Value>,
    },

    YtmSuggest {
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        term: Option<String>,
    },

    YtmBrowse {
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        browse_id: Option<String>,
    },

    YtmQueue {
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        video_id: Option<String>,
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        playlist_id: Option<String>,
    },

    MusicLyrics {
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        title: Option<String>,
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        artist: Option<String>,
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        album: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration: Option<Value>,
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        video_id: Option<String>,
    },

    SpotifyPlaylist {
        #[serde(
            default,
            deserialize_with = "js_opt_string::deserialize",
            skip_serializing_if = "Option::is_none"
        )]
        spotify_url: Option<String>,
    },

    #[serde(other)]
    Unknown,
}

impl PandaMessage {

    pub fn validate(&self) -> Result<NormalizedMessage, String> {
        match self {
            Self::Ping => Ok(NormalizedMessage::Ping),
            Self::YtmSearch { term } => {
                let term = js_trimmed(term);
                if term.is_empty() {
                    Ok(NormalizedMessage::EmptySearch)
                } else {
                    Ok(NormalizedMessage::YtmSearch { term })
                }
            }
            Self::YtmResolve {
                title,
                artist,
                duration,
            } => {
                let title = js_trimmed(title);
                let artist = js_trimmed(artist);
                if title.is_empty() {
                    return Ok(NormalizedMessage::NullData);
                }
                let duration = duration
                    .as_ref()
                    .and_then(Value::as_f64)
                    .filter(|seconds| *seconds > 0.0);
                Ok(NormalizedMessage::YtmResolve {
                    title,
                    artist,
                    duration,
                })
            }
            Self::YtmSuggest { term } => Ok(NormalizedMessage::YtmSuggest {
                term: js_trimmed(term),
            }),
            Self::YtmBrowse { browse_id } => {
                let browse_id = js_trimmed(browse_id);
                if browse_id.is_empty() {
                    Err("browseId vacío".to_owned())
                } else {
                    Ok(NormalizedMessage::YtmBrowse { browse_id })
                }
            }
            Self::YtmQueue {
                video_id,
                playlist_id,
            } => Ok(NormalizedMessage::YtmQueue {
                video_id: js_truthy_string(video_id),
                playlist_id: js_truthy_string(playlist_id),
            }),
            Self::MusicLyrics {
                title,
                artist,
                album,
                duration,
                video_id,
            } => Ok(NormalizedMessage::MusicLyrics {
                title: title.clone(),
                artist: artist.clone(),
                album: album.clone(),
                duration: duration.clone(),
                video_id: video_id.clone(),
            }),
            Self::SpotifyPlaylist { spotify_url } => Ok(NormalizedMessage::SpotifyPlaylist {
                spotify_url: js_string(spotify_url),
            }),
            Self::Unknown => Err("unknown".to_owned()),
        }
    }

    pub fn reply(&self) -> Reply {
        Reply::from_message(self)
    }

    pub fn is_async(&self) -> bool {
        !matches!(self, Self::Ping | Self::Unknown)
    }

    pub fn from_json(value: &Value) -> Self {
        serde_json::from_value(value.clone()).unwrap_or(Self::Unknown)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NormalizedMessage {

    Ping,

    EmptySearch,

    NullData,

    YtmSearch { term: String },

    YtmResolve {
        title: String,
        artist: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration: Option<f64>,
    },

    YtmSuggest { term: String },

    YtmBrowse { browse_id: String },

    YtmQueue {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        video_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        playlist_id: Option<String>,
    },

    MusicLyrics {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        artist: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        album: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        video_id: Option<String>,
    },

    SpotifyPlaylist { spotify_url: String },
}

impl NormalizedMessage {

    pub fn is_async(&self) -> bool {
        !matches!(self, Self::Ping)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {

    EmptySearch,

    NullData,

    Error(String),

    Ping,

    Forward(NormalizedMessage),
}

impl Reply {

    pub fn from_message(message: &PandaMessage) -> Self {
        match message.validate() {
            Ok(NormalizedMessage::Ping) => Self::Ping,
            Ok(NormalizedMessage::EmptySearch) => Self::EmptySearch,
            Ok(NormalizedMessage::NullData) => Self::NullData,
            Ok(normalized) => Self::Forward(normalized),
            Err(error) => Self::Error(error),
        }
    }

    pub fn is_async(&self) -> bool {
        match self {
            Self::Ping => false,
            Self::Error(error) => error.as_str() != "unknown",
            _ => true,
        }
    }

    pub fn response(&self) -> Response<Value> {
        self.respond_with(|request| {
            use super::music::http;
            use NormalizedMessage::*;
            fn value<T: Serialize>(r: Result<T, String>) -> Result<Value, String> {
                serde_json::to_value(r?).map_err(|e| e.to_string())
            }
            match request {
                YtmSearch { term } => value(http::search(term)),
                YtmBrowse { browse_id } => value(http::browse(browse_id)),
                YtmSuggest { term } => value(http::suggest(term)),
                YtmQueue {
                    video_id,
                    playlist_id,
                } => value(http::queue(video_id.as_deref(), playlist_id.as_deref())),
                YtmResolve {
                    title,
                    artist,
                    duration,
                } => value(http::resolve(title, artist, *duration)),
                SpotifyPlaylist { spotify_url } => value(http::spotify_playlist(spotify_url)),
                MusicLyrics {
                    video_id,
                    title,
                    artist,
                    album,
                    duration,
                } => value(http::lyrics_payload(
                    video_id.as_deref(),
                    title.as_deref(),
                    artist.as_deref(),
                    album.as_deref(),
                    duration.as_ref().and_then(Value::as_f64),
                )),
                _ => unreachable!("immediate response"),
            }
        })
    }
    fn respond_with(
        &self,
        backend: impl FnOnce(&NormalizedMessage) -> Result<Value, String>,
    ) -> Response<Value> {
        match self {
            Self::Ping => Response::ping(),
            Self::EmptySearch => Response::ok(serde_json::json!({
                "songs": [],
                "albums": [],
                "artists": [],
                "playlists": []
            })),
            Self::NullData => Response::ok(Value::Null),
            Self::Error(error) => Response::error(if error == "unknown" {
                error.clone()
            } else {
                format!("Error: {error}")
            }),
            Self::Forward(normalized) => match backend(normalized) {
                Ok(data) => Response::ok(data),
                Err(error) => Response::error(
                    if matches!(normalized, NormalizedMessage::SpotifyPlaylist { .. }) {
                        error
                    } else {
                        format!("Error: {error}")
                    },
                ),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response<T> {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<u8>,
}

impl<T> Response<T> {

    pub fn ok(data: T) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
            v: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(message.into()),
            v: None,
        }
    }

    pub fn ping() -> Self {
        Self {
            ok: true,
            data: None,
            error: None,
            v: Some(2),
        }
    }
}

