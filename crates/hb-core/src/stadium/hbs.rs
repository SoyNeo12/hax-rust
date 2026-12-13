use super::{SegmentRaw, StadiumRaw};
use crate::js_number::{parse_number, to_int32};
use serde::{
    de::{value::MapDeserializer, DeserializeOwned},
    Deserialize,
};
use serde_json::{Error, Map, Value};

impl SegmentRaw {

    pub(super) fn directed_curve(&self) -> ([usize; 2], f64, f64) {
        const MIN_ARC: f64 = 0.17435839227423353;
        const MAX_ARC: f64 = 5.934119456780721;
        let bias = self.bias.unwrap_or(0.0);
        if let Some(f) = self.curve_f {
            return ([self.v0, self.v1], f, bias);
        }
        let radians = self.curve.unwrap_or(0.0) * 0.017453292519943295;
        let angle = radians.abs();
        let f = if angle > MIN_ARC && angle < MAX_ARC {

            1.0 / libm::tan(angle / 2.0)
        } else {
            f64::INFINITY
        };

        if radians < 0.0 {
            ([self.v1, self.v0], f, -bias)
        } else {
            ([self.v0, self.v1], f, bias)
        }
    }
}

pub(super) fn resolve(mut document: Value) -> Result<StadiumRaw, Error> {
    let Some(root) = document.as_object_mut() else {
        return serde_json::from_value(document);
    };
    let traits = root.remove("traits");
    let Some(traits) = traits
        .as_ref()
        .and_then(Value::as_object)
        .filter(|m| !m.is_empty())
    else {
        return serde_json::from_value(document);
    };
    fn rows<T: DeserializeOwned>(
        root: &mut Map<String, Value>,
        key: &str,
        traits: &Map<String, Value>,
    ) -> Result<Vec<T>, Error> {
        let Some(value) = root.remove(key) else {
            return Ok(Vec::new());
        };
        let Value::Array(rows) = value else {
            return serde_json::from_value(value);
        };
        rows.into_iter()
            .map(|row| {
                let Some(own) = row.as_object() else {
                    return serde_json::from_value(row);
                };
                let Some(base) = own
                    .get("trait")
                    .and_then(Value::as_str)
                    .and_then(|s| traits.get(s))
                    .and_then(Value::as_object)
                else {
                    return serde_json::from_value(row);
                };
                let fields = own
                    .iter()
                    .filter(|(k, v)| !v.is_null() || !base.contains_key(*k))
                    .chain(
                        base.iter()
                            .filter(|(k, _)| own.get(*k).map_or(true, Value::is_null)),
                    )
                    .map(|(k, v)| (k.as_str(), v));
                T::deserialize(MapDeserializer::new(fields))
            })
            .collect()
    }
    let vertexes = rows(root, "vertexes", traits)?;
    let segments = rows(root, "segments", traits)?;
    let planes = rows(root, "planes", traits)?;
    let discs = rows(root, "discs", traits)?;
    let goals = rows(root, "goals", traits)?;
    let joints = rows(root, "joints", traits)?;
    Ok(StadiumRaw {
        vertexes,
        segments,
        planes,
        discs,
        goals,
        joints,
        ..StadiumRaw::deserialize(document)?
    })
}

pub(super) fn visual_index(s: &str) -> i32 {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units == 4 {
            return parse_number(&s[i..]).map_or(0, to_int32);
        }
        units += c.len_utf16();
        if units > 4 {
            break;
        }
    }
    0
}
