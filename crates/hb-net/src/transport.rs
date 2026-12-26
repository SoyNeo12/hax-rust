use crate::{stun, NetError};
use std::{
    collections::VecDeque,
    net::{SocketAddr, UdpSocket},
    time::{Duration, Instant},
};
use str0m::{
    channel::{ChannelConfig, ChannelId, Reliability},
    Candidate, Output, Rtc,
};

pub(crate) fn udp() -> Result<(UdpSocket, Vec<Candidate>), NetError> {
    let probe = UdpSocket::bind("0.0.0.0:0")?;
    probe.connect("8.8.8.8:80")?;
    let socket = UdpSocket::bind(SocketAddr::new(probe.local_addr()?.ip(), 0))?;
    socket.set_read_timeout(Some(Duration::from_millis(1)))?;
    let addr = socket.local_addr()?;
    let mut candidates =
        vec![Candidate::host(addr, "udp").map_err(|e| NetError::Rtc(e.to_string()))?];
    if let Some(mapped) =
        stun::discover_server_reflexive(&socket, "stun.l.google.com:19302").filter(|&a| a != addr)
    {
        if let Ok(candidate) = Candidate::server_reflexive(mapped, addr, "udp") {
            candidates.push(candidate);
        }
    }
    // Every network loop waits on its command channel, so reads must not block them.
    socket.set_nonblocking(true)?;
    Ok((socket, candidates))
}
pub(crate) fn configs() -> [ChannelConfig; 3] {
    let config = |id, label: &str, ordered, reliability| ChannelConfig {
        label: label.into(),
        ordered,
        reliability,
        negotiated: Some(id),
        ..Default::default()
    };
    [
        config(0, "ro", true, Reliability::Reliable),
        config(1, "ru", false, Reliability::Reliable),
        config(
            2,
            "uu",
            false,
            Reliability::MaxRetransmits { retransmits: 0 },
        ),
    ]
}

pub(crate) fn close_rtc(rtc: &mut Rtc, socket: &UdpSocket) {
    if rtc.close().is_err() {
        return;
    }
    loop {
        match rtc.poll_output() {
            Ok(Output::Transmit(t)) => {
                let _ = socket.send_to(&t.contents, t.destination);
            }
            Ok(Output::Event(_)) => {}
            _ => break,
        }
    }
}

#[derive(Default)]
pub(crate) struct Outbox {
    pending: VecDeque<(usize, Vec<u8>, Instant)>,
    bytes: usize,
}
const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_PACKETS: usize = 1024;
impl Outbox {
    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
    fn offer(
        &mut self,
        index: usize,
        data: &[u8],
        write: impl FnOnce(usize, &[u8]) -> Result<bool, NetError>,
    ) -> Result<(), NetError> {
        if index >= 3 {
            return Err(NetError::Rtc(format!("unknown channel {index}")));
        }
        if (self.is_empty() || index == 2) && write(index, data)? {
            return Ok(());
        }

        if index == 2 {
            return Ok(());
        }
        if self.pending.len() >= MAX_PACKETS || data.len() > MAX_BYTES - self.bytes {
            return Err(NetError::Rtc(
                "reliable data-channel backlog exceeded".into(),
            ));
        }
        self.bytes += data.len();
        self.pending
            .push_back((index, data.to_vec(), Instant::now()));
        Ok(())
    }
    fn retry(
        &mut self,
        mut write: impl FnMut(usize, &[u8]) -> Result<bool, NetError>,
    ) -> Result<(), NetError> {
        while let Some((i, data, at)) = self.pending.front() {
            if at.elapsed() >= Duration::from_secs(20) {
                return Err(NetError::Timeout("a writable data channel"));
            }
            if !write(*i, data)? {
                break;
            }
            self.bytes -= data.len();
            self.pending.pop_front();
        }
        Ok(())
    }
    pub(crate) fn send(
        &mut self,
        rtc: &mut Rtc,
        channels: &[ChannelId; 3],
        i: usize,
        data: &[u8],
    ) -> Result<(), NetError> {
        self.offer(i, data, |i, d| write(rtc, channels, i, d))
    }
    pub(crate) fn flush(
        &mut self,
        rtc: &mut Rtc,
        channels: &[ChannelId; 3],
    ) -> Result<(), NetError> {
        self.retry(|i, d| write(rtc, channels, i, d))
    }
}
fn write(
    rtc: &mut Rtc,
    channels: &[ChannelId; 3],
    i: usize,
    data: &[u8],
) -> Result<bool, NetError> {
    if let Some(mut ch) = rtc.channel(channels[i]) {
        return Ok(ch.write(true, data)?);
    }

    if i != 0 {
        if let Some(mut ro) = rtc.channel(channels[0]) {
            return Ok(ro.write(true, data)?);
        }
    }
    Ok(false)
}

