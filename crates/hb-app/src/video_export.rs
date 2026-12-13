use std::path::{Path, PathBuf};
use std::sync::Arc;
mod plan;
use hb_core::view::Viewport;
use plan::{Plan, FPS};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ff::codec;
use ff::util::format::Pixel;
use ff::Rational;
use ffmpeg_next as ff;
use hb_core::Game;
use hb_proto::ReplayData;
use macroquad::prelude::*;

use crate::render;
use crate::ui::{self, SettingsState, Ui};

pub const FORMATS: [&str; 5] = ["WebM", "MP4", "MKV", "MOV", "AVI"];
struct Codec {
    name: &'static str,
    pixel: Pixel,
}

fn codec(format: usize) -> Codec {
    match format {
        0 => Codec {
            name: "libvpx",
            pixel: Pixel::YUV420P,
        },
        1 => Codec {
            name: "libx264",
            pixel: Pixel::YUV420P,
        },
        2 => Codec {
            name: "libvpx-vp9",
            pixel: Pixel::YUV420P,
        },
        3 => Codec {
            name: "libx264",
            pixel: Pixel::YUV420P,
        },
        4 => Codec {
            name: "mjpeg",
            pixel: Pixel::YUVJ420P,
        },
        _ => Codec {
            name: "libvpx",
            pixel: Pixel::YUV420P,
        },
    }
}

struct EncoderSession {
    output: ff::format::context::Output,
    encoder: ff::encoder::Video,
    pixel: Pixel,
    next_pts: i64,
    fps: u32,
}

impl EncoderSession {
    fn new(path: &Path, format: usize, width: u32, height: u32, fps: u32) -> Result<Self, String> {
        path.to_str()
            .ok_or("FFmpeg necesita una ruta Unicode para exportar el vídeo")?;
        crate::content::media_runtime::init()?;
        let codec = codec(format);
        let encoder = ff::encoder::find_by_name(codec.name)
            .ok_or_else(|| format!("El codificador {} no está disponible", codec.name))?;
        let mut output = ff::format::output(path).map_err(|error| error.to_string())?;
        let mut video = codec::context::Context::new_with_codec(encoder)
            .encoder()
            .video()
            .map_err(|error| error.to_string())?;
        video.set_width(width);
        video.set_height(height);
        video.set_format(codec.pixel);
        video.set_color_range(ff::color::Range::JPEG);
        video.set_time_base(Rational(1, fps as i32));
        video.set_frame_rate(Some(Rational(fps as i32, 1)));

        if output
            .format()
            .flags()
            .contains(ff::format::Flags::GLOBAL_HEADER)
        {
            video.set_flags(codec::Flags::GLOBAL_HEADER);
        }
        video.set_bit_rate((width as usize * height as usize * 5 / 2).clamp(4_000_000, 12_000_000));
        video.set_gop(240);
        let mut options = ff::Dictionary::new();
        match format {
            0 | 2 => {
                options.set("deadline", "realtime");
                options.set("cpu-used", "8");
            }
            1 | 3 => {
                options.set("preset", "ultrafast");
                options.set("crf", "28");
            }
            4 => {
                options.set("q:v", "5");
            }
            _ => {}
        }
        let mut stream = output
            .add_stream_with(&video)
            .map_err(|error| error.to_string())?;
        let encoder = video
            .open_with(options)
            .map_err(|error| error.to_string())?;
        stream.set_parameters(&encoder);
        stream.set_time_base(Rational(1, fps as i32));
        stream.set_rate(Rational(fps as i32, 1));
        drop(stream);
        output.write_header().map_err(|error| error.to_string())?;
        Ok(Self {
            output,
            encoder,
            pixel: codec.pixel,
            next_pts: 0,
            fps,
        })
    }

    fn push(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
        let mut frame = ff::frame::Video::new(self.pixel, width, height);
        frame.set_pts(Some(self.next_pts));
        rgba_to_yuv420(width as usize, height as usize, rgba, &mut frame);
        self.encoder
            .send_frame(&frame)
            .map_err(|error| format!("No se pudo codificar el frame: {error}"))?;
        self.drain()?;
        self.next_pts += 1;
        Ok(())
    }

    fn drain(&mut self) -> Result<(), String> {
        let mut packet = ff::packet::Packet::empty();
        loop {
            match self.encoder.receive_packet(&mut packet) {
                Ok(()) => {}
                Err(
                    ff::Error::Eof
                    | ff::Error::Other {
                        errno: ff::error::EAGAIN,
                    },
                ) => break,
                Err(e) => return Err(e.to_string()),
            }
            packet.set_stream(0);
            if packet.duration() == 0 {
                packet.set_duration(1);
            }

            packet.rescale_ts(
                Rational(1, self.fps as i32),
                self.output.stream(0).expect("video stream").time_base(),
            );
            packet
                .write_interleaved(&mut self.output)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<(), String> {
        self.encoder.send_eof().map_err(|e| e.to_string())?;
        self.drain()?;
        self.output
            .write_trailer()
            .map_err(|error| error.to_string())
    }
}

fn rgba_to_yuv420(width: usize, height: usize, rgba: &[u8], frame: &mut ff::frame::Video) {
    let y_stride = frame.stride(0);
    let u_stride = frame.stride(1);
    let v_stride = frame.stride(2);
    for y in 0..height {
        let y_row = &mut frame.data_mut(0)[y * y_stride..][..width];
        for (x, pixel) in y_row.iter_mut().enumerate() {
            let index = (y * width + x) * 4;
            let r = f32::from(rgba[index]);
            let g = f32::from(rgba[index + 1]);
            let b = f32::from(rgba[index + 2]);
            *pixel = (0.299 * r + 0.587 * g + 0.114 * b).round() as u8;
        }
    }

    for (plane, stride, coeff) in [
        (1, u_stride, [-0.168736, -0.331264, 0.5]),
        (2, v_stride, [0.5, -0.418688, -0.081312]),
    ] {
        let dest = frame.data_mut(plane);
        for y in (0..height).step_by(2) {
            for x in (0..width).step_by(2) {
                let i = (y * width + x) * 4;
                let sum = |c: usize| {
                    [i, i + 4, i + width * 4, i + width * 4 + 4]
                        .iter()
                        .map(|p| f32::from(rgba[*p + c]))
                        .sum::<f32>()
                        * 0.25
                };
                dest[y / 2 * stride + x / 2] =
                    (128. + coeff[0] * sum(0) + coeff[1] * sum(1) + coeff[2] * sum(2)).round()
                        as u8;
            }
        }
    }
}

struct ReplayCursor {
    replay: Arc<ReplayData>,
    frame: u32,
    next_event: usize,
}

impl ReplayCursor {
    fn step(&mut self, game: &mut Game) {
        if self.frame >= self.replay.total_frames {
            return;
        }
        crate::sim::step_replay(game, &self.replay, self.frame, &mut self.next_event);
        self.frame += 1;
    }
}

pub struct VideoExport {
    view: render::MatchView,
    frame_dt: f64,
    cursor: ReplayCursor,
    game: Game,
    projected: Option<Game>,
    encoder: Option<EncoderSession>,
    source: RenderTarget,
    scaled: Option<RenderTarget>,
    window: hb_core::Vec2,
    pixel_ratio: f64,
    plan: Plan,
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    path: PathBuf,
    finished: bool,
}

impl VideoExport {

    pub fn new(
        replay: Arc<ReplayData>,
        settings: &SettingsState,
        format: usize,
        resolution: usize,
        fps_index: usize,
        range: usize,
        from: f64,
        to: f64,
    ) -> Result<Self, String> {
        if format >= FORMATS.len() || resolution >= plan::BOXES.len() || fps_index >= FPS.len() {
            return Err("Opciones de exportación no válidas".into());
        }
        if replay.total_frames == 0 {
            return Err("Rango sin datos".into());
        }
        let window = hb_core::Vec2::new(
            ui::paint::layout_width().into(),
            ui::paint::layout_height().into(),
        );
        let pixel_ratio = ui::paint::layout_scale().into();
        let vp = Viewport::new(
            window,
            pixel_ratio,
            settings.viewmode,
            settings.res_scale,
            settings.game_res,
            replay.room.stadium.max_view_width,
            crate::ui::replay_export::CHAT_HEIGHT.into(),
        );
        let (width, height) = plan::fit(vp.raster, resolution);
        let fps = FPS[fps_index];
        let plan = Plan::new(
            replay.total_frames,
            &replay.goal_markers,
            range,
            from,
            to,
            fps,
        );
        let (year, month, day, hour, minute) = utc_now();
        let stem = format!("PandaReplay-{year:04}-{month:02}-{day:02}-{hour:02}h{minute:02}m");
        let (path, file) =
            crate::replay_files::reserve(&stem, &FORMATS[format].to_ascii_lowercase())?;
        drop(file);
        let encoder = EncoderSession::new(&path, format, width, height, fps).map_err(|e| {
            let _ = std::fs::remove_file(&path);
            e
        })?;
        let source = render_target(vp.raster.0, vp.raster.1);
        source.texture.set_filter(FilterMode::Linear);
        let scaled = (vp.raster != (width, height)).then(|| render_target(width, height));
        Ok(Self {
            view: Default::default(),
            frame_dt: 1. / f64::from(fps),
            cursor: ReplayCursor {
                replay: replay.clone(),
                frame: 0,
                next_event: 0,
            },
            game: crate::sim::game_from_room(&replay.room),
            projected: None,
            encoder: Some(encoder),
            source,
            scaled,
            window,
            pixel_ratio,
            plan,
            rgba: vec![0; width as usize * height as usize * 4],
            width,
            height,
            path,
            finished: false,
        })
    }

    pub fn progress(&self) -> f32 {
        self.plan.done as f32 / self.plan.count as f32
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn pump(&mut self, ui: &Ui, settings: &SettingsState) -> Result<bool, String> {
        let start = Instant::now();
        let budget = Duration::from_millis(8);
        while let Some((target, first)) = self.plan.target() {
            while self.cursor.frame < target {
                self.cursor.step(&mut self.game);
                if self.cursor.frame % 8 == 0 && start.elapsed() >= budget {
                    return Ok(false);
                }
            }
            if first {
                self.view.snap_to_ball(&self.game);
            }
            self.render(ui, settings);
            self.encoder.as_mut().expect("encoder alive").push(
                &self.rgba,
                self.width,
                self.height,
            )?;
            self.plan.advance();
            if start.elapsed() >= budget {
                return Ok(false);
            }
        }
        if let Some(encoder) = self.encoder.take() {
            encoder.finish()?;
            self.finished = true;
        }
        Ok(true)
    }

    fn render(&mut self, ui: &Ui, settings: &SettingsState) {
        push_camera_state();
        let _layout = ui::paint::override_layout_size(
            self.source.texture.width() as u32,
            self.source.texture.height() as u32,
        );
        canvas(&self.source);
        clear_background(BLACK);

        let vp = Viewport::new(
            self.window,
            self.pixel_ratio,
            settings.viewmode,
            settings.res_scale,
            settings.game_res,
            self.game.stadium.max_view_width,
            crate::ui::replay_export::CHAT_HEIGHT.into(),
        );
        let game = crate::sim::replay_view(&self.game, &mut self.projected, 0.);
        self.view
            .paint_canvas(ui, game, &self.game, settings, None, vp, self.frame_dt);
        let target = if let Some(scaled) = &self.scaled {
            canvas(scaled);
            clear_background(BLACK);
            draw_texture_ex(
                &self.source.texture,
                0.,
                0.,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(self.width as f32, self.height as f32)),
                    ..Default::default()
                },
            );
            scaled
        } else {
            &self.source
        };
        let texture = target.texture.raw_miniquad_id();

        unsafe {
            let mut gl = macroquad::window::get_internal_gl();
            gl.flush();
            gl.quad_context.texture_read_pixels(texture, &mut self.rgba);
        }
        pop_camera_state();
    }
}

fn canvas(target: &RenderTarget) {
    let w = target.texture.width();
    let h = target.texture.height();
    set_camera(&Camera2D {
        zoom: vec2(2. / w, 2. / h),
        target: vec2(w / 2., h / 2.),
        render_target: Some(target.clone()),
        ..Default::default()
    });
}
impl Drop for VideoExport {
    fn drop(&mut self) {
        if !self.finished {
            drop(self.encoder.take());
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn utc_now() -> (i64, u32, u32, u32, u32) {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0);
    civil_from_timestamp(seconds)
}

fn civil_from_timestamp(seconds: i64) -> (i64, u32, u32, u32, u32) {
    let days = seconds.div_euclid(86_400);
    let daytime = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    (
        year,
        month as u32,
        day as u32,
        (daytime / 3600) as u32,
        ((daytime % 3600) / 60) as u32,
    )
}

