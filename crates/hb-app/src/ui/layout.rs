use macroquad::prelude::Rect;

pub const NICK_UNITS: usize = 25;
pub fn valid_nickname(name: &str) -> bool {
    !name.is_empty() && name.encode_utf16().count() <= NICK_UNITS
}
pub fn stored_nickname(name: String) -> String {
    if name.encode_utf16().count() <= NICK_UNITS {
        return name;
    }
    String::from_utf16_lossy(&name.encode_utf16().take(NICK_UNITS).collect::<Vec<_>>())
}

pub struct ChooseNickname {
    pub panel: Rect,
    pub field_box: Rect,
    pub input: Rect,
    pub ok: Rect,
}
impl ChooseNickname {
    pub fn new(width: f32, height: f32, header: bool) -> Self {

        let (top, bottom) = if header { (58., 6.) } else { (5., 5.) };
        let available = (height - top - bottom).max(1.);
        let w = (width - 16.).clamp(1., 340.);
        let h = available.min(181.);
        let panel = Rect::new((width - w) / 2., top + (available - h) / 2., w, h);
        let sx = w / 340.;
        let sy = h / 181.;
        let part = |x, y, w, h| Rect::new(panel.x + x * sx, panel.y + y * sy, w * sx, h * sy);
        let ok_w = 100.0_f32.min(w);
        Self {
            panel,

            field_box: part(37., 33., 266., 56.),
            input: part(42., 38., 256., 46.),

            ok: Rect::new((width - ok_w) / 2., panel.y + 107. * sy, ok_w, 41. * sy),
        }
    }
}

pub fn row_height(density: usize) -> f32 {
    match density {
        0 => 24.0,
        2 => 38.0,
        _ => 30.0,
    }
}

pub fn row_window(scroll: f32, viewport: f32, row: f32, count: usize) -> std::ops::Range<usize> {
    let first = ((scroll / row).floor() as usize).min(count);
    let end = (((scroll + viewport.max(0.0)) / row).ceil() as usize).min(count);
    first..end
}

