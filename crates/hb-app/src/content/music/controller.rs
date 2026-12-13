use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Instant;

use super::audio::{prepare_expected, NativeAudio, ReadyTrack};
use super::catalog::{browse_kind, BrowseKind as CatalogBrowseKind};
use super::http;
use super::search_rows;
use super::storage;
use super::types::{
    Artist, BrowseResult, LibraryPlaylist, LyricsResult, MediaItem, MediaSection, SearchResults,
    Track, View,
};
use super::view_model::{MusicAction, MusicViewModel};
use crate::ui::music_view::{self, MusicDialog, MusicFocus, MusicUiAction, MusicViewState, LIST_H};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LibrarySource {
    #[default]
    All,
    Playlist(usize),
    Liked,
}

const RADIO_TTL: std::time::Duration = std::time::Duration::from_secs(600);
const RADIO_CACHE_MAX: usize = 24;

const STREAM_START_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(75);

const STREAM_FINISH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

const STREAM_STALL_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

const STREAM_MAX_RETRIES: u8 = 1;

const IMPORT_PARALLELISM: usize = 4;

type StreamLoader = fn(
    &str,
    &AtomicBool,
    &mut dyn FnMut(f64),
    &mut dyn FnMut(&std::path::Path),
) -> Result<super::media_file::MediaFile, String>;
fn provider_audio(
    id: &str,
    cancel: &AtomicBool,
    duration: &mut dyn FnMut(f64),
    opening: &mut dyn FnMut(&std::path::Path),
) -> Result<super::media_file::MediaFile, String> {
    http::fetch_audio(id, cancel, duration, opening)
}
enum Job {
    Home,
    HomeRadio(u64, Vec<Track>, HashSet<String>),
    Search(String),
    Playlist(u64, String),
    Browse(String),
    Stream {
        track: Track,
        cancel: Arc<AtomicBool>,
        token: u64,
        generation: u64,
    },
    Lyrics(Track),
    Related {
        track: Track,
        token: u64,
    },
    Similar {
        seed: Track,
        force: bool,
        seen: HashSet<String>,
    },
    ImportSpotify(String),
}

enum Done {
    Duration {
        video_id: String,
        token: u64,
        duration: f64,
    },
    Opening(u64, ReadyTrack),
    Home(Result<BrowseResult, String>),
    HomeRadio(u64, Vec<super::types::MediaSection>),
    Search(String, Result<SearchResults, String>),
    Playlist(u64, Result<Vec<Track>, String>),
    Browse(Result<BrowseResult, String>),
    Stream {
        track: Track,
        token: u64,

        generation: u64,
        result: Result<ReadyTrack, String>,
    },
    Lyrics(String, Result<LyricsResult, String>),
    Related {
        video_id: String,
        token: u64,
        result: Result<Vec<Track>, String>,
    },
    Similar {
        seed: Track,
        result: Result<(Vec<Track>, String), String>,
    },
    ImportSpotify(Result<(String, Vec<Track>), String>),
}

fn flatten_browse(result: &BrowseResult) -> Vec<Track> {
    let mut tracks = result.tracks.clone();

    let mut seen: HashSet<&str> = result
        .tracks
        .iter()
        .map(|track| track.video_id.as_str())
        .collect();
    for section in &result.sections {
        for item in &section.items {
            if let MediaItem::Track { track } = item {
                if seen.insert(track.video_id.as_str()) {
                    tracks.push(track.clone());
                }
            }
        }
    }
    tracks
}

fn find_similar(seed: &Track, seen: &HashSet<String>) -> Result<(Vec<Track>, String), String> {
    let norm = |text: &str| text.trim().to_lowercase();
    let main = seed
        .artist
        .split([',', '&', '·'])
        .map(|part| {
            let lower = part.to_lowercase();
            let cut = lower
                .find("feat")
                .or_else(|| lower.find("ft."))
                .unwrap_or(part.len());
            part[..cut].trim()
        })
        .find(|part| !part.is_empty())
        .unwrap_or("")
        .to_string();

    let mut groups: Vec<(String, Vec<Track>)> = Vec::new();
    if !main.is_empty() {
        if let Ok(found) = http::search(&main) {
            let artist = found
                .artists
                .iter()
                .find(|item| norm(&item.name) == norm(&main))
                .or_else(|| found.artists.first())
                .cloned();
            if let Some(artist) = artist {
                let main_browse_id = artist.browse_id.clone();
                if let Ok(page) = http::browse(&artist.browse_id) {
                    let own: Vec<Track> = page.tracks.iter().take(5).cloned().collect();
                    if !own.is_empty() {
                        groups.push((main.clone(), own));
                    }
                    let mut related: Vec<Artist> = Vec::new();
                    let mut ids: HashSet<String> = HashSet::new();
                    for section in &page.sections {
                        if section.items.is_empty()
                            || !section
                                .items
                                .iter()
                                .all(|item| matches!(item, MediaItem::Artist { .. }))
                        {
                            continue;
                        }
                        for item in &section.items {
                            if let MediaItem::Artist { artist } = item {
                                if artist.browse_id == main_browse_id
                                    || norm(&artist.name) == norm(&main)
                                    || !ids.insert(artist.browse_id.clone())
                                {
                                    continue;
                                }
                                related.push(artist.clone());
                            }
                        }
                    }

                    let fetched: Vec<Option<(String, Vec<Track>)>> = std::thread::scope(|scope| {
                        let handles: Vec<_> = related
                            .iter()
                            .take(5)
                            .map(|artist| {
                                scope.spawn(move || {
                                    let data = http::browse(&artist.browse_id).ok()?;
                                    let tracks: Vec<Track> =
                                        data.tracks.iter().take(8).cloned().collect();
                                    (!tracks.is_empty()).then(|| (artist.name.clone(), tracks))
                                })
                            })
                            .collect();
                        handles
                            .into_iter()
                            .map(|handle| handle.join().ok().flatten())
                            .collect()
                    });
                    groups.extend(fetched.into_iter().flatten());
                }
            }
        }
    }

    let mut known: HashSet<String> = seen.clone();
    known.insert(seed.video_id.clone());
    let mut out: Vec<Track> = Vec::new();
    for round in 0..12 {
        if out.len() >= 40 {
            break;
        }
        for (_, tracks) in &groups {
            let Some(track) = tracks.get(round) else {
                continue;
            };
            if known.insert(track.video_id.clone()) {
                out.push(track.clone());
            }
            if out.len() >= 40 {
                break;
            }
        }
    }
    if out.len() < 10 {
        let term = if main.is_empty() {
            seed.title.as_str()
        } else {
            main.as_str()
        };
        if let Ok(res) = http::search(term) {
            for track in res.songs {
                if known.insert(track.video_id.clone()) {
                    out.push(track);
                    if out.len() >= 25 {
                        break;
                    }
                }
            }
        }
    }
    let names: Vec<&str> = groups.iter().map(|(name, _)| name.as_str()).collect();
    let basis = if names.is_empty() {
        format!(
            "Basado en {}",
            if main.is_empty() {
                seed.title.as_str()
            } else {
                main.as_str()
            }
        )
    } else {
        let head = names[..names.len().min(3)].join(", ");
        if names.len() > 3 {
            format!("Basado en {head} y más")
        } else {
            format!("Basado en {head}")
        }
    };
    Ok((out, basis))
}

#[derive(Debug)]
pub struct MusicController {
    pub vm: MusicViewModel,
    pub query: String,
    pub focus: MusicFocus,
    pub scroll: f32,
    full_phase: f32,
    nav_phase: f32,
    last_nav: Option<View>,
    sheet_phase: f32,
    sheet_scroll: f32,
    sheet_target: f32,
    greeting: &'static str,
    shelves: [(f32, f32); 14],
    shelf_hover: std::cell::Cell<Option<(usize, f32)>>,
    lyric_layout: crate::ui::lyric_layout::Lyrics,
    followed_lyric: Option<usize>,
    scroll_target: f32,
    pub(crate) scrub: Option<f64>,
    pub visible: bool,
    pub open: bool,
    pub mini: bool,
    pub widget_pos: Option<storage::WidgetPos>,
    searches: Vec<String>,

    similar_cache: HashMap<String, (Vec<Track>, String, Instant)>,

    radio_cache: HashMap<String, (Vec<Track>, Instant)>,

    queue_token: u64,

    last_stat_position: f64,

    next_lock: Option<Instant>,
    library: Vec<LibraryPlaylist>,
    library_source: LibrarySource,
    menu_track: Option<Track>,
    menu_playlist: Option<usize>,
    dialog: Option<MusicDialog>,
    dialog_text: String,

    pub queue_drag_from: Option<usize>,
    audio: Option<NativeAudio>,
    audio_error: Option<String>,
    notice: Option<String>,
    search_rows: Vec<search_rows::Row>,
    home_tracks: Vec<Track>,
    browse: Option<BrowseResult>,
    error: Option<String>,
    last_browse_id: Option<String>,
    home_generation: u64,
    lyric_pending: HashSet<String>,
    lyric_cache: std::collections::VecDeque<(String, LyricsResult)>,
    home_pending: bool,
    search_pending: bool,
    browse_pending: bool,
    query_changed_at: Option<Instant>,
    last_search_query: String,
    loading_track: Option<String>,
    stream_loader: StreamLoader,
    opening_playable: bool,
    opening_exhausted: bool,
    stream_cancel: Option<Arc<AtomicBool>>,
    next_stream: Option<(Track, u64)>,

    stream_generation: u64,

    load_started: Option<Instant>,

    exhausted_at: Option<Instant>,

    stream_retries: u8,
    playlist_token: u64,
    tx: Sender<Done>,
    rx: Receiver<Done>,
    last_save: Instant,
}

impl Drop for MusicController {
    fn drop(&mut self) {
        if let Some(c) = &self.stream_cancel {
            c.store(true, Ordering::Relaxed);
        }
    }
}

impl Default for MusicController {
    fn default() -> Self {
        Self::new()
    }
}

impl MusicController {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        let mut vm = MusicViewModel::default();
        let volume = storage::load_volume();
        if (0.0..=100.0).contains(&volume) && volume.is_finite() {
            vm.apply(MusicAction::Volume { value: volume });
        }
        vm.apply(MusicAction::SetScale {
            value: storage::load_scale(),
        });
        let library = storage::load_library();
        {
            let state = vm.state_mut();
            state.shuffle = storage::load_bool(storage::BoolKey::Shuffle, false);
            state.repeat = storage::load_repeat();
            state.lyrics_on = storage::load_bool(storage::BoolKey::Lyrics, false);
            state.liked = storage::load_liked();
            state.recent = storage::load_recent();
            state.stats = storage::load_stats();

            if let Some(last) = storage::load_last().filter(|s| !s.video_id.is_empty()) {
                let track = Track {
                    video_id: last.video_id,
                    title: last.title,
                    artist: last.artist,
                    art: last.art,
                    album: last.album.filter(|s| !s.is_empty()),
                    duration: last.duration,
                    album_browse_id: None,
                };
                state.position = 0.0;
                state.duration = track.duration.unwrap_or(0.);
                state.queue_index = 0;
                state.order_pos = 0;
                state.queue.push(track.clone());
                state.order.push(track.clone());
                state.current = Some(track);
                state.playing = false;
            }
        }

        if vm.current().is_some() {
            vm.mark_smart_queue();
        }

        Self {
            vm,
            query: String::new(),
            focus: MusicFocus::Query,
            scroll: 0.0,
            full_phase: 0.,
            nav_phase: 1.,
            last_nav: None,
            sheet_phase: 0.,
            sheet_scroll: 0.,
            sheet_target: 0.,
            scroll_target: 0.,
            scrub: None,
            greeting: super::view_model::local_greeting(),
            shelves: Default::default(),
            shelf_hover: Default::default(),
            lyric_layout: Default::default(),
            followed_lyric: None,

            visible: false,
            open: true,
            mini: false,
            widget_pos: storage::load_pos(),
            searches: storage::load_searches(),
            similar_cache: HashMap::new(),
            radio_cache: HashMap::new(),
            queue_token: 0,
            last_stat_position: 0.0,
            next_lock: None,
            library,
            library_source: LibrarySource::All,
            menu_track: None,
            menu_playlist: None,
            dialog: None,
            dialog_text: String::new(),
            queue_drag_from: None,
            audio: None,
            audio_error: None,
            notice: None,
            search_rows: Vec::new(),
            home_tracks: Vec::new(),
            browse: None,
            error: None,
            last_browse_id: None,
            home_generation: 0,
            lyric_pending: Default::default(),
            lyric_cache: Default::default(),
            home_pending: false,
            search_pending: false,
            browse_pending: false,
            query_changed_at: None,
            last_search_query: String::new(),
            loading_track: None,
            stream_loader: provider_audio,
            opening_playable: false,
            opening_exhausted: false,
            stream_cancel: None,
            next_stream: None,
            stream_generation: 0,
            load_started: None,
            exhausted_at: None,
            stream_retries: 0,
            playlist_token: 0,
            tx,
            rx,
            last_save: Instant::now(),
        }
    }

    pub fn request_home(&mut self, force: bool) {
        self.greeting = super::view_model::local_greeting();
        self.error = None;
        if force {
            if self.home_pending {
                return;
            }
            self.vm.state_mut().home = None;
            self.home_tracks.clear();
            self.reset_scroll();
        }
        if !self.home_pending && self.vm.state().home.is_none() {
            self.home_generation = self.home_generation.wrapping_add(1);
            self.home_pending = true;
            self.vm.state_mut().home_loading = true;
            self.spawn(Job::Home);
        }
    }

    pub fn note_query_changed(&mut self) {
        self.query_changed_at = Some(Instant::now());
    }

    pub fn note_dialog_char(&mut self, ch: char) {
        if !ch.is_control() && self.dialog_text.chars().count() < 240 {
            self.dialog_text.push(ch);
        }
    }

    pub fn note_dialog_backspace(&mut self) {
        self.dialog_text.pop();
    }

    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn place_window(&mut self, x: f32, y: f32, scale: Option<f64>) {
        self.widget_pos = Some(storage::WidgetPos {
            left: x.into(),
            top: y.into(),
        });
        if let Some(value) = scale {
            self.vm.apply(MusicAction::SetScale { value });
        }
    }
    pub fn save_window(&self, resized: bool) {
        if let Some(pos) = self.widget_pos {
            storage::save_pos(pos);
        }
        if resized {
            storage::save_scale(self.vm.scale());
        }
    }

    pub fn layout_lyrics(&mut self, ui: &crate::ui::Ui, font: usize) {
        let s = self.vm.state();
        if s.view != View::Lyrics {
            self.followed_lyric = None;
            return;
        }
        self.lyric_layout
            .update((s.rev as u64, font), &s.lyrics, |text, size, bold| {
                if bold {
                    ui.width(text, size, true)
                } else {
                    ui.width_semibold(text, size)
                }
            });
        let max = (self.lyric_layout.height - LIST_H).max(0.);
        self.scroll_target = self.scroll_target.clamp(0., max);
        self.scroll = self.scroll.clamp(0., max);
        let active = self.vm.active_lyric();
        if self.followed_lyric != active {
            self.followed_lyric = active;
            if let Some(&(top, bottom)) = active.and_then(|i| self.lyric_layout.cues.get(i)) {

                self.scroll_target = ((top + bottom) * 0.5 - LIST_H * 0.45).clamp(0., max);
            } else if active.is_none() {
                self.scroll_target = 0.;
            }
        }
    }
    fn reset_scroll(&mut self) {
        self.followed_lyric = None;
        self.scroll = 0.;
        self.scroll_target = 0.;
    }
    pub fn animate_scroll(&mut self, dt: f32, reduced: bool) {
        let visible_view =
            (self.visible && self.open && !self.mini).then_some(self.vm.state().view);
        if visible_view != self.last_nav {
            self.last_nav = visible_view;
            self.nav_phase = 0.;
        }
        self.nav_phase = crate::ui::anim::slide(self.nav_phase, true, dt, 0.18, reduced);
        self.full_phase =
            crate::ui::anim::slide(self.full_phase, self.vm.full_open(), dt, 0.30, reduced);
        self.sheet_phase = crate::ui::anim::slide(
            self.sheet_phase,
            self.vm.state().sheet.open,
            dt,
            0.28,
            reduced,
        );
        if self.sheet_phase > 0. {
            let max = music_view::similar_scroll_limit(self.vm.state().sheet.tracks.len());
            self.sheet_target = self.sheet_target.clamp(0., max);
            self.sheet_scroll = crate::ui::anim::scroll_position(
                self.sheet_scroll.min(max),
                self.sheet_target,
                dt,
                reduced,
            );
        }
        if self.visible && self.vm.state().view == View::Home {
            for (x, target) in &mut self.shelves {
                if *x != *target {
                    *x = crate::ui::anim::scroll_position(*x, *target, dt, reduced);
                }
            }
        }
        self.scroll =
            crate::ui::anim::scroll_position(self.scroll, self.scroll_target, dt, reduced);
    }
    pub fn drag_volume(&mut self, value: f32, commit: bool) {
        let percent = (f64::from(value.clamp(0., 1.)) * 100.).round();
        if percent != self.vm.volume() {
            self.vm.apply(MusicAction::Volume { value: percent });
            if let Some(a) = &mut self.audio {
                a.set_volume(percent / 100.);
            }
        }
        if commit {
            storage::save_volume(percent);
        }
    }
    fn panel_list_exposed(&self) -> bool {
        !self.mini
            && !self.vm.full_open()
            && self.full_phase == 0.
            && !self.vm.state().sheet.open
            && self.sheet_phase == 0.
            && self.dialog.is_none()
            && self.menu_track.is_none()
    }
    pub fn scroll_shelf(&mut self, delta: f32) -> bool {
        if self.vm.state().view == View::Home && self.panel_list_exposed() {
            if let Some((i, max)) = self.shelf_hover.get() {
                self.shelves[i].1 =
                    (self.shelves[i].1 - crate::ui::anim::wheel_pixels(delta, 52.)).clamp(0., max);
                return true;
            }
        }
        false
    }
    pub fn scroll_to(&mut self, value: f32) {
        self.scroll = value;
        self.scroll_target = value;
    }
    pub fn scroll_shelf_to(&mut self, i: usize, value: f32) {
        if let Some(p) = self.shelves.get_mut(i) {
            *p = (value, value);
        }
    }
    pub fn scroll_similar_to(&mut self, value: f32) {
        let max = music_view::similar_scroll_limit(self.vm.state().sheet.tracks.len());
        self.sheet_scroll = value.clamp(0., max);
        self.sheet_target = self.sheet_scroll;
    }
    pub fn scroll_by(&mut self, delta: f32, local_mouse: (f32, f32)) {
        let step = crate::ui::anim::wheel_pixels(delta, 48.);
        let sheet = &self.vm.state().sheet;
        if self.panel_list_exposed() {
            let max = music_view::scroll_limit(&self.view_state(false));
            self.scroll_target = (self.scroll_target - step).clamp(0., max);
        } else if sheet.open
            && !self.mini
            && self.dialog.is_none()
            && self.menu_track.is_none()
            && music_view::similar_body(self.sheet_phase, true).contains(local_mouse.into())
        {
            let max = music_view::similar_scroll_limit(sheet.tracks.len());
            self.sheet_target = (self.sheet_target - step).clamp(0., max);
        }
    }

    pub fn apply(&mut self, action: MusicUiAction) -> Option<String> {
        match action {
            MusicUiAction::ToggleOpen => {
                self.visible = !self.visible;
                if self.visible {
                    self.open = true;
                    self.mini = false;
                    self.vm.apply(MusicAction::ExitMini);
                    self.focus = MusicFocus::Query;
                    self.request_home(false);
                } else {
                    crate::ui::release_music_art();
                }
            }
            MusicUiAction::Close => {
                self.persist();
                self.visible = false;
                self.open = true;
                self.mini = false;
                self.vm.apply(MusicAction::ExitMini);
                crate::ui::release_music_art();
            }
            MusicUiAction::OpenView(view) => self.open_view(view),
            MusicUiAction::OpenMiniView(view) => {
                self.vm.apply(MusicAction::ExitMini);
                self.mini = false;
                self.open = true;
                if view == View::Library {
                    self.library_source = LibrarySource::All;
                }
                self.vm.apply(MusicAction::SetView { view });
                self.reset_scroll();
                if view == View::Home {
                    self.request_home(false);
                } else if view == View::Lyrics {
                    self.vm.state_mut().lyrics_on = true;
                    self.load_lyrics(false);
                }
            }
            MusicUiAction::FocusQuery => {
                self.focus = MusicFocus::Query;
                self.vm.apply(MusicAction::SetView { view: View::Search });
                self.reset_scroll();
            }
            MusicUiAction::Search => self.search(),
            MusicUiAction::PlayIndex(index) => self.play_index(index),
            MusicUiAction::MenuRecent(index) => {
                self.menu_playlist = None;
                self.menu_track = self.vm.state().recent.get(index).cloned();
            }
            MusicUiAction::MenuLiked(index) => {
                self.menu_playlist = None;
                self.menu_track = self.vm.state().liked.get(index).cloned();
            }
            MusicUiAction::MenuCurrent => {
                if let Some(track) = self.vm.current().cloned() {
                    if self.mini {
                        self.open = true;
                        self.mini = false;
                        self.vm.apply(MusicAction::ExitMini);
                    }
                    self.menu_playlist = None;
                    self.menu_track = Some(track);
                }
            }
            MusicUiAction::SmartRecent(index) => {
                if let Some(track) = self.vm.state().recent.get(index).cloned() {
                    self.play_smart_track(track);
                }
            }
            MusicUiAction::SmartLiked(index) => {
                if let Some(track) = self.vm.state().liked.get(index).cloned() {
                    self.play_smart_track(track);
                }
            }
            MusicUiAction::OpenHomeItem(section, item) => self.open_home_item(section, item),
            MusicUiAction::OpenSectionItem(section, item) => self.open_section_item(section, item),
            MusicUiAction::HomeTrackMenu(section, item) => {
                self.menu_playlist = None;
                self.menu_track = self.home_track(section, item);
            }
            MusicUiAction::SimilarTrack(index) => {
                if let Some(track) = self.vm.state().sheet.tracks.get(index).cloned() {
                    self.play_track(track);
                }
            }
            MusicUiAction::SearchItem(item) => self.open_search_item(item),
            MusicUiAction::RecentTrack(index) => {
                if let Some(track) = self.vm.state().recent.get(index).cloned() {
                    let context = self.vm.state().recent.clone();
                    self.vm.apply(MusicAction::PlayTrack {
                        track,
                        context,
                        index,
                    });
                    self.start_current();
                }
            }
            MusicUiAction::ShelfTrack(i, j) => {
                let view = self.view_state(false);
                if let Some(sec) = view
                    .similar
                    .iter()
                    .take(3)
                    .chain(view.sections.iter().take(10))
                    .filter(|s| !s.items.is_empty())
                    .nth(i)
                {
                    if let Some(MediaItem::Track { track }) = sec.items.get(j) {
                        let track = track.clone();
                        let tracks: Vec<_> = sec
                            .items
                            .iter()
                            .filter_map(|it| {
                                if let MediaItem::Track { track } = it {
                                    Some(track.clone())
                                } else {
                                    None
                                }
                            })
                            .collect();
                        let index = tracks
                            .iter()
                            .position(|t| t.video_id == track.video_id)
                            .unwrap_or(0);
                        self.vm.apply(MusicAction::PlayTrack {
                            track,
                            context: tracks,
                            index,
                        });
                        self.start_current();
                    }
                }
            }
            MusicUiAction::Retry => self.retry(),
            MusicUiAction::TogglePlay => self.toggle_play(),
            MusicUiAction::Next => self.skip(false, false),
            MusicUiAction::Prev => self.skip(true, false),
            MusicUiAction::Seek(seconds) => {
                self.vm.apply(MusicAction::Seek {
                    seconds: f64::from(seconds),
                });
                if let Some(audio) = &mut self.audio {
                    if self.opening_playable && self.vm.position() >= audio.duration() {
                        audio.clear();
                        self.opening_playable = false;
                        self.opening_exhausted = false;
                    } else if let Err(error) = audio.seek(self.vm.position()) {
                        self.notice = Some(error);
                    } else if self.opening_playable {
                        self.opening_exhausted = false;
                    }
                }
                self.persist();
            }
            MusicUiAction::Volume(value) => {
                let percent = f64::from(value.clamp(0.0, 1.0)) * 100.0;
                self.vm.apply(MusicAction::Volume { value: percent });
                if let Some(audio) = &mut self.audio {
                    audio.set_volume(percent / 100.0);
                }
                storage::save_volume(percent);
            }
            MusicUiAction::ToggleLyrics => {
                self.vm.apply(MusicAction::CloseFull);
                self.vm.apply(MusicAction::ToggleLyrics);
                self.reset_scroll();
                storage::save_bool(storage::BoolKey::Lyrics, self.vm.state().lyrics_on);
                if self.vm.state().lyrics_on {
                    self.load_lyrics(false);
                }
            }
            MusicUiAction::ToggleShuffle => {
                self.vm.apply(MusicAction::ToggleShuffle);
                storage::save_bool(storage::BoolKey::Shuffle, self.vm.state().shuffle);
            }
            MusicUiAction::CycleRepeat => {
                self.vm.apply(MusicAction::CycleRepeat);
                storage::save_repeat(self.vm.state().repeat);
            }

            MusicUiAction::Like => {
                if let Some(track) = self.vm.current().cloned() {
                    self.vm.apply(MusicAction::ToggleLike { track });
                    storage::save_liked(&self.vm.state().liked);
                }
            }
            MusicUiAction::Mini => {
                self.vm.apply(MusicAction::EnterMini);
                self.mini = true;
                self.open = false;
            }
            MusicUiAction::Maximize => {
                self.vm.apply(MusicAction::ExitMini);
                self.mini = false;
                self.open = true;
            }
            MusicUiAction::Back => self.back(),
            MusicUiAction::SearchTab(tab) => {
                self.vm.state_mut().search_tab = tab;
                self.reindex_search();
                self.reset_scroll();
            }
            MusicUiAction::RefreshHome => self.request_home(true),
            MusicUiAction::RetryLyrics => self.load_lyrics(true),
            MusicUiAction::FollowLyrics => {
                let max = (self.lyric_layout.height - LIST_H).max(0.);
                self.scroll_target = self
                    .vm
                    .active_lyric()
                    .and_then(|index| self.lyric_layout.cues.get(index))
                    .map(|(top, bottom)| ((top + bottom) * 0.5 - LIST_H * 0.45).clamp(0., max))
                    .unwrap_or(0.);
            }
            MusicUiAction::SearchRecent(index) => {
                if let Some(term) = self.searches.get(index).cloned() {
                    self.run_search(&term);
                }
            }
            MusicUiAction::SearchGenre(index) => {
                if let Some(&(term, _, _)) = music_view::GENRES.get(index) {
                    self.run_search(term);
                }
            }
            MusicUiAction::RemoveSearch(index) => {
                if index < self.searches.len() {
                    self.searches.remove(index);
                    storage::save_searches(&self.searches);
                }
            }
            MusicUiAction::ClearSearches => {
                self.searches.clear();
                storage::save_searches(&self.searches);
            }
            MusicUiAction::QueueMove { from, to } => {
                self.vm.apply(MusicAction::QueueMove { from, to });
            }
            MusicUiAction::ClearQueue => {
                self.vm.apply(MusicAction::ClearQueue);
                self.stop_stream();
                storage::clear_last();
            }
            MusicUiAction::QueueRemove(index) => {
                let current = index == self.vm.order_pos() && index < self.vm.order().len();
                self.vm.apply(MusicAction::QueueRemove { index });
                if current {
                    if self.vm.current().is_some() {
                        self.start_current();
                    } else {
                        self.stop_stream();
                        storage::clear_last();
                    }
                }
            }
            MusicUiAction::OpenFull => {
                self.mini = false;
                self.open = true;
                self.vm.apply(MusicAction::OpenFull);
            }
            MusicUiAction::CloseFull => self.vm.apply(MusicAction::CloseFull),
            MusicUiAction::SetScale(value) => {
                self.vm.apply(MusicAction::SetScale {
                    value: f64::from(value),
                });
                storage::save_scale(self.vm.scale());
            }
            MusicUiAction::TrackMenuAt(i) => {
                self.menu_playlist = match self.library_source {
                    LibrarySource::Playlist(i) if self.vm.state().view == View::Library => Some(i),
                    _ => None,
                };
                self.menu_track = self.view_state(false).tracks.get(i).cloned()
            }
            MusicUiAction::SimilarMenuAt(i) => {
                self.menu_playlist = None;
                self.menu_track = self.vm.state().sheet.tracks.get(i).cloned()
            }
            MusicUiAction::CloseTrackMenu => self.menu_track = None,
            MusicUiAction::QueueMenuTrack => {
                if let Some(track) = self.menu_track.take() {
                    self.vm.apply(MusicAction::QueueAdd { track });
                }
            }
            MusicUiAction::RemoveMenuTrackFromPlaylist { playlist } => {
                if let Some(track) = self.menu_track.take() {
                    self.remove_from_playlist(playlist, &track);
                }
            }
            MusicUiAction::OpenMenuTrackAlbum => {
                if let Some(id) = self
                    .menu_track
                    .as_ref()
                    .and_then(|track| track.album_browse_id.clone())
                {
                    self.menu_track = None;
                    self.vm.apply(MusicAction::CloseFull);
                    self.vm.state_mut().sheet.open = false;
                    self.open_browse(&id);
                }
            }
            MusicUiAction::OpenChooseMenuTrack => {
                if let Some(track) = self.menu_track.take() {
                    if self.library.is_empty() {
                        self.open_new_playlist(Some(track));
                    } else {
                        self.dialog = Some(MusicDialog::ChoosePlaylist { track });
                        self.focus = MusicFocus::Dialog;
                    }
                }
            }
            MusicUiAction::SelectPlaylist(index) => {
                if let Some(MusicDialog::ChoosePlaylist { track }) = self.dialog.take() {
                    self.save_to_playlist(index, track);
                    self.focus = MusicFocus::Query;
                }
            }
            MusicUiAction::OpenNewPlaylist => self.open_new_playlist(None),
            MusicUiAction::OpenNewPlaylistForDialog => match self.dialog.take() {
                Some(MusicDialog::ChoosePlaylist { track }) => {
                    self.open_new_playlist(Some(track));
                }
                dialog => self.dialog = dialog,
            },
            MusicUiAction::OpenRenamePlaylist(index) => {
                if let Some(playlist) = self.library.get(index) {
                    self.dialog_text = playlist.name.clone();
                    self.dialog = Some(MusicDialog::Rename { index });
                    self.focus = MusicFocus::Dialog;
                }
            }
            MusicUiAction::OpenDeletePlaylist(index) => {
                self.dialog = Some(MusicDialog::Delete { index });
                self.focus = MusicFocus::Dialog;
            }
            MusicUiAction::OpenSpotifyImport => {
                self.dialog_text.clear();
                self.dialog = Some(MusicDialog::Spotify);
                self.focus = MusicFocus::Dialog;
            }
            MusicUiAction::FocusDialog => self.focus = MusicFocus::Dialog,
            MusicUiAction::ConfirmDialog => {
                if let Some(dialog) = self.dialog.take() {
                    self.confirm_dialog(dialog);
                }
                self.focus = MusicFocus::Query;
            }
            MusicUiAction::CancelDialog => {
                self.dialog = None;
                self.focus = MusicFocus::Query;
            }
            MusicUiAction::DeletePlaylist(index) => self.delete_playlist(index),
            MusicUiAction::OpenPlaylist(index) => self.open_playlist(index),
            MusicUiAction::OpenLiked => self.open_liked(),
            MusicUiAction::LoadRadio => self.load_radio(),
            MusicUiAction::CurrentSimilar => {
                if let Some(track) = self.vm.current().cloned() {
                    self.open_similar(track, false);
                }
            }
            MusicUiAction::OpenSimilar => {
                if let Some(track) = self.menu_track.take() {
                    self.open_similar(track, false);
                }
            }
            MusicUiAction::CloseSimilar => self.vm.state_mut().sheet.open = false,
            MusicUiAction::PlaySimilar => self.play_similar(),
            MusicUiAction::QueueSimilar => {
                let tracks = self.vm.state().sheet.tracks.clone();
                self.vm.apply(MusicAction::QueueAddMany { tracks });
            }
            MusicUiAction::RefreshSimilar => {
                if let Some(seed) = self.vm.state().sheet.seed.clone() {
                    self.open_similar(seed, true);
                }
            }
            MusicUiAction::QueueDragStart(index) => self.queue_drag_from = Some(index),
            MusicUiAction::QueueDrop(index) => {
                if let Some(from) = self.queue_drag_from.take() {
                    if from != index {
                        self.vm.apply(MusicAction::QueueMove { from, to: index });
                    }
                }
            }
        }
        self.notice
            .take()
            .or_else(|| self.vm.notice().map(str::to_string))
    }

    pub fn poll(&mut self, dt: f64) {
        while let Ok(done) = self.rx.try_recv() {
            self.finish(done);
        }
        self.check_stream_timeout();
        if let Some(changed) = self.query_changed_at {
            if changed.elapsed() >= std::time::Duration::from_millis(650) {
                self.query_changed_at = None;
                let term = self.query.trim().to_string();
                if term != self.last_search_query {
                    self.search();
                }
            }
        }
        if self.loading_track.is_none() || self.opening_playable {
            self.poll_transport(dt);
        }
    }

    fn check_stream_timeout(&mut self) {
        if self.loading_track.is_none() {
            self.load_started = None;
            self.exhausted_at = None;
            return;
        }
        let started = *self.load_started.get_or_insert_with(Instant::now);
        let elapsed = started.elapsed();
        let opening_audible = self.opening_playable
            && self
                .audio
                .as_ref()
                .is_some_and(|audio| audio.duration() > 0.);

        if opening_audible && self.opening_exhausted {
            let stalled = self.exhausted_at.get_or_insert_with(Instant::now).elapsed();
            if stalled >= STREAM_STALL_RETRY && self.retry_stalled_stream() {
                return;
            }
        } else {
            self.exhausted_at = None;
        }
        let timed_out = if opening_audible {
            self.opening_exhausted && elapsed >= STREAM_FINISH_TIMEOUT
        } else {
            elapsed >= STREAM_START_TIMEOUT
        };
        if !timed_out {
            return;
        }
        if let Some(cancel) = self.stream_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.opening_playable = false;
        self.opening_exhausted = false;
        self.scrub = None;
        if self.next_stream.is_some() {

            self.launch_pending();
            return;
        }
        self.loading_track = None;
        self.load_started = None;
        self.queue_token = self.queue_token.wrapping_add(1);
        self.playlist_token = self.playlist_token.wrapping_add(1);
        if let Some(audio) = &mut self.audio {
            audio.clear();
        }
        self.vm.apply(MusicAction::SetPlaying { playing: false });
        self.notice = Some("La canción tardó demasiado en cargar. Probá de nuevo.".into());
        self.persist();
    }

    fn retry_stalled_stream(&mut self) -> bool {
        if self.stream_retries >= STREAM_MAX_RETRIES {
            return false;
        }
        let Some(id) = self.loading_track.as_deref() else {
            return false;
        };
        let Some(track) = self
            .vm
            .current()
            .filter(|track| track.video_id == id)
            .cloned()
        else {
            return false;
        };
        self.stream_retries += 1;
        self.exhausted_at = None;
        if let Some(cancel) = self.stream_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.next_stream = Some((track, self.queue_token));
        self.launch_pending();
        true
    }

    fn poll_transport(&mut self, dt: f64) {
        if let Some(audio) = &self.audio {
            if audio.ended() && self.vm.playing() {
                if self.opening_playable {
                    self.opening_exhausted = true;
                    let position = audio.duration();
                    self.vm.apply(MusicAction::Position {
                        position,
                        duration: 0.,
                    });
                } else {
                    self.skip(false, true);
                }
            } else if audio.is_playing() {
                let position = audio.position();
                let duration = if self.opening_playable || audio.duration() <= 0. {
                    self.vm.duration()
                } else {
                    audio.duration()
                };
                self.record_listening(position);
                self.vm.apply(MusicAction::Position { position, duration });
            }
        } else if self.vm.playing() && dt.is_finite() && dt > 0.0 {

            let duration = self.vm.duration();
            let position = self.vm.position() + dt;
            let ended = duration > 0.0 && position >= duration - 0.25;
            self.record_listening(position);
            self.vm.apply(MusicAction::Position {
                position,
                duration: 0.0,
            });
            if ended {
                self.skip(false, true);
            }
        }
        if self.vm.playing() && self.last_save.elapsed().as_secs() >= 5 {
            self.persist();
        }
    }
    fn persist(&mut self) {
        if let Some(t) = self.vm.current() {

            storage::save_last(t, 0.0, self.vm.playing());
            self.last_save = Instant::now();
        }
    }

    pub fn menu_track(&self) -> Option<&Track> {
        self.menu_track.as_ref()
    }

    pub fn view_state(&self, replay_active: bool) -> MusicViewState<'_> {
        let state = self.vm.state();
        let tracks: &[Track] = match state.view {
            View::Home => self.home_tracks.as_slice(),
            View::Search => state
                .search
                .as_ref()
                .map(|search| search.songs.as_slice())
                .unwrap_or(&[]),
            View::Album | View::Artist | View::Playlist => self
                .browse
                .as_ref()
                .map(|browse| browse.tracks.as_slice())
                .unwrap_or(&[]),
            View::Library => match self.library_source {
                LibrarySource::All => &[],
                LibrarySource::Playlist(index) => self
                    .library
                    .get(index)
                    .map(|playlist| playlist.tracks.as_slice())
                    .unwrap_or(&[]),
                LibrarySource::Liked => state.liked.as_slice(),
            },
            View::Queue | View::Lyrics => self.vm.order(),
        };
        let sections: &[MediaSection] = match state.view {
            View::Home => state
                .home
                .as_ref()
                .map(|home| home.sections.as_slice())
                .unwrap_or(&[]),
            View::Album | View::Artist | View::Playlist => self
                .browse
                .as_ref()
                .map(|browse| browse.sections.as_slice())
                .unwrap_or(&[]),
            _ => &[],
        };
        let (title, section) = match state.view {
            View::Home => (self.greeting, ""),
            View::Search => ("Buscar", "Resultados"),
            View::Album | View::Artist | View::Playlist => (
                self.browse
                    .as_ref()
                    .map(|browse| browse.title.as_str())
                    .unwrap_or("Panda Music"),
                "Canciones",
            ),
            View::Library => ("Biblioteca", "Tu música guardada"),
            View::Queue => ("Cola", "A continuación"),
            View::Lyrics => ("Letras", ""),
        };
        let liked = state.current.as_ref().is_some_and(|track| {
            state
                .liked
                .iter()
                .any(|item| item.video_id == track.video_id)
        });
        MusicViewState {
            visible: self.visible,
            open: self.open && !self.mini,
            replay_active,
            mini: self.mini,
            view: state.view,
            query: &self.query,
            focus: self.focus,
            tracks,
            queue: self.vm.queue(),
            sections,
            has_home: state.home.is_some(),
            home_error: &state.home_error,
            recent: &state.recent,
            similar: &state.similar,
            shelves: &self.shelves,
            shelf_hover: &self.shelf_hover,
            title,
            section,
            loading: match state.view {
                View::Home => self.home_pending,
                View::Search => state.search_loading,
                View::Album | View::Artist | View::Playlist => self.browse_pending,
                _ => false,
            },
            error: match state.view {
                View::Home | View::Search | View::Album | View::Artist | View::Playlist => {
                    self.error.as_deref()
                }
                View::Library | View::Queue | View::Lyrics => None,
            },
            current: self.vm.current(),
            playing: self.vm.playing(),
            buffering: self.loading_track.is_some()
                && (!self.opening_playable || self.opening_exhausted),
            position: self.scrub.unwrap_or_else(|| self.vm.position()),
            duration: self.vm.duration(),
            volume: self.vm.volume() / 100.0,
            liked,
            liked_tracks: &state.liked,
            lyrics: &state.lyrics,
            lyrics_loading: state.lyrics_loading,
            lyrics_error: &state.lyrics_error,
            active_lyric: self.vm.active_lyric(),
            lyric_layout: &self.lyric_layout,
            notice: self.notice.as_deref().or_else(|| self.vm.notice()),
            scroll: self.scroll,
            search_results: state.search.as_ref(),
            search_rows: &self.search_rows,
            listened_seconds: state.stats.listened_seconds,
            played_tracks: state.stats.played_tracks,
            shuffle: state.shuffle,
            repeat: state.repeat,
            search_tab: state.search_tab,
            searches: &self.searches,
            full_open: self.vm.full_open(),
            full_phase: self.full_phase,
            nav_phase: self.nav_phase,
            sheet_phase: self.sheet_phase,
            sheet_scroll: self.sheet_scroll,
            scale: self.vm.scale(),
            menu_track: self.menu_track.as_ref(),
            library: &self.library,
            menu_playlist: self.menu_playlist,
            library_overview: state.view == View::Library
                && matches!(self.library_source, LibrarySource::All),
            sheet: &state.sheet,
            dialog: self.dialog.as_ref(),
            dialog_text: &self.dialog_text,
            order_pos: state.order_pos,
            queue_drag: self.queue_drag_from.map(|from| (from, None)),
        }
    }

    pub(crate) fn dismiss_action(&self) -> MusicUiAction {
        if self.mini {
            MusicUiAction::Close
        } else if self.dialog_open() {
            MusicUiAction::CancelDialog
        } else if self.menu_track.is_some() {
            MusicUiAction::CloseTrackMenu
        } else if self.vm.state().sheet.open {
            MusicUiAction::CloseSimilar
        } else if self.vm.full_open() {
            MusicUiAction::CloseFull
        } else if !self.vm.state().history.is_empty()
            || (self.vm.state().view == View::Library
                && !matches!(self.library_source, LibrarySource::All))
        {
            MusicUiAction::Back
        } else {
            MusicUiAction::Close
        }
    }

    fn back(&mut self) {
        if self.vm.state().view == View::Library
            && !matches!(self.library_source, LibrarySource::All)
        {
            self.library_source = LibrarySource::All;
        } else if let Some(view) = self.vm.state_mut().history.pop() {
            self.vm.state_mut().view = view;
        } else {
            return;
        }
        self.reset_scroll();
    }

    fn run_search(&mut self, term: &str) {
        let term = term.trim();
        if term.is_empty() {
            return;
        }
        self.query = term.to_string();
        self.query_changed_at = None;
        self.search();
        self.searches
            .retain(|item| !item.eq_ignore_ascii_case(term));
        self.searches.insert(0, term.to_string());
        self.searches.truncate(8);
        storage::save_searches(&self.searches);
    }

    fn load_lyrics(&mut self, force: bool) {
        self.vm.state_mut().lyrics_error.clear();
        self.vm.state_mut().lyrics.clear();
        self.vm.state_mut().active_lyric = 0;
        self.followed_lyric = None;
        self.vm.state_mut().lyrics_loading = self.vm.current().is_some();
        if let Some(track) = self.vm.current().cloned() {
            if !force {
                if let Some((_, r)) = self
                    .lyric_cache
                    .iter()
                    .find(|(id, _)| id == &track.video_id)
                {
                    self.vm.apply(MusicAction::SetLyrics {
                        cues: r.cues.clone(),
                        instrumental: r.instrumental,
                    });
                    return;
                }
            }
            if self.lyric_pending.insert(track.video_id.clone()) {
                self.spawn(Job::Lyrics(track));
            }
        }
    }

    fn save_library(&mut self) {
        storage::save_library(&self.library);
    }

    fn open_new_playlist(&mut self, track: Option<Track>) {
        self.menu_track = None;
        self.dialog_text = format!("Lista {}", self.library.len() + 1);
        self.dialog = Some(MusicDialog::NewPlaylist { track });
        self.focus = MusicFocus::Dialog;
    }

    fn create_playlist(&mut self, name: &str, track: Option<Track>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let tracks = track.into_iter().collect();
        self.library.push(LibraryPlaylist {
            name: name.to_string(),
            tracks,
        });
        self.library_source = LibrarySource::Playlist(self.library.len() - 1);
        self.save_library();
    }

    fn save_to_playlist(&mut self, index: usize, track: Track) {
        let Some(playlist) = self.library.get_mut(index) else {
            return;
        };
        if !playlist
            .tracks
            .iter()
            .any(|item| item.video_id == track.video_id)
        {
            playlist.tracks.push(track);
            self.save_library();
        }
    }

    fn rename_playlist(&mut self, index: usize, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(playlist) = self.library.get_mut(index) {
            playlist.name = name.to_string();
            self.save_library();
        }
    }

    fn delete_playlist(&mut self, index: usize) {
        if index >= self.library.len() {
            return;
        }
        self.library.remove(index);
        self.library_source = match self.library_source {
            LibrarySource::Playlist(active) if active == index => LibrarySource::All,
            LibrarySource::Playlist(active) if active > index => {
                LibrarySource::Playlist(active - 1)
            }
            other => other,
        };
        self.save_library();
    }

    fn remove_from_playlist(&mut self, index: usize, track: &Track) {
        let Some(playlist) = self.library.get_mut(index) else {
            return;
        };
        playlist
            .tracks
            .retain(|item| item.video_id != track.video_id);
        self.save_library();
    }

    fn confirm_dialog(&mut self, dialog: MusicDialog) {
        match dialog {
            MusicDialog::NewPlaylist { track } => {
                let name = if self.dialog_text.trim().is_empty() {
                    format!("Lista {}", self.library.len() + 1)
                } else {
                    self.dialog_text.clone()
                };
                self.create_playlist(&name, track);
            }
            MusicDialog::Rename { index } => {
                let name = self.dialog_text.clone();
                self.rename_playlist(index, &name);
            }
            MusicDialog::Spotify => {
                let url = self.dialog_text.trim().to_string();
                if !url.is_empty() {
                    self.spawn(Job::ImportSpotify(url));
                    self.notice = Some("Importando lista de Spotify…".to_string());
                }
            }
            MusicDialog::Delete { index } => self.delete_playlist(index),
            MusicDialog::ChoosePlaylist { .. } => {}
        }
    }

    fn open_playlist(&mut self, index: usize) {
        if index >= self.library.len() {
            return;
        }
        self.library_source = LibrarySource::Playlist(index);
        self.reset_scroll();
        self.vm.apply(MusicAction::PushView {
            view: View::Library,
        });
    }

    fn open_liked(&mut self) {
        self.library_source = LibrarySource::Liked;
        self.reset_scroll();
        self.vm.apply(MusicAction::PushView {
            view: View::Library,
        });
    }

    fn load_radio(&mut self) {
        let seed = self
            .vm
            .current()
            .cloned()
            .or_else(|| self.vm.state().recent.first().cloned());
        match seed {
            Some(track) => self.open_similar(track, false),
            None => {
                self.notice = Some(
                    "Reproduce una canción primero para crear una cola de similares.".to_string(),
                );
            }
        }
    }

    fn open_similar(&mut self, seed: Track, force: bool) {
        self.menu_track = None;
        let sheet = &self.vm.state().sheet;
        let same = sheet
            .seed
            .as_ref()
            .is_some_and(|item| item.video_id == seed.video_id);
        if same && !force && !sheet.tracks.is_empty() && !sheet.loading {
            self.vm.state_mut().sheet.open = true;
            return;
        }
        self.scroll_similar_to(0.);
        if !force {
            let cached = self.similar_cache.get(&seed.video_id).cloned();
            if let Some((tracks, basis, at)) = cached {
                if at.elapsed() < std::time::Duration::from_secs(600) {
                    let sheet = &mut self.vm.state_mut().sheet;
                    sheet.open = true;
                    sheet.seed = Some(seed);
                    sheet.tracks = tracks;
                    sheet.basis = basis;
                    sheet.error.clear();
                    sheet.loading = false;
                    return;
                }
                self.similar_cache.remove(&seed.video_id);
            }
        }
        {
            let sheet = &mut self.vm.state_mut().sheet;
            sheet.open = true;
            sheet.seed = Some(seed.clone());
            sheet.tracks.clear();
            sheet.error.clear();
            sheet.basis.clear();
            sheet.loading = true;
        }
        let seen = self
            .vm
            .order()
            .iter()
            .map(|track| track.video_id.clone())
            .collect();
        self.spawn(Job::Similar { seed, force, seen });
    }

    fn play_similar(&mut self) {
        let sheet = self.vm.state().sheet.clone();
        let Some(seed) = sheet.seed else {
            return;
        };
        if sheet.tracks.is_empty() {
            return;
        }
        let mut all = vec![seed];
        all.extend(sheet.tracks);
        self.reset_scroll();
        self.vm.apply(MusicAction::PlayContext {
            tracks: all,
            index: 0,
        });
        self.start_current();
    }

    fn reindex_search(&mut self) {
        let s = self.vm.state();
        if let Some(results) = &s.search {
            search_rows::build(
                &mut self.search_rows,
                results,
                s.search_tab,
                &self.last_search_query,
            );
        } else {
            self.search_rows.clear();
        }
    }
    fn search(&mut self) {
        let term = self.query.trim().to_string();
        if term.is_empty() {
            self.vm.state_mut().search = None;
            self.search_rows.clear();
            self.last_search_query.clear();
            self.error = None;
            self.reset_scroll();
            return;
        }
        if self.search_pending {
            return;
        }
        self.search_pending = true;
        self.vm.state_mut().search_term = term.clone();
        self.error = None;
        self.last_search_query = term.clone();
        self.vm.apply(MusicAction::SetView { view: View::Search });
        self.vm.state_mut().search_loading = true;
        self.spawn(Job::Search(term));
    }

    fn open_view(&mut self, view: View) {
        self.vm.apply(MusicAction::CloseFull);
        if view == View::Library {
            self.library_source = LibrarySource::All;
        }
        self.vm.apply(MusicAction::SetView { view });
        self.reset_scroll();
        if view == View::Home {
            self.request_home(false);
        } else if view == View::Lyrics {
            self.vm.state_mut().lyrics_on = true;
            self.load_lyrics(false);
        }
    }

    fn request_playlist(&mut self, id: String) {
        self.playlist_token = self.playlist_token.wrapping_add(1);
        self.spawn(Job::Playlist(self.playlist_token, id));
    }

    fn play_smart_track(&mut self, track: Track) {
        if self
            .vm
            .current()
            .is_some_and(|current| current.video_id == track.video_id)
        {
            self.toggle_play();
        } else {
            self.vm.apply(MusicAction::PlaySmartTrack { track });
            self.start_current();
        }
    }

    fn home_media_item(&self, section: usize, item: usize) -> Option<MediaItem> {
        let state = self.view_state(false);
        state
            .similar
            .iter()
            .take(3)
            .chain(state.sections.iter().take(10))
            .filter(|section| !section.items.is_empty())
            .nth(section)?
            .items
            .get(item)
            .cloned()
    }

    fn home_track(&self, section: usize, item: usize) -> Option<Track> {
        match self.home_media_item(section, item)? {
            MediaItem::Track { track } => Some(track),
            _ => None,
        }
    }

    fn open_home_item(&mut self, section: usize, item: usize) {
        if let Some(item) = self.home_media_item(section, item) {
            self.open_media_item(item);
        }
    }

    fn open_section_item(&mut self, section: usize, item: usize) {
        let item = self
            .view_state(false)
            .sections
            .get(section)
            .and_then(|section| section.items.get(item))
            .cloned();
        if let Some(item) = item {
            self.open_media_item(item);
        }
    }

    fn open_media_item(&mut self, item: MediaItem) {
        match item {
            MediaItem::Track { track } => self.play_track(track),
            MediaItem::Album { album } => self.open_browse(&album.browse_id),
            MediaItem::Artist { artist } => self.open_browse(&artist.browse_id),
            MediaItem::Playlist { playlist } => {
                if let Some(browse_id) = playlist.browse_id {
                    self.open_browse(&browse_id);
                } else if let Some(playlist_id) = playlist.playlist_id {
                    self.request_playlist(playlist_id);
                } else {
                    self.open_view(View::Search);
                }
            }
        }
    }

    fn open_search_item(&mut self, item: search_rows::Item) {
        match item {
            search_rows::Item::Song(index) => self.play_index(index),
            search_rows::Item::Artist(index) => {
                let browse_id = self
                    .vm
                    .state()
                    .search
                    .as_ref()
                    .and_then(|search| search.artists.get(index))
                    .map(|artist| artist.browse_id.clone());
                if let Some(browse_id) = browse_id {
                    self.open_browse(&browse_id);
                }
            }
            search_rows::Item::Album(index) => {
                let browse_id = self
                    .vm
                    .state()
                    .search
                    .as_ref()
                    .and_then(|search| search.albums.get(index))
                    .map(|album| album.browse_id.clone());
                if let Some(browse_id) = browse_id {
                    self.open_browse(&browse_id);
                }
            }
            search_rows::Item::List(index) => {
                let ids = self
                    .vm
                    .state()
                    .search
                    .as_ref()
                    .and_then(|search| search.playlists.get(index))
                    .map(|playlist| (playlist.browse_id.clone(), playlist.playlist_id.clone()));
                if let Some((browse_id, playlist_id)) = ids {
                    if let Some(browse_id) = browse_id {
                        self.open_browse(&browse_id);
                    } else if let Some(playlist_id) = playlist_id {
                        self.request_playlist(playlist_id);
                    }
                }
            }
        }
    }

    fn play_index(&mut self, index: usize) {
        if self.vm.state().view == View::Queue {
            if index >= self.vm.order().len() {
                return;
            }
            if index == self.vm.order_pos() {
                self.toggle_play();
            } else {
                self.vm.apply(MusicAction::QueueJump { index });
                self.start_current();
            }
            return;
        }
        let tracks: Vec<Track> = self.view_state(false).tracks.to_vec();
        if tracks.is_empty() {
            return;
        }
        self.reset_scroll();
        self.vm.apply(MusicAction::PlayContext { tracks, index });
        self.start_current();
    }

    fn play_track(&mut self, track: Track) {
        if let Some(index) = self
            .view_state(false)
            .tracks
            .iter()
            .position(|item| item.video_id == track.video_id)
        {
            self.play_index(index);
            return;
        }
        self.reset_scroll();
        self.vm.apply(MusicAction::PlayContext {
            tracks: vec![track],
            index: 0,
        });
        self.start_current();
    }

    fn open_browse(&mut self, browse_id: &str) {
        let view = match browse_kind(browse_id) {
            CatalogBrowseKind::Album => View::Album,
            CatalogBrowseKind::Artist => View::Artist,
            CatalogBrowseKind::Playlist | CatalogBrowseKind::Unknown => View::Playlist,
            CatalogBrowseKind::Home => View::Home,
        };
        self.error = None;
        self.last_browse_id = Some(browse_id.to_string());
        self.browse_pending = true;
        self.browse = None;
        self.reset_scroll();
        self.vm.apply(MusicAction::PushView { view });
        if view == View::Home {
            self.request_home(false);
        } else {
            self.spawn(Job::Browse(browse_id.to_string()));
        }
    }

    fn retry(&mut self) {
        self.error = None;
        match self.vm.state().view {
            View::Home => self.request_home(false),
            View::Search => self.search(),
            View::Album | View::Artist | View::Playlist => {
                if let Some(browse_id) = self.last_browse_id.clone() {
                    self.open_browse(&browse_id);
                }
            }
            _ => {}
        }
    }

    fn toggle_play(&mut self) {
        if self.loading_track.is_some()
            && self.opening_playable
            && !self.opening_exhausted
            && self
                .audio
                .as_ref()
                .is_some_and(|audio| audio.ended() || audio.position() + 0.05 >= audio.duration())
        {
            self.opening_exhausted = true;
        }
        if self.loading_track.is_some() && (!self.opening_playable || self.opening_exhausted) {

            let playing = !self.vm.playing();
            self.vm.apply(MusicAction::SetPlaying { playing });
            self.persist();
            return;
        }
        if self.vm.current().is_none() {
            if !self.vm.state().recent.is_empty() {
                let tracks = self.vm.state().recent.clone();
                self.vm.apply(MusicAction::PlayContext { tracks, index: 0 });
                self.start_current();
            }
            return;
        }
        if self.vm.playing() {
            if let Some(audio) = &mut self.audio {
                if let Err(error) = audio.pause() {
                    self.notice = Some(error);
                    return;
                }
            }
            self.vm.apply(MusicAction::SetPlaying { playing: false });
            storage::save_stats(&self.vm.state().stats);
            self.persist();
            return;
        }
        if self.audio.as_ref().is_some_and(|audio| audio.is_paused()) {
            if let Some(audio) = &mut self.audio {
                if let Err(error) = audio.resume() {
                    self.notice = Some(error);
                    return;
                }
            }
            self.vm.apply(MusicAction::SetPlaying { playing: true });
            self.persist();
            return;
        }
        self.load_stream(false);
    }

    fn skip(&mut self, previous: bool, auto: bool) {
        if previous && self.vm.position() > 3. {
            self.apply(MusicUiAction::Seek(0.));
            return;
        }
        if auto
            && self.vm.state().repeat == super::types::RepeatMode::One
            && self.vm.current().is_some()
        {
            self.vm.apply(MusicAction::Next { auto: true });
            if let Some(a) = &mut self.audio {
                if let Err(e) = a.restart() {
                    self.notice = Some(e);
                }
            }
            return;
        }
        if previous {
            self.vm.apply(MusicAction::Prev);
        } else {
            if self
                .next_lock
                .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(700))
            {
                return;
            }
            self.next_lock = Some(Instant::now());
            self.vm.apply(MusicAction::Next { auto });
        }
        if self.vm.playing() {
            self.start_current();
        } else {
            self.stop_stream();
            self.persist();
        }
    }

    fn record_listening(&mut self, position: f64) {
        let delta = position - self.last_stat_position;
        self.last_stat_position = position;
        if !self.vm.playing() || delta <= 0.0 || delta > 3.0 {
            return;
        }
        let before = self.vm.state().stats.listened_seconds;
        let after = {
            let stats = &mut self.vm.state_mut().stats;
            stats.listened_seconds += delta;
            stats.listened_seconds
        };
        if (before / 10.).floor() < (after / 10.).floor() {

            self.vm.state_mut().stats.updated_at = storage::now_ms() as f64;
            storage::save_stats(&self.vm.state().stats);
        }
    }

    fn record_track_start(&mut self, track: &Track) {
        self.last_stat_position = 0.0;
        {
            let stats = &mut self.vm.state_mut().stats;
            stats.played_tracks += 1;
            let artist = track.artist.trim().to_lowercase();
            if !artist.is_empty() {
                let entry = stats.artist_plays.entry(artist).or_insert(0);
                *entry += 1;
            }
            stats.updated_at = storage::now_ms() as f64;
            if stats.artist_plays.len() > 40 {
                let mut ranking: Vec<_> = std::mem::take(&mut stats.artist_plays)
                    .into_iter()
                    .collect();
                ranking.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                ranking.truncate(40);
                stats.artist_plays.extend(ranking);
            }
        }
        storage::save_stats(&self.vm.state().stats);
    }

    fn start_current(&mut self) {
        self.load_stream(true);
    }
    fn load_stream(&mut self, new_selection: bool) {
        let Some(track) = self.vm.current().cloned() else {
            self.notice = Some("No hay ninguna canción seleccionada".to_string());
            return;
        };
        let start = self.vm.position();
        self.vm.apply(MusicAction::SetPlaying { playing: true });
        if new_selection {
            self.record_track_start(&track);
            let recent = &mut self.vm.state_mut().recent;
            recent.retain(|t| t.video_id != track.video_id);
            recent.insert(0, track.clone());
            recent.truncate(30);
            storage::save_recent(recent);
        }
        self.persist();
        self.vm.apply(MusicAction::Position {
            position: start,
            duration: track.duration.unwrap_or(0.0),
        });
        if self.audio.is_none() && self.audio_error.is_none() {
            self.audio = match NativeAudio::new() {
                Ok(audio) => Some(audio),
                Err(error) => {
                    self.audio_error = Some(error.clone());
                    self.notice = Some(error);
                    None
                }
            };
        }
        if let Some(audio) = &mut self.audio {
            audio.set_volume(self.vm.volume() / 100.0);
        }

        self.queue_token = self.queue_token.wrapping_add(1);
        let token = self.queue_token;
        self.playlist_token = self.playlist_token.wrapping_add(1);
        if let Some(audio) = &mut self.audio {
            audio.clear();
        }
        self.opening_playable = false;
        self.opening_exhausted = false;
        self.exhausted_at = None;
        self.stream_retries = 0;
        self.scrub = None;
        if self.vm.state().lyrics_on || self.vm.state().view == View::Lyrics {
            self.load_lyrics(false);
        } else {
            self.vm.state_mut().lyrics.clear();
            self.vm.state_mut().active_lyric = 0;
        }
        self.loading_track = Some(track.video_id.clone());
        self.next_stream = Some((track, token));

        if let Some(cancel) = self.stream_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.launch_pending();
    }
    fn launch_pending(&mut self) {
        if let Some((track, token)) = self.next_stream.take() {
            self.stream_generation = self.stream_generation.wrapping_add(1);
            self.load_started = Some(Instant::now());
            let cancel = Arc::new(AtomicBool::new(false));
            self.stream_cancel = Some(cancel.clone());
            self.spawn(Job::Stream {
                track,
                token,
                cancel,
                generation: self.stream_generation,
            });
        }
    }
    fn stop_stream(&mut self) {
        self.queue_token = self.queue_token.wrapping_add(1);
        self.playlist_token = self.playlist_token.wrapping_add(1);
        self.next_stream = None;
        self.loading_track = None;
        self.load_started = None;
        self.exhausted_at = None;
        self.stream_retries = 0;
        self.opening_playable = false;
        self.opening_exhausted = false;
        self.scrub = None;

        if let Some(c) = self.stream_cancel.take() {
            c.store(true, Ordering::Relaxed);
        }
        if let Some(audio) = &mut self.audio {
            audio.clear();
        }
    }

    fn finish(&mut self, done: Done) {
        match done {
            Done::Home(result) => {
                self.home_pending = false;
                self.vm.state_mut().home_loading = false;
                match result {
                    Ok(home) => {
                        self.home_tracks = flatten_browse(&home);
                        self.vm.state_mut().home = Some(home);
                        self.vm.state_mut().home_error.clear();
                        self.error = None;
                        self.reset_scroll();
                    }
                    Err(error) => {
                        self.vm.state_mut().home_error =
                            "No se pudieron cargar las recomendaciones. Comprueba tu conexión."
                                .into();
                        self.error = Some(error.clone());
                        self.notice = Some(error);
                    }
                }
                let state = self.vm.state();
                let mut candidates: Vec<_> = state.recent.iter().chain(&state.liked).collect();

                candidates.sort_by_cached_key(|t| {
                    std::cmp::Reverse(
                        state
                            .stats
                            .artist_plays
                            .get(&t.artist.to_lowercase())
                            .copied()
                            .unwrap_or(0),
                    )
                });
                let mut artists = HashSet::new();
                let seeds: Vec<_> = candidates
                    .iter()
                    .copied()
                    .filter(|t| {
                        artists.insert(if t.artist.is_empty() {
                            t.video_id.to_lowercase()
                        } else {
                            t.artist.to_lowercase()
                        })
                    })
                    .take(3)
                    .cloned()
                    .collect();
                if !seeds.is_empty() {
                    self.spawn(Job::HomeRadio(
                        self.home_generation,
                        seeds,
                        candidates.iter().map(|t| t.video_id.clone()).collect(),
                    ));
                }
            }
            Done::HomeRadio(gen, sections) => {
                if gen == self.home_generation {
                    self.vm.state_mut().similar = sections;
                }
            }
            Done::Search(term, result) => {
                self.search_pending = false;
                self.vm.state_mut().search_loading = false;
                if term != self.query.trim() {

                    if self.vm.state().view == View::Search && self.query_changed_at.is_none() {
                        self.search();
                    }
                    return;
                }
                match result {
                    Ok(search) => {
                        self.vm.state_mut().search = Some(search);
                        self.reindex_search();
                        self.error = None;
                        self.reset_scroll();
                    }
                    Err(error) => {
                        self.error = Some(error.clone());
                        self.notice = Some(error);
                    }
                }
            }
            Done::Playlist(token, result) => {
                if token != self.playlist_token {
                    return;
                }
                match result {
                    Ok(tracks) if !tracks.is_empty() => {
                        self.vm.state_mut().shuffle = false;
                        storage::save_bool(storage::BoolKey::Shuffle, false);
                        self.vm.apply(MusicAction::PlayContext { tracks, index: 0 });
                        self.start_current();
                    }
                    Err(e) => self.notice = Some(e),
                    _ => {}
                }
            }
            Done::Browse(result) => {
                self.browse_pending = false;
                match result {
                    Ok(browse) => {
                        self.browse = Some(browse);
                        self.error = None;
                        self.reset_scroll();
                    }
                    Err(error) => {
                        self.error = Some(error.clone());
                        self.notice = Some(error);
                    }
                }
            }
            Done::Duration {
                video_id,
                token,
                duration,
            } => {
                if token == self.queue_token
                    && self
                        .vm
                        .current()
                        .is_some_and(|track| track.video_id.as_str() == video_id.as_str())
                {
                    self.vm
                        .apply(MusicAction::SetDuration { video_id, duration });
                    self.persist();
                }
            }
            Done::Opening(token, file) => {

                let current_dur = self.audio.as_ref().map(|a| a.duration()).unwrap_or(0.0);
                let longer = file.duration > current_dur + 1.0;
                let can_accept = !self.opening_playable || self.opening_exhausted || longer;
                if token == self.queue_token
                    && self.loading_track.is_some()
                    && can_accept
                    && self.vm.position() + 0.25 < file.duration
                {
                    self.opening_exhausted = false;
                    self.exhausted_at = None;
                    if let Some(a) = &mut self.audio {
                        self.opening_playable =
                            a.play(file, self.vm.position(), self.vm.playing()).is_ok();
                    }
                }
            }
            Done::Stream {
                track,
                token,
                generation,
                result,
            } => {
                if generation != self.stream_generation {

                    return;
                }
                self.stream_cancel = None;
                if self.next_stream.is_some() {
                    self.launch_pending();
                } else {
                    self.load_started = None;
                }
                if token != self.queue_token {
                    return;
                }
                if self.loading_track.as_deref() == Some(track.video_id.as_str()) {
                    self.loading_track = None;
                }
                self.load_started = None;
                let opening_exhausted = self.opening_exhausted;
                let position = if self.opening_playable {
                    self.audio.as_ref().map_or(self.vm.position(), |a| {
                        if opening_exhausted || a.ended() {
                            a.duration()
                        } else {
                            a.position()
                        }
                    })
                } else {
                    self.vm.position()
                };
                self.opening_playable = false;
                self.opening_exhausted = false;
                if let Ok(file) = &result {
                    self.vm.apply(MusicAction::SetDuration {
                        video_id: track.video_id.clone(),
                        duration: file.duration,
                    });
                }
                match result {
                    Ok(file) => match &mut self.audio {
                        Some(audio) => {
                            if let Err(error) = audio.play(file, position, self.vm.playing()) {
                                self.vm.apply(MusicAction::SetPlaying { playing: false });
                                self.notice = Some(error);
                                self.persist();
                                return;
                            }
                        }

                        None => {}
                    },
                    Err(error) => {
                        if let Some(a) = &mut self.audio {
                            a.clear();
                        }

                        self.vm.apply(MusicAction::SetPlaying { playing: false });
                        let msg = error.clone();
                        let lower = error.to_ascii_lowercase();
                        let is_stale = lower.contains("no generó audio") || lower.contains("http 403") || lower.contains("no se pudo obtener");
                        if is_stale {
                            super::media_file::remove_cached(&track.video_id);
                            if self.stream_retries < 2 {
                                self.stream_retries += 1;
                                self.notice = Some("Reintentando...".to_string());
                                self.load_stream(false);
                                return;
                            }
                        }
                        self.notice = Some(msg);
                        self.persist();
                        return;
                    }
                }
                let related_token = self.queue_token;
                if let Some((cached, at)) = self.radio_cache.get(&track.video_id) {
                    if at.elapsed() < RADIO_TTL && !cached.is_empty() {
                        self.vm.apply(MusicAction::AddRelated {
                            tracks: cached.clone(),
                        });
                    } else {
                        self.radio_cache.remove(&track.video_id);
                        self.spawn(Job::Related {
                            track,
                            token: related_token,
                        });
                    }
                } else {
                    self.spawn(Job::Related {
                        track,
                        token: related_token,
                    });
                }
            }
            Done::Lyrics(id, result) => {
                self.lyric_pending.remove(&id);
                if let Ok(ref r) = result {
                    self.lyric_cache.retain(|(k, _)| k != &id);
                    self.lyric_cache.push_front((id.clone(), r.clone()));
                    self.lyric_cache.truncate(24);
                }
                if self.vm.current().is_some_and(|t| t.video_id == id) {
                    match result {
                        Ok(r) => self.vm.apply(MusicAction::SetLyrics {
                            cues: r.cues,
                            instrumental: r.instrumental,
                        }),
                        Err(_) => {
                            self.vm.state_mut().lyrics_loading = false;
                            self.vm.state_mut().lyrics_error =
                                "No se pudieron cargar las letras.".into();
                        }
                    }
                }
            }
            Done::Related {
                video_id,
                token,
                result,
            } => {
                if token != self.queue_token {
                    return;
                }
                if let Ok(tracks) = result {
                    self.radio_cache
                        .insert(video_id, (tracks.clone(), Instant::now()));
                    if self.radio_cache.len() > RADIO_CACHE_MAX {
                        let oldest = self
                            .radio_cache
                            .iter()
                            .min_by_key(|(_, (_, at))| *at)
                            .map(|(id, _)| id.clone());
                        if let Some(id) = oldest {
                            self.radio_cache.remove(&id);
                        }
                    }
                    self.vm.apply(MusicAction::AddRelated { tracks });
                }
            }
            Done::Similar { seed, result } => {
                let sheet = &mut self.vm.state_mut().sheet;
                if !sheet
                    .seed
                    .as_ref()
                    .is_some_and(|s| s.video_id == seed.video_id)
                {
                    return;
                }
                sheet.loading = false;
                match result {
                    Ok((tracks, basis)) => {
                        if !tracks.is_empty() {
                            self.similar_cache.insert(
                                seed.video_id.clone(),
                                (tracks.clone(), basis.clone(), Instant::now()),
                            );

                            if self.similar_cache.len() > RADIO_CACHE_MAX {
                                let oldest = self
                                    .similar_cache
                                    .iter()
                                    .min_by_key(|(_, (_, _, at))| *at)
                                    .map(|(id, _)| id.clone());
                                if let Some(id) = oldest {
                                    self.similar_cache.remove(&id);
                                }
                            }
                        }
                        sheet.tracks = tracks;
                        sheet.basis = basis;
                        sheet.error.clear();
                    }
                    Err(error) => {
                        let message = error.clone();
                        sheet.error = error;
                        self.notice = Some(message);
                    }
                }
            }
            Done::ImportSpotify(result) => match result {
                Ok((name, tracks)) => {
                    let index = self.library.len();
                    self.library.push(LibraryPlaylist { name, tracks });
                    self.library_source = LibrarySource::Playlist(index);
                    self.save_library();
                }
                Err(error) => {
                    self.notice = Some(error);
                }
            },
        }
    }

    fn spawn(&self, job: Job) {
        let tx = self.tx.clone();
        let stream_loader = self.stream_loader;
        std::thread::spawn(move || {
            let done = match job {
                Job::Home => Done::Home(http::browse("FEmusic_home")),
                Job::HomeRadio(gen, seeds, known) => {

                    let known = &known;
                    let sections: Vec<MediaSection> = std::thread::scope(|scope| {
                        let handles: Vec<_> = seeds
                            .iter()
                            .map(|t| {
                                scope.spawn(move || {
                                    let list = format!("RDAMVM{}", t.video_id);
                                    let radio = http::queue(Some(&t.video_id), Some(&list)).ok()?;
                                    let items: Vec<_> = radio
                                        .into_iter()
                                        .filter(|p| !known.contains(&p.video_id))
                                        .take(12)
                                        .map(|track| MediaItem::Track { track })
                                        .collect();
                                    (items.len() >= 3).then(|| MediaSection {
                                        title: format!("Similar a {}", t.title),
                                        items,
                                    })
                                })
                            })
                            .collect();
                        handles
                            .into_iter()
                            .filter_map(|handle| handle.join().ok().flatten())
                            .collect()
                    });
                    Done::HomeRadio(gen, sections)
                }
                Job::Search(term) => {
                    let result = http::search(&term);
                    Done::Search(term, result)
                }
                Job::Playlist(token, id) => Done::Playlist(token, http::queue(None, Some(&id))),
                Job::Browse(browse_id) => Done::Browse(http::browse(&browse_id)),
                Job::Stream {
                    track,
                    token,
                    cancel,
                    generation,
                } => {
                    let video_id = track.video_id.clone();
                    let expected_duration = track.duration;
                    let mut duration_sent = track
                        .duration
                        .is_some_and(|duration| duration.is_finite() && duration > 0.0);
                    let mut offered = false;
                    let result = stream_loader(
                        &track.video_id,
                        &cancel,
                        &mut |duration| {
                            if !duration_sent
                                && duration.is_finite()
                                && duration > 0.0
                                && !cancel.load(Ordering::Relaxed)
                            {
                                let _ = tx.send(Done::Duration {
                                    video_id: video_id.clone(),
                                    token,
                                    duration,
                                });
                                duration_sent = true;
                            }
                        },
                        &mut |prefix| {
                            if cancel.load(Ordering::Relaxed) {
                                return;
                            }
                            if let Ok(opening) = super::audio::opening_audio(prefix, &cancel) {
                                if opening.duration >= 0.5 {
                                    let _ = tx.send(Done::Opening(token, opening));
                                    offered = true;
                                }
                            }
                        },
                    )

                    .and_then(|file| prepare_expected(file, &cancel, expected_duration));
                    Done::Stream {
                        track,
                        token,
                        generation,
                        result,
                    }
                }
                Job::Lyrics(track) => {
                    let lyrics = http::lyrics(
                        Some(&track.video_id),
                        Some(&track.title),
                        Some(&track.artist),
                        track.album.as_deref(),
                        track.duration,
                    );
                    Done::Lyrics(track.video_id, lyrics)
                }
                Job::Related { track, token } => {
                    let video_id = track.video_id.clone();
                    let playlist_id = format!("RDAMVM{video_id}");
                    Done::Related {
                        video_id,
                        token,
                        result: http::queue(Some(&track.video_id), Some(&playlist_id))
                            .or_else(|_| http::queue(Some(&track.video_id), None)),
                    }
                }
                Job::Similar { seed, force, seen } => {
                    let _ = force;
                    let result = find_similar(&seed, &seen);
                    Done::Similar { seed, result }
                }
                Job::ImportSpotify(url) => {
                    let result = http::spotify_playlist(&url).and_then(|playlist| {
                        let mut seen = HashSet::new();
                        let mut tracks = Vec::new();

                        for batch in playlist.tracks.chunks(IMPORT_PARALLELISM) {
                            let found: Vec<_> = std::thread::scope(|scope| {
                                let handles: Vec<_> = batch
                                    .iter()
                                    .map(|reference| {
                                        scope.spawn(move || {
                                            http::resolve(
                                                &reference.title,
                                                &reference.artist,
                                                reference.duration,
                                            )
                                        })
                                    })
                                    .collect();
                                handles
                                    .into_iter()
                                    .map(|handle| handle.join().unwrap_or(Ok(None)))
                                    .collect()
                            });
                            for item in found {
                                if let Some(track) = item? {
                                    if seen.insert(track.video_id.clone()) {
                                        tracks.push(track);
                                    }
                                }
                            }
                        }
                        if tracks.is_empty() {
                            Err("No se encontraron canciones compatibles en YouTube Music."
                                .to_string())
                        } else {
                            Ok((playlist.name, tracks))
                        }
                    });
                    Done::ImportSpotify(result)
                }
            };
            let _ = tx.send(done);
        });
    }
}

