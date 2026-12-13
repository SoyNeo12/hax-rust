use super::layout;
use super::paint::{self, icon};
use super::screens::{self, paint_button, spaced_label, ButtonStyle, Canvas};
use super::{anim, theme, Action, Dialog, Focus, RoomFilter, Shell};
use macroquad::prelude::*;

pub(super) fn draw(shell: &Shell, c: &mut Canvas) {
    c.ui.background();
    let p = theme::get();
    let w = (c.width() - 20.0).clamp(1.0, 1000.0);
    let x = (c.width() - w) / 2.0;
    let head = if screens::header_visible(shell) {
        56.0
    } else {
        0.0
    };
    let avail = (c.height() - head - 12.0).max(1.0);
    let total_h = (avail * 0.95).min(710.0);
    let top = head + (avail - total_h) * 0.5 + 6.0 + (1.0 - shell.screen_alpha()) * 18.0;
    let lines = shell
        .notice
        .as_deref()
        .map(screens::strip_html)
        .filter(|s| !s.trim().is_empty())
        .map(|s| screens::wrap_ui(c, &s, w - 52.0, 14.0))
        .unwrap_or_default();
    let notice = if lines.is_empty() {
        0.0
    } else if total_h < 300.0 || lines.len() > 3 {

        c.ui.fill_round(x, top, w, 26., 7., p.CHIP);
        let line =
            c.ui.truncate(&format!("Notice  ·  {}", lines[0]), w - 56., 12., false);
        c.ui.text(
            &line,
            x + 10.,
            paint::baseline(top, 26., 12.),
            12.,
            p.TEXT_HEAD,
            false,
        );
        c.ui.icon_centered(
            icon::CANCEL,
            x + w - 14.,
            paint::baseline(top, 26., 12.),
            12.,
            p.TEXT_DIM,
        );
        c.hit(x, top, w - 28., 26., Action::ReadRoomNotice);
        c.hit(x + w - 28., top, 28., 26., Action::CloseNotice);
        30.
    } else {
        let h = 20.0 + lines.len() as f32 * 21.0;
        screens::draw_notice(c, x, top, w, h, &lines);
        h + 8.0
    };
    let y = top + notice;
    let h = (total_h - notice).max(1.0);
    let rail = w >= 680.0 && h >= 425.0;
    let pad = if rail { 24.0 } else { 10.0 };
    let tx = x + pad;
    let tw = w - 2.0 * pad;
    screens::surface(c, x, y, w, h, 18.0, p.PANEL2_A, p.PANEL2_B);
    let rows = shell.room_rows();
    let count = if rows.indices.len() == shell.rooms().len() {
        format!("{} rooms", rows.indices.len())
    } else {
        format!("{} of {} rooms", rows.indices.len(), shell.rooms().len())
    };
    let meta = format!("{} players  ·  {count}", rows.players);
    let short = h < 310.0;
    let title_h = if short { 30.0 } else { 47.0 };
    c.ui.text(
        "Room list",
        tx,
        y + title_h - 12.0,
        if short { 20.0 } else { 27.0 },
        p.TEXT_HEAD,
        true,
    );
    c.ui.text(
        &meta,
        x + w - pad - c.ui.width(&meta, 12.0, false),
        y + title_h - 13.0,
        12.0,
        p.TEXT_DIM,
        false,
    );
    c.ui.fill_rect(tx, y + title_h, tw, 1.0, p.with_alpha(p.TEXT_DIM, 0.19));
    let list_w = if rail { tw - 182.0 } else { tw };
    let search_y = y + title_h + if short { 4.0 } else { 12.0 };
    let tool_h = if short { 23.0 } else { 32.0 };
    let (_, error, _) = shell.rooms_status();
    let refresh_blocked = shell.room_refresh_blocked();
    let footer = y + h - if short { 24.0 } else { 38.0 };
    let list_y = if rail {
        search_y
    } else {
        search_y + tool_h + 5.0
    };
    search(c, shell, tx, list_y, list_w, tool_h);
    let heading = list_y + tool_h + 3.0;
    let row_top = heading + if short { 0.0 } else { 24.0 };
    let row_bottom = footer - 5.0 - if error.is_some() { 18.0 } else { 0.0 };
    table(c, shell, tx, heading, row_top, row_bottom, list_w);
    if let Some(msg) = error {
        let retry = shell.room_refresh_wait_seconds();
        let detail = retry.map_or_else(
            || msg.to_string(),
            |seconds| format!("HTTP 429 · retry in {seconds}s"),
        );
        let detail = if shell.rooms().is_empty() {
            detail
        } else {
            format!("{detail} · showing previous list")
        };
        let msg = c
            .ui
            .truncate(&format!("Error: {detail}"), list_w, 12.0, false);
        c.ui.text(&msg, tx, footer - 5.0, 12.0, p.TEAM_RED_TEXT, false);
    }
    filters(c, shell, tx, footer);
    if rail {
        let ax = tx + list_w + 20.0;
        c.ui.fill_rect(
            ax - 10.0,
            search_y,
            1.0,
            footer + 24.0 - search_y,
            p.with_alpha(p.TEXT_HEAD, 0.08),
        );
        spaced_label(
            c,
            "ACTIONS",
            ax + 3.0,
            search_y + 13.0,
            10.0,
            1.4,
            p.TEXT_DIM,
        );
        tools(
            c,
            shell,
            ax,
            search_y + 24.0,
            162.0,
            footer + 24.0,
            true,
            tool_h,
            refresh_blocked,
        );
    } else {
        tools(
            c,
            shell,
            tx,
            search_y,
            tw,
            0.0,
            false,
            tool_h,
            refresh_blocked,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn tools(
    c: &mut Canvas,
    shell: &Shell,
    x: f32,
    y: f32,
    w: f32,
    bottom: f32,
    rail: bool,
    h: f32,
    refresh_blocked: bool,
) {
    let mut tip = None;
    let actions = [
        (
            Some(icon::LOGIN),
            "Join room",
            Action::JoinSelectedRoom,
            shell.selected_room().is_some(),
        ),
        (Some(icon::PLUS), "Create room", Action::CreateRoom, true),
        (
            Some(icon::CW),
            "Refresh",
            Action::RefreshRooms,
            !refresh_blocked,
        ),
        (None, "Favorites", Action::ToggleFavoritesOnly, true),
        (Some(icon::PLAY), "Replays", Action::OpenReplayFile, true),
        (
            Some(icon::COG),
            "Settings",
            Action::OpenDialog(Dialog::Settings),
            true,
        ),
        (Some(icon::LOGIN), "Change nick", Action::ChangeNick, true),
    ];
    let gap = if rail { 6.0 } else { 3.0 };
    let bw = if rail { w } else { (w - gap * 6.0) / 7.0 };
    for (i, (glyph, label, action, enabled)) in actions.into_iter().enumerate() {
        let bx = if rail { x } else { x + i as f32 * (bw + gap) };
        let by = if !rail {
            y
        } else if i < 4 {
            y + i as f32 * (h + gap)
        } else {
            bottom - h - (6 - i) as f32 * (h + gap)
        };
        let hover = c.hovered(bx, by, bw, h);
        let style = if !enabled {
            ButtonStyle::Disabled
        } else if i == 0 {
            ButtonStyle::Ok
        } else {
            ButtonStyle::Blue
        };
        let (fg, dy) = paint_button(c, bx, by, bw, h, style, hover && enabled);
        let base = paint::baseline(by + dy, h, 14.0);
        let cx = if rail { bx + 20.0 } else { bx + bw / 2.0 };
        if let Some(glyph) = glyph {
            c.ui.icon_centered(glyph, cx, base, 14.0, fg);
        } else {
            let active = shell.favorites_only;
            favorite_mark(
                cx,
                by + dy + h / 2.,
                active,
                if active { theme::get().STAR_ON } else { fg },
            );
            if active {
                c.ui.stroke_round(bx, by, bw, h, 10.0, 1.2, theme::get().STAR_ON);
            }
        }
        if rail {
            c.ui.text_semibold(label, bx + 36.0, base, 14.0, fg);
        } else if hover {
            tip = Some((label, cx, by + h));
        }
        if enabled {
            c.hit(bx, by, bw, h, action);
        }
    }
    if let Some((label, tx, ty)) = tip {
        c.tooltip(label, tx, ty);
    }
}

fn favorite_mark(cx: f32, cy: f32, filled: bool, ink: Color) {
    const STAR: [(f32, f32); 10] = [
        (0., -1.),
        (0.24, -0.33),
        (0.95, -0.31),
        (0.38, 0.12),
        (0.59, 0.81),
        (0., 0.40),
        (-0.59, 0.81),
        (-0.38, 0.12),
        (-0.95, -0.31),
        (-0.24, -0.33),
    ];
    let point = |i: usize| vec2(cx + 7.0 * STAR[i].0, cy + 7.0 * STAR[i].1);
    for i in 0..STAR.len() {
        let a = point(i);
        let b = point((i + 1) % STAR.len());
        if filled {
            draw_triangle(vec2(cx, cy), a, b, ink);
        }
        draw_line(a.x, a.y, b.x, b.y, 1.25, ink);
    }
}

fn search(c: &mut Canvas, shell: &Shell, x: f32, y: f32, w: f32, h: f32) {
    let p = theme::get();
    let focus = shell.focus == Focus::RoomSearch;
    c.ui.fill_round(x, y, w, h, 8.0, p.INPUT);
    c.ui.stroke_round(
        x,
        y,
        w,
        h,
        8.0,
        1.0,
        if focus {
            p.FOCUS
        } else {
            p.with_alpha(p.TEXT_HEAD, 0.16)
        },
    );
    let cy = y + h * 0.5;
    draw_circle_lines(x + 15.0, cy - 1.0, 4.0, 1.4, p.TEXT_DIM);
    c.ui.line(x + 18.0, cy + 2.0, x + 22.0, cy + 6.0, 1.4, p.TEXT_DIM);
    let tx = x + 31.0;
    let value = c.ui.truncate(&shell.room_search, w - 46.0, 14.0, false);
    let (label, ink) = if value.is_empty() {
        ("Search by name", p.TEXT_DIM)
    } else {
        (value.as_str(), p.TEXT)
    };
    c.ui.text(label, tx, paint::baseline(y, h, 14.0), 14.0, ink, false);
    if focus {
        c.ui.caret(
            tx + c.ui.width(&value, 14.0, false) + 1.,
            y + 5.,
            h - 10.,
            p.TEXT_HEAD,
        );
    }
    c.hit(x, y, w, h, Action::Focus(Focus::RoomSearch));
}

fn table(c: &mut Canvas, shell: &Shell, x: f32, head: f32, top: f32, bottom: f32, w: f32) {
    let p = theme::get();
    let narrow = w < 460.;
    let star = x + w - 33.;
    let dist = star - if narrow { 64. } else { 90. };
    let lock = dist - if narrow { 24. } else { 52. };
    let count = lock - if narrow { 44. } else { 63. };
    if top > head {
        c.ui.text("NAME", x + 9., head + 16., 10., p.TEXT_DIM, true);
        c.ui.text("PLAYERS", count, head + 16., 10., p.TEXT_DIM, true);
        if !narrow {
            c.ui.text("PASS", lock, head + 16., 10., p.TEXT_DIM, true);
        }
        c.ui.text("DISTANCE", dist, head + 16., 10., p.TEXT_DIM, true);
    }
    let visible = shell.visible_rooms();
    let viewport = (bottom - top).max(0.0);
    shell.rooms.viewport.set(Some(viewport));
    if viewport <= 0.0 {
        return;
    }
    let row = layout::row_height(shell.settings.density);
    let max = (visible.len() as f32 * row - viewport).max(0.);
    let scroll = shell.room_scroll().clamp(0., max);
    c.ui.clip(Rect::new(x, top, w, viewport));
    let selected_room = shell.selected_room();
    let (lat, lon) = shell.room_coordinates();
    for i in layout::row_window(scroll, viewport, row, visible.len()) {
        let index = visible[i];
        let r = &shell.rooms()[index];
        let y = top + i as f32 * row - scroll;
        let hit_y = y.max(top);
        let hit_h = (y + row).min(bottom) - hit_y;
        let hover = c.hovered(x, hit_y, w, hit_h);
        let selected = selected_room == Some(index);
        let fav = shell.is_favorite(&r.name);
        let glow = anim::toggle(anim::key(&r.id), hover);
        if selected || fav {
            c.ui.fill_round(
                x,
                y + 1.,
                w - 8.,
                row - 2.,
                5.,
                p.accent(if selected { 0.19 } else { 0.09 }),
            );
            c.ui.fill_round(x, y + 5., 3., row - 10., 1.5, p.ACCENT);
        } else if glow > 0.001 || i % 2 == 0 {
            c.ui.fill_round(
                x,
                y + 1.,
                w - 8.,
                row - 2.,
                5.,
                p.with_alpha(
                    p.TEXT_HEAD,
                    (if i % 2 == 0 { 0.033 } else { 0.0 }) + 0.07 * glow,
                ),
            );
        }
        let text = if r.version < 9 {
            p.TEXT_MUTED
        } else {
            p.TEXT_HEAD
        };
        let base = paint::baseline(y, row, 14.);
        let name = c.ui.truncate(&r.name, count - x - 17., 14., false);
        c.ui.text(&name, x + 9., base, 14., text, false);
        c.ui.text(
            &format!("{}/{}", r.players, r.max_players),
            count,
            base,
            13.,
            p.TEXT_SOFT,
            false,
        );
        c.ui.icon(
            if r.password_protected {
                icon::LOCK
            } else {
                icon::LOCK_OPEN
            },
            lock + 2.,
            base,
            12.,
            if r.password_protected {
                p.GOLD
            } else {
                p.TEXT_DIM
            },
        );
        c.ui.flag(&r.country, dist, y + (row - 11.) / 2.);
        let km = r.distance_km(lat, lon) as i64;
        c.ui.text(
            &format!("{km} km"),
            dist + 19.,
            base,
            if narrow { 10. } else { 12. },
            p.TEXT_DIM,
            false,
        );
        favorite_mark(
            star + 10.,
            y + row / 2.,
            fav,
            if fav { p.STAR_ON } else { p.TEXT_DIM },
        );
        c.hit(x, hit_y, star - x - 2., hit_h, Action::SelectRoom(index));
        c.hit(
            star - 2.,
            hit_y,
            24.,
            hit_h,
            Action::ToggleFavorite(r.name.clone()),
        );
    }
    if visible.is_empty() {
        let (loading, error, _) = shell.rooms_status();
        let label = if loading {
            "Loading rooms…"
        } else if error.is_some() {
            "Could not load room list"
        } else {
            "No rooms match these filters"
        };
        c.ui.text_centered(
            label,
            x + w / 2.,
            paint::baseline(top, viewport, 14.),
            14.,
            p.TEXT_SOFT,
            true,
        );
    }
    if max > 0.0 {
        let thumb = (viewport * viewport / (visible.len() as f32 * row))
            .max(22.0)
            .min(viewport);
        let ty = top + scroll / max * (viewport - thumb);
        c.ui.fill_round(
            x + w - 5.,
            top,
            4.,
            viewport,
            2.,
            p.with_alpha(p.TEXT_HEAD, 0.08),
        );
        c.ui.fill_round(x + w - 5., ty, 4., thumb, 2., p.accent(0.70));
        c.hit(
            x + w - 9.,
            top,
            9.,
            viewport,
            Action::RoomScrollTo(((c.mouse.1 - top) / viewport).clamp(0., 1.)),
        );
    }
    c.ui.unclip();
}

fn filters(c: &mut Canvas, shell: &Shell, x: f32, y: f32) {
    let p = theme::get();
    let mut bx = x;
    for (label, on, filter) in [
        ("Locked", shell.filter_locked, RoomFilter::Locked),
        ("Full", shell.filter_full, RoomFilter::Full),
        ("Empty", shell.filter_empty, RoomFilter::Empty),
    ] {
        let bw = 29. + c.ui.width(label, 12., false);
        let t = anim::toggle(anim::key(label), c.hovered(bx, y, bw, 24.));
        c.ui.fill_round(
            bx,
            y,
            bw,
            24.,
            7.,
            if on {
                p.accent(0.12 + 0.09 * t)
            } else {
                p.with_alpha(p.TEXT_DIM, 0.07 + 0.08 * t)
            },
        );
        c.ui.icon(
            if on { icon::OK } else { icon::PLUS },
            bx + 7.,
            paint::baseline(y, 24., 10.),
            10.,
            if on { p.ACCENT } else { p.TEXT_DIM },
        );
        c.ui.text(
            label,
            bx + 21.,
            paint::baseline(y, 24., 12.),
            12.,
            p.TEXT_SOFT,
            false,
        );
        c.hit(bx, y, bw, 24., Action::ToggleFilter(filter));
        bx += bw + 5.;
    }
}
