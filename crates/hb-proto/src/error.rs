use std::fmt;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum ProtoError {

    UnexpectedEof,

    LengthOverflow { requested: usize, remaining: usize },

    Utf8(String),

    Network(String),

    RateLimited { retry_after: Option<Duration> },

    InvalidPayload(String),

    Json(String),

    Compression(String),
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof => f.write_str("unexpected end of buffer"),
            Self::LengthOverflow {
                requested,
                remaining,
            } => write!(
                f,
                "length prefix {requested} exceeds remaining {remaining} bytes"
            ),
            Self::Utf8(e) => write!(f, "invalid UTF-8: {e}"),
            Self::Network(e) => write!(f, "network error: {e}"),
            Self::RateLimited { .. } => f.write_str("HaxBall API rate limit (HTTP 429)"),
            Self::InvalidPayload(e) => write!(f, "invalid payload: {e}"),
            Self::Json(e) => write!(f, "json error: {e}"),
            Self::Compression(e) => write!(f, "compression error: {e}"),
        }
    }
}

impl std::error::Error for ProtoError {}

impl From<std::io::Error> for ProtoError {
    fn from(value: std::io::Error) -> Self {
        Self::Network(value.to_string())
    }
}

impl From<serde_json::Error> for ProtoError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value.to_string())
    }
}

impl From<std::str::Utf8Error> for ProtoError {
    fn from(value: std::str::Utf8Error) -> Self {
        Self::Utf8(value.to_string())
    }
}
