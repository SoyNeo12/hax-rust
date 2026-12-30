use macroquad::prelude::*;
use std::time::{Duration, Instant};

mod bench;
pub(crate) use bench::run as bench_replay;
mod controls;
mod live_profile;
mod pacing;
pub(crate) mod process_memory;

use crate::ui::{Action, Dialog, Focus, Screen, Shell, Ui};

pub(crate) fn window_conf(
    title: &str,
    width: u32,
    height: u32,
    samples: i32,
) -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: macroquad::miniquad::conf::Conf {
            window_title: title.to_string(),
            window_width: width.max(1) as i32,
            window_height: height.max(1) as i32,

            high_dpi: false,
            fullscreen: false,
            sample_count: samples,
            window_resizable: true,
            ..Default::default()
        },

        draw_call_vertex_capacity: crate::render::BATCH_VERTICES,
        draw_call_index_capacity: crate::render::BATCH_INDICES,
        ..Default::default()
    }
}

pub(crate) fn client_window() -> macroquad::conf::Conf {
    let mut conf = window_conf("PandaRust", 1280, 720, 1);
    conf.miniquad_conf.platform.swap_interval = Some(0);

    conf.miniquad_conf.platform.blocking_event_loop = cfg!(target_os = "macos");
    conf
}

fn raise_timer_resolution() {
    #[cfg(windows)]
    unsafe {
        windows::Win32::Media::timeBeginPeriod(1);
    }
}

pub fn run(profile_rooms: bool, profile_memory: bool) -> Result<(), Box<dyn std::error::Error>> {
    // Must run before any thread is started or the GL context exists.
    crate::platform::tune_process();
    raise_timer_resolution();
    pacing::install();

    crate::content::music::media_file::clear_session_cache();

    process_memory::set_enabled(profile_memory);
    if profile_memory {
        println!(
            "Perfil de memoria activo: muestras del proceso y estado de música cada 5 s; no altera el límite de FPS ni envía datos."
        );
        process_memory::sample("before_services");
    }

    crate::content::local_storage::sanitize_obsolete_keys();
    crate::captcha::cleanup_legacy_profiles();
    let conf = client_window();
    let samples = conf.miniquad_conf.sample_count;
    let mut profile = profile_rooms.then(live_profile::LiveProfile::default);
    if profile_rooms {
        println!(
            "Perfil de sala activo: muestras de 5 s por roster/estado (ajustes y sala); draw_us mide CPU, GPU sin cronómetro; no se envían datos."
        );
    }
    macroquad::Window::from_config(conf, async move {
        #[cfg(target_os = "linux")]
        crate::platform::install_x11_error_handler();
        let ui = Ui::load();
        if profile_memory {
            process_memory::sample("ui_loaded");
        }
        if let Some(mut bootstrap) = crate::content::bootstrap::Bootstrap::start() {
            loop {
                bootstrap.poll();
                clear_background(Color::new(
                    0x11 as f32 / 255.0,
                    0x11 as f32 / 255.0,
                    0x1b as f32 / 255.0,
                    1.0,
                ));
                let mut hits = Vec::new();
                let mouse = mouse_position();
                let mut canvas = crate::ui::screens::Canvas {
                    ui: &ui,
                    hits: &mut hits,
                    mouse,
                    now: macroquad::time::get_time() as f32,
                };
                let layout = crate::ui::bootstrap_view::draw(&bootstrap, &mut canvas);
                if is_mouse_button_pressed(MouseButton::Left) {
                    if let Some(rect) = layout.retry {
                        if mouse.0 >= rect.x
                            && mouse.0 <= rect.x + rect.w
                            && mouse.1 >= rect.y
                            && mouse.1 <= rect.y + rect.h
                            && bootstrap.failed()
                        {
                            bootstrap.retry();
                        }
                    }
                }
                if bootstrap.done() {
                    next_frame().await;
                    break;
                }
                next_frame().await;
            }
        }

        crate::content::music::prefetch_ytdlp();
        let _ = crate::content::auth::ensure();

        let _worker_url = crate::content::worker::start();
        let mut shell = Shell::new(None);
        shell.publish_profile_field(None);
        if profile_memory {
            process_memory::sample("shell_created");
        }
        shell.start_rpc();
        shell.updater.start_check();
        let mut last_memory_sample = Instant::now();
        let mut last_click: Option<(f64, (f32, f32))> = None;
        use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
        let subscriber = register_input_subscriber();
        let mut edges = controls::EdgeQueue::default();
        let mut held = controls::Held::default();
        let mut last = Instant::now();
        loop {
            let now = Instant::now();
            let dt = (now - last).as_secs_f64();
            last = now;
            shell.mouse = mouse_position();
            repeat_all_miniquad_input(&mut edges, subscriber);
            let was_game = shell.accepts_game_keys();
            handle_input(&mut shell, &ui);
            let game_keys = was_game && shell.accepts_game_keys();
            if !game_keys {
                held.clear();
            }
            for edge in edges.0.drain(..) {
                match held.event(edge, &shell.settings.bindings, game_keys) {
                    Some(controls::Command::Input(input)) => {
                        shell.set_game_input_at(input, dt, Some(Instant::now()));
                    }
                    Some(controls::Command::ToggleChat) => shell.toggle_chat_height(),
                    Some(controls::Command::Pause) => shell.apply(Action::RoomPause),
                    None => {}
                }
            }
            shell.set_game_input(held.input(), dt);
            crate::latency::set_input_frame(shell.input_changed_recently);
            let updating = profile.as_ref().map(|_| Instant::now());
            shell.update(dt);
            shell.update_video_export(&ui);
            if shell.quit_requested {
                break;
            }
            if profile_memory && last_memory_sample.elapsed() >= Duration::from_secs(5) {
                println!(
                    "memory_context in_room={} music_playing={} music_visible={}",
                    shell.game.is_some(),
                    shell.music.vm.playing(),
                    shell.music.visible
                );
                process_memory::sample("interactive");
                last_memory_sample = Instant::now();
            }
            let drawing = profile.as_ref().map(|_| Instant::now());
            shell.draw(&ui);

            if is_mouse_button_pressed(MouseButton::Left) {
                let now = get_time();
                let double = last_click.is_some_and(|(at, (x, y))| {
                    now - at < 0.35
                        && (shell.mouse.0 - x).abs() < 10.0
                        && (shell.mouse.1 - y).abs() < 10.0
                });
                let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                shell.click(shift);
                if double {
                    let _ = shell.double_click();
                }
                last_click = Some((now, shell.mouse));
            }
            if is_mouse_button_pressed(MouseButton::Right) {
                shell.right_click();
            }

            let presenting = profile.as_ref().map(|_| Instant::now());

            pacing::set_limit(pacing::effective_limit(
                shell.settings.fps_option().0,
                matches!(shell.screen, Screen::Game | Screen::Room),
                shell.game.is_some(),
                held.blurred(),
                shell.replay_export.busy,
            ));
            next_frame().await;
            shell.finish_input_presentation(pacing::presented_at());

            if let (Some(profile), Some(u), Some(d), Some(p)) =
                (&mut profile, updating, drawing, presenting)
            {
                profile.record(&shell, samples, [now, u, d, p, Instant::now()]);
            }
        }
    });
    crate::content::local_storage::flush_pending();
    Ok(())
}

fn handle_input(shell: &mut Shell, ui: &crate::ui::paint::Ui) {
    shell.sync_text_edit();

    static FULLSCREEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if is_key_pressed(KeyCode::F11) {
        let fullscreen = !FULLSCREEN.load(std::sync::atomic::Ordering::Relaxed);
        FULLSCREEN.store(fullscreen, std::sync::atomic::Ordering::Relaxed);
        set_fullscreen(fullscreen);
    }
    if shell.updater.visible {
        while get_char_pressed().is_some() {}
        return;
    }
    if shell.settings.press_key.is_some() {
        if is_key_pressed(KeyCode::Escape) {
            shell.apply(Action::CancelRebind);
        } else if let Some(name) = get_last_key_pressed().and_then(controls::name) {
            shell.rebind_key(name);
        }
        while get_char_pressed().is_some() {}
        return;
    }
    let game_keys = shell.accepts_game_keys();

    let bound = |key| {
        game_keys
            && controls::name(key)
                .is_some_and(|s| shell.settings.bindings.iter().flatten().any(|k| k == s))
    };
    let shortcuts = [
        KeyCode::Enter,
        KeyCode::KpEnter,
        KeyCode::Tab,
        KeyCode::Backspace,
        KeyCode::GraveAccent,
        KeyCode::R,
    ]
    .map(|k| is_key_pressed(k) && !bound(k));
    let wheel = mouse_wheel();
    if wheel.0 != 0. {
        shell.horizontal_wheel(wheel.0);
    }
    if wheel.1 != 0.0
        && !((is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift))
            && shell.horizontal_wheel(wheel.1))
    {
        shell.wheel(wheel.1);
    }

    if shell.screen == Screen::Rooms && shell.dialog == Dialog::None && !shell.plugins.visible {
        if is_key_pressed(KeyCode::PageDown) {
            shell.page_rooms(1.0);
        }
        if is_key_pressed(KeyCode::PageUp) {
            shell.page_rooms(-1.0);
        }
        if is_key_pressed(KeyCode::Home) {
            shell.page_rooms(-1.0e6);
        }
        if is_key_pressed(KeyCode::End) {
            shell.page_rooms(1.0e6);
        }
    }
    shell.mouse_held(is_mouse_button_down(MouseButton::Left));

    let ctrl = is_key_down(KeyCode::LeftControl)
        || is_key_down(KeyCode::RightControl)
        || is_key_down(KeyCode::LeftSuper)
        || is_key_down(KeyCode::RightSuper);
    let text_field = crate::ui::text_edit_active();
    let mut text_shortcut_handled = false;
    if text_field {
        for (key, action) in [
            (KeyCode::A, "all"),
            (KeyCode::C, "copy"),
            (KeyCode::X, "cut"),
            (KeyCode::V, "paste"),
        ] {
            if ctrl && is_key_pressed(key) {
                shell.text_shortcut(action, ui);
                text_shortcut_handled = true;
            }
        }
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let word = ctrl;
        if is_key_pressed(KeyCode::Left) {
            shell.text_caret(-1, false, shift, word, ui);
        }
        if is_key_pressed(KeyCode::Right) {
            shell.text_caret(1, false, shift, word, ui);
        }
        if is_key_pressed(KeyCode::Home) {
            shell.text_caret(-1, true, shift, false, ui);
        }
        if is_key_pressed(KeyCode::End) {
            shell.text_caret(1, true, shift, false, ui);
        }
        if is_key_pressed(KeyCode::Delete) {
            shell.text_delete(ui);
        }
    }
    let chat_modifier = ctrl
        && !text_field
        && ((is_key_pressed(KeyCode::A) && shell.match_chat_shortcut("all"))
            || (is_key_pressed(KeyCode::C) && shell.match_chat_shortcut("copy"))
            || (is_key_pressed(KeyCode::X) && shell.match_chat_shortcut("cut"))
            || (is_key_pressed(KeyCode::V) && shell.match_chat_shortcut("paste")));
    let plugin_modifier = ctrl && shell.plugins.visible && !text_field;
    if ctrl
        && is_key_pressed(KeyCode::V)
        && !text_field
        && matches!(shell.focus, Focus::AuthKey | Focus::AuthName)
    {
        if let Some(text) = crate::platform::clipboard_get() {
            if shell.focus == Focus::AuthKey {
                shell.auth_paste(&text);
            } else {
                shell.auth_name_paste(&text);
            }
        }
    }
    if plugin_modifier {
        for (key, action) in [
            (KeyCode::A, "all"),
            (KeyCode::C, "copy"),
            (KeyCode::X, "cut"),
            (KeyCode::V, "paste"),
            (KeyCode::S, "save"),
        ] {
            if is_key_pressed(key) {
                shell.plugin_shortcut(action);
            }
        }
    }
    let plugin_key = [
        (KeyCode::Escape, "Escape"),
        (KeyCode::Enter, "Enter"),
        (KeyCode::KpEnter, "Enter"),
        (KeyCode::Tab, "Tab"),
        (KeyCode::Backspace, "Backspace"),
        (KeyCode::Space, "Space"),
        (KeyCode::Up, "ArrowUp"),
        (KeyCode::Down, "ArrowDown"),
        (KeyCode::Left, "ArrowLeft"),
        (KeyCode::Right, "ArrowRight"),
        (KeyCode::Home, "Home"),
        (KeyCode::End, "End"),
        (KeyCode::Delete, "Delete"),
    ]
    .into_iter()
    .find(|(code, _)| is_key_pressed(*code))
    .map(|(_, name)| name);
    if shell.focus == Focus::PluginScriptCode
        && plugin_key.is_some_and(|k| k.starts_with("Arrow") || matches!(k, "Home" | "End"))
    {
        shell
            .plugins
            .extend_selection(is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift));
    }
    let plugin_handled = plugin_key
        .map(|name| shell.plugin_editor_key(name, ctrl))
        .unwrap_or(false);

    if !plugin_handled {
        if shell.focus == Focus::Chat {
            for (key, dir) in [(KeyCode::Up, -1), (KeyCode::Down, 1)] {
                if is_key_pressed(key) {
                    shell.chat_arrow(dir);
                }
            }
            for (key, dir, end) in [
                (KeyCode::Left, -1, false),
                (KeyCode::Right, 1, false),
                (KeyCode::Home, -1, true),
                (KeyCode::End, 1, true),
            ] {
                if is_key_pressed(key) {
                    shell.chat_caret(
                        dir,
                        end,
                        is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
                    );
                }
            }
            if is_key_pressed(KeyCode::Delete) {
                shell.chat_delete();
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            shell.key_escape();
        }
        if shortcuts[0] || shortcuts[1] {
            shell.key_enter();
        }
        if shortcuts[2] {
            shell.key_tab();
        }
        if shortcuts[3] {
            shell.key_backspace(ui);
        }
    }
    if shortcuts[4] && !shell.plugins.visible && shell.focus != Focus::HeaderLink {
        shell.apply(Action::ToggleHeader);
    }
    if game_keys && shell.is_practice() && shortcuts[5] {
        shell.apply(Action::ResetPositions);
    }

    if shell.screen == Screen::Game && shell.game_keyboard_clear() {
        let digits = [
            KeyCode::Key0,
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
        ];
        for (i, k) in digits.into_iter().enumerate() {
            if is_key_pressed(k)
                && !controls::name(k)
                    .is_some_and(|s| shell.settings.bindings.iter().flatten().any(|b| b == s))
            {
                shell.apply(Action::SetSettingIndex(crate::ui::Setting::ViewMode, i + 1));
                break;
            }
        }
    }

    if shell.screen == Screen::Game && shell.replay.is_some() && shell.game_keyboard_clear() {
        if is_key_pressed(KeyCode::Space) {
            shell.replay_toggle();
        }
        if is_key_pressed(KeyCode::Left) {
            shell.replay_seek(-300);
        }
        if is_key_pressed(KeyCode::Right) {
            shell.replay_seek(300);
        }
        if is_key_pressed(KeyCode::Home) {
            shell.replay_restart();
        }
        if is_key_pressed(KeyCode::Comma) {
            shell.replay_step(-1);
        }
        if is_key_pressed(KeyCode::Period) {
            shell.replay_step(1);
        }
        if is_key_pressed(KeyCode::Minus) {
            shell.replay_change_speed(-1);
        }
        if is_key_pressed(KeyCode::Equal) {
            shell.replay_change_speed(1);
        }
    }

    while let Some(ch) = get_char_pressed() {
        if !plugin_modifier && !chat_modifier && !text_shortcut_handled {
            shell.type_char(ch, ui);
        }
    }
}
