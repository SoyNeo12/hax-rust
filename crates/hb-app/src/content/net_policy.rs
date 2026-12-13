#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceType {
    Image,
    Media,
    Script,
    XmlHttpRequest,
    SubFrame,
    MainFrame,
    Other,
}

impl ResourceType {

    pub fn is_embedded(self) -> bool {
        !matches!(self, Self::MainFrame)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestAction {

    Allow,

    BlockAd,

    UseEmbeddedEngine,
}

const BLOCKED_HOSTS: &[&str] = &[
    "onetag-sys.com",
    "rubiconproject.com",
    "richaudience.com",
    "a-mo.net",
    "cpmstar.com",
    "googlesyndication.com",
    "doubleclick.net",
    "criteo.net",
    "ads.youtube.com",
    "googleadservices.com",
];

const YOUTUBE_ORIGIN: &str = "https://www.youtube.com";

fn host(url: &str) -> &str {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = after_scheme
        .split(|c| matches!(c, '/' | '?' | '#'))
        .next()
        .unwrap_or("");
    authority
        .rsplit('@')
        .next()
        .unwrap_or(authority)
        .split(':')
        .next()
        .unwrap_or("")
}

fn path(url: &str) -> &str {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    match after_scheme.find(|c| matches!(c, '/' | '?' | '#')) {
        Some(index) => &after_scheme[index..],
        None => "",
    }
}

fn host_matches(value: &str, suffix: &str) -> bool {
    let host = value.trim_end_matches('.').as_bytes();
    let Some(start) = host.len().checked_sub(suffix.len()) else {
        return false;
    };
    (start == 0 || host[start - 1] == b'.') && host[start..].eq_ignore_ascii_case(suffix.as_bytes())
}

fn is_ad_host(value: &str) -> bool {
    BLOCKED_HOSTS
        .iter()
        .any(|suffix| host_matches(value, suffix))
}

fn is_youtubei(url: &str) -> bool {
    host_matches(host(url), "youtube.com") && path(url).contains("/youtubei/")
}

pub fn is_patched_game_script(url: &str) -> bool {
    host_matches(host(url), "haxball.com") && path(url).ends_with("/__cache_static__/g/game-min.js")
}

pub fn request_action(url: &str, resource: ResourceType) -> RequestAction {
    if resource == ResourceType::Script && is_patched_game_script(url) {
        return RequestAction::UseEmbeddedEngine;
    }
    if resource.is_embedded() && is_ad_host(host(url)) {
        return RequestAction::BlockAd;
    }
    RequestAction::Allow
}

pub fn request_headers(url: &str) -> &'static [(&'static str, &'static str)] {
    if is_youtubei(url) {
        &[("origin", YOUTUBE_ORIGIN)]
    } else {
        &[]
    }
}

