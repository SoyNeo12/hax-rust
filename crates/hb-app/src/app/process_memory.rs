use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub(crate) fn sample(phase: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::System::{
            ProcessStatus::{
                K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
            },
            Threading::GetCurrentProcess,
        };
        let mib = |bytes: usize| bytes as f64 / 1048576.;
        let mut c = PROCESS_MEMORY_COUNTERS_EX2::default();
        c.cb = std::mem::size_of_val(&c) as u32;

        let ok = unsafe {
            K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
                c.cb,
            )
        };
        if ok.as_bool() && c.PrivateWorkingSetSize > 0 {
            println!(
                "memory phase={phase} private_ws_mib={:.2} ws_mib={:.2} private_commit_mib={:.2}",
                mib(c.PrivateWorkingSetSize),
                mib(c.WorkingSetSize),
                mib(c.PrivateUsage)
            );
        } else {
            let mut old = PROCESS_MEMORY_COUNTERS_EX::default();
            old.cb = std::mem::size_of_val(&old) as u32;
            if unsafe {
                K32GetProcessMemoryInfo(
                    GetCurrentProcess(),
                    (&mut old as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                    old.cb,
                )
            }
            .as_bool()
            {
                println!(
                    "memory phase={phase} private_ws_mib=NA ws_mib={:.2} private_commit_mib={:.2}",
                    mib(old.WorkingSetSize),
                    mib(old.PrivateUsage)
                );
            } else {
                println!("memory phase={phase} unavailable");
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
            println!("memory phase={phase} unavailable");
            return;
        };
        let mut rss_kib = None::<u64>;
        let mut swap_kib = None::<u64>;
        for line in status.lines() {
            if let Some(v) = line.strip_prefix("VmRSS:") {
                rss_kib = v.split_whitespace().next().and_then(|n| n.parse().ok());
            } else if let Some(v) = line.strip_prefix("VmSwap:") {
                swap_kib = v.split_whitespace().next().and_then(|n| n.parse().ok());
            }
        }
        match (rss_kib, swap_kib) {
            (Some(rss), Some(swap)) => println!(
                "memory phase={phase} rss_mib={:.2} swap_mib={:.2}",
                rss as f64 / 1024.0,
                swap as f64 / 1024.0
            ),
            (Some(rss), None) => {
                println!("memory phase={phase} rss_mib={:.2}", rss as f64 / 1024.0)
            }
            _ => println!("memory phase={phase} unavailable"),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = phase;
    }
}
