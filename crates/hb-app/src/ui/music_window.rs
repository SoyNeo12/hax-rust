#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub zoom: f32,
}

impl Frame {
    pub fn fit(
        viewport: (f32, f32),
        header: bool,
        mini: bool,
        scale: f64,
        pos: Option<(f32, f32)>,
    ) -> Self {
        let (vw, vh) = (viewport.0.max(1.), viewport.1.max(1.));
        let top = if header { 50.0_f32.min(vh * 0.4) } else { 0. };
        let (bw, bh) = if mini { (240., 178.) } else { (360., 520.) };
        let requested = if mini || !scale.is_finite() {
            1.
        } else {
            scale.clamp(0.7, 4.) as f32
        };
        let zoom = requested.min(vw / bw).min((vh - top) / bh);
        let (w, h) = (bw * zoom, bh * zoom);
        let (x, y) = pos
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .unwrap_or((vw - w - 14., 70.));
        Self {
            x: x.clamp(0., (vw - w).max(0.)),
            y: y.clamp(top, (vh - h).max(top)),
            w,
            h,
            zoom,
        }
    }
    pub fn local(self, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - self.x) / self.zoom, (y - self.y) / self.zoom)
    }
    pub(crate) fn contains(self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Gesture {
    start: Frame,
    pointer: (f32, f32),
    device_scale: f32,
    pub resize: bool,
    pub moved: bool,
}
impl Gesture {
    pub fn new(start: Frame, pointer: (f32, f32), resize: bool) -> Self {
        Self::new_scaled(start, pointer, resize, 1.0)
    }

    pub fn new_scaled(start: Frame, pointer: (f32, f32), resize: bool, device_scale: f32) -> Self {
        Self {
            start,
            pointer,
            device_scale: if device_scale.is_finite() { device_scale.max(0.5) } else { 1.0 },
            resize,
            moved: false,
        }
    }

    pub fn update(
        &mut self,
        pointer: (f32, f32),
        viewport: (f32, f32),
        header: bool,
        mini: bool,
        scale: f64,
    ) -> Option<(Frame, f64)> {
        let dpr = self.device_scale;
        let (dx, dy) = ((pointer.0 - self.pointer.0) / dpr, (pointer.1 - self.pointer.1) / dpr);
        if !self.moved && dx.abs().max(dy.abs()) < 2. {
            return None;
        }
        self.moved = true;
        let (x, y, s) = if self.resize {
            (
                self.start.x / dpr,
                self.start.y / dpr,
                ((self.start.w / dpr + dx) as f64 / 360.).clamp(0.7, 4.),
            )
        } else {
            (self.start.x / dpr + dx, self.start.y / dpr + dy, scale)
        };
        let mut frame = Frame::fit(
            (viewport.0 / dpr, viewport.1 / dpr),
            header,
            mini,
            s,
            Some((x, y)),
        );
        frame.x *= dpr;
        frame.y *= dpr;
        frame.w *= dpr;
        frame.h *= dpr;
        frame.zoom *= dpr;
        Some((frame, s))
    }
}

