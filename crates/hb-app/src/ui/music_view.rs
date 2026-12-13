#[path = "music_full.rs"]
mod full;
#[path = "music_home.rs"]
mod home;
pub(crate) fn scroll_limit(v: &MusicViewState) -> f32 {
    match v.view {
        View::Home => home::limit(v),
        View::Lyrics => (v.lyric_layout.height - LIST_H).max(0.),
        View::Search if !v.query.trim().is_empty() => max_scroll(v.search_rows.len(), LIST_H - 28.),
        View::Search => max_discover_scroll(!v.searches.is_empty(), LIST_H),
        _ if v.library_overview => max_library_scroll(v.library.len()),
        _ if !v.sections.is_empty() => max_section_scroll(v.sections, LIST_H),
        _ => max_scroll(v.tracks.len(), LIST_H),
    }
}
use macroquad::prelude::*;

use super::anim;
use super::music_art;
use super::music_window::Frame;
use super::paint::{self, icon};
use super::screens::Canvas;
use super::theme::{self, Palette};
use super::Action;
use crate::content::music::types::{
    LibraryPlaylist, LyricCue, MediaItem, MediaSection, SearchTab, SimilarSheet, Track, View,
};

const PANEL_W: f32 = 360.0;
const PANEL_H: f32 = 520.0;
const SHEET_H: f32 = PANEL_H * 0.72;
const SHEET_BODY_TOP: f32 = 68.;
const SHEET_LIST_H: f32 = SHEET_H - SHEET_BODY_TOP - 12.;
const SHEET_ROW_H: f32 = 44.;
const MINI_W: f32 = 240.0;
const MINI_H: f32 = 178.0;
const PANEL_RADIUS: f32 = 14.0;
const TOP_H: f32 = 44.0;
const SEARCH_H: f32 = 40.0;
const ROW_H: f32 = 56.0;
const NOW_H: f32 = 92.0;
const NAV_H: f32 = 46.0;

pub const LIST_H: f32 = 222.0;
const CARD_W: f32 = 158.0;
const CARD_H: f32 = 88.0;
const CARD_GAP: f32 = 10.0;

fn player_ink() -> Color {
    paint::rgb(13, 19, 21)
}
fn player_surface() -> Color {
    paint::rgb(23, 32, 34)
}
fn player_raised() -> Color {
    paint::rgb(34, 46, 47)
}
fn player_text() -> Color {
    paint::rgb(244, 240, 225)
}
fn player_muted() -> Color {
    paint::rgb(171, 184, 177)
}
fn player_coral() -> Color {
    paint::rgb(239, 135, 103)
}

pub(crate) const GENRES: [(&str, [u8; 3], [u8; 3]); 12] = [
    ("Pop", [0xe8, 0x11, 0x5b], [0x8d, 0x0b, 0x3a]),
    ("Hip hop", [0xba, 0x5d, 0x07], [0x6b, 0x35, 0x04]),
    ("Rock", [0xe1, 0x33, 0x00], [0x7a, 0x1c, 0x00]),
    ("Latino", [0xe1, 0x11, 0x8c], [0x7b, 0x0a, 0x4c]),
    ("Reggaetón", [0x8d, 0x67, 0xab], [0x4a, 0x35, 0x60]),
    ("Electrónica", [0x1e, 0x32, 0x64], [0x0d, 0x17, 0x33]),
    ("Indie", [0x47, 0x7d, 0x95], [0x24, 0x3f, 0x4d]),
    ("R&B", [0xdc, 0x14, 0x8c], [0x6e, 0x0a, 0x46]),
    ("Chill", [0x1e, 0x8a, 0x6b], [0x0e, 0x45, 0x35]),
    ("Entrenar", [0xc9, 0x3a, 0x2b], [0x6a, 0x1d, 0x15]),
    ("Jazz", [0x7d, 0x4b, 0x32], [0x3e, 0x25, 0x19]),
    ("Clásica", [0x5f, 0x7a, 0x8a], [0x2f, 0x3d, 0x45]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicFocus {
    Query,
    List,
    Volume,
    Dialog,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MusicDialog {
    NewPlaylist { track: Option<Track> },
    Rename { index: usize },
    Spotify,
    Delete { index: usize },
    ChoosePlaylist { track: Track },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MusicUiAction {
    ToggleOpen,
    OpenView(View),

    OpenMiniView(View),
    Close,
    FocusQuery,
    Search,
    PlayIndex(usize),

    SmartRecent(usize),
    SmartLiked(usize),
    MenuRecent(usize),
    MenuLiked(usize),
    OpenHomeItem(usize, usize),
    OpenSectionItem(usize, usize),
    HomeTrackMenu(usize, usize),
    SimilarTrack(usize),
    SearchItem(crate::content::music::search_rows::Item),
    MenuCurrent,
    ShelfTrack(usize, usize),
    RecentTrack(usize),
    Retry,
    TogglePlay,
    Next,
    Prev,
    Seek(f32),
    Volume(f32),
    ToggleLyrics,
    ToggleShuffle,
    CycleRepeat,
    Like,
    Mini,
    Maximize,

    Back,

    SearchTab(SearchTab),

    RefreshHome,

    RetryLyrics,

    FollowLyrics,

    SearchRecent(usize),
    SearchGenre(usize),
    RemoveSearch(usize),
    ClearSearches,

    QueueMove {
        from: usize,
        to: usize,
    },
    OpenFull,
    CloseFull,
    SetScale(f64),

    TrackMenuAt(usize),
    SimilarMenuAt(usize),
    CloseTrackMenu,
    QueueMenuTrack,
    RemoveMenuTrackFromPlaylist { playlist: usize },
    OpenMenuTrackAlbum,

    OpenChooseMenuTrack,
    SelectPlaylist(usize),
    OpenNewPlaylist,
    OpenNewPlaylistForDialog,
    OpenRenamePlaylist(usize),
    OpenDeletePlaylist(usize),
    OpenSpotifyImport,
    FocusDialog,
    ConfirmDialog,
    CancelDialog,
    DeletePlaylist(usize),
    OpenPlaylist(usize),
    OpenLiked,

    LoadRadio,
    CurrentSimilar,
    OpenSimilar,
    CloseSimilar,
    PlaySimilar,
    QueueSimilar,
    RefreshSimilar,

    QueueDragStart(usize),
    QueueDrop(usize),
    ClearQueue,
    QueueRemove(usize),
}

pub struct MusicViewState<'a> {
    pub visible: bool,
    pub open: bool,

    pub replay_active: bool,
    pub mini: bool,
    pub view: View,
    pub query: &'a str,
    pub focus: MusicFocus,
    pub tracks: &'a [Track],

    pub queue: &'a [Track],
    pub sections: &'a [MediaSection],
    pub has_home: bool,
    pub home_error: &'a str,
    pub recent: &'a [Track],
    pub similar: &'a [MediaSection],
    pub shelves: &'a [(f32, f32); 14],
    pub shelf_hover: &'a std::cell::Cell<Option<(usize, f32)>>,
    pub title: &'a str,
    pub section: &'a str,
    pub loading: bool,
    pub error: Option<&'a str>,
    pub lyrics: &'a [LyricCue],
    pub lyrics_loading: bool,
    pub lyrics_error: &'a str,
    pub active_lyric: Option<usize>,
    pub lyric_layout: &'a super::lyric_layout::Lyrics,
    pub current: Option<&'a Track>,
    pub playing: bool,

    pub buffering: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub liked: bool,

    pub liked_tracks: &'a [Track],
    pub notice: Option<&'a str>,
    pub scroll: f32,
    pub search_tab: SearchTab,
    pub search_results: Option<&'a crate::content::music::types::SearchResults>,
    pub search_rows: &'a [crate::content::music::search_rows::Row],
    pub listened_seconds: f64,
    pub played_tracks: usize,
    pub shuffle: bool,
    pub repeat: crate::content::music::types::RepeatMode,
    pub searches: &'a [String],
    pub full_open: bool,
    pub full_phase: f32,
    pub nav_phase: f32,
    pub sheet_phase: f32,
    pub sheet_scroll: f32,
    pub scale: f64,
    pub menu_track: Option<&'a Track>,
    pub library: &'a [LibraryPlaylist],
    pub menu_playlist: Option<usize>,

    pub library_overview: bool,
    pub sheet: &'a SimilarSheet,
    pub dialog: Option<&'a MusicDialog>,
    pub dialog_text: &'a str,

    pub order_pos: usize,
    pub queue_drag: Option<(usize, Option<usize>)>,
}

pub fn max_scroll(track_count: usize, list_h: f32) -> f32 {
    (track_count as f32 * ROW_H - list_h).max(0.0)
}

pub fn max_discover_scroll(recent: bool, h: f32) -> f32 {
    ((if recent { 54. } else { 0. }) + 22. + 6. * (CARD_H / 2. + CARD_GAP) - CARD_GAP - h).max(0.)
}

pub fn max_section_scroll(sections: &[MediaSection], list_h: f32) -> f32 {
    let mut height = 0.0;
    for section in sections {
        height += 30.0;
        height += ((section.items.len() + 1) / 2) as f32 * (CARD_H + CARD_GAP);
        height += 8.0;
    }
    (height - list_h).max(0.0)
}

pub fn max_library_scroll(playlists: usize) -> f32 {
    let content = 48.0 + 36.0 + 24.0 + 56.0 + playlists as f32 * 48.0 + 48.0 + 12.0;
    (content - LIST_H).max(0.0)
}

fn screen_rect(f: Frame, r: Rect) -> Rect {
    Rect::new(
        f.x + r.x * f.zoom,
        f.y + r.y * f.zoom,
        r.w * f.zoom,
        r.h * f.zoom,
    )
}

fn reveal(phase: f32, open: bool) -> f32 {
    if anim::reduced() {
        if open {
            1.
        } else {
            0.
        }
    } else {
        1. - (1. - phase).powi(3)
    }
}

pub(crate) fn similar_body(phase: f32, open: bool) -> Rect {
    let y = PANEL_H - SHEET_H * reveal(phase, open) + SHEET_BODY_TOP;
    Rect::new(0., y, PANEL_W, (PANEL_H - y).clamp(0., SHEET_LIST_H))
}
pub(crate) fn similar_scroll_limit(count: usize) -> f32 {
    (count as f32 * SHEET_ROW_H - SHEET_LIST_H).max(0.)
}

pub(super) fn draw(c: &mut Canvas, state: &MusicViewState<'_>, frame: Frame) {
    music_art::poll();
    let p = &theme::get();
    let pointer = c.mouse;
    let start = c.hits.len();
    c.mouse = frame.local(pointer);
    let matrix = Mat4::from_translation(vec3(frame.x, frame.y, 0.))
        * Mat4::from_scale(vec3(frame.zoom, frame.zoom, 1.));
    unsafe {
        macroquad::window::get_internal_gl()
            .quad_gl
            .push_model_matrix(matrix);
    }
    let (w, h) = if state.mini {
        (MINI_W, MINI_H)
    } else {
        (PANEL_W, PANEL_H)
    };
    let r = Rect::new(0., 0., w, h);
    c.hit_blocker(0., 0., w, h);
    let full = reveal(state.full_phase, state.full_open);
    let sheet = reveal(state.sheet_phase, state.sheet.open);
    if full < 1. || state.mini {
        shell(c, 0., 0., w, h, state.mini, p);
    }
    c.hit(
        0.,
        0.,
        w,
        if state.mini { 58. } else { TOP_H },
        Action::MusicGrip {
            frame,
            resize: false,
        },
    );
    if state.mini {
        draw_mini(c, state, 0., 0., p);
    } else {
        if full < 1. {
            let at = c.hits.len();
            draw_panel(c, state, 0., 0., p, frame);
            if state.full_open {
                c.hits.truncate(at);
            }
        }
        if full > 0. {
            let at = c.hits.len();
            c.ui.clip(screen_rect(frame, r));
            full::draw(c, state, p, (1. - full) * r.h * 1.02);
            c.ui.unclip();
            if state.full_open {
                trim_hits(c, at, r);
            } else {
                c.hits.truncate(at);
            }
        }

        let ink = if c.hovered(w - 18., h - 18., 18., 18.) {
            p.ACCENT
        } else {
            p.TEXT_DIM
        };
        for d in [5., 9.] {
            c.ui.line(w - d - 4., h - 4., w - 4., h - d - 4., 1.5, ink);
        }
        c.hit(
            w - 18.,
            h - 18.,
            18.,
            18.,
            Action::MusicGrip {
                frame,
                resize: true,
            },
        );
        if state.sheet.open {
            c.hits.truncate(start + 1);
        }
        if sheet > 0. {
            let at = c.hits.len();
            c.ui.clip(screen_rect(frame, r));
            draw_similar_sheet(c, state, r, p, sheet, frame);
            c.ui.unclip();
            if state.sheet.open {
                trim_hits(c, at, r);
            } else {
                c.hits.truncate(at);
            }
        }
        if let Some(track) = state.menu_track {
            c.hits.truncate(start + 1);
            draw_track_menu(c, state, track, r, p);
        }
        if let Some(dialog) = state.dialog {
            c.hits.truncate(start + 1);
            draw_dialog(c, state, dialog, r, p);
        }
    }
    unsafe {
        macroquad::window::get_internal_gl()
            .quad_gl
            .pop_model_matrix();
    }
    c.mouse = pointer;
    for hit in &mut c.hits[start..] {
        hit.rect = screen_rect(frame, hit.rect);
    }
}

pub fn fab_rect(layout_width: f32, layout_height: f32) -> Rect {
    Rect::new(
        (layout_width - 10.0 - 48.0).max(4.0),
        (layout_height - 17.0 - 48.0).max(4.0),
        48.0,
        48.0,
    )
}

pub(super) fn draw_fab(c: &mut Canvas, p: &Palette) {
    let r = fab_rect(c.width(), c.height());
    let hover = c.hovered(r.x, r.y, r.w, r.h);
    let lift = anim::toggle(anim::key("music-fab"), hover);
    let offset = if anim::reduced() { 0.0 } else { 2.0 * lift };
    let r = Rect::new(r.x, r.y - offset, r.w, r.h);
    let fill = if hover {

        Color::new(
            (p.ACCENT.r * 1.1).min(1.0),
            (p.ACCENT.g * 1.1).min(1.0),
            (p.ACCENT.b * 1.1).min(1.0),
            p.ACCENT.a,
        )
    } else {
        p.ACCENT
    };

    let shadow = Color::new(0.0, 0.0, 0.0, 0.40);
    c.ui.soft_shadow(r.x, r.y, r.w, r.h, r.w * 0.4, 16.0, 6.0, shadow);
    c.ui.fill_round(r.x, r.y, r.w, r.h, r.w * 0.4, fill);
    let icon_color = paint::rgb(0x06, 0x13, 0x0a);
    music_note(c, r.x + r.w * 0.5, r.y + r.h * 0.5, 19., icon_color);
    c.hit(r.x, r.y, r.w, r.h, Action::Music(MusicUiAction::ToggleOpen));
    if hover {
        c.tooltip("Abrir música", r.x + r.w / 2.0, r.y - 28.0);
    }
}

pub(super) fn music_note(c: &Canvas, cx: f32, cy: f32, size: f32, ink: Color) {
    let k = size / 24.;
    let x = cx - size * 0.5;
    let y = cy - size * 0.5;
    for (a, b, d, e) in [(9., 18., 9., 5.), (9., 5., 21., 3.), (21., 3., 21., 16.)] {
        c.ui.line(x + a * k, y + b * k, x + d * k, y + e * k, 2. * k, ink);
    }
    for (a, b) in [(6., 18.), (18., 16.)] {
        draw_circle_lines(x + a * k, y + b * k, 3. * k, 2. * k, ink);
    }
}

fn shell(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, _mini: bool, p: &Palette) {
    let radius = 16.0;
    c.ui.soft_shadow(x, y, w, h, radius, 30.0, 12.0, Color::new(0.0, 0.0, 0.0, 0.48));
    c.ui.fill_round(x, y, w, h, radius, player_ink());
    c.ui.fill_round_stops(
        x,
        y,
        w,
        h,
        radius,
        &[
            (0.0, theme::with_alpha(p.ACCENT_RGB, 0.13)),
            (0.28, theme::with_alpha(player_coral(), 0.045)),
            (1.0, theme::with_alpha(player_ink(), 0.0)),
        ],
    );
    c.ui.stroke_round(x, y, w, h, radius, 1.0, Color::new(0.78, 0.88, 0.82, 0.13));
}

fn draw_pm_background(c: &mut Canvas, state: &MusicViewState<'_>, r: Rect, full: bool) {
    let Some(url) = state
        .current
        .map(|track| track.art.as_str())
        .filter(|url| !url.is_empty())
    else {
        return;
    };
    let Some(texture) = music_art::blurred_texture(url, full) else {
        music_art::request(url);
        return;
    };
    let (opacity, scale) = if full {

        (0.60, (1.70 * r.w).max(1.60 * r.h) / r.w.max(r.h) * 1.05)
    } else {
        (0.30, 1.25)
    };
    let panel_ratio = r.w / r.h.max(1.0);
    let art_ratio = texture.width() / texture.height().max(1.0);
    let (mut draw_w, mut draw_h) = if art_ratio > panel_ratio {
        (r.h * scale * art_ratio, r.h * scale)
    } else {
        (r.w * scale, r.w * scale / art_ratio)
    };
    draw_w = draw_w.max(r.w * scale);
    draw_h = draw_h.max(r.h * scale);

    let (tw, th) = (texture.width(), texture.height());
    let (sw, sh) = (tw * r.w / draw_w, th * r.h / draw_h);
    let src = Rect::new((tw - sw) / 2., (th - sh) / 2., sw, sh);
    c.ui.draw_texture_round4(
        &texture,
        r.x + 1.,
        r.y + 1.,
        r.w - 2.,
        r.h - 2.,
        [11.; 4],
        Some(src),
        Color::new(1., 1., 1., opacity * anim::to(anim::key(url), 0., 1., 6.)),
    );
}

fn draw_panel(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    y: f32,
    p: &Palette,
    frame: Frame,
) {
    draw_pm_background(c, state, Rect::new(x, y, PANEL_W, PANEL_H), false);
    draw_top(c, state, x, y, p);
    draw_search(c, state, x, y, p);

    let now_y = y + PANEL_H - NAV_H - NOW_H - 2.0;
    let body_top = y + TOP_H + SEARCH_H + 8.0;
    let body_bottom = now_y - 6.0;
    draw_body(
        c,
        state,
        x + 14.0,
        body_top,
        PANEL_W - 28.0,
        (body_bottom - body_top).max(0.0),
        p,
        frame,
    );
    if state.nav_phase < 1. && !anim::reduced() {
        c.ui.fill_rect(
            x + 1.,
            body_top,
            PANEL_W - 2.,
            body_bottom - body_top,
            theme::with_alpha(
                paint::rgb(18, 18, 18),
                (1. - state.nav_phase).powi(2) * 0.85,
            ),
        );
    }
    let offset = match state.view {
        View::Home => 0.,
        View::Search if !state.query.trim().is_empty() => 88.,
        _ => 60.,
    };
    super::scrollbar::paint(
        c,
        super::scrollbar::Surface::Music,
        Rect::new(
            x + PANEL_W - 9.,
            body_top + offset,
            7.,
            body_bottom - body_top - offset,
        ),
        state.scroll,
        scroll_limit(state),
        Color::new(1., 1., 1., 0.32),
    );
    draw_nowbar(c, state, x, now_y, p);
    draw_nav(c, state, x, y + PANEL_H - NAV_H, p);
    draw_toast(c, state, x, y, p);
}

fn draw_top(c: &mut Canvas, state: &MusicViewState<'_>, x: f32, y: f32, p: &Palette) {
    let cy = y + TOP_H / 2.0;
    c.ui.fill_round(x + 14., cy - 10., 20., 20., 7., p.ACCENT);
    music_note(c, x + 24., cy, 12., player_ink());
    c.ui.text(
        "PANDA",
        x + 41.,
        paint::baseline(y + 2., 24., 12.5),
        12.5,
        player_text(),
        true,
    );
    if c.hovered(x, y, PANEL_W - 166., TOP_H) {
        c.tooltip("Arrastrá para mover", x + 88., y + TOP_H - 6.);
    }
    let zoom_x = x + PANEL_W - 162.;
    for (dx, delta, label) in [(0., -0.1, "−"), (52., 0.1, "+")] {
        text_circle(c, zoom_x + dx, y + 9., 24., label, false, p);
        c.hit(
            zoom_x + dx,
            y + 6.,
            24.,
            30.,
            Action::Music(MusicUiAction::SetScale(state.scale + delta)),
        );
    }
    let scale_label = percent_text(state.scale * 100.);
    c.ui.text_centered(
        scale_label.as_str(),
        zoom_x + 38.,
        paint::baseline(y + 8., 27., 10.),
        10.,
        p.TEXT_DIM,
        false,
    );
    let close_x = x + PANEL_W - 12.0 - 30.0;
    let mini_x = close_x - 6.0 - 30.0;
    text_circle(c, mini_x, y + 7.0, 30.0, "—", false, p);
    c.hit(
        mini_x,
        y + 7.0,
        30.0,
        30.0,
        Action::Music(MusicUiAction::Mini),
    );
    text_circle(c, close_x, y + 7.0, 30.0, "×", false, p);
    c.hit(
        close_x,
        y + 7.0,
        30.0,
        30.0,
        Action::Music(MusicUiAction::Close),
    );
}

fn draw_search(c: &mut Canvas, state: &MusicViewState<'_>, x: f32, y: f32, p: &Palette) {
    let sx = x + 14.0;
    let sy = y + TOP_H;
    let sw = PANEL_W - 28.0;
    let focused = state.focus == MusicFocus::Query;
    let field_y = sy + 3.0;
    let field_h = SEARCH_H - 6.0;
    c.ui.fill_round(sx, field_y, sw, field_h, 12.0, player_surface());
    c.ui.stroke_round(
        sx,
        field_y,
        sw,
        field_h,
        12.0,
        1.0,
        if focused {
            theme::with_alpha(p.ACCENT, 0.72)
        } else {
            Color::new(0.72, 0.82, 0.76, 0.10)
        },
    );

    c.ui.stroke_round(sx + 13.0, sy + 13.0, 11.0, 11.0, 5.5, 1.5, player_muted());
    c.ui.line(sx + 22.0, sy + 22.0, sx + 28.0, sy + 28.0, 1.5, player_muted());

    let shown = if state.query.is_empty() {
        "Buscar música..."
    } else {
        state.query
    };
    let color = if state.query.is_empty() {
        player_muted()
    } else {
        player_text()
    };
    let text_x = sx + 40.0;
    let baseline = paint::baseline(sy, SEARCH_H, 13.0);
    let shown = c.ui.truncate_ref(shown, sw - 82., 13., false);
    c.ui.text(&shown, text_x, baseline, 13.0, color, false);
    if focused && ((c.now * 2.0) as i32) % 2 == 0 {
        let caret = text_x
            + if state.query.is_empty() {
                0.
            } else {
                c.ui.width(&shown, 13., false)
            };
        c.ui.fill_rect(caret, sy + 10.0, 1.0, SEARCH_H - 20.0, p.TEXT);
    }
    c.hit(
        sx,
        sy,
        sw,
        SEARCH_H,
        Action::Music(MusicUiAction::FocusQuery),
    );

    let go_x = sx + sw - 34.0;
    let go_y = sy + 6.0;
    let go_hover = c.hovered(go_x, go_y, 28.0, 28.0);
    c.ui.fill_round(
        go_x,
        go_y,
        28.0,
        28.0,
        10.0,
        if go_hover { p.ACCENT_BRIGHT } else { p.ACCENT },
    );
    control_icon(
        c,
        "→",
        go_x + 14.0,
        go_y + 14.0,
        13.0,
        theme::readable_on(if go_hover { p.ACCENT_BRIGHT } else { p.ACCENT }),
    );
    c.hit(
        sx + 8.0,
        sy + 8.0,
        28.0,
        28.0,
        Action::Music(MusicUiAction::Search),
    );
    c.hit(go_x, go_y, 28.0, 28.0, Action::Music(MusicUiAction::Search));
}

fn draw_discover(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    p: &Palette,
) {
    let mut y = top
        - state
            .scroll
            .clamp(0., max_discover_scroll(!state.searches.is_empty(), h));
    if !state.searches.is_empty() {
        c.ui.text(
            "Búsquedas recientes",
            x,
            paint::baseline(y, 18.0, 12.0),
            12.0,
            p.TEXT_MID,
            true,
        );
        y += 22.0;
        let mut cursor = x;
        for (index, term) in state.searches.iter().take(4).enumerate() {
            let label = c.ui.truncate_ref(term, 90.0, 11.0, false);
            let width = c.ui.width(&label, 11.0, false) + 24.0;
            if cursor + width > x + w {
                break;
            }
            c.ui.fill_round(
                cursor,
                y,
                width,
                22.0,
                11.0,
                theme::with_alpha(p.TEXT, 0.10),
            );
            c.ui.text(
                &label,
                cursor + 8.0,
                paint::baseline(y, 22.0, 11.0),
                11.0,
                p.TEXT,
                false,
            );
            c.hit(
                cursor,
                y,
                width - 16.0,
                22.0,
                Action::Music(MusicUiAction::SearchRecent(index)),
            );
            c.hit(
                cursor + width - 16.0,
                y,
                16.0,
                22.0,
                Action::Music(MusicUiAction::RemoveSearch(index)),
            );
            cursor += width + 6.0;
        }
        let clear = "Borrar";
        let clear_w = c.ui.width(clear, 10.0, true) + 12.0;
        c.ui.text(
            clear,
            x + w - clear_w,
            paint::baseline(y, 22.0, 10.0),
            10.0,
            p.TEXT_DIM,
            true,
        );
        c.hit(
            x + w - clear_w,
            y,
            clear_w,
            22.0,
            Action::Music(MusicUiAction::ClearSearches),
        );
        y += 32.0;
    }

    c.ui.text(
        "Explora géneros",
        x,
        paint::baseline(y, 18.0, 12.0),
        12.0,
        p.TEXT_MID,
        true,
    );
    y += 22.0;
    let tile_w = (w - CARD_GAP) / 2.0;
    for (index, (name, a, b)) in GENRES.iter().enumerate() {
        let row = index / 2;
        let col = index % 2;
        let tx = x + col as f32 * (tile_w + CARD_GAP);
        let ty = y + row as f32 * (CARD_H / 2.0 + CARD_GAP);
        if ty + CARD_H / 2. < top {
            continue;
        }
        if ty > top + h {
            break;
        }
        let color_a = paint::rgb(a[0], a[1], a[2]);
        let color_b = paint::rgb(b[0], b[1], b[2]);
        c.ui.fill_vgrad_round(tx, ty, tile_w, CARD_H / 2.0, 8.0, color_a, color_b);
        c.ui.text(
            name,
            tx + 10.0,
            paint::baseline(ty, CARD_H / 2.0, 13.0),
            13.0,
            p.TEXT,
            true,
        );
        c.hit(
            tx,
            ty,
            tile_w,
            CARD_H / 2.0,
            Action::Music(MusicUiAction::SearchGenre(index)),
        );
    }
}

fn draw_search_tabs(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    y: f32,
    w: f32,
    p: &Palette,
) -> f32 {
    let tabs = [
        (SearchTab::All, "Todo"),
        (SearchTab::Songs, "Canciones"),
        (SearchTab::Albums, "Álbumes"),
        (SearchTab::Artists, "Artistas"),
        (SearchTab::Playlists, "Listas"),
    ];
    let mut cursor = x;
    for (tab, label) in tabs {
        let width = c.ui.width(label, 11.0, true) + 16.0;
        if cursor + width > x + w {
            break;
        }
        let active = state.search_tab == tab;
        let fill = if active {
            theme::with_alpha(p.MUSIC_H_A_RGB, 0.28)
        } else {
            theme::with_alpha(p.TEXT, 0.08)
        };
        c.ui.fill_round(cursor, y, width, 22.0, 11.0, fill);
        c.ui.text(
            label,
            cursor + 8.0,
            paint::baseline(y, 22.0, 11.0),
            11.0,
            if active { p.ACCENT } else { p.TEXT_MID },
            true,
        );
        c.hit(
            cursor,
            y,
            width,
            22.0,
            Action::Music(MusicUiAction::SearchTab(tab)),
        );
        cursor += width + 6.0;
    }
    y + 28.0
}

fn draw_body(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    p: &Palette,
    frame: Frame,
) {
    if state.view == View::Home {
        let clip = Rect::new(x, top, w, h);
        c.ui.clip(screen_rect(frame, clip));
        let start = c.hits.len();
        home::draw(c, state, clip, p);
        trim_hits(c, start, clip);
        c.ui.unclip();
        return;
    }
    c.ui.clip(screen_rect(frame, Rect::new(x, top, w, h)));
    c.ui.text(
        &c.ui.truncate_ref(state.title, w, 23., true),
        x,
        paint::baseline(top, 30.0, 23.0),
        23.0,
        p.TEXT,
        true,
    );

    let section_y = top + 34.0;
    let chip_y = section_y + 1.0;
    if state.view == View::Lyrics {
        let title = state.current.map(lyrics_header_text);
        let title = title.as_ref().map_or(
            "Reproduce una canción para ver sus letras",
            InlineText::as_str,
        );
        let action_label = if state.current.is_some() { "Seguir" } else { "Buscar" };
        let action = if state.current.is_some() {
            MusicUiAction::FollowLyrics
        } else {
            MusicUiAction::FocusQuery
        };
        let action_w = if state.current.is_some() { 58.0 } else { 56.0 };
        let info_w = (w - action_w - 8.0).max(40.0);
        c.ui.text(
            &c.ui.truncate_ref(title, info_w, 11.5, false),
            x,
            paint::baseline(section_y, 20., 11.5),
            11.5,
            p.TEXT_DIM,
            false,
        );
        let bx = x + w - action_w;
        let hovered = c.hovered(bx, chip_y, action_w, 20.0);
        c.ui.fill_round(
            bx,
            chip_y,
            action_w,
            20.0,
            10.0,
            theme::with_alpha(p.ACCENT_RGB, if hovered { 0.28 } else { 0.16 }),
        );
        c.ui.text_centered(
            action_label,
            bx + action_w / 2.0,
            paint::baseline(chip_y, 20.0, 10.0),
            10.0,
            p.ACCENT,
            true,
        );
        c.hit(
            bx,
            chip_y,
            action_w,
            20.0,
            Action::Music(action),
        );
        if hovered && state.current.is_none() {
            c.tooltip("Buscar una canción", bx + action_w / 2.0, chip_y + 12.0);
        }
    } else {
        let section = if state.view == View::Queue {
            match state.tracks.len() {
                0 => "Tu cola",
                1 => "Ahora suena",
                _ => "A continuación",
            }
        } else {
            state.section
        };
        c.ui.text(
            section,
            x,
            paint::baseline(section_y, 20.0, 15.0),
            15.0,
            p.TEXT,
            true,
        );
    }
    if state.loading {
        c.ui.text(
            "Cargando…",
            x + w - 70.0,
            paint::baseline(section_y, 20.0, 11.0),
            11.0,
            p.TEXT_DIM,
            false,
        );
    }

    if state.view == View::Queue {
        let mut count = InlineText::new();
        count.push_u64(state.tracks.len() as u64);
        count.push_str(if state.tracks.len() == 1 {
            " tema"
        } else {
            " temas"
        });
        let count = count.as_str();
        let count_w = c.ui.width(count, 10.0, false) + 14.0;
        let count_x = if state.tracks.is_empty() {
            x + w - count_w
        } else {
            let clear_w = c.ui.width("Vaciar cola", 10.0, true) + 18.0;
            x + w - clear_w - count_w - 6.0
        };
        c.ui.fill_round(
            count_x,
            chip_y,
            count_w,
            20.0,
            10.0,
            theme::with_alpha(p.TEXT, 0.08),
        );
        c.ui.text_centered(
            count,
            count_x + count_w / 2.0,
            paint::baseline(chip_y, 20.0, 10.0),
            10.0,
            p.TEXT_MID,
            false,
        );
        if !state.tracks.is_empty() {
            let label = "Vaciar cola";
            let clear_w = c.ui.width(label, 10.0, true) + 18.0;
            let clear_x = x + w - clear_w;
            let hovered = c.hovered(clear_x, chip_y, clear_w, 20.0);
            c.ui.fill_round(
                clear_x,
                chip_y,
                clear_w,
                20.0,
                10.0,
                theme::with_alpha(p.MUSIC_H_A_RGB, if hovered { 0.26 } else { 0.16 }),
            );
            c.ui.text_centered(
                label,
                clear_x + clear_w / 2.0,
                paint::baseline(chip_y, 20.0, 10.0),
                10.0,
                p.ACCENT,
                true,
            );
            c.hit(
                clear_x,
                chip_y,
                clear_w,
                20.0,
                Action::Music(MusicUiAction::ClearQueue),
            );
        }
    }
    let mut list_top = section_y + 26.0;
    if state.view == View::Queue {
        let subtitle = if state.tracks.is_empty() {
            "Agregá temas desde Buscar o Biblioteca"
        } else {
            "Reordená con el agarre · × quita un tema"
        };
        c.ui.text(
            subtitle,
            x,
            paint::baseline(list_top, 16.0, 10.0),
            10.0,
            p.TEXT_DIM,
            false,
        );
        list_top += 19.0;
    }
    if state.view == View::Search && !state.query.trim().is_empty() {
        list_top = draw_search_tabs(c, state, x, list_top, w, p);
    }
    let list_h = (top + h - list_top).max(0.0);
    let clip = Rect::new(x, list_top, w, list_h);
    c.ui.clip(screen_rect(frame, clip));
    let start = c.hits.len();
    draw_list(c, state, clip, p);

    trim_hits(c, start, clip);
    c.ui.unclip();
}
fn trim_hits(c: &mut Canvas, start: usize, clip: Rect) {
    let mut kept = start;
    for i in start..c.hits.len() {
        let r = c.hits[i].rect;
        let x1 = r.x.max(clip.x);
        let y1 = r.y.max(clip.y);
        let x2 = (r.x + r.w).min(clip.x + clip.w);
        let y2 = (r.y + r.h).min(clip.y + clip.h);
        if x2 > x1 && y2 > y1 {
            c.hits[i].rect = Rect::new(x1, y1, x2 - x1, y2 - y1);
            c.hits.swap(i, kept);
            kept += 1;
        }
    }
    c.hits.truncate(kept);
}
fn draw_list(c: &mut Canvas, state: &MusicViewState<'_>, clip: Rect, p: &Palette) {
    let (x, top, w, h) = (clip.x, clip.y, clip.w, clip.h);
    let list_top = top;
    let list_h = h;
    if state.view == View::Queue {
        draw_queue(c, state, clip, p);
        return;
    }
    if state.view == View::Search && state.error.is_none() {
        if state.query.trim().is_empty() {
            draw_discover(c, state, x, list_top, w, list_h, p);
        } else {
            draw_results(c, state, x, list_top, w, list_h, p);
        }
        return;
    }
    if state.view == View::Lyrics {
        draw_lyrics(c, state, x, list_top, w, list_h, p);
        return;
    }
    if state.library_overview {
        draw_library(c, state, x, list_top, w, list_h, p);
        return;
    }
    if let Some(error) = state.error {
        draw_error(c, x, list_top, w, error, p);
        return;
    }
    if !state.sections.is_empty() {
        draw_sections(c, state, x, list_top, w, list_h, p);
        return;
    }
    if state.tracks.is_empty() {
        if state.view == View::Home && !state.loading {
            draw_discover(c, state, x, list_top, w, list_h, p);
            return;
        }
        c.ui.text_centered(
            if state.loading {
                "Cargando música…"
            } else {
                "Sin resultados"
            },
            x + w / 2.0,
            paint::baseline(list_top + 32.0, 20.0, 13.0),
            13.0,
            p.TEXT_MID,
            false,
        );
    } else {
        if state.focus == MusicFocus::List {
            c.ui.fill_rect(x, list_top, 2.0, list_h, p.ACCENT);
        }
        let scroll = state
            .scroll
            .clamp(0.0, max_scroll(state.tracks.len(), list_h));
        let meta_w = w - 58.0 - 46.0 - 8.0;
        for index in super::layout::row_window(scroll, list_h, ROW_H, state.tracks.len()) {
            let track = &state.tracks[index];
            let ry = list_top + index as f32 * ROW_H - scroll;
            if ry + ROW_H < list_top || ry > list_top + list_h {
                continue;
            }
            let active = state
                .current
                .is_some_and(|cur| cur.video_id == track.video_id);
            if active {
                c.ui.fill_round(
                    x,
                    ry,
                    w,
                    ROW_H,
                    9.0,
                    theme::with_alpha(p.MUSIC_H_A_RGB, 0.18),
                );
            } else if c.hovered(x, ry, w, ROW_H) {
                c.ui.fill_round(x, ry, w, ROW_H, 9.0, theme::with_alpha(p.TEXT, 0.07));
                let shimmer = anim::wave(c.now * 4.0);
                c.ui.fill_round(
                    x,
                    ry + 6.0,
                    2.0 + 2.0 * shimmer,
                    ROW_H - 12.0,
                    2.0,
                    theme::with_alpha(p.ACCENT_RGB, 0.45 + 0.25 * shimmer),
                );
            }
            cover(c, x + 6.0, ry + 6.0, 44.0, p, &track.art, &track.video_id);
            let title = c.ui.truncate_ref(&track.title, meta_w, 12.0, true);
            c.ui.text(
                &title,
                x + 58.0,
                paint::baseline(ry + 6.0, 18.0, 12.0),
                12.0,
                if active { p.ACCENT } else { p.TEXT },
                true,
            );
            let artist = c.ui.truncate_ref(&track.artist, meta_w, 11.0, false);
            c.ui.text(
                &artist,
                x + 58.0,
                paint::baseline(ry + 25.0, 16.0, 11.0),
                11.0,
                p.TEXT_MID,
                false,
            );
            let duration = track
                .duration
                .filter(|d| d.is_finite() && *d > 0.0)
                .map(fmt_time)
                .unwrap_or_else(|| InlineText::from_str("—"));
            let dur_x = x + w - 8.0 - c.ui.width(duration.as_str(), 11.0, false);
            c.ui.text(
                duration.as_str(),
                dur_x,
                paint::baseline(ry + 18.0, 20.0, 11.0),
                11.0,
                p.TEXT_DIM,
                false,
            );

            let hit_y = ry.max(list_top);
            let hit_bottom = (ry + ROW_H).min(top + h);
            if hit_bottom > hit_y {
                c.hit(
                    x,
                    hit_y,
                    w,
                    hit_bottom - hit_y,
                    Action::Music(MusicUiAction::PlayIndex(index)),
                );
                c.hit_right(
                    x,
                    hit_y,
                    w,
                    hit_bottom - hit_y,
                    Action::Music(MusicUiAction::TrackMenuAt(index)),
                );
            }
        }
    }
}

fn draw_queue(c: &mut Canvas, state: &MusicViewState<'_>, clip: Rect, p: &Palette) {
    let (x, top, w, h) = (clip.x, clip.y, clip.w, clip.h);
    if state.tracks.is_empty() {
        let cx = x + w / 2.0;
        let badge_y = top + 23.0;
        c.ui.fill_round(
            cx - 27.0,
            badge_y,
            54.0,
            54.0,
            17.0,
            theme::with_alpha(p.ACCENT_RGB, 0.14),
        );
        c.ui.icon(
            icon::MENU,
            cx - 11.0,
            paint::baseline(badge_y + 13.0, 28.0, 22.0),
            22.0,
            p.ACCENT,
        );
        c.ui.text_centered(
            "Tu cola está vacía",
            cx,
            paint::baseline(top + 88.0, 22.0, 15.0),
            15.0,
            p.TEXT,
            true,
        );
        c.ui.text_centered(
            "Añadí temas desde Buscar o Biblioteca.",
            cx,
            paint::baseline(top + 111.0, 18.0, 11.0),
            11.0,
            p.TEXT_MID,
            false,
        );
        pill(
            c,
            cx - 58.0,
            top + 145.0,
            116.0,
            "Buscar música",
            Action::Music(MusicUiAction::FocusQuery),
            p,
        );
        return;
    }

    if state.focus == MusicFocus::List {
        c.ui.fill_rect(x, top, 2.0, h, p.ACCENT);
    }
    let scroll = state.scroll.clamp(0.0, max_scroll(state.tracks.len(), h));
    const HANDLE_W: f32 = 20.0;
    const COVER: f32 = 42.0;
    let cover_x = x + HANDLE_W + 3.0;
    let title_x = cover_x + COVER + 7.0;
    let remove_x = x + w - 27.0;
    let duration_x = remove_x - 47.0;
    let meta_w = (duration_x - title_x - 8.0).max(32.0);

    for index in super::layout::row_window(scroll, h, ROW_H, state.tracks.len()) {
        let track = &state.tracks[index];
        let ry = top + index as f32 * ROW_H - scroll;
        if ry + ROW_H < top || ry > top + h {
            continue;
        }
        let active = index == state.order_pos;
        let hovered = c.hovered(x, ry, w, ROW_H);
        if active {
            c.ui.fill_round(
                x,
                ry,
                w,
                ROW_H,
                9.0,
                theme::with_alpha(p.MUSIC_H_A_RGB, 0.16),
            );
            c.ui.fill_round(x, ry + 8.0, 2.0, ROW_H - 16.0, 1.0, p.ACCENT);
        } else if hovered {
            c.ui.fill_round(x, ry, w, ROW_H, 9.0, theme::with_alpha(p.TEXT, 0.06));
        }

        for dy in [0.0_f32, 5.0, 10.0] {
            c.ui.fill_round(
                x + 5.0,
                ry + 18.0 + dy,
                10.0,
                1.5,
                0.75,
                if active { p.ACCENT } else { p.TEXT_DIM },
            );
        }
        cover(c, cover_x, ry + 7.0, COVER, p, &track.art, &track.video_id);
        if active {
            c.ui.fill_round(
                cover_x + 25.0,
                ry + 31.0,
                15.0,
                15.0,
                7.5,
                theme::with_alpha(BLACK, 0.82),
            );
            if state.buffering {
                c.ui.fill_round(cover_x + 29.0, ry + 37.0, 2.0, 2.0, 1.0, p.ACCENT);
                c.ui.fill_round(cover_x + 33.0, ry + 37.0, 2.0, 2.0, 1.0, p.ACCENT);
            } else {
                c.ui.icon(
                    if state.playing { icon::PAUSE } else { icon::PLAY },
                    cover_x + 28.0,
                    paint::baseline(ry + 33.0, 11.0, 8.0),
                    8.0,
                    p.ACCENT,
                );
            }
        }

        let title = c.ui.truncate_ref(&track.title, meta_w, 12.0, true);
        c.ui.text(
            &title,
            title_x,
            paint::baseline(ry + 5.0, 19.0, 12.0),
            12.0,
            if active { p.ACCENT } else { p.TEXT },
            true,
        );
        let subtitle = if active && state.buffering {
            "Cargando música"
        } else if track.artist.is_empty() {
            "Artista desconocido"
        } else {
            track.artist.as_str()
        };
        let artist = c.ui.truncate_ref(subtitle, meta_w, 10.5, false);
        c.ui.text(
            &artist,
            title_x,
            paint::baseline(ry + 26.0, 15.0, 10.5),
            10.5,
            p.TEXT_MID,
            false,
        );
        let duration = track
            .duration
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map(fmt_time)
            .unwrap_or_else(|| InlineText::from_str("—"));
        let dur_x = duration_x + 36.0 - c.ui.width(duration.as_str(), 10.0, false);
        c.ui.text(
            duration.as_str(),
            dur_x,
            paint::baseline(ry + 18.0, 20.0, 10.0),
            10.0,
            p.TEXT_DIM,
            false,
        );

        let hit_y = ry.max(top);
        let hit_bottom = (ry + ROW_H).min(top + h);
        if hit_bottom <= hit_y {
            continue;
        }
        c.hit(
            x,
            hit_y,
            w,
            hit_bottom - hit_y,
            Action::Music(MusicUiAction::PlayIndex(index)),
        );
        c.hit_right(
            x,
            hit_y,
            w,
            hit_bottom - hit_y,
            Action::Music(MusicUiAction::TrackMenuAt(index)),
        );
        c.hit(
            x + 1.0,
            hit_y,
            HANDLE_W,
            hit_bottom - hit_y,
            Action::Music(MusicUiAction::QueueDragStart(index)),
        );
        let remove_hovered = c.hovered(remove_x, ry + 15.0, 24.0, 24.0);
        if remove_hovered {
            c.ui.fill_round(
                remove_x,
                ry + 15.0,
                24.0,
                24.0,
                12.0,
                theme::with_alpha(p.TEXT, 0.10),
            );
        }
        c.ui.text_centered(
            "×",
            remove_x + 12.0,
            paint::baseline(ry + 15.0, 24.0, 15.0),
            15.0,
            if remove_hovered { p.TEXT } else { p.TEXT_DIM },
            true,
        );
        c.hit(
            remove_x,
            hit_y,
            24.0,
            hit_bottom - hit_y,
            Action::Music(MusicUiAction::QueueRemove(index)),
        );
        c.hit_drop(
            x,
            hit_y,
            w,
            hit_bottom - hit_y,
            Action::Music(MusicUiAction::QueueDrop(index)),
        );
        if remove_hovered {
            c.tooltip("Quitar de la cola", remove_x + 12.0, ry + 39.0);
        }
        if state.queue_drag.is_some_and(|(from, _)| from == index) {
            c.ui.stroke_round(x, ry, w, ROW_H, 8.0, 1.5, p.ACCENT);
        }
    }
}

fn draw_results(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    p: &Palette,
) {
    use crate::content::music::search_rows::Item;
    if state.loading || state.search_rows.is_empty() || state.search_results.is_none() {
        c.ui.text_centered(
            if state.loading {
                "Buscando…"
            } else {
                "Sin resultados"
            },
            x + w / 2.,
            top + 36.,
            13.,
            p.TEXT_MID,
            false,
        );
        return;
    }
    let s = state.search_results.unwrap();
    let scroll = state.scroll.min(max_scroll(state.search_rows.len(), h));
    for i in super::layout::row_window(scroll, h, ROW_H, state.search_rows.len()) {
        let r = state.search_rows[i];
        let (title, art, kind, sub) = match r.item {
            Item::Song(j) => {
                let t = &s.songs[j];
                let sub = if t.artist.trim().is_empty() { "Artista desconocido" } else { t.artist.as_str() };
                (t.title.as_str(), t.art.as_str(), "Canción", sub)
            }
            Item::Artist(j) => {
                let a = &s.artists[j];
                (a.name.as_str(), a.art.as_str(), "Artista", "Artista")
            }
            Item::Album(j) => {
                let a = &s.albums[j];
                let sub = if a.artist.trim().is_empty() { "Álbum" } else { a.artist.as_str() };
                (a.title.as_str(), a.art.as_str(), "Álbum", sub)
            }
            Item::List(j) => {
                let a = &s.playlists[j];
                let sub = if a.artist.trim().is_empty() { "Playlist" } else { a.artist.as_str() };
                (a.title.as_str(), a.art.as_str(), "Lista", sub)
            }
        };
        let y = top + i as f32 * ROW_H - scroll;
        let y1 = y.max(top);
        let y2 = (y + ROW_H).min(top + h);
        if r.best || c.hovered(x, y1, w, y2 - y1) {
            c.ui.fill_round(
                x,
                y + 1.,
                w,
                ROW_H - 2.,
                8.,
                p.accent(if r.best { 0.15 } else { 0.07 }),
            );
        }
        cover(c, x + 6., y + 7., 42., p, art, title);
        let name = c.ui.truncate_ref(title, w - 64., 14., true);
        c.ui.text(&name, x + 58., y + 24., 14., p.TEXT_HEAD, true);
        let line = c.ui.truncate_ref(sub, w - 64., 11., false);
        c.ui.text(
            &line,
            x + 58.,
            y + 41.,
            11.,
            p.TEXT_MID,
            false,
        );

        let tag = if r.best { "★" } else { kind };
        let tw = c.ui.width(tag, 9.0, true) + 10.0;
        let tx = x + w - tw - 8.0;
        let ty = y + 10.0;
        c.ui.fill_round(tx, ty, tw, 16.0, 8.0, theme::with_alpha(p.ACCENT_RGB, if r.best { 0.22 } else { 0.10 }));
        c.ui.text_centered(tag, tx + tw / 2.0, paint::baseline(ty, 16.0, 9.0), 9.0, p.ACCENT, true);
        c.hit(
            x,
            y1,
            w,
            y2 - y1,
            Action::Music(MusicUiAction::SearchItem(r.item)),
        );
        if let Item::Song(j) = r.item {
            c.hit_right(
                x,
                y1,
                w,
                y2 - y1,
                Action::Music(MusicUiAction::TrackMenuAt(j)),
            );
        }
    }
}

fn draw_error(c: &mut Canvas, x: f32, top: f32, w: f32, error: &str, p: &Palette) {
    let box_y = top + 8.0;
    let box_h = 92.0;
    c.ui.fill_round(x, box_y, w, box_h, 10.0, p.INPUT);
    c.ui.stroke_round(
        x,
        box_y,
        w,
        box_h,
        10.0,
        1.0,
        theme::with_alpha(p.MUSIC_H_B, 0.35),
    );
    c.ui.text(
        "No se pudo cargar la música",
        x + 12.0,
        paint::baseline(box_y + 8.0, 20.0, 12.0),
        12.0,
        p.TEXT,
        true,
    );
    let detail = c.ui.truncate_ref(error, w - 24.0, 10.0, false);
    c.ui.text(
        &detail,
        x + 12.0,
        paint::baseline(box_y + 32.0, 28.0, 10.0),
        10.0,
        p.TEXT_MID,
        false,
    );
    let button_w = 104.0;
    let button_x = x + w - button_w - 12.0;
    let button_y = box_y + box_h - 30.0;
    c.ui.fill_round(button_x, button_y, button_w, 22.0, 11.0, p.ACCENT);
    c.ui.text_centered(
        "Reintentar",
        button_x + button_w / 2.0,
        paint::baseline(button_y, 22.0, 11.0),
        11.0,
        p.TEXT_HEAD,
        true,
    );
    c.hit(
        button_x,
        button_y,
        button_w,
        22.0,
        Action::Music(MusicUiAction::Retry),
    );
}

fn draw_sections(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    p: &Palette,
) {
    let scroll = state
        .scroll
        .clamp(0.0, max_section_scroll(state.sections, h));
    let mut y = top - scroll;
    for (section_index, section) in state.sections.iter().enumerate() {
        c.ui.text(
            &section.title,
            x,
            paint::baseline(y, 24.0, 13.0),
            13.0,
            p.TEXT_MID,
            true,
        );
        y += 30.0;
        for (row_index, row) in section.items.chunks(2).enumerate() {
            for (column, item) in row.iter().enumerate() {
                let card_x = x + column as f32 * (CARD_W + CARD_GAP);
                if card_x + CARD_W > x + w {
                    continue;
                }
                if y + CARD_H >= top && y <= top + h {
                    draw_card(c, card_x, y, item, p, state.current);
                }
                let hit_y = y.max(top);
                let hit_bottom = (y + CARD_H).min(top + h);
                if hit_bottom > hit_y {
                    c.hit(
                        card_x,
                        hit_y,
                        CARD_W,
                        hit_bottom - hit_y,
                        Action::Music(MusicUiAction::OpenSectionItem(
                            section_index,
                            row_index * 2 + column,
                        )),
                    );
                }
            }
            y += CARD_H + CARD_GAP;
        }
        y += 8.0;
    }
}

fn draw_card(
    c: &mut Canvas,
    x: f32,
    y: f32,
    item: &MediaItem,
    p: &Palette,
    current: Option<&Track>,
) {
    let (art, title, subtitle, active) = match item {
        MediaItem::Track { track } => {
            let sub = if track.artist.trim().is_empty() { "Artista desconocido" } else { track.artist.as_str() };
            (
                track.art.as_str(),
                track.title.as_str(),
                sub,
                current.is_some_and(|cur| cur.video_id == track.video_id),
            )
        }
        MediaItem::Album { album } => {
            let sub = if album.artist.trim().is_empty() { "Álbum" } else { album.artist.as_str() };
            (
                album.art.as_str(),
                album.title.as_str(),
                sub,
                false,
            )
        }
        MediaItem::Artist { artist } => {
            (artist.art.as_str(), artist.name.as_str(), "Artista", false)
        }
        MediaItem::Playlist { playlist } => {
            let sub = if playlist.artist.trim().is_empty() { "Playlist" } else { playlist.artist.as_str() };
            (
                playlist.art.as_str(),
                playlist.title.as_str(),
                sub,
                false,
            )
        }
    };
    c.ui.fill_round(x, y, CARD_W, CARD_H, 9.0, p.INPUT);
    c.ui.fill_vgrad_round(
        x + 1.0,
        y + 1.0,
        CARD_W - 2.0,
        CARD_H - 2.0,
        8.0,
        theme::with_alpha(p.MUSIC_A, 0.32),
        theme::with_alpha(p.MUSIC_B, 0.24),
    );
    if active {
        c.ui.stroke_round(
            x,
            y,
            CARD_W,
            CARD_H,
            9.0,
            1.5,
            theme::with_alpha(p.MUSIC_H_A_RGB, 0.7),
        );
    }
    let kind = match item {
        MediaItem::Track { .. } => "CANCIÓN",
        MediaItem::Album { .. } => "ÁLBUM",
        MediaItem::Artist { .. } => "ARTISTA",
        MediaItem::Playlist { .. } => "LISTA",
    };
    cover(c, x + 8., y + 6., 42., p, art, title);
    c.ui.text_semibold(
        kind,
        x + 60.,
        paint::baseline(y + 8., 17., 9.),
        9.,
        p.ACCENT_BRIGHT,
    );
    let text_x = x + 8.;
    let text_w = CARD_W - 16.;
    let title = c.ui.truncate_ref(title, text_w, 13., true);
    c.ui.text(
        &title,
        text_x,
        paint::baseline(y + 51., 18., 13.),
        13.,
        if active { p.ACCENT } else { p.TEXT },
        true,
    );
    let subtitle = c.ui.truncate_ref(subtitle, text_w, 11., false);
    c.ui.text(
        &subtitle,
        text_x,
        paint::baseline(y + 69., 15., 11.),
        11.,
        p.TEXT_MID,
        false,
    );
}

fn draw_lyrics(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    p: &Palette,
) {
    let cx = x + w / 2.0;
    if state.lyrics_loading {
        c.ui.text_centered(
            "Buscando letras…",
            cx,
            paint::baseline(top + 34.0, 22.0, 14.0),
            14.0,
            p.TEXT,
            true,
        );
        c.ui.text_centered(
            "La búsqueda sigue mientras escuchás.",
            cx,
            paint::baseline(top + 58.0, 18.0, 11.0),
            11.0,
            p.TEXT_MID,
            false,
        );
        return;
    }
    if !state.lyrics_error.is_empty() {
        if state.lyrics_error == "Esta canción es instrumental." {
            c.ui.text_centered(
                "Pista instrumental",
                cx,
                paint::baseline(top + 34.0, 22.0, 14.0),
                14.0,
                p.TEXT,
                true,
            );
            c.ui.text_centered(
                "No hay letra para sincronizar.",
                cx,
                paint::baseline(top + 58.0, 18.0, 11.0),
                11.0,
                p.TEXT_MID,
                false,
            );
        } else {
            c.ui.text_centered(
                "No se pudieron cargar las letras.",
                cx,
                paint::baseline(top + 34.0, 22.0, 13.0),
                13.0,
                p.TEXT_MID,
                false,
            );
            pill(
                c,
                cx - 42.0,
                top + 57.0,
                84.0,
                "Reintentar",
                Action::Music(MusicUiAction::RetryLyrics),
                p,
            );
        }
        return;
    }
    if state.lyrics.is_empty() {
        c.ui.text_centered(
            if state.current.is_some() {
                "No hay letras disponibles"
            } else {
                "Elegí una canción para ver sus letras"
            },
            cx,
            paint::baseline(top + 34.0, 22.0, 13.0),
            13.0,
            p.TEXT_MID,
            false,
        );
        if state.current.is_some() {
            pill(
                c,
                cx - 42.0,
                top + 57.0,
                84.0,
                "Reintentar",
                Action::Music(MusicUiAction::RetryLyrics),
                p,
            );
        } else {
            pill(
                c,
                cx - 58.0,
                top + 57.0,
                116.0,
                "Buscar música",
                Action::Music(MusicUiAction::FocusQuery),
                p,
            );
        }
        return;
    }

    let rows = &state.lyric_layout.rows;
    let first = rows.partition_point(|r| r.y + r.height < state.scroll);
    for row in rows[first..].iter().take_while(|r| r.y < state.scroll + h) {
        let cue = &state.lyrics[row.cue];
        let ry = top + row.y - state.scroll;
        let synced = cue.t >= 0.;
        let active = state.active_lyric == Some(row.cue);
        let t = anim::toggle(anim::key("pm-ly-line") ^ row.cue as u64, active);
        let over = synced && c.hovered(x, ry, w, row.height);
        let size = if synced { 18.0 * (1.0 + 0.055 * t) } else { 14.5 };
        let text = cue.text[row.text.clone()].trim();
        let base = paint::baseline(ry, row.height, size);

        let tw = if synced {
            c.ui.width(text, size, true)
        } else {
            c.ui.width_semibold(text, size)
        }
        .min((w - 24.0).max(1.0));
        let tx = cx - tw * 0.5;
        if synced {
            if active {

                c.ui.fill_round(
                    tx - 10.0,
                    ry + 1.0,
                    tw + 20.0,
                    (row.height - 2.0).max(1.0),
                    (row.height - 2.0) * 0.42,
                    theme::with_alpha(p.ACCENT_RGB, 0.16 * t),
                );

                c.ui.text(
                    text,
                    tx,
                    base + 1.0,
                    size,
                    Color::new(0.0, 0.0, 0.0, 0.45 * t),
                    true,
                );
                c.ui.text(text, tx, base, size, WHITE, true);
            } else {
                let alpha = if over { 0.82 } else { 0.50 };
                c.ui.text(
                    text,
                    tx,
                    base + 1.0,
                    size,
                    Color::new(0.0, 0.0, 0.0, 0.38),
                    true,
                );
                c.ui.text(
                    text,
                    tx,
                    base,
                    size,
                    Color::new(1.0, 1.0, 1.0, alpha),
                    true,
                );
            }
            c.hit(
                x,
                ry,
                w,
                row.height,
                Action::Music(MusicUiAction::Seek(cue.t as f32)),
            );
        } else {

            c.ui.text(
                text,
                tx,
                base + 1.0,
                size,
                Color::new(0.0, 0.0, 0.0, 0.32),
                false,
            );
            c.ui.text_semibold(
                text,
                tx,
                base,
                size,
                Color::new(0.86, 0.86, 0.86, 0.78),
            );
        }
    }
}

fn draw_nowbar(c: &mut Canvas, state: &MusicViewState<'_>, x: f32, y: f32, p: &Palette) {

    let (bx, bw) = (x + 8., PANEL_W - 16.);
    c.ui.fill_round(bx, y, bw, NOW_H, 13., player_surface());
    c.ui.stroke_round(bx, y, bw, NOW_H, 13., 1., Color::new(0.74, 0.86, 0.78, 0.10));
    c.ui.fill_round(bx + 1., y + 12., 3., NOW_H - 24., 1.5, player_coral());
    let art = state.current.map_or("", |t| t.art.as_str());
    cover(
        c,
        bx + 9.,
        y + 9.,
        42.,
        p,
        art,
        state.current.map_or("", |t| &t.title),
    );
    let tx = bx + 60.;
    let controls = bx + bw - 126.;
    let tw = controls - tx - 6.;
    let title = c.ui.truncate_ref(
        state.current.map_or("Nada sonando", |t| t.title.as_str()),
        tw,
        13.5,
        true,
    );
    let artist = c.ui.truncate_ref(
        if state.buffering {
            "Cargando música"
        } else {
            state
                .current
                .map_or("Elegí una canción", |t| t.artist.as_str())
        },
        tw,
        10.5,
        false,
    );
    c.ui.text(
        &title,
        tx,
        paint::baseline(y + 18., 18., 13.5),
        13.5,
        player_text(),
        true,
    );
    c.ui.text(
        &artist,
        tx,
        paint::baseline(y + 35., 14., 10.5),
        10.5,
        player_muted(),
        false,
    );

    c.hit(bx, y, bw, NOW_H, Action::Music(MusicUiAction::OpenFull));
    if state.current.is_some() {
        c.hit_right(
            bx + 8.,
            y + 8.,
            controls - bx - 14.,
            42.,
            Action::Music(MusicUiAction::MenuCurrent),
        );
    }
    let buttons = [
        (
            0.,
            26.,
            if state.liked { "♥" } else { "♡" },
            MusicUiAction::Like,
        ),
        (27., 26., "⏮", MusicUiAction::Prev),
        (
            56.,
            36.,
            if state.playing { "⏸" } else { "▶" },
            MusicUiAction::TogglePlay,
        ),
        (94., 26., "⏭", MusicUiAction::Next),
    ];
    for (dx, size, label, action) in buttons {
        let (bx, by) = (controls + dx, y + 28. - size / 2.);
        if size == 36. {
            glyph_button(c, bx, by, size, label, true, p);
        } else {
            text_circle(c, bx, by, size, label, label == "♥", p);
        }
        c.hit(bx, by, size, size, Action::Music(action));
    }
    let (sx, sw) = (bx + 10., bw - 20.);
    let duration = state.duration.max(0.);
    let frac = if duration > 0. {
        (state.position / duration).clamp(0., 1.)
    } else {
        0.
    };
    slider(c, sx, y + 57., sw, 4., frac as f32, p.ACCENT, p, false);
    c.hit(sx, y + 49., sw, 16., Action::MusicRange { volume: false });
    let mut stamp = InlineText::new();
    stamp.push_str(fmt_time(state.position).as_str());
    stamp.push_str("  /  ");
    stamp.push_str(fmt_time(duration).as_str());
    stamp.finish();
    c.ui.text(
        stamp.as_str(),
        sx,
        paint::baseline(y + 67., 17., 10.),
        10.,
        player_muted(),
        false,
    );
    let vx = bx + bw - 112.;
    c.ui.icon(
        icon::VOLUME_UP,
        vx - 19.,
        paint::baseline(y + 66., 19., 12.),
        12.,
        player_muted(),
    );
    slider(
        c,
        vx,
        y + 74.,
        70.,
        3.,
        state.volume as f32,
        p.ACCENT,
        p,
        false,
    );
    c.hit(vx, y + 67., 70., 19., Action::MusicRange { volume: true });
    let percent = percent_text(state.volume * 100.);
    c.ui.text_centered(
        percent.as_str(),
        bx + bw - 21.,
        paint::baseline(y + 66., 19., 10.),
        10.,
        player_muted(),
        false,
    );
}

fn draw_nav(c: &mut Canvas, state: &MusicViewState<'_>, x: f32, y: f32, p: &Palette) {

    let items = ["Inicio", "Buscar", "Biblioteca", "Cola", "Letras"];
    let item_w = PANEL_W / items.len() as f32;
    for (index, label) in items.iter().enumerate() {
        let ix = x + index as f32 * item_w;
        let cx = ix + item_w / 2.0;
        let active = matches!(
            (index, state.view),
            (0, View::Home)
                | (1, View::Search)
                | (2, View::Library)
                | (3, View::Queue)
                | (4, View::Lyrics)
        );
        let hover = c.hovered(ix, y, item_w, NAV_H);
        let t = anim::toggle(anim::key("music-nav-active") ^ index as u64, active);
        let lift = anim::toggle(anim::key("music-nav-hover") ^ index as u64, hover);
        c.ui.fill_round(
            ix + 9.,
            y + 3.,
            item_w - 18.,
            NAV_H - 6.,
            12.,
            theme::with_alpha(p.ACCENT_RGB, 0.12 * t + 0.045 * lift),
        );
        let dim = player_muted();
        let color = super::screens::mix(
            super::screens::mix(dim, player_text(), lift),
            p.ACCENT_BRIGHT,
            t,
        );
        let icon_y = y + 8. - if anim::reduced() { 0. } else { 2. * lift };
        match index {
            0 => {
                c.ui.fill_triangle(
                    (cx - 7.0, icon_y + 7.0),
                    (cx + 7.0, icon_y + 7.0),
                    (cx, icon_y),
                    color,
                );
                c.ui.fill_rect(cx - 5.0, icon_y + 7.0, 10.0, 9.0, color);
            }
            1 => {
                c.ui.stroke_round(cx - 6.0, icon_y, 10.0, 10.0, 5.0, 1.5, color);
                c.ui.line(cx + 3.0, icon_y + 9.0, cx + 7.0, icon_y + 13.0, 1.5, color);
            }
            2 => {
                c.ui.fill_rect(cx - 7.0, icon_y, 3.0, 15.0, color);
                c.ui.fill_rect(cx - 2.0, icon_y + 2.0, 3.0, 13.0, color);
                c.ui.fill_rect(cx + 3.0, icon_y + 4.0, 3.0, 11.0, color);
            }
            3 => {
                for (row, len) in [(0.0_f32, 14.0_f32), (5.0, 14.0), (10.0, 9.0)] {
                    c.ui.fill_rect(cx - 7.0, icon_y + row, len, 1.5, color);
                }
            }
            _ => {
                for row in [0.0_f32, 4.0, 8.0, 12.0] {
                    c.ui.fill_rect(cx - 7.0, icon_y + row, 14.0, 1.5, color);
                }
            }
        }
        c.ui.text_centered(
            label,
            cx,
            paint::baseline(y + 27.0, 14.0, 10.0),
            10.0,
            if active || hover { player_text() } else { color },
            true,
        );
        let action = match index {
            1 => MusicUiAction::FocusQuery,
            4 => MusicUiAction::ToggleLyrics,
            2 => MusicUiAction::OpenView(View::Library),
            3 => MusicUiAction::OpenView(View::Queue),
            _ => MusicUiAction::OpenView(View::Home),
        };
        c.hit(ix, y, item_w, NAV_H, Action::Music(action));
    }
}

fn draw_similar_sheet(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    area: Rect,
    p: &Palette,
    slide: f32,
    frame: Frame,
) {
    c.ui.fill_rect(
        area.x,
        area.y,
        area.w,
        area.h,
        Color::new(0.0, 0.0, 0.0, 0.5 * slide),
    );
    c.hit(
        area.x,
        area.y,
        area.w,
        area.h,
        Action::Music(MusicUiAction::CloseSimilar),
    );
    let sh = SHEET_H;
    let clip = similar_body(state.sheet_phase, state.sheet.open);
    let sy = clip.y - SHEET_BODY_TOP;
    c.hit_blocker(area.x, sy, area.w, sh);
    c.hit(
        area.x + area.w / 2. - 24.,
        sy,
        48.,
        16.,
        Action::Music(MusicUiAction::CloseSimilar),
    );
    c.ui.fill_round(area.x, sy, area.w, sh, 16.0, paint::rgb(0x18, 0x18, 0x18));
    c.ui.stroke_round(
        area.x,
        sy,
        area.w,
        sh,
        16.0,
        1.0,
        Color::new(1.0, 1.0, 1.0, 0.10),
    );
    c.ui.fill_round(
        area.x + area.w / 2.0 - 18.0,
        sy + 6.0,
        36.0,
        3.0,
        1.5,
        p.TEXT_DIM,
    );

    let head_y = sy + 18.0;
    cover(
        c,
        area.x + 12.0,
        head_y,
        40.0,
        p,
        state
            .sheet
            .seed
            .as_ref()
            .map_or("", |track| track.art.as_str()),
        state.sheet.seed.as_ref().map_or("", |t| &t.title),
    );
    c.ui.text(
        "Canciones similares",
        area.x + 60.0,
        paint::baseline(head_y, 20.0, 14.0),
        14.0,
        p.TEXT,
        true,
    );
    let sub = if state.sheet.loading {
        "Buscando canciones similares…"
    } else if !state.sheet.error.is_empty() {
        &state.sheet.error
    } else {
        &state.sheet.basis
    };
    c.ui.text(
        &c.ui.truncate_ref(sub, area.w - 200.0, 10.5, false),
        area.x + 60.0,
        paint::baseline(head_y + 20.0, 16.0, 10.5),
        10.5,
        p.TEXT_MID,
        false,
    );

    let mut bx = area.x + area.w - 40.0;
    let actions = [
        ("☰", MusicUiAction::QueueSimilar),
        ("▶", MusicUiAction::PlaySimilar),
        ("↻", MusicUiAction::RefreshSimilar),
        ("×", MusicUiAction::CloseSimilar),
    ];
    for (label, action) in actions {
        bx -= 32.0;
        text_circle(c, bx, head_y + 2.0, 26.0, label, false, p);
        c.hit(bx, head_y + 2.0, 26.0, 26.0, Action::Music(action));
    }

    if clip.h <= 0. {
        return;
    }

    c.ui.clip(screen_rect(frame, clip));
    let at = c.hits.len();
    let list_y = clip.y;
    let row_h = SHEET_ROW_H;
    let max = similar_scroll_limit(state.sheet.tracks.len());
    let scroll = state.sheet_scroll.clamp(0., max);
    if state.sheet.tracks.is_empty() && !state.sheet.loading && state.sheet.error.is_empty() {
        c.ui.text_centered(
            "Sin resultados",
            area.x + area.w / 2.0,
            paint::baseline(list_y + 20.0, 20.0, 12.0),
            12.0,
            p.TEXT_MID,
            false,
        );
    }
    if !state.sheet.error.is_empty() {
        pill(
            c,
            area.x + (area.w - 84.0) / 2.0,
            list_y + 6.0,
            84.0,
            "Reintentar",
            Action::Music(MusicUiAction::RefreshSimilar),
            p,
        );
    }
    let over_list = clip.contains(c.mouse.into());
    for index in super::layout::row_window(scroll, clip.h, row_h, state.sheet.tracks.len()) {
        let track = &state.sheet.tracks[index];
        let ry = list_y + index as f32 * row_h - scroll;
        if over_list && c.hovered(area.x + 8.0, ry, area.w - 16.0, row_h) {
            c.ui.fill_round(
                area.x + 8.0,
                ry,
                area.w - 16.0,
                row_h,
                8.0,
                theme::with_alpha(p.TEXT, 0.07),
            );
        }
        cover(
            c,
            area.x + 14.0,
            ry + 4.0,
            36.0,
            p,
            &track.art,
            &track.video_id,
        );
        c.ui.text(
            &c.ui.truncate_ref(&track.title, area.w - 130.0, 12.0, true),
            area.x + 58.0,
            paint::baseline(ry + 4.0, 18.0, 12.0),
            12.0,
            p.TEXT,
            true,
        );
        c.ui.text(
            &c.ui
                .truncate_ref(&track.artist, area.w - 130.0, 10.5, false),
            area.x + 58.0,
            paint::baseline(ry + 23.0, 16.0, 10.5),
            10.5,
            p.TEXT_MID,
            false,
        );
        c.hit(
            area.x + 8.0,
            ry,
            area.w - 16.0,
            row_h,
            Action::Music(MusicUiAction::SimilarTrack(index)),
        );
        c.hit_right(
            area.x + 8.0,
            ry,
            area.w - 16.0,
            row_h,
            Action::Music(MusicUiAction::SimilarMenuAt(index)),
        );
    }
    super::scrollbar::paint(
        c,
        super::scrollbar::Surface::Similar,
        Rect::new(clip.right() - 9., clip.y, 7., clip.h),
        scroll,
        max,
        Color::new(1., 1., 1., 0.32),
    );
    trim_hits(c, at, clip);
}

fn queue_contains_video(queue: &[Track], track: &Track) -> bool {
    queue
        .iter()
        .any(|queued| queued.video_id == track.video_id)
}

fn draw_track_menu(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    track: &Track,
    area: Rect,
    p: &Palette,
) {
    c.ui.fill_rect(
        area.x,
        area.y,
        area.w,
        area.h,
        Color::new(0.0, 0.0, 0.0, 0.32),
    );
    c.hit(
        area.x,
        area.y,
        area.w,
        area.h,
        Action::Music(MusicUiAction::CloseTrackMenu),
    );

    let mut options: Vec<(&str, MusicUiAction)> = vec![
        ("Ver similares", MusicUiAction::OpenSimilar),
        ("Añadir a lista", MusicUiAction::OpenChooseMenuTrack),
    ];
    if !queue_contains_video(state.queue, track) {
        options.insert(1, ("Añadir a la cola", MusicUiAction::QueueMenuTrack));
    }
    if let Some(playlist) = state.menu_playlist {
        options.push((
            "Quitar de esta lista",
            MusicUiAction::RemoveMenuTrackFromPlaylist { playlist },
        ));
    }
    if track.album_browse_id.is_some() {
        options.push(("Ir al álbum", MusicUiAction::OpenMenuTrackAlbum));
    }

    let row_h = 36.0;
    let mw = (area.w - 24.0).min(210.0);
    let mh = 40.0 + options.len() as f32 * row_h + 38.0;

    let mx = area.x + (area.w - mw) / 2.;
    let my = area.y + (area.h - mh) / 2.;
    c.ui.fill_round(mx, my, mw, mh, 10.0, paint::rgb(0x28, 0x28, 0x28));
    c.ui.stroke_round(mx, my, mw, mh, 10.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.13));
    c.ui.text(
        &c.ui.truncate_ref(&track.title, mw - 20.0, 12.0, true),
        mx + 10.0,
        paint::baseline(my + 6.0, 24.0, 12.0),
        12.0,
        p.TEXT,
        true,
    );
    for (index, (label, action)) in options.iter().enumerate() {
        let oy = my + 40.0 + index as f32 * row_h;
        if c.hovered(mx + 4.0, oy, mw - 8.0, row_h) {
            c.ui.fill_round(
                mx + 4.0,
                oy,
                mw - 8.0,
                row_h,
                7.0,
                theme::with_alpha(p.TEXT, 0.10),
            );
        }
        c.ui.text(
            label,
            mx + 14.0,
            paint::baseline(oy, row_h, 12.0),
            12.0,
            p.TEXT,
            true,
        );
        c.hit(mx + 4.0, oy, mw - 8.0, row_h, Action::Music(*action));
    }
    let close_y = my + mh - 34.0;
    c.ui.fill_round(mx + mw - 76.0, close_y, 68.0, 28.0, 14.0, p.ACCENT);
    c.ui.text_centered(
        "Cerrar",
        mx + mw - 42.0,
        paint::baseline(close_y, 28.0, 11.0),
        11.0,
        p.TEXT_HEAD,
        true,
    );
    c.hit(
        mx + mw - 76.0,
        close_y,
        68.0,
        28.0,
        Action::Music(MusicUiAction::CloseTrackMenu),
    );
}

fn draw_dialog(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    dialog: &MusicDialog,
    area: Rect,
    p: &Palette,
) {
    c.ui.fill_rect(
        area.x,
        area.y,
        area.w,
        area.h,
        Color::new(0.0, 0.0, 0.0, 0.56),
    );
    c.hit_blocker(area.x, area.y, area.w, area.h);

    let w = (area.w - 36.0).min(290.0).max(180.0);
    let rows = match dialog {
        MusicDialog::ChoosePlaylist { .. } => state.library.len() + 1,
        _ => 0,
    };
    let h = match dialog {
        MusicDialog::ChoosePlaylist { .. } => 96.0 + rows as f32 * 36.0,
        _ => 172.0,
    }
    .min(area.h - 16.0);
    let x = area.x + (area.w - w) / 2.0;
    let y = area.y + (area.h - h) / 2.0;
    c.ui.fill_round(x, y, w, h, 12.0, paint::rgb(0x28, 0x28, 0x28));
    let pulse = anim::wave(c.now * 2.4);
    c.ui.stroke_round(
        x,
        y,
        w,
        h,
        12.0,
        1.0,
        theme::with_alpha(p.ACCENT_RGB, 0.16 + 0.22 * pulse),
    );
    c.ui.fill_round(
        x + 10.0,
        y + 1.0,
        (w - 20.0) * (0.25 + 0.45 * pulse),
        2.0,
        1.0,
        theme::with_alpha(p.ACCENT_RGB, 0.30 + 0.40 * pulse),
    );

    match dialog {
        MusicDialog::NewPlaylist { .. } | MusicDialog::Rename { .. } | MusicDialog::Spotify => {
            let title = match dialog {
                MusicDialog::Rename { .. } => "Nuevo nombre",
                MusicDialog::Spotify => "Importar lista de Spotify",
                _ => "Nombre de la nueva lista",
            };
            c.ui.text(
                title,
                x + 16.0,
                paint::baseline(y + 14.0, 22.0, 15.0),
                15.0,
                p.TEXT,
                true,
            );
            let ix = x + 16.0;
            let iy = y + 46.0;
            let iw = w - 32.0;
            c.ui.fill_round(ix, iy, iw, 38.0, 7.0, paint::rgb(0x12, 0x12, 0x12));
            c.ui.stroke_round(ix, iy, iw, 38.0, 7.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.18));
            let placeholder = if matches!(dialog, MusicDialog::Spotify) {
                "Pega el enlace público de Spotify"
            } else {
                "Nombre"
            };
            let shown = if state.dialog_text.is_empty() {
                placeholder
            } else {
                state.dialog_text
            };
            let color = if state.dialog_text.is_empty() {
                p.TEXT_DIM
            } else {
                p.TEXT
            };
            c.ui.text(
                &c.ui.truncate_ref(shown, iw - 20.0, 12.0, false),
                ix + 10.0,
                paint::baseline(iy, 38.0, 12.0),
                12.0,
                color,
                false,
            );
            if state.focus == MusicFocus::Dialog && ((c.now * 2.0) as i32) % 2 == 0 {
                let shown_w = c.ui.width(shown, 12.0, false).min(iw - 20.0);
                c.ui.fill_rect(ix + 10.0 + shown_w + 1.0, iy + 9.0, 1.0, 20.0, p.ACCENT);
            }
            c.hit(ix, iy, iw, 38.0, Action::Music(MusicUiAction::FocusDialog));
            dialog_buttons(
                c,
                x,
                y + h - 48.0,
                w,
                "Guardar",
                Action::Music(MusicUiAction::ConfirmDialog),
                p,
            );
        }
        MusicDialog::Delete { index } => {
            c.ui.text(
                "Eliminar lista",
                x + 16.0,
                paint::baseline(y + 14.0, 22.0, 15.0),
                15.0,
                p.TEXT,
                true,
            );
            let name = state
                .library
                .get(*index)
                .map_or("", |playlist| playlist.name.as_str());
            let detail = format!("¿Eliminar “{name}”? Esta acción no se puede deshacer.");
            c.ui.text(
                &detail,
                x + 16.0,
                paint::baseline(y + 48.0, 40.0, 12.0),
                12.0,
                p.TEXT_MID,
                false,
            );
            dialog_buttons(
                c,
                x,
                y + h - 48.0,
                w,
                "Eliminar",
                Action::Music(MusicUiAction::ConfirmDialog),
                p,
            );
        }
        MusicDialog::ChoosePlaylist { track } => {
            let title = format!("Añadir “{}”", track.title);
            c.ui.text(
                &c.ui.truncate_ref(&title, w - 32.0, 15.0, true),
                x + 16.0,
                paint::baseline(y + 12.0, 22.0, 15.0),
                15.0,
                p.TEXT,
                true,
            );
            for (index, playlist) in state.library.iter().enumerate() {
                let oy = y + 42.0 + index as f32 * 36.0;
                if c.hovered(x + 10.0, oy, w - 20.0, 32.0) {
                    c.ui.fill_round(
                        x + 10.0,
                        oy,
                        w - 20.0,
                        32.0,
                        7.0,
                        theme::with_alpha(p.TEXT, 0.10),
                    );
                }
                c.ui.text(
                    &c.ui.truncate_ref(&playlist.name, w - 40.0, 12.0, false),
                    x + 18.0,
                    paint::baseline(oy, 32.0, 12.0),
                    12.0,
                    p.TEXT,
                    false,
                );
                c.hit(
                    x + 10.0,
                    oy,
                    w - 20.0,
                    32.0,
                    Action::Music(MusicUiAction::SelectPlaylist(index)),
                );
            }
            let create_y = y + 42.0 + rows.saturating_sub(1) as f32 * 36.0;
            c.ui.text(
                "Crear lista nueva",
                x + 18.0,
                paint::baseline(create_y, 32.0, 12.0),
                12.0,
                p.ACCENT,
                true,
            );
            c.hit(
                x + 10.0,
                create_y,
                w - 20.0,
                32.0,
                Action::Music(MusicUiAction::OpenNewPlaylistForDialog),
            );
            dialog_buttons(
                c,
                x,
                y + h - 44.0,
                w,
                "Cancelar",
                Action::Music(MusicUiAction::CancelDialog),
                p,
            );
        }
    }
}

fn dialog_buttons(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    primary: &str,
    action: Action,
    p: &Palette,
) {
    let bw = 72.0;
    let cancel_x = x + w - 16.0 - bw * 2.0 - 8.0;
    let primary_x = cancel_x + bw + 8.0;
    c.ui.fill_round(primary_x, y, bw, 32.0, 16.0, p.ACCENT);
    c.ui.text_centered(
        primary,
        primary_x + bw / 2.0,
        paint::baseline(y, 32.0, 11.0),
        11.0,
        p.TEXT_HEAD,
        true,
    );
    c.hit(primary_x, y, bw, 32.0, action);
    c.ui.fill_round(cancel_x, y, bw, 32.0, 16.0, theme::with_alpha(p.TEXT, 0.10));
    c.ui.text_centered(
        "Cancelar",
        cancel_x + bw / 2.0,
        paint::baseline(y, 32.0, 11.0),
        11.0,
        p.TEXT,
        true,
    );
    c.hit(
        cancel_x,
        y,
        bw,
        32.0,
        Action::Music(MusicUiAction::CancelDialog),
    );
}

fn draw_library(
    c: &mut Canvas,
    state: &MusicViewState<'_>,
    x: f32,
    top: f32,
    w: f32,
    h: f32,
    p: &Palette,
) {
    let scroll = state
        .scroll
        .clamp(0.0, max_library_scroll(state.library.len()));
    let mut y = top - scroll;
    let row_h = 48.0;

    text_circle(c, x + 4.0, y + 4.0, 40.0, "♥", false, p);
    c.ui.text(
        "Me gusta",
        x + 54.0,
        paint::baseline(y + 2.0, 20.0, 13.0),
        13.0,
        p.TEXT,
        true,
    );
    let count = state.liked_tracks.len();
    c.ui.text(
        &format!(
            "Lista • {} {}",
            count,
            if count == 1 { "canción" } else { "canciones" }
        ),
        x + 54.0,
        paint::baseline(y + 23.0, 18.0, 10.5),
        10.5,
        p.TEXT_MID,
        false,
    );
    c.hit(x, y, w, row_h, Action::Music(MusicUiAction::OpenLiked));
    y += row_h;

    c.ui.fill_round(
        x,
        y,
        w,
        32.0,
        16.0,
        theme::with_alpha(p.MUSIC_H_A_RGB, 0.28),
    );
    c.ui.text(
        "Importar lista de Spotify",
        x + 14.0,
        paint::baseline(y, 32.0, 11.0),
        11.0,
        p.ACCENT,
        true,
    );
    c.hit(
        x,
        y,
        w,
        32.0,
        Action::Music(MusicUiAction::OpenSpotifyImport),
    );
    y += 36.0;

    c.ui.text(
        "Tus estadísticas",
        x,
        paint::baseline(y, 22.0, 12.0),
        12.0,
        p.TEXT_MID,
        true,
    );
    y += 24.0;
    let cell_w = w / 4.0;
    let cells = [
        (
            "escuchados",
            format!(
                "{}h {}m",
                state.listened_seconds as u64 / 3600,
                state.listened_seconds as u64 / 60 % 60
            ),
        ),
        ("canciones", state.played_tracks.to_string()),
        ("me gusta", count.to_string()),
        ("listas", state.library.len().to_string()),
    ];
    for (index, (label, value)) in cells.iter().enumerate() {
        let cx = x + index as f32 * cell_w;
        c.ui.fill_round(
            cx,
            y,
            cell_w - 4.0,
            48.0,
            8.0,
            theme::with_alpha(p.TEXT, 0.06),
        );
        c.ui.text_centered(
            value,
            cx + (cell_w - 4.0) / 2.0,
            paint::baseline(y + 6.0, 22.0, 13.0),
            13.0,
            p.TEXT,
            true,
        );
        c.ui.text_centered(
            label,
            cx + (cell_w - 4.0) / 2.0,
            paint::baseline(y + 28.0, 16.0, 9.5),
            9.5,
            p.TEXT_DIM,
            false,
        );
    }
    y += 56.0;

    for (index, playlist) in state.library.iter().enumerate() {
        let py = y + index as f32 * row_h;
        if py > top + h || py + row_h < top {
            continue;
        }
        let art = playlist
            .tracks
            .first()
            .map_or("", |track| track.art.as_str());
        cover(c, x + 4.0, py + 4.0, 40.0, p, art, &playlist.name);
        c.ui.text(
            &c.ui.truncate_ref(&playlist.name, w - 96.0, 12.0, false),
            x + 54.0,
            paint::baseline(py + 2.0, 20.0, 12.0),
            12.0,
            p.TEXT,
            false,
        );
        let tracks = playlist.tracks.len();
        c.ui.text(
            &format!(
                "Lista • {} {}",
                tracks,
                if tracks == 1 { "canción" } else { "canciones" }
            ),
            x + 54.0,
            paint::baseline(py + 23.0, 18.0, 10.5),
            10.5,
            p.TEXT_MID,
            false,
        );
        c.hit(
            x,
            py,
            w - 60.0,
            row_h,
            Action::Music(MusicUiAction::OpenPlaylist(index)),
        );
        text_circle(c, x + w - 56.0, py + 9.0, 28.0, "✎", false, p);
        c.hit(
            x + w - 56.0,
            py + 9.0,
            28.0,
            28.0,
            Action::Music(MusicUiAction::OpenRenamePlaylist(index)),
        );
        text_circle(c, x + w - 24.0, py + 9.0, 28.0, "×", false, p);
        c.hit(
            x + w - 24.0,
            py + 9.0,
            28.0,
            28.0,
            Action::Music(MusicUiAction::OpenDeletePlaylist(index)),
        );
    }
    y += state.library.len() as f32 * row_h;

    c.ui.fill_round(x, y, w, row_h, 8.0, theme::with_alpha(p.TEXT, 0.06));
    c.ui.text(
        "Crear lista",
        x + 54.0,
        paint::baseline(y, row_h, 12.0),
        12.0,
        p.TEXT,
        true,
    );
    text_circle(c, x + 4.0, y + 4.0, 40.0, "+", false, p);
    c.hit(
        x,
        y,
        w,
        row_h,
        Action::Music(MusicUiAction::OpenNewPlaylist),
    );
}

fn draw_mini(c: &mut Canvas, state: &MusicViewState<'_>, x: f32, y: f32, p: &Palette) {
    let mini_art = state.current.map_or("", |track| track.art.as_str());
    cover(
        c,
        x + 12.0,
        y + 10.0,
        44.0,
        p,
        mini_art,
        state.current.map_or("", |t| &t.title),
    );
    if c.hovered(x + 12.0, y + 10.0, 44.0, 44.0) {
        c.tooltip("Ver portada", x + 34.0, y + 54.0);
    }
    let meta_x = x + 64.0;
    let title = c.ui.truncate_ref(
        state
            .current
            .map_or("Nada sonando", |track| track.title.as_str()),
        104.0,
        12.0,
        true,
    );
    c.ui.text(
        &title,
        meta_x,
        paint::baseline(y + 11.0, 17.0, 12.0),
        12.0,
        player_text(),
        true,
    );
    let artist = c.ui.truncate_ref(
        if state.buffering {
            "Cargando música"
        } else {
            state.current.map_or("Panda Music", |track| {
                if track.artist.is_empty() {
                    "Panda Music"
                } else {
                    track.artist.as_str()
                }
            })
        },
        104.0,
        11.0,
        false,
    );
    c.ui.text(
        &artist,
        meta_x,
        paint::baseline(y + 29.0, 15.0, 11.0),
        11.0,
        player_muted(),
        false,
    );
    c.hit(
        x + 12.0,
        y + 10.0,
        44.0,
        44.0,
        Action::Music(MusicUiAction::OpenFull),
    );
    if state.current.is_some() {
        c.hit_right(
            x + 12.,
            y + 10.,
            156.,
            44.,
            Action::Music(MusicUiAction::MenuCurrent),
        );
    }
    let close_x = x + MINI_W - 12.0 - 26.0;
    let max_x = close_x - 4.0 - 26.0;
    text_circle(c, max_x, y + 12.0, 26.0, "⤢", false, p);
    c.hit(
        max_x,
        y + 12.0,
        26.0,
        26.0,
        Action::Music(MusicUiAction::Maximize),
    );
    text_circle(c, close_x, y + 12.0, 26.0, "×", false, p);
    c.hit(
        close_x,
        y + 12.0,
        26.0,
        26.0,
        Action::Music(MusicUiAction::Close),
    );

    let nav_items = [
        ("Inicio", View::Home),
        ("Buscar", View::Search),
        ("Biblioteca", View::Library),
        ("Cola", View::Queue),
        ("Letras", View::Lyrics),
    ];
    let nav_x = x + 10.0;
    let nav_y = y + 58.0;
    let nav_w = MINI_W - 20.0;
    let nav_h = 18.0;
    let item_w = nav_w / nav_items.len() as f32;
    let selected = nav_items.iter().position(|(_, view)| state.view == *view);
    if let Some(selected) = selected {
        let target = selected as f32;
        let slot = anim::to(anim::key("mini-tab"), target, target, 18.0);
        c.ui.fill_round(
            nav_x + slot * item_w,
            nav_y,
            item_w,
            nav_h,
            nav_h / 2.0,
            theme::with_alpha(p.ACCENT_RGB, 0.18),
        );
    }
    for (index, (label, view)) in nav_items.iter().enumerate() {
        let ix = nav_x + index as f32 * item_w;
        let active = state.view == *view;
        let hovered = c.hovered(ix, nav_y, item_w, nav_h);
        let shown = c.ui.truncate_ref(label, item_w - 4.0, 8.5, active);
        c.ui.text_centered(
            &shown,
            ix + item_w / 2.0,
            paint::baseline(nav_y, nav_h, 8.5),
            8.5,
            if active {
                p.ACCENT_BRIGHT
            } else if hovered {
                player_text()
            } else {
                player_muted()
            },
            active,
        );
        c.hit(
            ix,
            nav_y,
            item_w,
            nav_h,
            Action::Music(MusicUiAction::OpenMiniView(*view)),
        );
    }

    let seek_y = y + 82.0;
    let current = fmt_time(state.position);
    let duration = fmt_time(state.duration);
    c.ui.text(
        current.as_str(),
        x + 12.0,
        paint::baseline(seek_y, 14.0, 9.5),
        9.5,
        player_muted(),
        false,
    );
    let bar_x = x + 44.0;
    let bar_w = MINI_W - 88.0;
    let seconds = state.duration.max(0.0);
    let frac = if seconds > 0.0 {
        (state.position / seconds).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    slider(
        c,
        bar_x,
        seek_y + 6.0,
        bar_w,
        3.0,
        frac,
        p.MUSIC_H_B,
        p,
        false,
    );
    c.hit(
        bar_x,
        seek_y - 3.0,
        bar_w,
        16.0,
        Action::MusicRange { volume: false },
    );
    c.ui.text(
        duration.as_str(),
        x + MINI_W - 40.0,
        paint::baseline(seek_y, 14.0, 9.5),
        9.5,
        player_muted(),
        false,
    );

    glyph_button(c, x + 54.0, y + 108.0, 30.0, "⏮", false, p);
    c.hit(
        x + 54.0,
        y + 108.0,
        30.0,
        30.0,
        Action::Music(MusicUiAction::Prev),
    );
    glyph_button(
        c,
        x + 102.0,
        y + 105.0,
        36.0,
        if state.playing { "⏸" } else { "▶" },
        true,
        p,
    );
    c.hit(
        x + 102.0,
        y + 105.0,
        36.0,
        36.0,
        Action::Music(MusicUiAction::TogglePlay),
    );
    glyph_button(c, x + 156.0, y + 108.0, 30.0, "⏭", false, p);
    c.hit(
        x + 156.0,
        y + 108.0,
        30.0,
        30.0,
        Action::Music(MusicUiAction::Next),
    );

    let vol_y = y + 154.0;
    c.ui.icon(
        icon::VOLUME_UP,
        x + 14.0,
        paint::baseline(vol_y, 12.0, 11.0),
        11.0,
        player_muted(),
    );
    let vol_x = x + 32.0;
    let vol_w = MINI_W - 44.0;
    let vol_frac = state.volume.clamp(0.0, 1.0) as f32;
    slider(
        c,
        vol_x,
        vol_y + 5.0,
        vol_w,
        3.0,
        vol_frac,
        p.MUSIC_H_B,
        p,
        state.focus == MusicFocus::Volume,
    );
    c.hit(
        vol_x,
        vol_y - 3.0,
        vol_w,
        16.0,
        Action::MusicRange { volume: true },
    );
}

#[derive(Clone, Copy)]
struct InlineText {
    bytes: [u8; 96],
    len: usize,
    clipped: bool,
}

impl InlineText {
    fn new() -> Self {
        Self {
            bytes: [0; 96],
            len: 0,
            clipped: false,
        }
    }

    fn from_str(value: &str) -> Self {
        let mut text = Self::new();
        text.push_str(value);
        text.finish();
        text
    }

    fn as_str(&self) -> &str {

        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    fn push_byte(&mut self, byte: u8) {
        if self.clipped {
            return;
        }
        if self.len < self.bytes.len() {
            self.bytes[self.len] = byte;
            self.len += 1;
        } else {
            self.clipped = true;
        }
    }

    fn push_str(&mut self, value: &str) {
        if self.clipped {
            return;
        }
        let room = self.bytes.len() - self.len;
        let mut end = value.len().min(room);
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        self.bytes[self.len..self.len + end].copy_from_slice(&value.as_bytes()[..end]);
        self.len += end;
        self.clipped = end < value.len();
    }

    fn push_u64(&mut self, mut value: u64) {
        let mut digits = [0u8; 20];
        let mut len = 0;
        loop {
            digits[len] = b'0' + (value % 10) as u8;
            len += 1;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        for digit in digits[..len].iter().rev() {
            self.push_byte(*digit);
        }
    }

    fn finish(&mut self) {
        if !self.clipped {
            return;
        }
        while self.len + 3 > self.bytes.len() {
            let start = self.as_str().char_indices().last().map_or(0, |(i, _)| i);
            self.len = start;
        }
        self.clipped = false;
        self.push_str("…");
    }
}

fn fmt_time(seconds: f64) -> InlineText {
    let mut text = InlineText::new();
    if !seconds.is_finite() || seconds < 0.0 {
        text.push_str("0:00");
        return text;
    }
    let minutes = (seconds / 60.0) as u64;
    let remainder = (seconds % 60.0) as u64;
    text.push_u64(minutes);
    text.push_byte(b':');
    if remainder < 10 {
        text.push_byte(b'0');
    }
    text.push_u64(remainder);
    text
}

fn percent_text(value: f64) -> InlineText {
    let mut text = InlineText::new();
    text.push_u64(value.round().max(0.0) as u64);
    text.push_byte(b'%');
    text
}

fn full_artist_text(track: Option<&Track>) -> InlineText {
    let Some(track) = track else {
        return InlineText::new();
    };
    let artist = track.artist.trim();
    let album = track.album.as_deref().unwrap_or("").trim();
    let mut text = InlineText::new();
    if artist.is_empty() && album.is_empty() {
        text.push_str("YouTube Music");
    } else {
        if !artist.is_empty() {
            text.push_str(artist);
        }
        if !album.is_empty() {
            if !artist.is_empty() {
                text.push_str(" • ");
            }
            text.push_str(album);
        }
    }
    text.finish();
    text
}

fn lyrics_header_text(track: &Track) -> InlineText {
    let title = if track.title.trim().is_empty() {
        "Nada sonando"
    } else {
        track.title.trim()
    };
    let artist = if track.artist.trim().is_empty() {
        "YouTube Music"
    } else {
        track.artist.trim()
    };
    let mut text = InlineText::new();
    text.push_str(title);
    text.push_str(" • ");
    text.push_str(artist);
    text.finish();
    text
}

fn fraction_at(c: &Canvas, x: f32, w: f32) -> f32 {
    if w <= 0.0 {
        0.0
    } else {
        ((c.mouse.0 - x) / w).clamp(0.0, 1.0)
    }
}

fn cover(c: &mut Canvas, x: f32, y: f32, size: f32, p: &Palette, url: &str, seed: &str) {
    if let Some(texture) = music_art::texture(url) {
        let tw = texture.width();
        let th = texture.height();
        let side = tw.min(th).max(1.0);
        let sx = ((tw - side) * 0.5).floor();
        let sy = ((th - side) * 0.5).floor();
        draw_texture_ex(
            &texture,
            x,
            y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(sx, sy, side, side)),
                dest_size: Some(vec2(size, size)),
                ..Default::default()
            },
        );
        c.ui.stroke_round(x, y, size, size, 5.0, 1.0, Color::new(1.0, 1.0, 1.0, 0.12));
        return;
    }
    if !url.is_empty() {
        music_art::request(url);
    }

    let colors = [
        (0x37, 0x81, 0x78),
        (0x8b, 0x59, 0x88),
        (0xab, 0x68, 0x49),
        (0x44, 0x71, 0x9b),
        (0x7d, 0x79, 0x40),
    ];
    let hash = seed
        .bytes()
        .take(64)
        .fold(0u32, |n, b| n.wrapping_mul(31) + u32::from(b));
    let (r, g, b) = colors[hash as usize % colors.len()];
    let tint = if seed.is_empty() {
        p.MUSIC_H_A
    } else {
        paint::rgb(r, g, b)
    };
    c.ui.fill_linear_grad_round(
        x,
        y,
        size,
        size,
        5.,
        140.,
        tint,
        super::screens::mix(tint, BLACK, 0.58),
    );
    let (cx, cy) = (x + size * 0.5, y + size * 0.5);
    let r = size * 0.22;
    draw_circle(cx, cy, r, Color::new(1., 1., 1., 0.12));

    c.ui.fill_round(cx - r * 0.15, cy - r * 0.75, r * 0.18, r * 1.25, 1.0, Color::new(1.,1.,1.,0.78));
    c.ui.fill_round(cx + r * 0.55, cy - r * 0.55, r * 0.18, r * 1.05, 1.0, Color::new(1.,1.,1.,0.78));
    c.ui.fill_rect(cx - r * 0.05, cy - r * 0.75, r * 0.78, r * 0.16, Color::new(1.,1.,1.,0.78));
    draw_circle(cx - r * 0.28, cy + r * 0.52, r * 0.28, Color::new(1.,1.,1.,0.78));
    draw_circle(cx + r * 0.42, cy + r * 0.52, r * 0.28, Color::new(1.,1.,1.,0.78));
}

fn draw_equalizer(c: &mut Canvas, x: f32, bottom: f32, playing: bool, p: &Palette) {
    for index in 0..3 {
        let wave = anim::wave(c.now * 7.0 + index as f32 * 1.4);
        let h = if playing { 4.0 + 7.0 * wave } else { 3.0 };
        let color = if playing {
            p.ACCENT
        } else {
            theme::with_alpha(p.TEXT, 0.28)
        };
        c.ui.fill_round(x + index as f32 * 3.5, bottom - h, 2.0, h, 1.0, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn slider(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fraction: f32,
    fill: Color,
    p: &Palette,
    focused: bool,
) {
    if w <= 0.0 {
        return;
    }
    c.ui.fill_round(
        x,
        y,
        w,
        h,
        h / 2.0,
        if focused {
            theme::with_alpha(p.TEXT, 0.45)
        } else {
            theme::with_alpha(p.TEXT, 0.25)
        },
    );
    let filled = w * fraction.clamp(0.0, 1.0);
    if filled > 0.5 {
        c.ui.fill_round(x, y, filled, h, h / 2.0, fill);
    }

    let over = c.hovered(x - 4.0, y - 7.0, w + 8.0, h + 14.0);
    let t = anim::toggle(anim::rect_key("slider", x, y, w), over || focused);
    if t <= 0.001 {
        return;
    }
    let thumb = 8. + 4. * t;
    c.ui.fill_round(
        x + filled - thumb / 2.0,
        y + h / 2.0 - thumb / 2.0,
        thumb,
        thumb,
        thumb / 2.0,
        theme::with_alpha(WHITE, t),
    );
}

fn control_icon(c: &Canvas, label: &str, cx: f32, cy: f32, s: f32, color: Color) -> bool {
    let tri = |from: f32, to: f32| {
        c.ui.fill_triangle(
            (cx + from, cy - s * 0.5),
            (cx + from, cy + s * 0.5),
            (cx + to, cy),
            color,
        );
    };
    let bar = |dx: f32, w: f32| {
        c.ui.fill_round(cx + dx, cy - s * 0.5, w, s, w * 0.4, color);
    };
    match label {
        "▶" => tri(-s * 0.32, s * 0.50),
        "⏸" => {
            bar(-s * 0.38, s * 0.26);
            bar(s * 0.12, s * 0.26);
        }
        "⏮" => {
            bar(-s * 0.50, s * 0.18);
            tri(s * 0.45, -s * 0.30);
        }
        "⏭" => {
            tri(-s * 0.45, s * 0.30);
            bar(s * 0.32, s * 0.18);
        }
        "♡" | "♥" => {

            let points = [
                (0., 0.48),
                (-0.37, 0.15),
                (-0.5, -0.07),
                (-0.47, -0.29),
                (-0.32, -0.43),
                (-0.13, -0.42),
                (0., -0.29),
                (0.13, -0.42),
                (0.32, -0.43),
                (0.47, -0.29),
                (0.5, -0.07),
                (0.37, 0.15),
            ];
            for n in 0..points.len() {
                let (a, b) = points[n];
                let (d, e) = points[(n + 1) % points.len()];
                if label == "♥" {
                    c.ui.fill_triangle(
                        (cx, cy),
                        (cx + a * s, cy + b * s),
                        (cx + d * s, cy + e * s),
                        color,
                    );
                } else {
                    c.ui.line(cx + a * s, cy + b * s, cx + d * s, cy + e * s, 1.45, color);
                }
            }
        }
        "→" => {
            c.ui.line(cx - s * 0.42, cy, cx + s * 0.42, cy, 1.5, color);
            for dy in [-0.3, 0.3] {
                c.ui.line(cx + s * 0.42, cy, cx + s * 0.1, cy + s * dy, 1.5, color);
            }
        }
        "⌄" => {
            c.ui.line(cx - s * 0.4, cy - s * 0.18, cx, cy + s * 0.2, 1.6, color);
            c.ui.line(cx, cy + s * 0.2, cx + s * 0.4, cy - s * 0.18, 1.6, color);
        }
        "×" => {
            let d = s * 0.38;
            c.ui.line(cx - d, cy - d, cx + d, cy + d, 1.6, color);
            c.ui.line(cx - d, cy + d, cx + d, cy - d, 1.6, color);
        }
        "⤢" => {
            let d = s * 0.42;
            let k = s * 0.36;
            c.ui.line(cx - d, cy + d, cx + d, cy - d, 1.5, color);
            c.ui.line(cx + d, cy - d, cx + d - k, cy - d, 1.5, color);
            c.ui.line(cx + d, cy - d, cx + d, cy - d + k, 1.5, color);
            c.ui.line(cx - d, cy + d, cx - d + k, cy + d, 1.5, color);
            c.ui.line(cx - d, cy + d, cx - d, cy + d - k, 1.5, color);
        }
        _ => return false,
    }
    true
}

fn text_circle(c: &mut Canvas, x: f32, y: f32, size: f32, label: &str, active: bool, p: &Palette) {
    let hovered = c.hovered(x, y, size, size);
    let t = anim::toggle(anim::rect_key("circle", x, y, size), hovered);
    let bg = if active {
        theme::with_alpha(p.ACCENT_RGB, 0.18 + 0.08 * t)
    } else {
        theme::with_alpha(p.TEXT, 0.10 * t)
    };
    c.ui.fill_round(x, y, size, size, size / 2.0, bg);
    let color = if active {
        p.ACCENT
    } else if hovered {
        p.TEXT
    } else {
        p.TEXT_MID
    };
    if control_icon(c, label, x + size / 2.0, y + size / 2.0, size * 0.40, color) {
        return;
    }
    let glyph_size = size * 0.55;
    c.ui.text_centered(
        label,
        x + size / 2.0,
        paint::baseline(y, size, glyph_size),
        glyph_size,
        color,
        true,
    );
}

fn glyph_button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    size: f32,
    label: &str,
    primary: bool,
    p: &Palette,
) {
    let hovered = c.hovered(x, y, size, size);
    let t = anim::toggle(anim::rect_key("glyph", x, y, size), hovered);
    let color = if primary {
        let s = size + 2.0 * t;
        c.ui.fill_round(x - t, y - t, s, s, s / 2.0, p.ACCENT);
        theme::readable_on(p.ACCENT)
    } else {
        c.ui.fill_round(
            x,
            y,
            size,
            size,
            size / 2.0,
            theme::with_alpha(p.TEXT, 0.10 * t),
        );
        if hovered {
            p.TEXT
        } else {
            p.TEXT_MID
        }
    };
    if control_icon(c, label, x + size / 2.0, y + size / 2.0, size * 0.36, color) {
        return;
    }
    let glyph_size = size * 0.48;
    c.ui.text_centered(
        label,
        x + size / 2.0,
        paint::baseline(y, size, glyph_size),
        glyph_size,
        color,
        true,
    );
}

fn pill(c: &mut Canvas, x: f32, y: f32, w: f32, label: &str, action: Action, p: &Palette) {
    let hovered = c.hovered(x, y, w, 28.0);
    c.ui.fill_round(
        x,
        y,
        w,
        28.0,
        14.0,
        theme::with_alpha(p.ACCENT_RGB, if hovered { 0.30 } else { 0.18 }),
    );
    c.ui.stroke_round(
        x,
        y,
        w,
        28.0,
        14.0,
        1.0,
        theme::with_alpha(p.ACCENT_RGB, if hovered { 0.65 } else { 0.42 }),
    );
    c.ui.text_centered(
        label,
        x + w / 2.0,
        paint::baseline(y, 28.0, 11.0),
        11.0,
        p.ACCENT,
        true,
    );
    c.hit(x, y, w, 28.0, action);
}

fn draw_toast(c: &mut Canvas, state: &MusicViewState<'_>, x: f32, y: f32, p: &Palette) {
    if let Some(text) = state.notice {
        let size = 12.0;
        let tw = c.ui.width(text, size, true) + 28.0;
        let tx = x + (PANEL_W - tw) / 2.0;
        let ty = y + PANEL_H - 128.0 - 26.0;
        c.ui.fill_round(tx, ty, tw, 26.0, 13.0, p.TEXT);
        c.ui.text_centered(
            text,
            tx + tw / 2.0,
            paint::baseline(ty, 26.0, size),
            size,
            Color::new(0.0, 0.0, 0.0, 1.0),
            true,
        );
    }
}

