use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use crate::{
    transport::{self, Outbox},
    ws::{WsEvent, WsTransport},
    CaptchaChallenge, NetError,
};
use hb_proto::signaling::{decode_host_signal, encode_host_signal, HostOutFrame, HostSignalFrame};
use hb_proto::{decode_client_message, ClientMessage, HaxballApi, Reader, Writer};
use serde_json::Value;
use str0m::change::SdpOffer;
use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const LOAD_TIMEOUT: Duration = Duration::from_secs(45);
const PEER_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub struct HostOptions {

    pub recaptcha: String,

    pub headless_token: String,

    pub version: u16,

    pub max_players: usize,

    pub password: Option<String>,
}

impl Default for HostOptions {
    fn default() -> Self {
        Self {
            recaptcha: String::new(),
            headless_token: String::new(),
            version: 9,
            max_players: 32,
            password: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum HostEvent {

    RoomId(String),

    Token(String),

    PeerConnected(u32),

    PeerMessage {
        client_id: u32,
        message: ClientMessage,
    },

    PeerClosed(u32),

    PeerRejected { client_id: u32, reason: u16 },

    Closed(String),
}

struct Peer {
    rtc: Rtc,
    channels: [ChannelId; 3],
    fingerprint: Vec<u8>,
    srflx: HashSet<IpAddr>,
    connected: bool,
    ready: bool,
    last_rx: Instant,
    outbox: Outbox,
    closing: Option<Instant>,
    next_timeout: Instant,
}

pub struct NetHost {
    socket: UdpSocket,
    local_addr: SocketAddr,
    local_candidates: Vec<Candidate>,
    ws: WsTransport,
    peers: HashMap<u32, Peer>,
    banned_fingerprints: HashSet<Vec<u8>>,
    banned_srflx: HashSet<IpAddr>,
    max_peers: usize,
    version: u16,
    password: Option<String>,
    room_id: String,
    token: String,
    state: Option<Vec<u8>>,
    paused: bool,
    last_heartbeat: Instant,
    closed: bool,
}

impl NetHost {

    pub fn host(options: &HostOptions) -> Result<Self, NetError> {
        let api = HaxballApi::new();
        let token = api.host_token(&options.headless_token, &options.recaptcha)?;
        if token.captcha_required() {
            return Err(NetError::CaptchaRequired(CaptchaChallenge {
                sitekey: token.sitekey.unwrap_or_default(),
                cf_sitekey: token.cf_sitekey,
            }));
        }
        if token.action != "connect" {
            return Err(NetError::Websocket(format!(
                "unexpected host API action: {}",
                token.action
            )));
        }
        let url = if token.url.is_empty() {
            "wss://p2p.haxball.com/host".to_string()
        } else {
            token.url
        };
        if token.token.is_empty() {
            return Err(NetError::Websocket(
                "the API did not return a host token".into(),
            ));
        }
        let full_url = format!("{url}?token={}", urlencode(&token.token));
        let (socket, candidates) = transport::udp()?;
        Self::connect(options, &full_url, token.token, socket, candidates)
    }
    fn connect(
        options: &HostOptions,
        url: &str,
        token: String,
        socket: UdpSocket,
        local_candidates: Vec<Candidate>,
    ) -> Result<Self, NetError> {
        let ws = WsTransport::connect(url)?;
        let local_addr = socket.local_addr()?;
        Ok(Self {
            socket,
            local_addr,
            local_candidates,
            ws,
            peers: HashMap::new(),
            banned_fingerprints: HashSet::new(),
            banned_srflx: HashSet::new(),
            max_peers: options.max_players.max(1),
            version: options.version,
            password: options.password.clone(),
            room_id: String::new(),
            token,
            state: None,
            paused: false,
            last_heartbeat: Instant::now(),
            closed: false,
        })
    }

    pub fn room_id(&self) -> &str {
        &self.room_id
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    pub fn set_room_state(&mut self, state: &[u8]) -> Result<(), NetError> {
        self.state = Some(state.to_vec());
        self.send_ws(&HostOutFrame::State(state.to_vec()))
    }

    pub fn set_password(&mut self, password: Option<String>) {
        self.password = password;
    }

    pub fn set_paused(&mut self, paused: bool) -> Result<(), NetError> {
        if self.paused == paused {
            return Ok(());
        }
        self.paused = paused;
        self.send_ws(&HostOutFrame::Paused(paused))
    }

    pub fn send(&mut self, client_id: u32, channel: usize, data: &[u8]) -> Result<(), NetError> {
        let Some(peer) = self.peers.get_mut(&client_id) else {
            return Err(NetError::Closed(format!("unknown peer {client_id}")));
        };
        if peer.closing.is_some() {
            return Err(NetError::Closed("peer is closing".into()));
        }
        peer.outbox
            .send(&mut peer.rtc, &peer.channels, channel, data)
    }

    pub fn broadcast(&mut self, channel: usize, data: &[u8]) {
        let ids: Vec<u32> = self
            .peers
            .iter()
            .filter(|(_, peer)| peer.connected)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if self.send(id, channel, data).is_err() {
                let _ = self.drop_peer(id, None);
            }
        }
    }

    pub fn drop_peer(&mut self, client_id: u32, reason: Option<u16>) -> Result<(), NetError> {
        if let Some(peer) = self.peers.get_mut(&client_id) {
            if reason == Some(4102) {
                self.banned_fingerprints.insert(peer.fingerprint.clone());
                self.banned_srflx.extend(&peer.srflx);
            }

            peer.closing.get_or_insert_with(Instant::now);
        }
        Ok(())
    }

    pub fn clear_bans(&mut self) {
        self.banned_srflx.clear();
        self.banned_fingerprints.clear();
    }

    pub fn poll(&mut self, wait: Duration) -> Result<Vec<HostEvent>, NetError> {
        if self.closed {
            return Ok(Vec::new());
        }
        let mut events = Vec::new();

        if !wait.is_zero() {
            match self
                .ws
                .events
                .recv_timeout(wait.min(Duration::from_millis(20)))
            {
                Ok(event) => self.handle_ws(event, &mut events),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.closed = true;
                    events.push(HostEvent::Closed("signalling channel closed".into()));
                }
            }
        }
        while let Ok(event) = self.ws.events.try_recv() {
            self.handle_ws(event, &mut events);
        }

        self.receive_udp()?;
        self.poll_peers(&mut events)?;

        let now = Instant::now();
        if now.duration_since(self.last_heartbeat) >= Duration::from_secs(40) {
            self.last_heartbeat = now;
            self.send_ws(&HostOutFrame::Heartbeat)?;
        }
        Ok(events)
    }

    fn send_ws(&mut self, frame: &HostOutFrame) -> Result<(), NetError> {
        let data = encode_host_signal(frame)?;
        self.ws.send(data)
    }

    fn handle_ws(&mut self, event: WsEvent, events: &mut Vec<HostEvent>) {
        match event {
            WsEvent::Binary(data) => match decode_host_signal(&data) {
                Ok(HostSignalFrame::Offer {
                    client_id,
                    fingerprint,
                    sdp,
                    candidates,
                    extra,
                    ..
                }) => {
                    if let Err(reason) =
                        self.accept_offer(client_id, fingerprint, sdp, candidates, extra)
                    {
                        let _ = self.send_ws(&HostOutFrame::Error { client_id, reason });
                        events.push(HostEvent::PeerRejected { client_id, reason });
                    }
                }
                Ok(HostSignalFrame::IceCandidate {
                    client_id,
                    candidate,
                }) => {
                    if let Some(peer) = self.peers.get_mut(&client_id).filter(|p| !p.connected) {
                        if let Ok(candidate) = serde_json::from_value::<Candidate>(candidate) {
                            if let Some(ip) = server_reflexive_addr(&candidate) {
                                peer.srflx.insert(ip);
                                if self.banned_srflx.contains(&ip) {
                                    return;
                                }
                            }
                            peer.rtc.add_remote_candidate(candidate);
                        }
                    }
                }
                Ok(HostSignalFrame::RoomId(id)) => {
                    self.room_id = id.clone();
                    events.push(HostEvent::RoomId(id));
                }
                Ok(HostSignalFrame::Token(token)) => {
                    self.token = token.clone();
                    events.push(HostEvent::Token(token));
                }
                Ok(HostSignalFrame::Unknown { .. }) | Err(_) => {}
            },
            WsEvent::Closed(reason) => {
                self.closed = true;
                events.push(HostEvent::Closed(reason.to_string()));
            }
        }
    }

    fn accept_offer(
        &mut self,
        client_id: u32,
        fingerprint: Vec<u8>,
        sdp: String,
        candidates: Value,
        extra: Vec<u8>,
    ) -> Result<(), u16> {

        let pending = self.peers.values().filter(|peer| !peer.connected).count();
        if pending >= 16 || self.peers.contains_key(&client_id) {
            return Err(4104);
        }
        if self.banned_fingerprints.contains(&fingerprint) {
            return Err(4102);
        }

        let mut remote_candidates = Vec::new();
        if let Some(list) = candidates.as_array() {
            for value in list {
                if let Ok(candidate) = serde_json::from_value::<Candidate>(value.clone()) {
                    if let Some(addr) = server_reflexive_addr(&candidate) {
                        if self.banned_srflx.contains(&addr) {
                            return Err(4102);
                        }
                        remote_candidates.push((candidate, Some(addr)));
                    } else {
                        remote_candidates.push((candidate, None));
                    }
                }
            }
        }

        if self
            .peers
            .values()
            .filter(|p| p.connected && p.closing.is_none())
            .count()
            >= self.max_peers
        {
            return Err(4100);
        }

        let mut reader = Reader::new(&extra, false);
        if reader.u16().map_err(|_| 4103u16)? != self.version {
            return Err(4103);
        }
        let password = reader.nullable_string().map_err(|_| 4101u16)?;
        if let Some(expected) = &self.password {
            if password.as_deref() != Some(expected.as_str()) {
                return Err(4101);
            }
        }

        let now = Instant::now();
        let mut rtc = Rtc::builder().build(now);
        for candidate in &self.local_candidates {
            rtc.add_local_candidate(candidate.clone());
        }
        let offer = SdpOffer::from_sdp_string(&sdp).map_err(|_| 0u16)?;
        let answer = rtc.sdp_api().accept_offer(offer).map_err(|_| 0u16)?;
        let channels = transport::configs().map(|cfg| rtc.direct_api().create_data_channel(cfg));
        let mut srflx = HashSet::new();
        for (candidate, addr) in remote_candidates {
            rtc.add_remote_candidate(candidate);
            if let Some(addr) = addr {
                srflx.insert(addr);
            }
        }

        let candidates = serde_json::to_value(&self.local_candidates).map_err(|_| 0u16)?;
        self.send_ws(&HostOutFrame::Answer {
            client_id,
            sdp: answer.to_sdp_string(),
            candidates,
            extra: None,
        })
        .map_err(|_| 0u16)?;

        self.send_ws(&HostOutFrame::PeerLeft { client_id })
            .map_err(|_| 0u16)?;
        self.peers.insert(
            client_id,
            Peer {
                rtc,
                channels,
                fingerprint,
                srflx,
                connected: false,
                ready: false,
                outbox: Default::default(),
                closing: None,
                last_rx: now,
                next_timeout: now,
            },
        );

        Ok(())
    }

    fn receive_udp(&mut self) -> Result<(), NetError> {
        let mut buffer = [0u8; 2048];
        loop {
            let (len, source) = match self.socket.recv_from(&mut buffer) {
                Ok(value) => value,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock
                            | std::io::ErrorKind::TimedOut
                            | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    break;
                }
                Err(error) => return Err(NetError::Io(error)),
            };
            let destination = self.socket.local_addr()?;
            let now = Instant::now();
            let mut owner = None;
            for (id, peer) in &self.peers {
                if let Ok(receive) =
                    Receive::new(Protocol::Udp, source, destination, &buffer[..len])
                {
                    if peer.rtc.accepts(&Input::Receive(now, receive)) {
                        owner = Some(*id);
                        break;
                    }
                }
            }
            if let Some(id) = owner {
                if let Some(peer) = self.peers.get_mut(&id) {
                    if let Ok(receive) =
                        Receive::new(Protocol::Udp, source, destination, &buffer[..len])
                    {
                        if peer.rtc.handle_input(Input::Receive(now, receive)).is_err() {
                            peer.closing.get_or_insert(now);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn poll_peers(&mut self, events: &mut Vec<HostEvent>) -> Result<(), NetError> {
        let ids: Vec<u32> = self.peers.keys().copied().collect();
        let mut closed = Vec::new();
        let mut occupied = self
            .peers
            .values()
            .filter(|p| p.connected && p.closing.is_none())
            .count();
        for id in ids {
            let Some(peer) = self.peers.get_mut(&id) else {
                continue;
            };
            if peer.outbox.flush(&mut peer.rtc, &peer.channels).is_err() {
                closed.push(id);
                continue;
            }
            loop {
                let Ok(output) = peer.rtc.poll_output() else {
                    closed.push(id);
                    break;
                };
                match output {
                    Output::Timeout(timeout) => {
                        peer.next_timeout = timeout;
                        break;
                    }
                    Output::Transmit(transmit) => {
                        let _ = self
                            .socket
                            .send_to(&transmit.contents, transmit.destination);
                    }
                    Output::Event(event) => match event {
                        Event::ChannelOpen(channel, _label) => {
                            if let Some(index) = peer.channels.iter().position(|c| *c == channel) {
                                if index == 0 && !peer.connected && peer.closing.is_none() {

                                    if occupied >= self.max_peers {
                                        peer.closing = Some(Instant::now());
                                        continue;
                                    }
                                    occupied += 1;
                                    peer.last_rx = Instant::now();
                                    peer.connected = true;
                                    events.push(HostEvent::PeerConnected(id));
                                }
                            }
                        }
                        Event::ChannelData(data) => {

                            if peer.connected
                                && peer.closing.is_none()
                                && peer.channels.contains(&data.id)
                            {
                                peer.last_rx = Instant::now();
                                if let Ok(message) = decode_client_message(&data.data) {
                                    peer.ready |= matches!(message, ClientMessage::Ping { .. });
                                    events.push(HostEvent::PeerMessage {
                                        client_id: id,
                                        message,
                                    });
                                }
                            }
                        }
                        Event::ChannelClose(_) | Event::Closed => {
                            closed.push(id);
                        }
                        _ => {}
                    },
                }
            }
            let now = Instant::now();
            if let Some(at) = peer.closing {
                let buffered = peer.channels.into_iter().any(|c| {
                    peer.rtc
                        .channel(c)
                        .is_some_and(|mut ch| ch.buffered_amount() != 0)
                });
                if (!buffered && peer.outbox.is_empty())
                    || now.duration_since(at) >= Duration::from_millis(500)
                {
                    closed.push(id);
                }
            } else {
                let limit = if !peer.connected {
                    CONNECT_TIMEOUT
                } else if !peer.ready {
                    LOAD_TIMEOUT
                } else {
                    PEER_TIMEOUT
                };
                if now.duration_since(peer.last_rx) >= limit {
                    closed.push(id);
                }
            }
            if now >= peer.next_timeout {
                if peer.rtc.handle_input(Input::Timeout(now)).is_err() {
                    closed.push(id);
                }
            }
        }
        for id in closed {
            if let Some(mut peer) = self.peers.remove(&id) {
                transport::close_rtc(&mut peer.rtc, &self.socket);
                events.push(HostEvent::PeerClosed(id));
            }
        }
        Ok(())
    }

    pub fn close(mut self) {
        self.closed = true;
        let at = Instant::now();
        for peer in self.peers.values_mut() {
            peer.closing.get_or_insert(at);
        }
        while !self.peers.is_empty() && at.elapsed() < Duration::from_millis(500) {
            if self.receive_udp().is_err() || self.poll_peers(&mut Vec::new()).is_err() {
                break;
            }
            if !self.peers.is_empty() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        for (_, mut peer) in self.peers.drain() {
            transport::close_rtc(&mut peer.rtc, &self.socket);
        }

    }
}

fn server_reflexive_addr(candidate: &Candidate) -> Option<IpAddr> {
    if matches!(candidate.kind(), str0m::CandidateKind::ServerReflexive) {
        Some(candidate.addr().ip())
    } else {
        None
    }
}

fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn host_offer_extra(version: u16, password: Option<&str>) -> Vec<u8> {
    let mut writer = Writer::new(false);
    writer.u16(version);
    writer.nullable_string(password);
    writer.into_bytes()
}

