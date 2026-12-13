mod app;
mod captcha;
mod content;
mod host;
mod platform;
mod recorder;
mod render;
mod replay_files;
use hb_proto::simulation as sim;
mod ui;
mod video_export;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    if command
        .as_ref()
        .is_some_and(|a| a == "--version" || a == "-V")
    {
        println!("PandaRust {}", content::version::current());
        return;
    }
    if command.as_ref().is_some_and(|a| a == "--apply-update") {
        let result = match (args.next(), args.next(), args.next()) {
            (Some(stage), Some(install), Some(pid)) => {
                let pid = pid.to_string_lossy().parse().unwrap_or(0);
                content::updater::run_update_helper(
                    std::path::Path::new(&stage),
                    std::path::Path::new(&install),
                    pid,
                )
            }
            _ => Err("Uso: panda-hb --apply-update <nuevo> <instalacion> <pid>".into()),
        };
        if let Err(error) = result {
            eprintln!("PandaRust: {error}");
            std::process::exit(1);
        }
        return;
    }
    let result = if command.as_ref().is_some_and(|a| a == "--bench-replay") {
        match (args.next(), args.next()) {
            (Some(path), None) => app::bench_replay(std::path::Path::new(&path)),
            _ => Err("Uso: panda-hb --bench-replay <partido.hbr2>".into()),
        }
    } else if command.as_ref().is_some_and(|a| a == "--bench-memory") {
        ui::memory_bench::run()
    } else {
        app::run(
            command.as_ref().is_some_and(|a| a == "--profile-room"),
            command.as_ref().is_some_and(|a| a == "--profile-memory"),
        )
    };
    if let Err(error) = result {
        eprintln!("PandaRust: {error}");
        std::process::exit(1);
    }
}
