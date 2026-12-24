use super::*;
use crate::content::{profiles::PandaProfile, profiles_client::rank_key};
use crate::ui::ProfilePanel;

pub(super) fn profile_media_hit(c: &mut Canvas, r: Rect, banner: bool, has_image: bool) {
    c.hit(
        r.x,
        r.y,
        r.w,
        r.h,
        Action::ProfileImage {
            banner,
            clear: false,
        },
    );
    if !c.hovered(r.x, r.y, r.w, r.h) {
        return;
    }
    c.ui.fill_round(
        r.x,
        r.y,
        r.w,
        r.h,
        if banner { 12. } else { r.w / 2. },
        Color::new(0., 0., 0., 0.4),
    );
    let mid = r.center();
    c.ui.fill_round(mid.x - 16., mid.y - 16., 32., 32., 16., WHITE);
    c.ui.text_centered(
        "✎",
        mid.x,
        paint::baseline(mid.y - 16., 32., 16.),
        16.,
        BLACK,
        true,
    );
    if has_image {
        let x = r.right() - 34.;
        let y = r.y + 6.;
        c.ui.fill_round(x, y, 26., 26., 13., Color::new(0., 0., 0., 0.7));
        c.ui.text_centered("×", x + 13., paint::baseline(y, 26., 15.), 15., WHITE, true);
        c.hit(
            x,
            y,
            26.,
            26.,
            Action::ProfileImage {
                banner,
                clear: true,
            },
        );
    }
}
fn avatar(c: &mut Canvas, p: &PandaProfile, x: f32, y: f32, d: f32) {
    let pal = theme::get();
    c.ui.fill_vgrad_round(x, y, d, d, d / 2., pal.ACCENT, pal.PANEL2_B);
    if let Some(t) = p
        .img
        .as_deref()
        .or(p.ava.as_deref())
        .and_then(crate::content::image_data::texture)
    {
        c.ui.draw_texture_round4(
            &t,
            x,
            y,
            d,
            d,
            [d / 2.; 4],
            Some(cover_source(&t, d, d)),
            WHITE,
        );
    } else {
        let initial = p
            .name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        c.ui.text_centered(
            &initial,
            x + d / 2.,
            paint::baseline(y, d, d * 0.40),
            d * 0.40,
            WHITE,
            true,
        );
    }
}
pub(super) fn profile_rank(
    shell: &Shell,
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    uid: &str,
) {
    let users = &shell.profile_snapshot.ranking;
    let p = theme::get();
    let cols = (((w - 10.) / 118.).floor() as usize).clamp(1, 5);
    let n = users.len().min(5);
    if n == 0 {
        let msg = if shell.profile_snapshot.error.is_some() {
            "No se pudo consultar el ranking."
        } else {
            "No hay usuarios registrados todavía."
        };
        c.ui.text_centered(msg, x + w / 2., cursor.y + 23., 12., p.TEXT_DIM, false);
        cursor.y += 48.;
        return;
    }
    let cw = (w - 20.).min(108.);
    let h = 115.;
    let rows = n.div_ceil(cols);
    let rh = rows as f32 * (h + 18.) + 14.;
    c.ui.fill_round(x, cursor.y, w, rh, 14., p.INPUT_SOFT);
    for (i, profile) in users.iter().take(5).enumerate() {
        let group = (n - i / cols * cols).min(cols);
        let bx = x + (w - group as f32 * (cw + 10.) + 10.) / 2. + (i % cols) as f32 * (cw + 10.);
        let by = cursor.y + 18. + (i / cols) as f32 * (h + 18.);
        let edge = match i {
            0 => hex_color("#ffd76a"),
            1 => hex_color("#c8ccd4"),
            2 => hex_color("#e0a45c"),
            _ => p.TEXT_DIM,
        };
        let hover = anim::toggle(anim::key("rank-card") ^ i as u64, c.hovered(bx, by, cw, h));
        c.ui.fill_round(bx, by, cw, h, 12., p.with_alpha(edge, 0.08 + 0.08 * hover));
        c.ui.stroke_round(bx, by, cw, h, 12., 1., p.with_alpha(edge, 0.6));
        let cx = bx + cw / 2.;
        avatar(c, profile, cx - 26., by + 16., 52.);
        c.ui.fill_round(cx - 12., by - 12., 24., 24., 12., p.PANEL3_B);
        c.ui.stroke_round(cx - 12., by - 12., 24., 24., 12., 1., edge);
        c.ui.text_centered(&(i + 1).to_string(), cx, by + 5., 13., edge, true);
        c.ui.text_centered(
            &c.ui.truncate_ref(&profile.name, cw - 10., 13., true),
            cx,
            by + 86.,
            13.,
            p.TEXT_HEAD,
            true,
        );
        let score = rank_key(profile.stats.as_ref()).0;
        if score > 0 {
            c.ui.text_centered(
                &(score.saturating_add(1) / 2).to_string(),
                cx,
                by + 106.,
                12.,
                edge,
                true,
            );
        }
        if profile.uid != uid {
            c.hit(bx, by, cw, h, Action::ProfilePanel(ProfilePanel::Player(i)));
        }
    }
    cursor.y += rh + 8.;
    if users.len() > 5 {
        settings_button(
            c,
            x,
            cursor.y,
            w,
            34.,
            12.,
            &format!("Más jugadores ({})", users.len() - 5),
            Action::ProfilePanel(ProfilePanel::More),
            true,
        );
        cursor.y += 42.;
    }
}
pub(in crate::ui) fn profile_overlay(shell: &Shell, c: &mut Canvas) {
    let p = theme::get();
    let (sw, sh) = (c.width(), c.height());
    let w = (sw - 24.).clamp(1., 420.);
    let h = (sh - 24.)
        .min(match shell.profile_panel {
            ProfilePanel::Delete => 174.,
            ProfilePanel::Player(_) => 225.,
            _ => 420.,
        })
        .max(1.);
    let (x, y) = ((sw - w) / 2., (sh - h) / 2.);
    c.ui.fill_rect(0., 0., sw, sh, Color::new(0., 0., 0., 0.38));
    c.hit_blocker(0., 0., sw, sh);
    c.hit(0., 0., sw, sh, Action::ProfilePanel(ProfilePanel::Closed));
    if let ProfilePanel::Player(_) = shell.profile_panel {
        if let Some(player) = &shell.profile_detail {
            readonly_player(shell, c, player);
        }
        return;
    }
    c.hit_blocker(x, y, w, h);
    c.ui.soft_shadow(x, y, w, h, 20., 48., 18., Color::new(0., 0., 0., 0.5));
    if super::super::glass::enabled() {
        c.ui.glass_round(x, y, w, h, 20., p.PANEL2_A, p.accent(0.3));
    } else {
        c.ui.fill_vgrad_round(x, y, w, h, 20., p.PANEL2_A, p.PANEL2_B);
        c.ui.stroke_round(x, y, w, h, 20., 1., p.accent(0.3));
    }
    let label = match shell.profile_panel {
        ProfilePanel::Delete => "¿Borrar tu perfil?",
        ProfilePanel::Player(_) => "Perfil",
        _ => "Más jugadores",
    };
    c.ui.fill_round(x + 18., y + 17., 4., 18., 2., p.ACCENT_BRIGHT);
    c.ui.text(label, x + 30., y + 32., 18., p.TEXT_HEAD, true);
    settings_button(
        c,
        x + w - 44.,
        y + 9.,
        30.,
        30.,
        14.,
        "×",
        Action::ProfilePanel(ProfilePanel::Closed),
        true,
    );
    match shell.profile_panel {
        ProfilePanel::Delete => {
            c.ui.text(
                "Se eliminarán tu perfil y tus estadísticas.",
                x + 18.,
                y + 70.,
                13.,
                p.TEXT,
                false,
            );
            c.ui.text(
                "No se puede deshacer.",
                x + 18.,
                y + 92.,
                13.,
                p.TEXT_DIM,
                false,
            );
            let bw = (w - 44.) / 2.;
            settings_button(
                c,
                x + 18.,
                y + h - 50.,
                bw,
                34.,
                12.,
                "Cancelar",
                Action::ProfilePanel(ProfilePanel::Closed),
                true,
            );
            settings_button(
                c,
                x + 26. + bw,
                y + h - 50.,
                bw,
                34.,
                12.,
                "Borrar mi perfil",
                Action::ConfirmOwnDelete,
                false,
            );
        }
        ProfilePanel::Player(_) => {}
        ProfilePanel::More => {
            let fy = y + 52.;
            c.ui.fill_round(x + 14., fy, w - 28., 32., 10., p.with_alpha(p.INPUT, 0.55));
            c.ui.stroke_round(x + 14., fy, w - 28., 32., 10., 1., p.accent(0.3));
            let query = &shell.profile_search;
            let focus = super::super::text_edit::active_field()
                == super::super::text_edit::Field::from_focus(Focus::ProfileSearch);
            super::super::text_edit::draw(
                c.ui,
                super::super::text_edit::Field::ProfileSearch,
                Rect::new(x + 14., fy, w - 28., 32.),
                query,
                13.,
                10.,
                Some("Buscar jugador…"),
                p.TEXT,
                focus,
            );
            c.hit(
                x + 14.,
                fy,
                w - 28.,
                32.,
                Action::Focus(Focus::ProfileSearch),
            );
            let clip = Rect::new(x + 14., fy + 42., w - 28., (h - 108.).max(1.));
            c.ui.clip(clip);
            let q = query.trim().to_lowercase();
            let mut count = 0;
            let uid = super::super::profile_uid();
            for (i, u) in shell
                .profile_snapshot
                .ranking
                .iter()
                .enumerate()
                .skip(5)
                .filter(|(_, p)| q.is_empty() || p.name.to_lowercase().contains(&q))
            {
                let ry = clip.y + count as f32 * 40. - shell.rank_scroll;
                count += 1;
                if ry + 39. <= clip.y || ry >= clip.bottom() {
                    continue;
                }
                let (rx, rw) = (clip.x, clip.w - 14.);
                let hover = u.uid != uid
                    && c.hovered(rx, ry, rw, 36.)
                    && c.hovered(clip.x, clip.y, clip.w, clip.h);
                let fill = if hover { 0.14 } else { 0.055 };
                c.ui.fill_round(rx, ry + 1., rw, 35., 11., p.with_alpha(p.TEXT_HEAD, fill));
                c.ui.fill_round(rx + 8., ry + 6., 30., 25., 8., p.accent(0.24));
                c.ui.text_centered(
                    &(i + 1).to_string(),
                    rx + 23.,
                    ry + 23.,
                    12.,
                    p.TEXT_HEAD,
                    true,
                );
                c.ui.text(
                    &c.ui.truncate_ref(&u.name, rw - 62., 13.5, true),
                    rx + 50.,
                    ry + 23.,
                    13.5,
                    p.TEXT_HEAD,
                    true,
                );
                let start = ry.max(clip.y);
                if u.uid != uid {
                    c.hit(
                        clip.x,
                        start,
                        clip.w,
                        (ry + 39.).min(clip.bottom()) - start,
                        Action::ProfilePanel(ProfilePanel::Player(i)),
                    );
                }
            }
            c.ui.unclip();
            let limit = (count as f32 * 40. - clip.h).max(0.);
            shell.rank_limit.set(limit);
            crate::ui::scrollbar::paint(
                c,
                crate::ui::scrollbar::Surface::Ranking,
                Rect::new(clip.right() - 7., clip.y, 7., clip.h),
                shell.rank_scroll,
                limit,
                p.TEXT_DIM,
            );
        }
        ProfilePanel::Closed => {}
    }
}

use crate::content::{local_storage as storage, profiles::PandaAccent};
use crate::ui::AccentTarget;
pub(in crate::ui) fn load_color(target: AccentTarget) -> PandaAccent {
    let mut p = storage::get(target.key())
        .and_then(|s| serde_json::from_str::<PandaAccent>(&s).ok())
        .unwrap_or_else(|| PandaAccent {
            t: if target == AccentTarget::Name {
                match storage::get("pandaTagStyle").as_deref() {
                    Some("1") => "solid",
                    Some("2") => "grad",
                    _ => "none",
                }
            } else {
                "normal"
            }
            .into(),
            d: 135.,
            ..Default::default()
        });
    if !matches!(p.t.as_str(), "grad" | "solid") {
        p.t = target.off().into();
    }
    for (s, default) in [(&mut p.a, "#2f9e44"), (&mut p.b, "#7048e8")] {
        if s.len() != 7
            || !s.starts_with('#')
            || !s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            *s = default.into();
        }
    }
    p.d = p.d.clamp(0., 360.);
    p
}
pub(in crate::ui) fn paint_name_tag(ui: &super::paint::Ui, r: Rect, tag: &PandaAccent) {
    match tag.t.as_str() {
        "solid" => ui.fill_round(r.x, r.y, r.w, r.h, 6., hex_color(&tag.a)),
        "grad" => ui.fill_linear_grad_round(
            r.x,
            r.y,
            r.w,
            r.h,
            6.,
            tag.d as f32,
            hex_color(&tag.a),
            hex_color(&tag.b),
        ),
        _ => (),
    }
}
pub(super) fn colors(col: &PandaAccent) -> (f32, Color, Color) {
    let p = theme::get();
    match col.t.as_str() {
        "solid" => {
            let a = hex_color(&col.a);
            (160., a, screens::mix(a, hex_color("#0b0f0d"), 1. / 2.3))
        }
        "grad" => (col.d as f32, hex_color(&col.a), hex_color(&col.b)),
        _ => (165., p.PANEL2_A, p.PANEL2_B),
    }
}
pub(super) fn color_row(
    target: AccentTarget,
    s: &Shell,
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
) {
    let m = cursor.m;
    let y = cursor.y;
    let tag = target == AccentTarget::Name;
    let color = target.color(s);
    let labels = [
        if tag { "Ninguno" } else { "Normal (tema)" },
        "Color sólido",
        "Degradado",
    ];
    let i = match color.t.as_str() {
        "solid" => 1,
        "grad" => 2,
        _ => 0,
    };
    let small = w < if tag { 660. } else { 510. };
    let h = m.control_row_h() + if small { 32. } else { 0. };
    settings_card_box(c, x, y, w, h, false);
    let title = if tag {
        "Fondo de tu nombre (lista de jugadores)"
    } else {
        "Color de tu tarjeta de perfil"
    };
    c.ui.text_semibold(
        title,
        x + m.pad_x,
        paint::baseline(y + m.pad_y, if small { 20. } else { m.ctl }, m.title),
        m.title,
        theme::get().TEXT_HEAD,
    );
    let cy = y + h - m.pad_y - m.ctl;
    let mut right = x + w - m.pad_x;
    let sw = if small && i == 2 { 26. } else { 48. };
    right -= sw;
    if tag {
        paint_name_tag(c.ui, Rect::new(right, cy, sw, m.ctl), color);
        c.ui.stroke_round(right, cy, sw, m.ctl, 6., 1., theme::get().accent(0.4));
    } else {
        let (ang, a, b) = colors(color);
        c.ui.fill_linear_grad_round(
            right,
            cy,
            sw,
            m.ctl,
            6.,
            ang,
            if i == 0 { theme::get().ACCENT } else { a },
            b,
        );
    }
    if i == 2 {
        let width = if small { 42. } else { 65. };
        right -= width + 8.;
        c.ui.fill_round(
            right,
            cy + m.ctl * 0.5 - 2.,
            width,
            4.,
            2.,
            theme::get().INPUT,
        );
        c.ui.fill_round(
            right + width * color.d as f32 / 360. - 4.,
            cy + m.ctl * 0.5 - 4.,
            8.,
            8.,
            4.,
            theme::get().FOCUS,
        );
        c.hit(right, cy, width, m.ctl, Action::ColorAngle(target));
    }
    for second in [true, false] {
        if (!second && i > 0) || (second && i == 2) {
            right -= if small { 27. } else { 38. };
            let width = if small { 23. } else { 32. };
            c.ui.fill_round(
                right,
                cy,
                width,
                m.ctl,
                6.,
                hex_color(if second { &color.b } else { &color.a }),
            );
            c.hit(right, cy, width, m.ctl, Action::PickColor(target, second));
        }
    }
    let bw = (right - x - m.pad_x - 6.).clamp(70., 160.);
    let sx = right - 6. - bw;
    settings_select_box(c, sx, cy, bw, labels[i], m);
    c.hit(
        sx,
        cy,
        bw,
        m.ctl,
        Action::OpenSelect {
            options: labels.map(str::to_string).to_vec(),
            actions: (0..3).map(|i| Action::ColorMode(target, i)).collect(),
            selected: i,
        },
    );
    cursor.y += h + m.gap;
}
pub(super) fn banner_glow(c: &Canvas, x: f32, y: f32, w: f32, h: f32) {
    thread_local! {static GLOW:std::cell::OnceCell<Texture2D>=const{std::cell::OnceCell::new()};}
    GLOW.with(|slot| {
        let t = slot.get_or_init(|| {
            let mut rgba = Vec::with_capacity(96 * 48 * 4);
            for j in 0..48 {
                for i in 0..96 {
                    let r = ((i as f32 / 95. - 0.15) / 0.9).hypot(j as f32 / 47. / 1.4);
                    rgba.extend_from_slice(&[
                        255,
                        255,
                        255,
                        ((1. - r / 0.58).clamp(0., 1.) * 127.) as u8,
                    ]);
                }
            }
            let t = Texture2D::from_rgba8(96, 48, &rgba);
            t.set_filter(FilterMode::Linear);
            t
        });
        c.ui.draw_texture_round4(t, x, y, w, h, [16., 16., 0., 0.], None, theme::get().ACCENT);
    });
}

#[derive(Clone, Default)]
pub(super) struct Media {
    pub avatar: Option<Texture2D>,
    pub banner: Option<Texture2D>,
    pub has_image: bool,
    pub has_banner: bool,
}
pub(super) fn own_media() -> Media {
    use crate::content::{image_data, image_fit};
    thread_local! {static CACHE:std::cell::RefCell<Option<(u64,Media)>>=const{std::cell::RefCell::new(None)};}
    let rev = storage::profile_media_revision();
    CACHE.with(|slot| {
        let mut cache = slot.borrow_mut();
        if let Some((r, m)) = cache.as_ref() {
            if *r == rev {
                return m.clone();
            }
        }
        let banner = storage::get("pandaBanner");
        let photo = storage::get("pandaProfileImg");
        let has_image = photo.is_some();
        let fit = if has_image {
            Default::default()
        } else {
            image_fit::ImageFit::load(image_fit::ImageKind::Avatar)
        };
        let m = Media {
            has_image,
            has_banner: banner.is_some(),
            banner: banner.as_deref().and_then(image_data::texture),
            avatar: photo
                .or_else(|| storage::get("pandaAvatar"))
                .and_then(|uri| {
                    image_data::fit_texture(
                        &uri,
                        fit,
                        image_data::FitTextureMode::EditorPreview {
                            width: 88,
                            height: 88,
                            radius: 44,
                        },
                    )
                }),
        };
        *cache = Some((rev, m.clone()));
        m
    })
}
fn readonly_player(_shell: &Shell, c: &mut Canvas, u: &PandaProfile) {
    let p = theme::get();
    let (sw, sh) = (c.width(), c.height());
    let w = (sw - 32.).clamp(280., 520.);
    let h = (sh - 32.).clamp(280., 360.);
    let x = (sw - w) / 2.;
    let y = (sh - h) / 2.;
    c.hit_blocker(x, y, w, h);
    let (angle, a, b) = u
        .col
        .as_ref()
        .map(colors)
        .unwrap_or((165., p.PANEL2_A, p.PANEL2_B));
    c.ui.fill_linear_grad_round(x, y, w, h, 18., angle, a, b);
    c.ui.stroke_round(x, y, w, h, 18., 1., p.with_alpha(WHITE, 0.10));

    let bh = (h * 0.36).clamp(96., 132.);
    banner_glow(c, x, y, w, bh);
    if let Some(t) = u
        .banner
        .as_deref()
        .and_then(crate::content::image_data::texture)
    {
        c.ui.draw_texture_round4(
            &t,
            x,
            y,
            w,
            bh,
            [18., 18., 0., 0.],
            Some(cover_source(&t, w, bh)),
            WHITE,
        );
    }
    c.ui.fill_linear_grad_round(x, y + bh - 46., w, 46., 0., 90., Color::new(0., 0., 0., 0.), Color::new(0., 0., 0., 0.28));

    let d = 92.;
    let avatar_x = x + 18.;
    let avatar_y = y + bh - d / 2. + 6.;
    c.ui.fill_round(avatar_x - 4., avatar_y - 4., d + 8., d + 8., (d + 8.) / 2., p.with_alpha(p.PANEL2_A, 0.95));
    avatar(c, u, avatar_x, avatar_y, d);

    c.ui.text(
        &c.ui.truncate_ref(&u.name, w - d - 72., 22., true),
        avatar_x + d + 14.,
        y + bh + 20.,
        22.,
        p.TEXT_HEAD,
        true,
    );
    c.ui.text(
        "Perfil del jugador",
        avatar_x + d + 14.,
        y + bh + 38.,
        12.,
        p.with_alpha(p.TEXT_DIM, 0.95),
        false,
    );

    settings_button(
        c,
        x + w - 42.,
        y + 10.,
        32.,
        32.,
        14.,
        "×",
        Action::ProfilePanel(ProfilePanel::Closed),
        true,
    );

    let stats = u.stats.clone().unwrap_or_default();
    let body_x = x + 16.;
    let body_y = avatar_y + d + 14.;
    let body_w = w - 32.;
    let cols = 3;
    let gap = 10.;
    let cw = (body_w - gap * (cols as f32 - 1.)) / cols as f32;
    let rh = 56.;

    for (i, (label, v, accent)) in [
        ("Goles", stats.g, p.ACCENT),
        ("Asistencias", stats.a, p.FOCUS),
        ("Autogoles", stats.og, p.TEXT_DIM),
        ("Partidos", stats.m, p.TEXT_DIM),
        ("Victorias", stats.w, Color::new(0.40, 0.86, 0.56, 1.0)),
        ("Derrotas", stats.l, Color::new(0.95, 0.45, 0.45, 1.0)),
    ]
    .into_iter()
    .enumerate()
    {
        let row = i / cols;
        let col = i % cols;
        let left = body_x + col as f32 * (cw + gap);
        let top = body_y + row as f32 * (rh + gap);
        c.ui.fill_round(left, top, cw, rh, 12., p.with_alpha(p.INPUT_SOFT, 0.88));
        c.ui.stroke_round(left, top, cw, rh, 12., 1., p.with_alpha(accent, 0.18));
        c.ui.fill_round(left + 10., top + 10., 18., 3., 2., p.with_alpha(accent, 0.9));
        c.ui.text(label, left + 10., top + 28., 11., p.TEXT_DIM, false);
        c.ui.text(&v.to_string(), left + 10., top + 48., 20., p.TEXT_HEAD, true);
    }
}
