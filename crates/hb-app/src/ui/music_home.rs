use super::*;
const BODY_H: f32 = PANEL_H - TOP_H - SEARCH_H - 8. - NOW_H - NAV_H - 8.;
const SHELF: f32 = 187.;
const STEP: f32 = 116.;
#[derive(Clone, Copy)]
enum PickSource {
    Recent(usize),
    Liked(usize),
}
#[derive(Clone, Copy)]
struct Pick<'a> {
    track: &'a Track,
    source: PickSource,
}
fn picks<'a>(s: &MusicViewState<'a>) -> [Option<Pick<'a>>; 6] {
    let mut out: [Option<Pick<'a>>; 6] = [None; 6];
    let mut n = 0;
    let recent = s
        .recent
        .iter()
        .enumerate()
        .map(|(index, track)| (PickSource::Recent(index), track));
    let liked = s
        .liked_tracks
        .iter()
        .enumerate()
        .map(|(index, track)| (PickSource::Liked(index), track));
    for (source, track) in recent.chain(liked) {
        if !out[..n]
            .iter()
            .flatten()
            .any(|picked| picked.track.video_id == track.video_id)
        {
            out[n] = Some(Pick { track, source });
            n += 1;
            if n == out.len() {
                break;
            }
        }
    }
    out
}
fn shelves<'a>(s: &MusicViewState<'a>) -> impl Iterator<Item = &'a MediaSection> {
    s.similar
        .iter()
        .take(3)
        .chain(s.sections.iter().take(10))
        .filter(|sec| !sec.items.is_empty())
}
fn message<'a>(s: &MusicViewState<'a>) -> Option<&'a str> {
    if s.loading {
        Some("Cargando…")
    } else if !s.has_home {
        Some(if s.home_error.is_empty() {
            "No se pudo cargar"
        } else {
            s.home_error
        })
    } else {
        None
    }
}
pub(crate) fn limit(s: &MusicViewState) -> f32 {
    let n = picks(s).iter().flatten().count();
    (90. + n.div_ceil(2) as f32 * 60.
        + SHELF * (shelves(s).count() + usize::from(!s.recent.is_empty())) as f32
        + if message(s).is_some() { 62. } else { 0. }
        - BODY_H)
        .max(0.)
}
pub(super) fn draw(c: &mut Canvas, s: &MusicViewState, clip: Rect, p: &Palette) {
    let (x, w) = (clip.x, clip.w);
    let mut y = clip.y - s.scroll.min(limit(s));
    c.ui.text(
        "MÚSICA PARA HOY",
        x,
        paint::baseline(y + 2., 12., 8.5),
        8.5,
        player_coral(),
        true,
    );
    c.ui.text(
        s.title,
        x,
        paint::baseline(y + 13., 29., 24.),
        24.,
        player_text(),
        true,
    );
    y += 42.;
    let over = c.hovered(x, y, 73., 30.);
    let radio_fill = if over { p.ACCENT_BRIGHT } else { p.ACCENT };
    c.ui.fill_round(x, y, 73., 30., 15., radio_fill);
    c.ui.text_centered(
        "Para ti",
        x + 36.5,
        paint::baseline(y, 30., 12.),
        12.,
        theme::readable_on(radio_fill),
        true,
    );
    c.hit(x, y, 73., 30., Action::Music(MusicUiAction::LoadRadio));
    c.ui.fill_round(x + 81., y, 30., 28., 10., player_raised());
    c.ui.icon_centered(icon::CW, x + 96., paint::baseline(y, 28., 13.), 13., player_text());
    c.hit(
        x + 81.,
        y,
        30.,
        28.,
        Action::Music(MusicUiAction::RefreshHome),
    );
    y += 42.;
    let picks = picks(s);
    let mut count = 0;
    let tw = (w - 8.) / 2.;
    for (i, pick) in picks.iter().flatten().enumerate() {
        count += 1;
        let t = pick.track;
        let bx = x + (i % 2) as f32 * (tw + 8.);
        let by = y + (i / 2) as f32 * 60.;
        if by + 52. < clip.y || by >= clip.bottom() {
            continue;
        }
        let hover = anim::toggle(
            anim::key("quick-pick") ^ anim::key(&t.video_id),
            c.hovered(bx, by, tw, 52.),
        );
        c.ui.fill_round(
            bx,
            by,
            tw,
            52.,
            10.,
            super::super::screens::mix(player_raised(), player_surface(), hover),
        );
        c.ui.stroke_round(
            bx,
            by,
            tw,
            52.,
            10.,
            1.,
            Color::new(0.82, 0.9, 0.84, 0.09),
        );
        cover(c, bx + 1., by + 1., 50., p, &t.art, &t.title);
        c.ui.text(
            &c.ui.truncate_ref(&t.title, tw - 68., 12., true),
            bx + 60.,
            paint::baseline(by, 52., 12.),
            12.,
            player_text(),
            true,
        );
        let (play, menu) = match pick.source {
            PickSource::Recent(index) => (
                MusicUiAction::SmartRecent(index),
                MusicUiAction::MenuRecent(index),
            ),
            PickSource::Liked(index) => (
                MusicUiAction::SmartLiked(index),
                MusicUiAction::MenuLiked(index),
            ),
        };
        c.hit(bx, by, tw, 52., Action::Music(play));
        c.hit_right(bx, by, tw, 52., Action::Music(menu));
    }
    y += ((count + 1) / 2) as f32 * 60.;
    s.shelf_hover.set(None);
    for (i, sec) in shelves(s).enumerate() {
        shelf(
            c,
            s,
            p,
            clip,
            y,
            i,
            &sec.title,
            sec.items.len(),
            |j| match &sec.items[j] {
                MediaItem::Track { track: t } => (
                    &t.art,
                    &t.title,
                    &t.artist,
                    MusicUiAction::ShelfTrack(i, j),
                    Some(MusicUiAction::HomeTrackMenu(i, j)),
                ),
                MediaItem::Album { album: a } => (
                    &a.art,
                    &a.title,
                    &a.artist,
                    MusicUiAction::OpenHomeItem(i, j),
                    None,
                ),
                MediaItem::Artist { artist: a } => (
                    &a.art,
                    &a.name,
                    "Artista",
                    MusicUiAction::OpenHomeItem(i, j),
                    None,
                ),
                MediaItem::Playlist { playlist: a } => (
                    &a.art,
                    &a.title,
                    &a.artist,
                    MusicUiAction::OpenHomeItem(i, j),
                    None,
                ),
            },
        );
        y += SHELF;
    }
    if let Some(msg) = message(s) {
        let (first, last) = msg.split_once(". ").unwrap_or((msg, ""));
        c.ui.text_centered(first, x + w / 2., y + 21., 13., player_muted(), false);
        c.ui.text_centered(last, x + w / 2., y + 40., 13., player_muted(), false);
        y += 62.;
    }
    if !s.recent.is_empty() {
        shelf(
            c,
            s,
            p,
            clip,
            y,
            13,
            "Escuchado recientemente",
            s.recent.len().min(12),
            |j| {
                let t = &s.recent[j];
                (
                    &t.art,
                    &t.title,
                    &t.artist,
                    MusicUiAction::RecentTrack(j),
                    Some(MusicUiAction::MenuRecent(j)),
                )
            },
        );
    }
}
fn shelf<'a>(
    c: &mut Canvas,
    s: &MusicViewState,
    p: &Palette,
    clip: Rect,
    y: f32,
    i: usize,
    title: &str,
    n: usize,
    item: impl Fn(usize) -> (
        &'a str,
        &'a str,
        &'a str,
        MusicUiAction,
        Option<MusicUiAction>,
    ),
) {
    if y + SHELF < clip.y || y >= clip.bottom() {
        return;
    }
    c.ui.text(
        &c.ui.truncate_ref(
            if title.is_empty() { "Para ti" } else { title },
            clip.w,
            16.,
            true,
        ),
        clip.x,
        y + 18.,
        16.,
        player_text(),
        true,
    );
    let max = (n as f32 * STEP - 12. - clip.w).max(0.);
    let dx = s.shelves[i].0.min(max);
    if c.hovered(clip.x, y + 25., clip.w, SHELF - 25.) {
        s.shelf_hover.set(Some((i, max)));
    }
    for j in (dx / STEP) as usize..n {
        let bx = clip.x + j as f32 * STEP - dx;
        if bx >= clip.right() {
            break;
        }
        let by = y + 30.;
        let (art, title, sub, action, menu_action) = item(j);
        cover(c, bx, by, 104., p, art, title);
        c.ui.text(
            &c.ui.truncate_ref(title, 104., 12., true),
            bx,
            by + 122.,
            12.,
            player_text(),
            true,
        );
        c.ui.text(
            &c.ui.truncate_ref(sub, 104., 11., false),
            bx,
            by + 138.,
            11.,
            player_muted(),
            false,
        );
        c.hit(bx, by, 104., 144., Action::Music(action));
        if let Some(action) = menu_action {
            c.hit_right(bx, by, 104., 144., Action::Music(action));
        }
    }
    if max > 0. && c.hovered(clip.x, y, clip.w, SHELF) {
        super::super::scrollbar::paint(
            c,
            super::super::scrollbar::Surface::Shelf(i),
            Rect::new(clip.x, y + SHELF - 10., clip.w, 8.),
            dx,
            max,
            Color::new(1., 1., 1., 0.35),
        );
    }
}
