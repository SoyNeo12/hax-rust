use hb_core::js_number::to_int32;
pub(crate) use hb_core::js_number::{parse_number, whitespace};
use serde_json::Value;

pub fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Null => Some(0.0),
        Value::Bool(boolean) => Some(if *boolean { 1.0 } else { 0.0 }),
        Value::Number(number) => number.as_f64(),
        Value::String(text) => parse_number(text),
        Value::Array(values) => match values.as_slice() {
            [] => Some(0.0),
            [only] => match only {
                Value::Null => Some(0.),
                Value::Number(_) | Value::String(_) => number(only),
                other => parse_number(&string(other)),
            },
            _ => None,
        },
        Value::Object(_) => None,
    }
}

pub fn int32(value: &Value) -> i32 {
    number(value).map_or(0, int32_from_f64)
}

pub fn int32_from_f64(number: f64) -> i32 {
    to_int32(number)
}

pub fn integer_id(value: Option<&Value>) -> Option<i32> {
    let number = number(value?)?;
    if number.is_finite()
        && number.fract() == 0.0
        && number >= i32::MIN as f64
        && number <= i32::MAX as f64
    {
        Some(number as i32)
    } else {
        None
    }
}

pub fn index(value: Option<&Value>) -> Option<usize> {
    let number = number(value?)?;
    if number.is_finite()
        && number >= 0.0
        && number.fract() == 0.0
        && number <= usize::MAX as f64
    {
        Some(number as usize)
    } else {
        None
    }
}

pub fn string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(boolean) => boolean.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(values) => values
            .iter()
            .map(|value| match value {
                Value::Null => String::new(),
                other => string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}

pub fn string_lossless(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_string(),
        Some(value) => string(value),
    }
}

pub fn string_or(value: Option<&Value>, fallback: &str) -> String {
    match value {
        None | Some(Value::Null) => fallback.to_string(),
        Some(value) => string(value),
    }
}

pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(boolean)) => *boolean,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

pub fn is_nullish(value: Option<&Value>) -> bool {
    matches!(value, None | Some(Value::Null))
}

pub fn round(number: f64) -> f64 {
    (number + 0.5).floor()
}

