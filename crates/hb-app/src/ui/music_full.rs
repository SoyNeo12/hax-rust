use super::*;
use crate::content::music::types::RepeatMode;
use std::cell::OnceCell;

#[derive(Clone, Copy, PartialEq)]
#[repr(usize)]
enum Icon {
    Collapse,
    Heart,
    HeartFilled,
    Shuffle,
    Prev,
    Play,
    Pause,
    Next,
    Repeat,
    RepeatOne,
    Volume,
    Lyrics,
    Radio,
    Queue,
}
thread_local! { static ICONS: OnceCell<Texture2D> = const { OnceCell::new() }; }
fn icon(glyph: Icon, cx: f32, cy: f32, size: f32, tint: Color) {
    ICONS.with(|slot| {
        let atlas = slot.get_or_init(|| {
            paint::rasterize_svg(include_str!("../../images/icons/music-transport.svg"))
        });
        draw_texture_ex(
            atlas,
            cx - size / 2.,
            cy - size / 2.,
            tint,
            DrawTextureParams {
                source: Some(Rect::new(glyph as usize as f32 * 72., 0., 72., 72.)),
                dest_size: Some(vec2(size, size)),
                ..Default::default()
            },
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn button(
    c: &mut Canvas,
    r: Rect,
    glyph: Icon,
    size: f32,
    on: bool,
    action: MusicUiAction,
    p: &Palette,
) {
    let center = r.center();
    let primary = matches!(glyph, Icon::Play | Icon::Pause);
    let over = c.hovered(r.x, r.y, r.w, r.h);

    let control = match glyph {
        Icon::HeartFilled => Icon::Heart,
        Icon::Pause => Icon::Play,
        Icon::RepeatOne => Icon::Repeat,
        other => other,
    };
    let key = anim::key("full-button") ^ control as u64;
    let hover = anim::toggle(key, over);
    let down = anim::toggle(!key, over && is_mouse_button_down(MouseButton::Left));
    let scale = if anim::reduced() {
        1.
    } else {
        1. + if primary { 0.07 * hover } else { 0. } - 0.08 * down
    };
    let bg = if primary {
        p.ACCENT_BRIGHT
    } else if on {
        theme::with_alpha(p.ACCENT_RGB, 0.16 + 0.08 * hover)
    } else {
        theme::with_alpha(player_text(), 0.08 * hover)
    };
    let d = r.w * scale;
    if bg.a > 0.001 {
        c.ui.fill_round(center.x - d / 2., center.y - d / 2., d, d, d / 2., bg);
    }
    let ink = if primary {
        theme::readable_on(p.ACCENT_BRIGHT)
    } else if on {
        p.ACCENT_BRIGHT
    } else {
        super::super::screens::mix(dim(), player_text(), hover)
    };
    icon(glyph, center.x, center.y, size * scale, ink);
    c.hit(r.x, r.y, r.w, r.h, Action::Music(action));
}
fn dim() -> Color {
    player_muted()
}

fn range(c: &mut Canvas, r: Rect, fraction: f32, volume: bool, p: &Palette) {
    let over = c.hovered(r.x, r.y, r.w, r.h);
    let hover = anim::toggle(
        anim::key(if volume { "full-volume" } else { "full-seek" }),
        over,
    );
    let cy = r.center().y;
    let fill = r.w * fraction.clamp(0., 1.);
    c.ui.fill_round(r.x, cy - 2., r.w, 4., 2., theme::with_alpha(player_text(), 0.24));
    if fill > 0. {
        c.ui.fill_round(
            r.x,
            cy - 2.,
            fill,
            4.,
            2.,
            super::super::screens::mix(player_coral(), p.ACCENT_BRIGHT, hover),
        );
    }
    if hover > 0.001 {
        draw_circle(r.x + fill, cy, 6., theme::with_alpha(player_text(), hover));
    }
    c.hit(r.x, r.y, r.w, r.h, Action::MusicRange { volume });
}

pub(super) fn draw(c: &mut Canvas, state: &MusicViewState<'_>, p: &Palette, y: f32) {
    let r = Rect::new(0., y, PANEL_W, PANEL_H);
    c.ui.fill_round(r.x, r.y, r.w, r.h, 16., player_ink());
    draw_pm_background(c, state, r, true);
    c.ui.fill_round_stops(
        r.x,
        r.y,
        r.w,
        r.h,
        16.,
        &[
            (0., theme::with_alpha(player_ink(), 0.12)),
            (0.48, theme::with_alpha(player_ink(), 0.42)),
            (1., theme::with_alpha(player_ink(), 0.97)),
        ],
    );
    c.ui.stroke_round(r.x, r.y, r.w, r.h, 16., 1., Color::new(0.82, 0.9, 0.84, 0.12));

    button(
        c,
        Rect::new(16., y + 10., 36., 36.),
        Icon::Collapse,
        21.,
        false,
        MusicUiAction::CloseFull,
        p,
    );
    button(
        c,
        Rect::new(308., y + 10., 36., 36.),
        if state.liked {
            Icon::HeartFilled
        } else {
            Icon::Heart
        },
        19.,
        state.liked,
        MusicUiAction::Like,
        p,
    );

    let appear = state.current.map_or(1., |track| {
        anim::to(
            anim::key("full-sleeve") ^ anim::key(&track.video_id),
            0.,
            1.,
            15.,
        )
    });
    let d = 224. * (0.975 + 0.025 * appear);
    let art_x = (r.w - d) / 2.;
    let art_y = y + 54. + (1. - appear) * 4.;
    c.ui.soft_shadow(
        art_x,
        art_y,
        d,
        d,
        14.,
        34.,
        14.,
        theme::with_alpha(BLACK, 0.55),
    );
    c.ui.fill_round(
        art_x + 4.,
        art_y + 5.,
        d,
        d,
        16.,
        theme::with_alpha(player_coral(), 0.68),
    );
    c.ui.fill_round(art_x - 3., art_y - 3., d + 6., d + 6., 18., player_raised());
    let art = state.current.map_or("", |track| track.art.as_str());
    let seed = state.current.map_or("", |track| track.video_id.as_str());
    if let Some(texture) = music_art::texture(art) {
        c.ui.draw_texture_round4(&texture, art_x, art_y, d, d, [14.; 4], None, WHITE);
    } else {
        cover(c, art_x, art_y, d, p, art, seed);
    }
    c.ui.stroke_round(art_x, art_y, d, d, 14., 1., Color::new(1., 1., 1., 0.14));
    if state.current.is_some() {
        c.hit_right(
            art_x,
            art_y,
            d,
            d,
            Action::Music(MusicUiAction::MenuCurrent),
        );
    }

    let title = c.ui.truncate_ref(
        state.current.map_or("Nada sonando", |track| track.title.as_str()),
        316.,
        19.5,
        true,
    );
    c.ui.text(
        &title,
        22.,
        paint::baseline(y + 286., 26., 19.5),
        19.5,
        player_text(),
        true,
    );
    let artist = if state.buffering {
        InlineText::from_str("Cargando música")
    } else {
        full_artist_text(state.current)
    };
    let artist = c.ui.truncate_ref(artist.as_str(), 316., 11.5, false);
    c.ui.text(
        &artist,
        22.,
        paint::baseline(y + 314., 18., 11.5),
        11.5,
        dim(),
        false,
    );
    if state.current.is_some() {
        c.hit_right(
            20.,
            y + 278.,
            320.,
            56.,
            Action::Music(MusicUiAction::MenuCurrent),
        );
    }

    let seconds = state.duration.max(0.);
    let current = fmt_time(state.position);
    let total = fmt_time(seconds);
    c.ui.text(
        current.as_str(),
        22.,
        paint::baseline(y + 346., 16., 9.5),
        9.5,
        player_muted(),
        false,
    );
    c.ui.text_centered(
        total.as_str(),
        338.,
        paint::baseline(y + 346., 16., 9.5),
        9.5,
        player_muted(),
        false,
    );
    range(
        c,
        Rect::new(58., y + 346., 244., 16.),
        if seconds > 0. {
            (state.position / seconds) as f32
        } else {
            0.
        },
        false,
        p,
    );

    let controls = [
        (
            44.,
            42.,
            18.,
            Icon::Shuffle,
            state.shuffle,
            MusicUiAction::ToggleShuffle,
        ),
        (112., 42., 22., Icon::Prev, false, MusicUiAction::Prev),
        (
            180.,
            52.,
            23.,
            if state.playing { Icon::Pause } else { Icon::Play },
            false,
            MusicUiAction::TogglePlay,
        ),
        (248., 42., 22., Icon::Next, false, MusicUiAction::Next),
        (
            316.,
            42.,
            18.,
            if state.repeat == RepeatMode::One {
                Icon::RepeatOne
            } else {
                Icon::Repeat
            },
            state.repeat != RepeatMode::Off,
            MusicUiAction::CycleRepeat,
        ),
    ];
    for (cx, hit, size, glyph, on, action) in controls {
        button(
            c,
            Rect::new(cx - hit / 2., y + 382., hit, hit),
            glyph,
            size,
            on,
            action,
            p,
        );
    }

    icon(Icon::Volume, 27., y + 482., 15., player_muted());
    range(
        c,
        Rect::new(44., y + 474., 164., 16.),
        state.volume as f32,
        true,
        p,
    );
    for (cx, glyph, on, action) in [
        (
            246.,
            Icon::Lyrics,
            state.view == View::Lyrics,
            MusicUiAction::ToggleLyrics,
        ),
        (293., Icon::Radio, false, MusicUiAction::CurrentSimilar),
        (
            340.,
            Icon::Queue,
            false,
            MusicUiAction::OpenView(View::Queue),
        ),
    ] {
        button(
            c,
            Rect::new(cx - 19., y + 463., 38., 38.),
            glyph,
            17.,
            on,
            action,
            p,
        );
    }
}
