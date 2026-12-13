use std::io::Read;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::error::ProtoError;
use crate::room_list::{parse_room_list, RoomInfo};

const BASE_URL: &str = "https://www.haxball.com/rs/api";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 PandaApp/2.0";
const MAX_RETRY_AFTER_SECONDS: u64 = 7 * 24 * 60 * 60;

fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds.min(MAX_RETRY_AFTER_SECONDS)));
    }

    let retry_at = parse_http_date(value)?;
    let now = now.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(Duration::from_secs(
        retry_at
            .saturating_sub(now)
            .min(MAX_RETRY_AFTER_SECONDS),
    ))
}

fn parse_http_date(value: &str) -> Option<u64> {
    let mut parts = value.split_ascii_whitespace();
    let weekday = parts.next()?;
    if !matches!(
        weekday,
        "Mon," | "Tue," | "Wed," | "Thu," | "Fri," | "Sat," | "Sun,"
    ) {
        return None;
    }

    let day_text = parts.next()?;
    let month_text = parts.next()?;
    let year_text = parts.next()?;
    let time_text = parts.next()?;
    if parts.next()? != "GMT" || parts.next().is_some() {
        return None;
    }
    if day_text.len() != 2 || !day_text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if year_text.len() != 4 || !year_text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let day = day_text.parse::<u32>().ok()?;
    let month = match month_text {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year = year_text.parse::<u32>().ok()?;
    let days_in_month = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day == 0 || day > days_in_month {
        return None;
    }

    let mut clock = time_text.split(':');
    let hour = parse_two_digits(clock.next()?)?;
    let minute = parse_two_digits(clock.next()?)?;
    let second = parse_two_digits(clock.next()?)?;
    if clock.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }

    let days = days_from_civil(i64::from(year), i64::from(month), i64::from(day));
    let timestamp = days
        .checked_mul(86_400)?
        .checked_add(i64::from(hour * 3_600 + minute * 60 + second))?;
    u64::try_from(timestamp.max(0)).ok()
}

fn parse_two_digits(value: &str) -> Option<u32> {
    if value.len() != 2 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - if month <= 2 { 1 } else { 0 };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era =
        year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn map_http_error(error: ureq::Error) -> ProtoError {
    match error {
        ureq::Error::Status(429, response) => {
            let retry_after = response
                .header("Retry-After")
                .and_then(|value| parse_retry_after(value, SystemTime::now()));
            ProtoError::RateLimited { retry_after }
        }
        other => ProtoError::Network(other.to_string()),
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ClientToken {

    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub sitekey: Option<String>,

    #[serde(default)]
    pub cf_sitekey: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ClientEnvelope {
    #[serde(default)]
    data: ClientToken,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct HostToken {

    #[serde(default)]
    pub action: String,

    #[serde(default)]
    pub url: String,

    #[serde(default)]
    pub token: String,

    #[serde(default)]
    pub sitekey: Option<String>,

    #[serde(default)]
    pub cf_sitekey: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

impl HostToken {

    pub fn captcha_required(&self) -> bool {
        self.action == "recaptcha"
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct HostEnvelope {
    #[serde(default)]
    data: HostToken,
}

impl HostEnvelope {
    fn into_token(self) -> HostToken {
        self.data
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct GeoLocation {
    #[serde(default)]
    pub ip: String,
    #[serde(default, alias = "code")]
    pub country: String,
    #[serde(default, alias = "lat")]
    pub latitude: f64,
    #[serde(default, alias = "lon")]
    pub longitude: f64,
}

fn reject_api_error(error: Option<&str>) -> Result<(), ProtoError> {
    match error {
        Some(message) if !message.is_empty() => Err(ProtoError::InvalidPayload(message.to_string())),
        _ => Ok(()),
    }
}

#[derive(Clone, Debug)]
pub struct HaxballApi {
    agent: ureq::Agent,
}

impl Default for HaxballApi {
    fn default() -> Self {
        Self::new()
    }
}

impl HaxballApi {
    pub fn new() -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(20))
            .timeout_write(Duration::from_secs(20))
            .user_agent(USER_AGENT)
            .build();
        Self { agent }
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, ProtoError> {
        let response = self
            .agent
            .get(url)
            .set("referer", "https://www.haxball.com/play")
            .call()
            .map_err(map_http_error)?;
        let mut bytes = Vec::new();
        response
            .into_reader()
            .read_to_end(&mut bytes)
            .map_err(ProtoError::from)?;
        Ok(bytes)
    }

    fn post_form(&self, url: &str, body: &str) -> Result<String, ProtoError> {
        let response = self
            .agent
            .post(url)
            .set("referer", "https://www.haxball.com/play")
            .set("content-type", "application/x-www-form-urlencoded")
            .send_string(body)
            .map_err(map_http_error)?;
        response
            .into_string()
            .map_err(|e| ProtoError::Network(e.to_string()))
    }

    pub fn room_list(&self) -> Result<Vec<RoomInfo>, ProtoError> {
        let bytes = self.get(&format!("{BASE_URL}/list"))?;
        parse_room_list(&bytes)
    }

    pub fn client_token(&self, room_id: &str, recaptcha: &str) -> Result<ClientToken, ProtoError> {
        let body = format!("room={room_id}&rcr={recaptcha}");
        let text = self.post_form(&format!("{BASE_URL}/client"), &body)?;
        let envelope: ClientEnvelope = serde_json::from_str(&text)?;
        reject_api_error(envelope.data.error.as_deref())?;
        Ok(envelope.data)
    }

    pub fn host_token(&self, host_token: &str, recaptcha: &str) -> Result<HostToken, ProtoError> {
        let body = format!("token={host_token}&rcr={recaptcha}");
        let text = self.post_form(&format!("{BASE_URL}/host"), &body)?;
        let envelope: HostEnvelope = serde_json::from_str(&text)?;
        let token = envelope.into_token();
        reject_api_error(token.error.as_deref())?;
        Ok(token)
    }

    pub fn geo(&self) -> Result<GeoLocation, ProtoError> {
        let bytes = self.get(&format!("{BASE_URL}/geo"))?;
        let envelope: GeoEnvelope = serde_json::from_slice(&bytes)?;
        Ok(envelope.data)
    }

    pub fn notice(&self) -> Result<Option<String>, ProtoError> {
        let bytes = self.get(&format!("{BASE_URL}/notice"))?;
        let envelope: NoticeEnvelope = serde_json::from_slice(&bytes)?;
        Ok(envelope.data.content.filter(|content| !content.is_empty()))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct GeoEnvelope {
    #[serde(default)]
    data: GeoLocation,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct NoticeEnvelope {
    #[serde(default)]
    data: NoticeData,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct NoticeData {
    #[serde(default)]
    content: Option<String>,
}

