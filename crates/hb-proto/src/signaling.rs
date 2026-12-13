use serde_json::Value;

use crate::compression::{deflate_raw, inflate_raw};
use crate::error::ProtoError;
use crate::reader::Reader;
use crate::writer::Writer;

#[derive(Clone, Debug, PartialEq)]
pub enum SignalFrame {

    Empty,

    Offer {
        sdp: String,
        candidates: Value,

        extra: Vec<u8>,
    },

    Answer {
        sdp: String,
        candidates: Value,
        extra: Vec<u8>,
    },

    IceCandidate(Value),
    Unknown {
        kind: u8,
        payload: Vec<u8>,
    },
}

impl SignalFrame {
    pub fn kind(&self) -> u8 {
        match self {
            Self::Empty => 0,
            Self::Offer { .. } | Self::Answer { .. } => 1,
            Self::IceCandidate(_) => 4,
            Self::Unknown { kind, .. } => *kind,
        }
    }
}

pub fn decode_signal(data: &[u8]) -> Result<SignalFrame, ProtoError> {
    let (&kind, rest) = data
        .split_first()
        .ok_or_else(|| ProtoError::InvalidPayload("empty signalling frame".into()))?;
    if kind == 0 {

        return Ok(SignalFrame::Empty);
    }
    let payload = inflate_raw(rest)?;
    match kind {
        1 => {

            let mut reader = Reader::new(&payload, false);
            let sdp = reader.string()?;
            let candidates = reader.json()?;
            let remaining = reader.remaining();
            let extra = reader.bytes(remaining)?.to_vec();
            Ok(SignalFrame::Answer {
                sdp,
                candidates,
                extra,
            })
        }
        4 => {
            let mut reader = Reader::new(&payload, false);
            let candidate = reader.json()?;
            Ok(SignalFrame::IceCandidate(candidate))
        }
        other => Ok(SignalFrame::Unknown {
            kind: other,
            payload,
        }),
    }
}

pub fn encode_signal(frame: &SignalFrame) -> Result<Vec<u8>, ProtoError> {
    if matches!(frame, SignalFrame::Empty) {
        return Ok(vec![0]);
    }
    let mut writer = Writer::new(false);
    match frame {
        SignalFrame::Empty => unreachable!(),
        SignalFrame::Offer {
            sdp,
            candidates,
            extra,
        } => {
            writer.u8(0);
            writer.string(sdp);
            writer.json(candidates);
            writer.bytes(extra);
        }
        SignalFrame::Answer {
            sdp,
            candidates,
            extra,
        } => {
            writer.string(sdp);
            writer.json(candidates);
            writer.bytes(extra);
        }
        SignalFrame::IceCandidate(candidate) => {
            writer.json(candidate);
        }
        SignalFrame::Unknown { payload, .. } => {
            let compressed = deflate_raw(payload)?;
            let mut out = Vec::with_capacity(1 + compressed.len());
            out.push(frame.kind());
            out.extend_from_slice(&compressed);
            return Ok(out);
        }
    }
    let compressed = deflate_raw(writer.as_slice())?;
    let mut out = Vec::with_capacity(1 + compressed.len());
    out.push(frame.kind());
    out.extend_from_slice(&compressed);
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostSignalFrame {

    Offer {

        client_id: u32,

        fingerprint: Vec<u8>,

        role: bool,
        sdp: String,
        candidates: Value,

        extra: Vec<u8>,
    },

    IceCandidate {
        client_id: u32,
        candidate: Value,
    },

    RoomId(String),

    Token(String),
    Unknown {
        kind: u8,
        payload: Vec<u8>,
    },
}

impl HostSignalFrame {
    pub fn kind(&self) -> u8 {
        match self {
            Self::Offer { .. } => 1,
            Self::IceCandidate { .. } => 4,
            Self::RoomId(_) => 5,
            Self::Token(_) => 6,
            Self::Unknown { kind, .. } => *kind,
        }
    }
}

pub fn decode_host_signal(data: &[u8]) -> Result<HostSignalFrame, ProtoError> {
    let (&kind, rest) = data
        .split_first()
        .ok_or_else(|| ProtoError::InvalidPayload("empty signalling frame".into()))?;
    let mut reader = Reader::new(rest, false);
    match kind {
        1 => {
            let client_id = reader.u32()?;
            let fingerprint_len = reader.u8()? as usize;
            let fingerprint = reader.bytes(fingerprint_len)?.to_vec();
            let payload = inflate_raw(reader.bytes(reader.remaining())?)?;
            let mut inner = Reader::new(&payload, false);
            let role = inner.u8()? != 0;
            let sdp = inner.string()?;
            let candidates = inner.json()?;
            let extra = inner.bytes(inner.remaining())?.to_vec();
            Ok(HostSignalFrame::Offer {
                client_id,
                fingerprint,
                role,
                sdp,
                candidates,
                extra,
            })
        }
        4 => {
            let client_id = reader.u32()?;
            let payload = inflate_raw(reader.bytes(reader.remaining())?)?;
            let mut inner = Reader::new(&payload, false);
            let candidate = inner.json()?;
            Ok(HostSignalFrame::IceCandidate {
                client_id,
                candidate,
            })
        }
        5 => {
            let len = reader.u8()? as usize;
            let bytes = reader.bytes(len)?;
            Ok(HostSignalFrame::RoomId(crate::text::decode(bytes)?))
        }
        6 => Ok(HostSignalFrame::Token(crate::text::decode(rest)?)),
        other => Ok(HostSignalFrame::Unknown {
            kind: other,
            payload: rest.to_vec(),
        }),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostOutFrame {

    PeerLeft { client_id: u32 },

    Error { client_id: u32, reason: u16 },

    Answer {
        client_id: u32,
        sdp: String,
        candidates: Value,
        extra: Option<Vec<u8>>,
    },

    IceCandidate { client_id: u32, candidate: Value },

    State(Vec<u8>),

    Heartbeat,

    Paused(bool),
}

pub fn encode_host_signal(frame: &HostOutFrame) -> Result<Vec<u8>, ProtoError> {
    match frame {
        HostOutFrame::PeerLeft { client_id } => {
            let mut writer = Writer::new(false);
            writer.u8(0).u32(*client_id);
            Ok(writer.into_bytes())
        }
        HostOutFrame::Error { client_id, reason } => {
            let mut writer = Writer::new(false);
            writer.u8(0).u32(*client_id).u16(*reason);
            Ok(writer.into_bytes())
        }
        HostOutFrame::Answer {
            client_id,
            sdp,
            candidates,
            extra,
        } => {
            let mut payload = Writer::new(false);
            payload.string(sdp);
            payload.json(candidates);
            if let Some(extra) = extra {
                payload.bytes(extra);
            }
            let compressed = deflate_raw(payload.as_slice())?;
            let mut writer = Writer::new(false);
            writer.u8(1).u32(*client_id).bytes(&compressed);
            Ok(writer.into_bytes())
        }
        HostOutFrame::IceCandidate {
            client_id,
            candidate,
        } => {
            let mut payload = Writer::new(false);
            payload.json(candidate);
            let compressed = deflate_raw(payload.as_slice())?;
            let mut writer = Writer::new(false);
            writer.u8(4).u32(*client_id).bytes(&compressed);
            Ok(writer.into_bytes())
        }
        HostOutFrame::State(state) => {
            let mut writer = Writer::new(false);
            writer.u8(7).bytes(state);
            Ok(writer.into_bytes())
        }
        HostOutFrame::Heartbeat => Ok(vec![8]),
        HostOutFrame::Paused(paused) => Ok(vec![9, *paused as u8]),
    }
}

