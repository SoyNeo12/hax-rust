#[derive(Clone, Debug, Default)]
pub struct Writer {
    data: Vec<u8>,
    little_endian: bool,
}

impl Writer {
    pub fn new(little_endian: bool) -> Self {
        Self {
            data: Vec::new(),
            little_endian,
        }
    }

    pub fn set_little_endian(&mut self, little: bool) {
        self.little_endian = little;
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }

    pub fn clear(&mut self) {
        self.data.clear();
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn bytes(&mut self, value: &[u8]) -> &mut Self {
        self.data.extend_from_slice(value);
        self
    }

    pub fn u8(&mut self, value: u8) -> &mut Self {
        self.data.push(value);
        self
    }

    pub fn i8(&mut self, value: i8) -> &mut Self {
        self.data.push(value as u8);
        self
    }

    pub fn bool(&mut self, value: bool) -> &mut Self {
        self.u8(value as u8)
    }

    pub fn u16(&mut self, value: u16) -> &mut Self {
        let bytes = if self.little_endian {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        self.bytes(&bytes)
    }

    pub fn i16(&mut self, value: i16) -> &mut Self {
        self.u16(value as u16)
    }

    pub fn u32(&mut self, value: u32) -> &mut Self {
        let bytes = if self.little_endian {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        self.bytes(&bytes)
    }

    pub fn i32(&mut self, value: i32) -> &mut Self {
        self.u32(value as u32)
    }

    pub fn f32(&mut self, value: f32) -> &mut Self {
        self.u32(value.to_bits())
    }

    pub fn f64(&mut self, value: f64) -> &mut Self {
        let bytes = if self.little_endian {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        self.bytes(&bytes)
    }

    pub fn varint(&mut self, mut value: u64) -> &mut Self {
        loop {
            let mut byte = (value & 0x7f) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            self.data.push(byte);
            if value == 0 {
                break;
            }
        }
        self
    }

    pub fn string(&mut self, value: &str) -> &mut Self {
        self.string_prefix(value, usize::MAX)
    }
    pub(crate) fn string_prefix(&mut self, value: &str, units: usize) -> &mut Self {
        let bytes = crate::text::encode_prefix(value, units);
        self.varint(bytes.len() as u64);
        self.bytes(&bytes)
    }

    pub fn short_string(&mut self, value: &str) -> Result<&mut Self, crate::ProtoError> {
        let len = u8::try_from(value.len()).map_err(|_| {
            crate::ProtoError::InvalidPayload("short string exceeds 255 bytes".into())
        })?;
        Ok(self.u8(len).bytes(value.as_bytes()))
    }

    pub fn nullable_string(&mut self, value: Option<&str>) -> &mut Self {
        match value {
            Some(text) => {
                let bytes = crate::text::encode(text);
                self.varint(bytes.len() as u64 + 1);
                self.bytes(&bytes)
            }
            None => {
                self.varint(0);
                self
            }
        }
    }

    pub fn json<T: serde::Serialize>(&mut self, value: &T) -> &mut Self {
        match serde_json::to_string(value) {
            Ok(text) => self.string(&text),
            Err(_) => self.string("null"),
        }
    }
}

