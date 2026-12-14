use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

use super::storage::sanitize_tracks;
use super::types::{AppState, LyricCue, LyricsResult, RepeatMode, Track, View};

pub const BASE_W: f64 = 360.0;

pub const BASE_H: f64 = 520.0;

pub const MINI_W: f64 = 240.0;

pub const MINI_H: f64 = 178.0;

pub const SCALE_MIN: f64 = 0.7;

pub const SCALE_MAX: f64 = 4.0;

const HISTORY_MAX: usize = 64;

pub const DEFAULT_VOLUME: f64 = 80.0;
pub const MIN_VOLUME: f64 = 0.0;
pub const MAX_VOLUME: f64 = 100.0;

pub const PREV_RESTART_SECONDS: f64 = 3.0;

pub const LYRIC_LEAD_SECONDS: f64 = 0.15;

pub const MAX_RECENT: usize = 30;
pub const MAX_SEARCHES: usize = 8;
pub const MAX_QUICK_PICKS: usize = 6;
pub const MAX_HOME_SECTIONS: usize = 10;
pub const MAX_SMART_QUEUE: usize = 30;
pub const MAX_SIMILAR_SEEDS: usize = 3;
pub const MAX_STAT_ARTISTS: usize = 40;

pub const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

pub fn clamp_scale(scale: f64) -> f64 {
    finite_or(scale, 1.0).clamp(SCALE_MIN, SCALE_MAX)
}

pub fn clamp_volume(value: f64) -> f64 {
    if value.is_finite() {
        value.round().clamp(MIN_VOLUME, MAX_VOLUME)
    } else {
        DEFAULT_VOLUME
    }
}

pub fn widget_size(scale: f64) -> (i64, i64) {
    let scale = clamp_scale(scale);
    (
        (BASE_W * scale).round() as i64,
        (BASE_H * scale).round() as i64,
    )
}

pub const fn mini_size() -> (i64, i64) {
    (MINI_W as i64, MINI_H as i64)
}

pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".into();
    }
    let total = seconds.floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

pub fn fill_percent(value: f64, max: f64) -> f64 {
    if !value.is_finite() || !max.is_finite() || max <= 0.0 {
        return 0.0;
    }
    ((value / max) * 100.0).clamp(0.0, 100.0)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub current: String,
    pub duration: String,
    pub fill: f64,
}

impl Progress {
    pub fn new(position: f64, duration: f64) -> Self {
        Self {
            current: format_time(position),
            duration: format_time(duration),
            fill: fill_percent(position, duration),
        }
    }
}

fn parse_lrc_tag(line: &str, start: usize) -> Option<(f64, usize)> {
    let bytes = line.as_bytes();
    let mut i = start + 1;

    let minute_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() && i - minute_start < 2 {
        i += 1;
    }
    if i == minute_start || bytes.get(i) != Some(&b':') {
        return None;
    }
    let minutes = line[minute_start..i].parse::<f64>().ok()?;
    i += 1;

    let second_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() && i - second_start < 2 {
        i += 1;
    }
    if i - second_start != 2 {
        return None;
    }
    let seconds = line[second_start..i].parse::<f64>().ok()?;

    let mut fraction = 0.0;
    if matches!(bytes.get(i), Some(&b'.') | Some(&b':')) {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() && i - frac_start < 3 {
            i += 1;
        }
        let digits = i - frac_start;
        if !(1..=3).contains(&digits) {
            return None;
        }
        let raw = line[frac_start..i].parse::<f64>().ok()?;
        fraction = raw / 10f64.powi(digits as i32);
    }

    if bytes.get(i) != Some(&b']') {
        return None;
    }
    Some((minutes * 60.0 + seconds + fraction, i + 1))
}

pub fn lrc_to_cues(text: &str) -> Vec<LyricCue> {
    let mut cues = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let mut stamps = Vec::new();
        let mut body = String::new();
        let mut i = 0;
        while i < line.len() {
            if line.as_bytes()[i] == b'[' {
                if let Some((time, end)) = parse_lrc_tag(line, i) {
                    stamps.push(time);
                    i = end;
                    continue;
                }
            }
            let ch = line[i..]
                .chars()
                .next()
                .expect("índice dentro de una cadena UTF-8");
            body.push(ch);
            i += ch.len_utf8();
        }
        if stamps.is_empty() {
            continue;
        }
        let body = body.trim();
        if body.is_empty() {
            continue;
        }
        for time in stamps {
            cues.push(LyricCue {
                t: time,
                text: body.to_string(),
            });
        }
    }

    cues.sort_by(|a, b| a.t.total_cmp(&b.t));
    cues
}

pub fn format_lrc(synced: &str, plain: &str) -> LyricsResult {
    let cues = lrc_to_cues(synced);
    if !cues.is_empty() {
        return LyricsResult {
            cues,
            instrumental: false,
        };
    }
    let cues = plain
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|text| LyricCue {
            t: -1.0,
            text: text.to_string(),
        })
        .collect();
    LyricsResult {
        cues,
        instrumental: false,
    }
}

pub fn sanitize_text(value: Option<&str>, fallback: &str) -> String {
    let text = value.unwrap_or("").trim();
    if text.is_empty() {
        fallback.to_string()
    } else {
        text.to_string()
    }
}

pub fn display_title(track: Option<&Track>) -> String {
    match track {
        Some(track) => sanitize_text(Some(&track.title), "Nada sonando"),
        None => "Nada sonando".into(),
    }
}

pub fn display_artist(track: Option<&Track>) -> String {
    match track {
        Some(track) => sanitize_text(Some(&track.artist), "YouTube Music"),
        None => String::new(),
    }
}

pub fn mini_artist(track: Option<&Track>) -> String {
    match track {
        Some(_) => display_artist(track),
        None => "Panda Music".into(),
    }
}

pub fn full_artist(track: Option<&Track>) -> String {
    let Some(track) = track else {
        return String::new();
    };
    let mut parts: Vec<&str> = Vec::new();
    let artist = track.artist.trim();
    if !artist.is_empty() {
        parts.push(artist);
    }
    if let Some(album) = track.album.as_deref() {
        let album = album.trim();
        if !album.is_empty() {
            parts.push(album);
        }
    }
    if parts.is_empty() {
        "YouTube Music".into()
    } else {
        parts.join(" • ")
    }
}

pub fn lyrics_header(track: &Track) -> String {
    format!(
        "{} • {}",
        sanitize_text(Some(&track.title), "Nada sonando"),
        sanitize_text(Some(&track.artist), "YouTube Music")
    )
}

pub fn repeat_title(mode: RepeatMode) -> &'static str {
    match mode {
        RepeatMode::One => "Repetir canción",
        RepeatMode::All => "Repetir todo",
        RepeatMode::Off => "Repetir",
    }
}

pub fn local_greeting() -> &'static str {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(system_time: *mut [u16; 8]);
        }
        let mut t = [0; 8];
        unsafe {
            GetLocalTime(&mut t);
        }
        return greeting(t[4] as u32);
    }
    #[cfg(not(windows))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        let hour = ((secs.rem_euclid(86_400)) / 3600) as u32;
        greeting(hour)
    }
}
pub fn greeting(hour: u32) -> &'static str {
    if (5..12).contains(&hour) {
        "Buenos días"
    } else if (12..20).contains(&hour) {
        "Buenas tardes"
    } else {
        "Buenas noches"
    }
}

pub fn index_of(queue: &[Track], track: &Track) -> Option<usize> {
    queue
        .iter()
        .position(|item| item.video_id == track.video_id)
}

pub fn normalize_tracks(value: Option<&Value>) -> Vec<Track> {
    sanitize_tracks(value)
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

pub fn shuffle_array<T>(items: &mut [T], seed: u64) {
    let mut rng = Rng::new(seed);
    for i in (1..items.len()).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

pub fn build_order(queue: &[Track], queue_index: usize, shuffle: bool, seed: u64) -> Vec<Track> {
    let current = queue.get(queue_index);
    let mut rest: Vec<Track> = queue
        .iter()
        .filter(|item| current.map_or(true, |c| item.video_id != c.video_id))
        .cloned()
        .collect();
    if !shuffle {
        return queue.to_vec();
    }
    shuffle_array(&mut rest, seed);
    match current {
        Some(track) => {
            let mut order = Vec::with_capacity(rest.len() + 1);
            order.push(track.clone());
            order.extend(rest);
            order
        }
        None => rest,
    }
}

pub fn active_lyric_at(lyrics: &[LyricCue], position: f64) -> Option<usize> {
    let first = lyrics.first()?;
    if first.t < 0.0 {
        return None;
    }
    let at = position + LYRIC_LEAD_SECONDS;
    lyrics.partition_point(|cue| cue.t <= at).checked_sub(1)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum MusicAction {

    TogglePlay,

    Next {
        #[serde(default)]
        auto: bool,
    },

    Prev,

    Seek {
        seconds: f64,
    },

    Volume {
        value: f64,
    },
    ToggleShuffle,
    CycleRepeat,

    SetView {
        view: View,
    },

    PushView {
        view: View,
    },
    ToggleLyrics,

    SetLyrics {
        cues: Vec<LyricCue>,
        instrumental: bool,
    },

    SyncLyrics {
        position: f64,
    },

    Position {
        position: f64,
        duration: f64,
    },

    SetDuration {
        video_id: String,
        duration: f64,
    },

    SetPlaying {
        playing: bool,
    },
    ToggleLike {
        track: Track,
    },
    PlayTrack {
        track: Track,
        context: Vec<Track>,
        index: usize,
    },
    PlaySmartTrack {
        track: Track,
    },
    PlayContext {
        tracks: Vec<Track>,
        index: usize,
    },
    PlayShuffle {
        tracks: Vec<Track>,
    },
    QueueAdd {
        track: Track,
    },
    QueueAddMany {
        tracks: Vec<Track>,
    },
    QueueJump {
        index: usize,
    },
    QueueRemove {
        index: usize,
    },
    QueueMove {
        from: usize,
        to: usize,
    },
    ClearQueue,

    AddRelated {
        tracks: Vec<Track>,
    },

    SetScale {
        value: f64,
    },
    EnterMini,
    ExitMini,
    OpenFull,
    CloseFull,
}

#[derive(Clone, Debug)]
pub struct MusicViewModel {
    state: AppState,
    seed: u64,
    scale: f64,
    mini: bool,
    full_open: bool,
    smart_queue: bool,
    notice: Option<String>,
}

impl Default for MusicViewModel {
    fn default() -> Self {
        Self::with_seed(DEFAULT_SEED)
    }
}

impl MusicViewModel {

    pub fn with_seed(seed: u64) -> Self {
        let mut state = AppState::default();
        state.autoplay = true;

        state.queue_index = usize::MAX;
        Self {
            state,
            seed,
            scale: 1.0,
            mini: false,
            full_open: false,
            smart_queue: false,
            notice: None,
        }
    }

    pub fn from_state(state: AppState, seed: u64) -> Self {
        Self {
            state,
            seed,
            scale: 1.0,
            mini: false,
            full_open: false,
            smart_queue: false,
            notice: None,
        }
    }

    fn push_history(&mut self, view: View) {
        if self.state.history.len() >= HISTORY_MAX {
            self.state.history.remove(0);
        }
        self.state.history.push(view);
    }

    pub fn apply(&mut self, action: MusicAction) {
        self.notice = None;
        match action {
            MusicAction::TogglePlay => {
                if self.state.current.is_none() {
                    if !self.state.order.is_empty() {
                        let last = self.state.order.len() - 1;
                        self.state.order_pos = self.state.order_pos.min(last);
                        self.load_current();
                    } else if let Some(track) = self.state.recent.first().cloned() {
                        let context = self.state.recent.clone();
                        self.play_track(&track, context, 0);
                    }
                } else {

                    self.state.playing = !self.state.playing;
                }
            }
            MusicAction::Next { auto } => self.next(auto),
            MusicAction::Prev => self.prev(),
            MusicAction::Seek { seconds } => {
                self.state.position = finite_or(seconds, 0.0).max(0.0);
                self.sync_lyrics(self.state.position);
            }
            MusicAction::Volume { value } => self.state.volume = clamp_volume(value),
            MusicAction::ToggleShuffle => {
                self.state.shuffle = !self.state.shuffle;
                if let Some(current) = self.state.current.clone() {
                    self.state.queue_index = index_of(&self.state.queue, &current).unwrap_or(0);
                    self.build_order(Some(&current));
                } else {
                    self.build_order(None);
                }
            }
            MusicAction::CycleRepeat => {
                self.state.repeat = match self.state.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
            }
            MusicAction::SetView { view } => {
                self.state.view = view;
                self.state.history.clear();
            }
            MusicAction::PushView { view } => {
                if view != self.state.view {
                    self.push_history(self.state.view);
                    self.state.view = view;
                    self.state.rev = self.state.rev.wrapping_add(1);
                }
            }
            MusicAction::ToggleLyrics => {
                if self.state.view != View::Lyrics {
                    self.state.lyrics_on = true;
                    self.push_history(self.state.view);
                    self.state.view = View::Lyrics;
                    self.state.lyrics.clear();
                    self.state.lyrics_loading = true;
                    self.state.active_lyric = 0;
                } else {
                    self.state.lyrics_on = false;
                    self.state.view = self.state.history.pop().unwrap_or(View::Home);
                    self.state.lyrics_loading = false;
                }
            }
            MusicAction::SetLyrics { cues, instrumental } => {
                self.state.rev = self.state.rev.wrapping_add(1);
                self.state.lyrics_loading = false;
                self.state.active_lyric = 0;
                if instrumental {
                    self.state.lyrics.clear();
                    self.state.lyrics_error = "Esta canción es instrumental.".into();
                } else {
                    self.state.lyrics = cues;
                    self.state.lyrics_error.clear();
                    self.sync_lyrics(self.state.position);
                }
            }
            MusicAction::SyncLyrics { position } => self.sync_lyrics(position),
            MusicAction::Position { position, duration } => {
                self.state.position = finite_or(position, 0.0).max(0.0);
                if duration > 0.0 && duration.is_finite() {
                    self.state.duration = duration;
                }
                self.sync_lyrics(self.state.position);
            }
            MusicAction::SetDuration { video_id, duration } => {
                self.set_duration(&video_id, duration);
            }
            MusicAction::SetPlaying { playing } => self.state.playing = playing,
            MusicAction::ToggleLike { track } => self.toggle_like(&track),
            MusicAction::PlayTrack {
                track,
                context,
                index,
            } => self.play_track(&track, context, index),
            MusicAction::PlaySmartTrack { track } => {
                self.smart_queue = true;
                self.state.queue = vec![track.clone()];
                self.state.queue_index = 0;
                self.state.order = vec![track];
                self.state.order_pos = 0;
                self.load_current();
            }
            MusicAction::PlayContext { tracks, index } => self.play_context(tracks, index),
            MusicAction::PlayShuffle { tracks } => self.play_shuffle(tracks),
            MusicAction::QueueAdd { track } => {
                let already_queued = self
                    .state
                    .queue
                    .iter()
                    .any(|item| item.video_id == track.video_id);

                if self.push_unique(&track, true) {
                    self.notice = Some("Añadida a la cola".into());
                } else if already_queued {
                    self.notice = Some("Ya está en la cola".into());
                }
            }
            MusicAction::QueueAddMany { tracks } => {
                let added = self.add_many(tracks, true);
                self.notice = Some(if added > 0 {
                    format!("{added} canciones añadidas a la cola")
                } else {
                    "Ya están en la cola".into()
                });
            }
            MusicAction::QueueJump { index } => self.queue_jump(index),
            MusicAction::QueueRemove { index } => self.queue_remove(index),
            MusicAction::QueueMove { from, to } => self.queue_move(from, to),
            MusicAction::ClearQueue => self.clear_queue(),
            MusicAction::AddRelated { tracks } => self.add_related(tracks),
            MusicAction::SetScale { value } => {
                if !self.mini {
                    self.scale = clamp_scale(value);
                }
            }
            MusicAction::EnterMini => {
                self.mini = true;
                self.full_open = false;
            }
            MusicAction::ExitMini => self.mini = false,
            MusicAction::OpenFull => {
                if self.mini {
                    self.mini = false;
                }
                self.full_open = true;
            }
            MusicAction::CloseFull => self.full_open = false,
        }
    }

    fn next(&mut self, auto: bool) {
        if auto && self.state.repeat == RepeatMode::One {
            self.state.position = 0.0;
            self.state.playing = true;
            return;
        }
        let mut pos = self.state.order_pos + 1;
        if pos >= self.state.order.len() {
            if self.state.repeat == RepeatMode::All && !self.state.order.is_empty() {
                pos = 0;
            } else {

                self.stop();
                return;
            }
        }
        self.state.order_pos = pos;
        self.load_current();
    }

    fn prev(&mut self) {
        if self.state.position > PREV_RESTART_SECONDS {
            self.state.position = 0.0;
            return;
        }
        if self.state.order.is_empty() {
            return;
        }
        let pos = if self.state.order_pos == 0 {
            if self.state.repeat == RepeatMode::All {
                self.state.order.len() - 1
            } else {
                0
            }
        } else {
            self.state.order_pos - 1
        };
        self.state.order_pos = pos;
        self.load_current();
    }

    fn stop(&mut self) {
        self.state.playing = false;
        self.state.position = 0.0;
    }

    fn load_current(&mut self) {
        let Some(track) = self.state.order.get(self.state.order_pos).cloned() else {
            return;
        };
        self.state.current = Some(track.clone());
        self.state.queue_index = index_of(&self.state.queue, &track).unwrap_or(0);
        self.state.position = 0.0;
        self.state.duration = track
            .duration
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(0.0);
        self.state.active_lyric = 0;
        self.state.playing = true;
    }

    fn build_order(&mut self, first: Option<&Track>) {
        let current = first
            .cloned()
            .or_else(|| self.state.queue.get(self.state.queue_index).cloned());
        let order = build_order(
            &self.state.queue,
            self.state.queue_index,
            self.state.shuffle,
            self.seed,
        );
        let mut order = order;
        if current.is_some() && self.state.shuffle {

            if let Some(pos) = current.as_ref().and_then(|track| index_of(&order, track)) {
                order.swap(0, pos);
            }
        }
        self.state.order_pos = if self.state.shuffle {
            0
        } else {
            self.state.queue_index.min(order.len().saturating_sub(1))
        };
        self.state.order = order;
    }

    fn play_track(&mut self, track: &Track, context: Vec<Track>, index: usize) {
        self.smart_queue = false;
        let mut queue = context;
        let at = match index_of(&queue, track) {
            Some(at) => at,
            None => {
                let at = index.min(queue.len());
                queue.insert(at, track.clone());
                at
            }
        };
        self.state.queue = queue;
        self.state.queue_index = at;
        self.build_order(Some(track));
        self.load_current();
    }

    fn play_context(&mut self, tracks: Vec<Track>, index: usize) {
        if tracks.is_empty() {
            return;
        }
        self.smart_queue = false;
        let last = tracks.len() - 1;
        let index = index.min(last);
        let first = tracks[index].clone();
        self.state.queue = tracks;
        self.state.queue_index = index;
        self.build_order(Some(&first));
        self.load_current();
    }

    fn play_shuffle(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        self.smart_queue = false;
        self.state.shuffle = true;
        let mut queue = tracks;
        shuffle_array(&mut queue, self.seed);
        self.state.queue_index = 0;
        self.state.order_pos = 0;
        self.state.order = queue.clone();
        self.state.queue = queue;
        self.load_current();
    }

    fn toggle_like(&mut self, track: &Track) {
        if let Some(index) = index_of(&self.state.liked, track) {
            self.state.liked.remove(index);
        } else {
            self.state.liked.insert(0, track.clone());
        }
        if self.state.view == View::Playlist
            && self
                .state
                .browse
                .as_ref()
                .is_some_and(|browse| browse.title == "Me gusta")
        {
            if let Some(browse) = self.state.browse.as_mut() {
                browse.tracks = self.state.liked.clone();
            }
        }
    }

    fn push_unique(&mut self, track: &Track, manual: bool) -> bool {
        if self
            .state
            .queue
            .iter()
            .any(|item| item.video_id == track.video_id)
        {
            return false;
        }
        if !manual && self.make_smart_room(1) == 0 {
            return false;
        }
        self.state.queue.push(track.clone());
        let at = self
            .state
            .order_pos
            .saturating_add(1)
            .min(self.state.order.len());
        self.state.order.insert(at, track.clone());
        true
    }

    fn add_many(&mut self, tracks: Vec<Track>, manual: bool) -> usize {
        let mut seen: HashSet<String> = self
            .state
            .queue
            .iter()
            .map(|track| track.video_id.clone())
            .collect();
        let mut fresh: Vec<Track> = tracks
            .into_iter()
            .filter(|track| seen.insert(track.video_id.clone()))
            .collect();
        if !manual {
            let available = self.make_smart_room(fresh.len());
            fresh.truncate(available);
        }
        let added = fresh.len();
        if added == 0 {
            return 0;
        }
        let at = self
            .state
            .order_pos
            .saturating_add(1)
            .min(self.state.order.len());
        for (offset, track) in fresh.iter().enumerate() {
            self.state.order.insert(at + offset, track.clone());
        }
        self.state.queue.extend(fresh);
        added
    }

    fn make_smart_room(&mut self, requested: usize) -> usize {
        if !self.smart_queue {
            return requested;
        }
        let requested = requested.min(MAX_SMART_QUEUE);
        let overflow = self
            .state
            .queue
            .len()
            .saturating_add(requested)
            .saturating_sub(MAX_SMART_QUEUE);
        let discard = overflow.min(self.state.order_pos);
        if discard > 0 {
            let played: HashSet<String> = self
                .state
                .order
                .iter()
                .take(discard)
                .map(|track| track.video_id.clone())
                .collect();
            self.state.order.drain(..discard);
            self.state
                .queue
                .retain(|track| !played.contains(&track.video_id));
            self.state.order_pos -= discard;
            self.state.queue_index = self
                .state
                .current
                .as_ref()
                .and_then(|current| index_of(&self.state.queue, current))
                .unwrap_or(usize::MAX);
        }
        requested.min(MAX_SMART_QUEUE.saturating_sub(self.state.queue.len()))
    }

    fn add_related(&mut self, tracks: Vec<Track>) {
        let mut seen: HashSet<String> = self
            .state
            .queue
            .iter()
            .map(|track| track.video_id.clone())
            .collect();
        let mut fresh: Vec<Track> = tracks
            .into_iter()
            .filter(|track| seen.insert(track.video_id.clone()))
            .collect();
        let available = self.make_smart_room(fresh.len());
        fresh.truncate(available);
        if !fresh.is_empty() {
            self.state.queue.extend(fresh.iter().cloned());
            self.state.order.extend(fresh);
        }
    }

    fn set_duration(&mut self, video_id: &str, duration: f64) {
        if !duration.is_finite()
            || duration <= 0.0
            || !self
                .state
                .current
                .as_ref()
                .is_some_and(|track| track.video_id.as_str() == video_id)
        {
            return;
        }
        self.state.duration = duration;
        if let Some(current) = self.state.current.as_mut() {
            current.duration = Some(duration);
        }
        for track in self
            .state
            .queue
            .iter_mut()
            .chain(self.state.order.iter_mut())
            .chain(self.state.recent.iter_mut())
        {
            if track.video_id.as_str() == video_id {
                track.duration = Some(duration);
            }
        }
    }

    fn queue_jump(&mut self, index: usize) {
        let Some(track) = self.state.order.get(index).cloned() else {
            return;
        };
        if index == self.state.order_pos {
            self.state.playing = !self.state.playing;
            return;
        }
        self.state.order_pos = index;
        self.state.queue_index = index_of(&self.state.queue, &track).unwrap_or(0);
        self.load_current();
    }

    fn queue_remove(&mut self, index: usize) {
        let Some(track) = self.state.order.get(index).cloned() else {
            return;
        };
        let was_current = index == self.state.order_pos;
        self.state.order.remove(index);
        if let Some(queue_index) = index_of(&self.state.queue, &track) {
            self.state.queue.remove(queue_index);
        }
        if index < self.state.order_pos {
            self.state.order_pos -= 1;
        }
        if was_current {
            if self.state.order.is_empty() {
                self.stop();
                self.state.current = None;
                self.state.queue_index = usize::MAX;
                self.state.order_pos = 0;
                self.state.duration = 0.0;
                return;
            }
            self.state.order_pos = self.state.order_pos.min(self.state.order.len() - 1);
            self.load_current();
        }
    }

    fn queue_move(&mut self, from: usize, to: usize) {
        if from >= self.state.order.len() || to >= self.state.order.len() {
            return;
        }
        let order = &mut self.state.order;
        let track = order.remove(from);
        order.insert(to, track);
        if let Some(i) = index_of(&self.state.queue, &order[to]) {
            let track = self.state.queue.remove(i);
            let at = order
                .get(to + 1)
                .and_then(|next| index_of(&self.state.queue, next))
                .unwrap_or(self.state.queue.len());
            self.state.queue.insert(at, track);
        }
        self.state.order_pos = self
            .state
            .current
            .as_ref()
            .and_then(|current| index_of(&self.state.order, current))
            .unwrap_or(0);
        self.state.queue_index = match &self.state.current {
            Some(current) => index_of(&self.state.queue, current).unwrap_or(0),
            None => usize::MAX,
        };
    }

    fn clear_queue(&mut self) {
        self.smart_queue = false;
        self.stop();
        self.state.queue.clear();
        self.state.order.clear();
        self.state.order_pos = 0;
        self.state.queue_index = usize::MAX;
        self.state.current = None;
        self.state.duration = 0.0;
    }

    fn sync_lyrics(&mut self, position: f64) {
        if self.state.view != View::Lyrics {
            return;
        }

        self.state.active_lyric = active_lyric_at(&self.state.lyrics, position)
            .map(|index| index + 1)
            .unwrap_or(0);
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut AppState {
        &mut self.state
    }
    pub fn mark_smart_queue(&mut self) {
        self.smart_queue = true;
    }
    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }
    pub fn current(&self) -> Option<&Track> {
        self.state.current.as_ref()
    }
    pub fn playing(&self) -> bool {
        self.state.playing
    }
    pub fn position(&self) -> f64 {
        self.state.position
    }
    pub fn duration(&self) -> f64 {
        self.state.duration
    }
    pub fn volume(&self) -> f64 {
        self.state.volume
    }
    pub fn shuffle(&self) -> bool {
        self.state.shuffle
    }
    pub fn repeat(&self) -> RepeatMode {
        self.state.repeat
    }
    pub fn queue(&self) -> &[Track] {
        &self.state.queue
    }
    pub fn order(&self) -> &[Track] {
        &self.state.order
    }
    pub fn order_pos(&self) -> usize {
        self.state.order_pos
    }
    pub fn queue_index(&self) -> Option<usize> {
        (self.state.queue_index != usize::MAX).then_some(self.state.queue_index)
    }
    pub fn liked(&self) -> &[Track] {
        &self.state.liked
    }
    pub fn lyrics(&self) -> &[LyricCue] {
        &self.state.lyrics
    }
    pub fn active_lyric(&self) -> Option<usize> {
        self.state.active_lyric.checked_sub(1)
    }
    pub fn scale(&self) -> f64 {
        self.scale
    }
    pub fn mini(&self) -> bool {
        self.mini
    }
    pub fn full_open(&self) -> bool {
        self.full_open
    }

    pub fn widget_size(&self) -> (i64, i64) {
        if self.mini {
            mini_size()
        } else {
            widget_size(self.scale)
        }
    }
    pub fn now_title(&self) -> String {
        display_title(self.state.current.as_ref())
    }
    pub fn now_artist(&self) -> String {
        display_artist(self.state.current.as_ref())
    }
    pub fn mini_artist_text(&self) -> String {
        mini_artist(self.state.current.as_ref())
    }
    pub fn full_artist_text(&self) -> String {
        full_artist(self.state.current.as_ref())
    }
    pub fn lyrics_header_text(&self) -> Option<String> {
        self.state.current.as_ref().map(lyrics_header)
    }
    pub fn repeat_title_text(&self) -> &'static str {
        repeat_title(self.state.repeat)
    }
    pub fn progress(&self) -> Progress {
        Progress::new(self.state.position, self.state.duration)
    }
}

