use super::*;
use base64::Engine;
use macroquad::prelude::{clear_background, screen_dpi_scale, screen_height, screen_width, BLACK};
use std::path::PathBuf;

struct Profile(PathBuf);
impl Profile {
    fn create() -> std::io::Result<Self> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("panda-ram-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&dir)?;

        std::env::set_var("PANDA_CONFIG_DIR", &dir);
        Ok(Self(dir))
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn room() -> Game {
    let mut game = Game::classic().expect("bundled Classic");
    let mut cache = serde_json::Map::new();
    for id in 0..40 {
        let name = format!("Jugador {id}");
        game.add_player_with_id(
            id,
            &name,
            match id {
                0..=4 => Team::Red,
                5..=9 => Team::Blue,
                _ => Team::Spectator,
            },
        );
        if id < 10 {
            let pixels = image::RgbaImage::from_fn(128, 128, |x, y| {
                image::Rgba([x as u8, y as u8, 23 * id as u8, 255])
            });
            let mut png = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(pixels)
                .write_to(&mut png, image::ImageOutputFormat::Png)
                .unwrap();
            let uri = format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(png.into_inner())
            );
            if id == 0 {
                crate::content::local_storage::set("pandaAvatar", uri);
            } else {
                cache.insert(name.to_lowercase(), serde_json::json!({"ava":uri}));
            }
        }
    }
    crate::content::local_storage::set(
        "pandaRemoteCache",
        serde_json::Value::Object(cache).to_string(),
    );
    game.start_match();
    game.discs[game.ball].speed = hb_core::Vec2::new(1., 0.25);
    game
}

pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let _private = Profile::create()?;
    let sample = crate::app::process_memory::sample;
    sample("start");
    let mut s = Shell::demo(Screen::Rooms);

    s.sound_on = false;
    s.music.visible = false;
    s.mouse = (-100., -100.);
    sample("shell");
    let cfg = crate::app::client_window();
    let msaa = cfg.miniquad_conf.sample_count;
    macroquad::Window::from_config(cfg, async move {
        for _ in 0..8 {
            clear_background(BLACK);
            crate::app::present_frame(Instant::now(), 0, false, false).await;
        }
        println!(
            "memory_scene width={} height={} dpr={} requested_msaa={msaa} active=10 spectators=30",
            screen_width(),
            screen_height(),
            screen_dpi_scale()
        );

        #[cfg(any(windows, target_os = "linux"))]
        unsafe {
            use macroquad::miniquad::gl;
            let renderer = gl::glGetString(0x1F01);
            let mut samples = 0;
            gl::glGetIntegerv(0x80A9, &mut samples);
            if !renderer.is_null() {
                println!(
                    "memory_driver renderer={} samples={samples}",
                    std::ffi::CStr::from_ptr(renderer.cast()).to_string_lossy()
                );
            }
        }
        sample("window");
        let ui = Ui::load();
        sample("ui_loaded");
        for phase in ["home", "directory", "field", "menu", "left"] {
            match phase {
                "home" => s.screen = Screen::Home,
                "directory" => s.screen = Screen::Rooms,
                "field" => {
                    let state = crate::sim::room_from_game(&room(), Some("Medición".into()));
                    s.handle_net_event(NetEvent::FullState(hb_proto::FullState {
                        local_id: 0,
                        frame: 0,
                        tick: 0,
                        lead: 0,
                        frames: vec![],
                        room: state,
                    }));
                    assert!(s.match_started && s.screen == Screen::Game && s.local == Some(0));
                }
                "menu" => s.apply(Action::ToggleRoomMenu),
                _ => {
                    s.apply(Action::RoomLeave);
                    assert!(s.game.is_none() && s.screen == Screen::Rooms);
                }
            }
            let mut times = Vec::with_capacity(90);
            for frame in 1..=120 {
                let start = Instant::now();
                if s.online {
                    let n = s.live.clock.frame + 1;
                    s.handle_net_event(NetEvent::Clock { frame: n, count: 0 });
                    s.handle_net_event(NetEvent::Estimate {
                        frame: f64::from(n) + 3.5,
                        at: Instant::now(),
                        rtt_ms: 25,
                    });
                }
                s.update(1. / 60.);
                s.draw(&ui);
                crate::app::present_frame(start, 0, false, false).await;
                if frame > 30 {
                    times.push(start.elapsed());
                }
                if matches!(frame, 60 | 90 | 120) {
                    sample(phase);
                }
            }
            times.sort_unstable();
            let fps = times.len() as f64 / times.iter().sum::<Duration>().as_secs_f64();
            let p95 = times[(times.len() * 95).div_ceil(100) - 1].as_secs_f64() * 1000.;
            let photos = s.match_view.resident_player_photos();
            if phase == "field" {
                assert_eq!(photos, 10, "missing photo textures");
            }
            println!(
                "memory_frame phase={phase} n={} fps={fps:.1} p95_ms={p95:.2} photos={photos}",
                times.len()
            );
        }
    });
    Ok(())
}
