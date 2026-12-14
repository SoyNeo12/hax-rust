use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[cfg(windows)]
pub(crate) fn sample(phase: &str) {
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

#[cfg(not(windows))]
pub(crate) fn sample(phase: &str) {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        println!("memory phase={phase} unavailable");
        return;
    };
    let mut rss_kb = None::<f64>;
    let mut vm_kb = None::<f64>;
    for line in status.lines() {
        if let Some(v) = line.strip_prefix("VmRSS:") {
            rss_kb = v.split_whitespace().next().and_then(|n| n.parse().ok());
        } else if let Some(v) = line.strip_prefix("VmSize:") {
            vm_kb = v.split_whitespace().next().and_then(|n| n.parse().ok());
        }
    }
    match (rss_kb, vm_kb) {
        (Some(rss), Some(vm)) => println!(
            "memory phase={phase} rss_mib={:.2} vm_mib={:.2}",
            rss / 1024.0,
            vm / 1024.0
        ),
        (Some(rss), None) => println!("memory phase={phase} rss_mib={:.2} vm_mib=NA", rss / 1024.0),
        _ => println!("memory phase={phase} unavailable"),
    }
}
