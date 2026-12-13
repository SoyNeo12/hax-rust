use crate::error::ProtoError;

pub(crate) fn display_prefix(s: &str, mut units: usize) -> std::borrow::Cow<'_, str> {
    for (i, c) in s.char_indices() {
        if units < c.len_utf16() {
            return if units == 0 {
                s[..i].into()
            } else {
                format!("{}�", &s[..i]).into()
            };
        }
        units -= c.len_utf16();
    }
    s.into()
}

pub fn decode(bytes: &[u8]) -> Result<String, ProtoError> {
    let mut out = String::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let first = bytes[index];
        if first < 0x80 {
            out.push(first as char);
            index += 1;
            continue;
        }
        let (code, len) = decode_unit(bytes, index)?;
        index += len;
        if (0xD800..0xDC00).contains(&code) {
            if index < bytes.len() {
                let (low, low_len) = decode_unit(bytes, index)?;
                if (0xDC00..0xE000).contains(&low) {
                    let scalar = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                    out.push(char::from_u32(scalar).unwrap_or('\u{FFFD}'));
                    index += low_len;
                    continue;
                }
            }
            out.push('\u{FFFD}');
            continue;
        }
        if (0xDC00..0xE000).contains(&code) {
            out.push('\u{FFFD}');
            continue;
        }
        out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
    }
    Ok(out)
}

fn decode_unit(bytes: &[u8], index: usize) -> Result<(u32, usize), ProtoError> {
    let first = bytes[index];
    let (len, mut code) = match first {
        0x00..=0x7F => return Ok((first as u32, 1)),
        0xC0..=0xDF => (2, (first & 0x1F) as u32),
        0xE0..=0xEF => (3, (first & 0x0F) as u32),
        0xF0..=0xF7 => (4, (first & 0x07) as u32),
        _ => {
            return Err(ProtoError::InvalidPayload(format!(
                "invalid UTF-8 lead byte {first:#04X}"
            )))
        }
    };
    if index + len > bytes.len() {
        return Err(ProtoError::UnexpectedEof);
    }
    for offset in 1..len {
        let byte = bytes[index + offset];
        if byte & 0xC0 != 0x80 {
            return Err(ProtoError::InvalidPayload(format!(
                "invalid UTF-8 continuation byte {byte:#04X}"
            )));
        }
        code = (code << 6) | (byte & 0x3F) as u32;
    }
    Ok((code, len))
}

pub fn encode(value: &str) -> Vec<u8> {
    encode_prefix(value, usize::MAX)
}

pub(crate) fn encode_prefix(value: &str, units: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len().min(units.saturating_mul(3)));
    for unit in value.encode_utf16().take(units) {
        let code = u32::from(unit);
        if code < 0x80 {
            out.push(code as u8);
        } else if code < 0x800 {
            out.push(0xC0 | (code >> 6) as u8);
            out.push(0x80 | (code & 0x3F) as u8);
        } else {
            push_three(&mut out, code);
        }
    }
    out
}

fn push_three(out: &mut Vec<u8>, code: u32) {
    out.push(0xE0 | (code >> 12) as u8);
    out.push(0x80 | ((code >> 6) & 0x3F) as u8);
    out.push(0x80 | (code & 0x3F) as u8);
}

