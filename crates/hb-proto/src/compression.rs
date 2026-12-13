use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

use crate::error::ProtoError;

pub fn inflate_raw(data: &[u8]) -> Result<Vec<u8>, ProtoError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let mut decoder = DeflateDecoder::new(data);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| ProtoError::Compression(e.to_string()))?;
    Ok(out)
}

pub fn deflate_raw(data: &[u8]) -> Result<Vec<u8>, ProtoError> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(data)
        .map_err(|e| ProtoError::Compression(e.to_string()))?;
    encoder
        .finish()
        .map_err(|e| ProtoError::Compression(e.to_string()))
}

