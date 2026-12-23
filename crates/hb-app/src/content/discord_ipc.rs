use super::rpc::ActivityPayload;
use serde_json::{json, Value};
use std::{
    io::{self, Read, Write},
    time::{Duration, Instant},
};
const CLIENT: &str = "1534602070668218498";
const TIMEOUT: Duration = Duration::from_millis(1200);
const MAX: usize = 64 * 1024;
struct Pipe {
    #[cfg(windows)]
    file: std::fs::File,
    #[cfg(not(windows))]
    stream: std::os::unix::net::UnixStream,
}
impl Read for Pipe {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            #[link(name = "kernel32")]
            extern "system" {
                fn PeekNamedPipe(
                    h: *mut std::ffi::c_void,
                    data: *mut u8,
                    n: u32,
                    read: *mut u32,
                    available: *mut u32,
                    left: *mut u32,
                ) -> i32;
            }
            let until = Instant::now() + TIMEOUT;
            loop {
                let mut available = 0;
                let null = std::ptr::null_mut();
                if unsafe {
                    PeekNamedPipe(
                        self.file.as_raw_handle(),
                        std::ptr::null_mut(),
                        0,
                        null,
                        &mut available,
                        null,
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
                if available > 0 {
                    let n = b.len().min(available as usize);
                    return self.file.read(&mut b[..n]);
                }
                if Instant::now() >= until {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        #[cfg(not(windows))]
        {
            self.stream.read(b)
        }
    }
}
impl Write for Pipe {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        #[cfg(windows)]
        {
            self.file.write(b)
        }
        #[cfg(not(windows))]
        {
            self.stream.write(b)
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        #[cfg(windows)]
        {
            Ok(())
        }
        #[cfg(not(windows))]
        {
            self.stream.flush()
        }
    }
}
fn connect() -> io::Result<Pipe> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        for i in 0..10 {
            if let Ok(file) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .security_qos_flags(0x0010_0000 | 0x0001_0000)
                .open(format!(r"\\.\pipe\discord-ipc-{i}"))
            {
                return Ok(Pipe { file });
            }
        }
        Err(io::ErrorKind::NotConnected.into())
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::net::UnixStream;
        let bases: Vec<std::path::PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(std::path::PathBuf::from)
            .chain(std::iter::once(std::env::temp_dir()))
            .collect();
        for base in bases {
            for i in 0..10 {
                let path = base.join(format!("discord-ipc-{i}"));
                if let Ok(stream) = UnixStream::connect(&path) {
                    stream.set_read_timeout(Some(TIMEOUT)).ok();
                    stream.set_write_timeout(Some(TIMEOUT)).ok();
                    return Ok(Pipe { stream });
                }
            }
        }
        Err(io::ErrorKind::NotConnected.into())
    }
}
fn write_frame(w: &mut impl Write, op: u32, data: &[u8]) -> io::Result<()> {
    if data.len() > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    w.write_all(&op.to_le_bytes())?;
    w.write_all(&(data.len() as u32).to_le_bytes())?;
    w.write_all(data)
}
fn read_frame(r: &mut impl Read) -> io::Result<(u32, Vec<u8>)> {
    let mut h = [0; 8];
    r.read_exact(&mut h)?;
    let len = u32::from_le_bytes(h[4..].try_into().unwrap()) as usize;
    if len > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; len];
    r.read_exact(&mut data)?;
    Ok((u32::from_le_bytes(h[..4].try_into().unwrap()), data))
}
fn request(
    pipe: &mut (impl Read + Write),
    opcode: u32,
    msg: Value,
    ack: impl Fn(u32, &Value) -> bool,
) -> io::Result<()> {
    write_frame(pipe, opcode, &serde_json::to_vec(&msg)?)?;
    for _ in 0..8 {
        let (op, b) = read_frame(pipe)?;
        if op == 3 {
            write_frame(pipe, 4, &b)?;
            continue;
        }
        let value: Value = serde_json::from_slice(&b)?;
        if op == 2 || value["evt"] == "ERROR" {
            break;
        }
        if ack(op, &value) {
            return Ok(());
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}
fn activity(p: &ActivityPayload, nonce: &str) -> Value {
    let mut a = json!({"details":p.details,"assets":{"large_image":p.large_image_key,"large_text":p.large_image_text},"timestamps":{"start":p.start_timestamp},"buttons":p.buttons,"instance":false});
    if !p.state.is_empty() {
        a["state"] = json!(p.state);
    }
    json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":a},"nonce":nonce})
}
#[derive(Default)]
pub(super) struct DesktopPresence {
    pipe: Option<Pipe>,
    sent: Option<ActivityPayload>,
    nonce: u64,
    checked: Option<Instant>,
    retry_at: Option<Instant>,
}
impl DesktopPresence {
    pub fn update(&mut self, p: ActivityPayload) {
        if self.pipe.is_none() && self.retry_at.is_some_and(|at| Instant::now() < at) {
            return;
        }
        if self.publish(&p).is_err() {
            self.pipe = None;
            self.sent = None;
            self.retry_at = Some(Instant::now() + Duration::from_secs(10));
        } else {
            self.retry_at = None;
        }
    }
    fn handshake(&mut self, mut s: Pipe) -> io::Result<()> {
        request(&mut s, 0, json!({"v":1,"client_id":CLIENT}), |op, v| {
            op == 1 && v["evt"] == "READY"
        })?;
        self.sent = None;
        self.pipe = Some(s);
        Ok(())
    }
    fn publish(&mut self, p: &ActivityPayload) -> io::Result<()> {
        if self.pipe.is_none() {
            self.handshake(connect()?)?;
        }
        let s = self.pipe.as_mut().unwrap();
        if self.sent.as_ref() == Some(p) {
            if self
                .checked
                .is_some_and(|at| at.elapsed() < Duration::from_secs(15))
            {
                return Ok(());
            }
            request(s, 3, json!({}), |op, _| op == 4)?;
        } else {
            self.nonce = self.nonce.wrapping_add(1);
            let nonce = self.nonce.to_string();
            request(s, 1, activity(p, &nonce), |op, v| {
                op == 1 && v["cmd"] == "SET_ACTIVITY" && v["nonce"] == nonce
            })?;
            self.sent = Some(p.clone());
        }
        self.checked = Some(Instant::now());
        Ok(())
    }
}

