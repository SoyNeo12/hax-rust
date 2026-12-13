use crate::error::ProtoError;

#[derive(Clone, Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    little_endian: bool,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8], little_endian: bool) -> Self {
        Self {
            data,
            pos: 0,
            little_endian,
        }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    pub fn set_little_endian(&mut self, little: bool) {
        self.little_endian = little;
    }

    pub fn bytes(&mut self, len: usize) -> Result<&'a [u8], ProtoError> {
        if self.pos + len > self.data.len() {
            return Err(ProtoError::LengthOverflow {
                requested: len,
                remaining: self.remaining(),
            });
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    pub fn skip(&mut self, len: usize) -> Result<(), ProtoError> {
        self.bytes(len).map(|_| ())
    }

    pub fn u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.bytes(1)?[0])
    }

    pub fn i8(&mut self) -> Result<i8, ProtoError> {
        Ok(self.u8()? as i8)
    }

    pub fn bool(&mut self) -> Result<bool, ProtoError> {
        Ok(self.u8()? != 0)
    }

    pub fn u16(&mut self) -> Result<u16, ProtoError> {
        let b = self.bytes(2)?;
        let arr = [b[0], b[1]];
        Ok(if self.little_endian {
            u16::from_le_bytes(arr)
        } else {
            u16::from_be_bytes(arr)
        })
    }

    pub fn i16(&mut self) -> Result<i16, ProtoError> {
        Ok(self.u16()? as i16)
    }

    pub fn u32(&mut self) -> Result<u32, ProtoError> {
        let b = self.bytes(4)?;
        let arr = [b[0], b[1], b[2], b[3]];
        Ok(if self.little_endian {
            u32::from_le_bytes(arr)
        } else {
            u32::from_be_bytes(arr)
        })
    }

    pub fn i32(&mut self) -> Result<i32, ProtoError> {
        Ok(self.u32()? as i32)
    }

    pub fn f32(&mut self) -> Result<f32, ProtoError> {
        Ok(f32::from_bits(self.u32()?))
    }

    pub fn f64(&mut self) -> Result<f64, ProtoError> {
        let b = self.bytes(8)?;
        let arr = [b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]];
        Ok(f64::from_bits(if self.little_endian {
            u64::from_le_bytes(arr)
        } else {
            u64::from_be_bytes(arr)
        }))
    }

    pub fn varint(&mut self) -> Result<u64, ProtoError> {
        let mut result: u64 = 0;
        let mut shift = 0u32;
        loop {
            let byte = self.u8()?;
            result |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
            if shift >= 64 {
                return Err(ProtoError::InvalidPayload("varint overflow".into()));
            }
        }
    }

    pub fn varint_usize(&mut self) -> Result<usize, ProtoError> {
        Ok(self.varint()? as usize)
    }

    pub fn string(&mut self) -> Result<String, ProtoError> {
        let len = self.varint_usize()?;
        let bytes = self.bytes(len)?;
        crate::text::decode(bytes)
    }

    pub(crate) fn limited_string(&mut self, units: usize) -> Result<String, ProtoError> {
        let n = self.varint_usize()?;
        let too_long = || ProtoError::InvalidPayload("message too long".into());
        if n > units.saturating_mul(3) {
            return Err(too_long());
        }
        let text = crate::text::decode(self.bytes(n)?)?;
        if text.encode_utf16().count() > units {
            return Err(too_long());
        }
        Ok(text)
    }

    pub fn short_string(&mut self) -> Result<String, ProtoError> {
        let len = self.u8()? as usize;
        let bytes = self.bytes(len)?;
        crate::text::decode(bytes)
    }

    pub fn nullable_string(&mut self) -> Result<Option<String>, ProtoError> {
        let len = self.varint_usize()?;
        if len == 0 {
            return Ok(None);
        }
        let bytes = self.bytes(len - 1)?;
        Ok(Some(crate::text::decode(bytes)?))
    }

    pub fn json<T: serde::de::DeserializeOwned>(&mut self) -> Result<T, ProtoError> {
        let text = self.string()?;
        Ok(serde_json::from_str(&text)?)
    }
}

