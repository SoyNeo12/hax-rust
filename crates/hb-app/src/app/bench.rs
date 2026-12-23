use super::{client_window, present_frame, Screen, Shell, Ui};
use macroquad::prelude::*;
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn sample_start(replay: &hb_proto::ReplayData) -> Option<u32> {
    const MIN_MATCH_TICKS: u32 = 7 * 60;
    let mut start = replay.room.game_state.as_ref().map(|_| 0);
    for event in &replay.events {
        match event.event {
            hb_proto::LiveEvent::GameStart => {
                start.get_or_insert(event.frame.saturating_add(1));
            }
            hb_proto::LiveEvent::GameStop => {
                if let Some(at) = start
                    .take()
                    .filter(|&at| event.frame.saturating_sub(at) >= MIN_MATCH_TICKS)
                {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    start.filter(|&at| replay.total_frames.saturating_sub(at) >= MIN_MATCH_TICKS)
}

pub(crate) fn run(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let replay = hb_proto::decode_replay(&std::fs::read(path)?)?;
    let frame = sample_start(&replay)
        .ok_or("Elegí un replay con al menos 7 segundos seguidos de partido")?;
    let mut shell = Shell::new(None).open_replay(replay);
    shell.replay_seek(i64::from(frame));
    if !shell.match_started {
        return Err("No hay un partido activo en el tramo seleccionado".into());
    }
    let map = hb_proto::replay::stadium_checksum(&shell.game.as_ref().ok_or("Sin cancha")?.stadium);
    shell.loader_done = true;
    shell.sound_on = false;
    shell.music.visible = false;
    shell.show_fps = true;
    shell.settings.fps_limit = 0;
    shell.mouse = (-100., -100.);
    let conf = client_window();
    let msaa = conf.miniquad_conf.sample_count;
    macroquad::Window::from_config(conf, async move {
        let ui = Ui::load();
        println!("Cancha {map:08X} · tick inicial {frame} · {:.0}×{:.0} lógicos · DPR {:.2} · MSAA {msaa} · escala {} · resolución {} · sin límite · 1 s de calentamiento + 5 s de muestra",
            screen_width(),screen_height(),screen_dpi_scale(),shell.settings.res_scale,shell.settings.game_res);
        let mut intervals = Vec::with_capacity(24000);
        let mut cpu = Duration::ZERO;
        let mut previous = Instant::now();
        let warm = previous + Duration::from_secs(1);
        let mut begin = None;
        loop {
            let now = Instant::now();
            if now >= warm && begin.is_none() {
                begin = Some(now);
            }
            shell.update((now - previous).as_secs_f64());
            previous = now;
            if shell.screen != Screen::Game
                || !shell.match_started
                || shell.replay.as_ref().is_some_and(|p| p.paused)
            {
                eprintln!("El partido terminó antes de completar la muestra; no se cuentan cuadros del menú");
                break;
            }
            shell.draw(&ui);
            let draw_and_update = now.elapsed();
            present_frame(now, 0, false, false).await;
            if let Some(start) = begin {
                cpu += draw_and_update;
                intervals.push(now.elapsed());
                let seconds = start.elapsed().as_secs_f64();
                if seconds >= 5. {
                    let n = intervals.len();
                    intervals.sort_unstable();
                    println!("{n} presentaciones en {seconds:.3} s de cancha · {:.1} FPS · frame p50/p95 {:.3}/{:.3} ms · update+dibujo CPU medio {:.3} ms",
                        n as f64 / seconds, intervals[n/2].as_secs_f64()*1000.,intervals[n*95/100].as_secs_f64()*1000.,cpu.as_secs_f64()*1000./n as f64);
                    break;
                }
            }
            if is_key_pressed(KeyCode::Escape) {
                eprintln!("Medición cancelada");
                break;
            }
        }
    });
    Ok(())
}

