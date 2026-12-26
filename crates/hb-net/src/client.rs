use std::collections::VecDeque;
use std::net::UdpSocket;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::{Duration, Instant};

use crate::{
    transport::{self, Outbox},
    ws::{WsEvent, WsTransport},
};
use hb_proto::{
    decode_host_message, decode_signal, encode_client_message, encode_signal, ClientMessage,
    FrameRecord, HaxballApi, HostMessage, LiveEvent, SignalFrame, Writer,
};
use str0m::change::SdpAnswer;
use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc};

const SIGNAL_URL: &str = "wss://p2p.haxball.com/client";
const SIGNAL_ATTEMPTS: u8 = 3;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const LOAD_TIMEOUT: Duration = Duration::from_secs(45);
const PEER_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub struct JoinOptions {
    pub room_id: String,
    pub player_name: String,
    pub avatar: Option<String>,
    pub password: Option<String>,

    pub country: String,

    pub recaptcha: String,

    pub auth_key: Option<crate::auth::PlayerAuthIdentity>,

    pub answer_timeout: Duration,
}

impl JoinOptions {
    pub fn new(room_id: impl Into<String>) -> Self {
        Self {
            room_id: room_id.into(),
            player_name: "Panda".into(),
            avatar: None,
            password: None,
            country: "es".into(),
            recaptcha: String::new(),
            auth_key: None,
            answer_timeout: Duration::from_secs(30),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CaptchaChallenge {
    pub sitekey: String,
    pub cf_sitekey: Option<String>,
}

#[derive(Debug)]
pub enum NetError {
    Proto(hb_proto::ProtoError),
    Io(std::io::Error),
    Websocket(String),

    SignalHttp(u16),
    GatewayUnavailable(u16),
    Rtc(String),
    Authentication(String),
    CaptchaRequired(CaptchaChallenge),
    Rejected(u16),
    Timeout(&'static str),
    Closed(String),
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Proto(e) => write!(f, "protocol error: {e}"),
            Self::Io(e) => write!(f, "network error: {e}"),
            Self::SignalHttp(code) => write!(f,"Signalling service returned HTTP {code}."),
            Self::GatewayUnavailable(code) => write!(f,"El servidor de conexión sigue sin responder (HTTP {code}, 3 intentos). Intenta entrar de nuevo en unos momentos."),
            Self::Websocket(e) => write!(f, "websocket error: {e}"),
            Self::Rtc(e) => write!(f, "webrtc error: {e}"),
            Self::Authentication(e) => write!(f, "HaxBall authentication failed: {e}"),
            Self::CaptchaRequired(challenge) => {
                let sitekey = if !challenge.sitekey.is_empty() {
                    challenge.sitekey.as_str()
                } else {
                    challenge.cf_sitekey.as_deref().unwrap_or("")
                };
                write!(f, "the room requires a captcha token (sitekey {sitekey})")
            }
            Self::Rejected(code) => match code {
                4001 => f.write_str("The room was closed."),
                4100 => f.write_str("The room is full."),
                4101 => f.write_str("Wrong password."),
                4102 => f.write_str("You are banned from this room."),
                4103 => f.write_str("Incompatible game version."),
                _ => write!(f, "Connection closed ({code})"),
            },
            Self::Timeout(what) => write!(f, "timed out waiting for {what}"),
            Self::Closed(reason) => write!(f, "connection closed: {reason}"),
        }
    }
}

impl std::error::Error for NetError {}

impl From<hb_proto::ProtoError> for NetError {
    fn from(value: hb_proto::ProtoError) -> Self {
        Self::Proto(value)
    }
}

impl From<std::io::Error> for NetError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<str0m::RtcError> for NetError {
    fn from(value: str0m::RtcError) -> Self {
        Self::Rtc(value.to_string())
    }
}

#[derive(Clone, Debug)]
pub enum NetEvent {

    SignallingRetry {
        status: u16,
        attempt: u8,
    },

    Connected,

    ChannelOpen(u8),

    FullState(hb_proto::FullState),

    Frame(FrameRecord),
    Clock {
        frame: u32,
        count: u32,
    },
    Estimate {
        frame: f64,
        at: Instant,
        rtt_ms: u32,
    },

    PingSample(Option<u32>),
    LocalPrediction(FrameRecord),

    Event(LiveEvent),

    KickBan {
        banned: bool,
        reason: String,
        by: Option<String>,
    },

    Closed(String),
}

fn accept_auth_data(
    identity: Option<&crate::auth::PlayerAuthIdentity>,
    challenge: Option<&[u8]>,
) -> Result<Option<Vec<u8>>, crate::auth::PlayerAuthError> {
    match (identity, challenge) {
        (Some(identity), Some(challenge)) => identity.sign_challenge(challenge).map(Some),
        _ => Ok(None),
    }
}

fn settle_ping_samples(
    pending: &mut VecDeque<f64>,
    received: f64,
    rtt_ms: f64,
) -> Vec<Option<u32>> {
    if !received.is_finite() || !rtt_ms.is_finite() || rtt_ms < 0.0 {
        return Vec::new();
    }
    let Some(index) = pending.iter().position(|sent| *sent == received) else {
        return Vec::new();
    };
    pending.remove(index);
    vec![Some(rtt_ms.round().min(u32::MAX as f64) as u32)]
}

const LOST_PING_AFTER_MS: f64 = 3_000.0;

fn expire_ping_samples(pending: &mut VecDeque<f64>, now_ms: f64) -> Vec<Option<u32>> {
    if !now_ms.is_finite() {
        return Vec::new();
    }
    let mut samples = Vec::new();
    while pending
        .front()
        .is_some_and(|sent| now_ms - *sent >= LOST_PING_AFTER_MS)
    {
        pending.pop_front();
        samples.push(None);
    }
    samples
}

pub struct NetClient {
    rtc: Rtc,
    socket: UdpSocket,
    ws: Option<WsTransport>,
    outbox: Outbox,
    last_rx: Instant,
    channels: [ChannelId; 3],
    next_timeout: Instant,

    started: Instant,
    accept_sent: bool,
    connected: bool,
    closed: bool,
    channel_closing: Option<Instant>,
    last_ping: Instant,

    pending_pings: VecDeque<f64>,
    pending_offer: Option<str0m::change::SdpPendingOffer>,

    player_name: String,
    avatar: Option<String>,
    rtt: hb_proto::timeline::PingSamples,
    offset: hb_proto::timeline::PingSamples,
    before_state: Vec<FrameRecord>,

    country: String,

    auth_key: Option<crate::auth::PlayerAuthIdentity>,

    next_action_id: u32,

    pub local_id: Option<u16>,
}

fn admit<T>(
    answer: &str,
    mut connect: impl FnMut(Option<&str>) -> Result<T, NetError>,
    request: impl FnOnce(&str) -> Result<hb_proto::ClientToken, NetError>,
) -> Result<T, NetError> {
    if answer.is_empty() {
        match connect(None) {
            Err(NetError::Rejected(4004)) => {}
            other => return other,
        }
    }
    let token = request(answer)?;
    match token.action.as_str() {
        "recaptcha" => Err(NetError::CaptchaRequired(CaptchaChallenge {
            sitekey: token.sitekey.unwrap_or_default(),
            cf_sitekey: token.cf_sitekey,
        })),
        "connect" => connect(Some(
            token
                .token
                .as_deref()
                .filter(|t| !t.is_empty())
                .ok_or_else(|| {
                    NetError::Websocket("the API did not return a client token".into())
                })?,
        )),
        _ => Err(NetError::Websocket(format!(
            "unexpected client API action: {}",
            token.action
        ))),
    }
}

fn open_signal<T>(
    mut open: impl FnMut() -> Result<T, NetError>,
    mut wait: impl FnMut(u16, u8, Duration) -> bool,
) -> Result<T, NetError> {
    for attempt in 1..=3 {
        match open() {
            Err(NetError::SignalHttp(code @ (502 | 503 | 504))) => {
                if attempt == 3 {
                    return Err(NetError::GatewayUnavailable(code));
                }
                if !wait(
                    code,
                    attempt + 1,
                    Duration::from_millis(400 * u64::from(attempt)),
                ) {
                    return Err(NetError::Closed("join cancelled".into()));
                }
            }
            result => return result,
        }
    }
    unreachable!()
}

impl NetClient {

    pub fn join(options: &JoinOptions) -> Result<Self, NetError> {
        Self::join_with_retry(options, |_, _, delay| {
            thread::sleep(delay);
            true
        })
    }

    pub fn join_with_retry(
        options: &JoinOptions,
        mut wait: impl FnMut(u16, u8, Duration) -> bool,
    ) -> Result<Self, NetError> {
        admit(
            &options.recaptcha,
            |token| {
                let mut url = format!("{SIGNAL_URL}?id={}", urlencode(&options.room_id));
                if let Some(token) = token {
                    url.push_str("&token=");
                    url.push_str(&urlencode(token));
                }
                let mut attempt = 1;
                loop {
                    let (socket, candidates) = transport::udp()?;
                    let result =
                        Self::connect_with_retry(options, &url, socket, candidates, &mut wait);
                    let dropped = match &result {
                        Err(NetError::Closed(reason)) => reason.starts_with("signalling"),
                        Err(NetError::Websocket(_)) => true,
                        _ => false,
                    };
                    if !dropped || token.is_some() || attempt == SIGNAL_ATTEMPTS {
                        return result;
                    }
                    thread::sleep(Duration::from_millis(500 * u64::from(attempt)));
                    attempt += 1;
                }
            },
            |answer| Ok(HaxballApi::new().client_token(&options.room_id, answer)?),
        )
    }

    fn connect_with_retry(
        options: &JoinOptions,
        url: &str,
        socket: UdpSocket,
        candidates: Vec<Candidate>,
        wait: impl FnMut(u16, u8, Duration) -> bool,
    ) -> Result<Self, NetError> {
        let ws = open_signal(|| WsTransport::connect(url), wait)?;
        Self::offer(options, ws, socket, candidates)
    }
    fn offer(
        options: &JoinOptions,
        ws: WsTransport,
        socket: UdpSocket,
        local_candidates: Vec<Candidate>,
    ) -> Result<Self, NetError> {
        let now = Instant::now();
        let mut rtc = Rtc::builder().build(now);
        for c in &local_candidates {
            rtc.add_local_candidate(c.clone());
        }
        let mut sdp = rtc.sdp_api();
        let channels = transport::configs().map(|cfg| sdp.add_channel_with_config(cfg));
        let (offer, pending) = sdp
            .apply()
            .ok_or_else(|| NetError::Rtc("failed to create an SDP offer".into()))?;
        let candidates = serde_json::to_value(&local_candidates)
            .map_err(|e| NetError::Websocket(e.to_string()))?;
        let frame = SignalFrame::Offer {
            sdp: offer.to_sdp_string(),
            candidates,
            extra: crate::host::host_offer_extra(9, options.password.as_deref()),
        };
        let encoded = encode_signal(&frame)?;
        ws.send(encoded)?;
        ws.send(vec![0])?;
        let mut client = Self {
            rtc,
            socket,
            ws: Some(ws),
            outbox: Default::default(),
            last_rx: now,
            channels,
            next_timeout: now,
            started: now,
            accept_sent: false,
            connected: false,
            closed: false,
            channel_closing: None,
            last_ping: now,
            pending_pings: VecDeque::new(),
            pending_offer: Some(pending),
            player_name: options.player_name.clone(),
            avatar: options.avatar.clone(),
            rtt: Default::default(),
            offset: Default::default(),
            before_state: Vec::new(),
            country: options.country.clone(),
            auth_key: options.auth_key.clone(),
            next_action_id: 1,
            local_id: None,
        };

        client.await_answer(options.answer_timeout)?;
        Ok(client)
    }

    fn await_answer(&mut self, timeout: Duration) -> Result<(), NetError> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(NetError::Timeout("the host's SDP answer"));
            }
            match self
                .ws
                .as_ref()
                .expect("waiting for SDP")
                .events
                .recv_timeout(remaining.min(Duration::from_millis(200)))
            {
                Ok(WsEvent::Binary(data)) => match decode_signal(&data) {
                    Ok(SignalFrame::Answer {
                        sdp, candidates, ..
                    }) => {
                        let answer = SdpAnswer::from_sdp_string(&sdp)
                            .map_err(|e| NetError::Rtc(e.to_string()))?;
                        let pending = self
                            .pending_offer
                            .take()
                            .ok_or_else(|| NetError::Rtc("no pending offer".into()))?;
                        self.rtc.sdp_api().accept_answer(pending, answer)?;
                        self.add_candidates(&candidates);
                        self.last_rx = Instant::now();
                        return Ok(());
                    }
                    Ok(SignalFrame::IceCandidate(candidate)) => {
                        self.add_candidate_value(&candidate);
                    }
                    Ok(_) => {}
                    Err(_) => {}
                },
                Ok(WsEvent::Closed(error)) => return Err(error),
                Err(RecvTimeoutError::Timeout) => {

                    self.drain_rtc(Vec::new())?;
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(NetError::Closed("signalling channel closed".into()))
                }
            }
        }
    }

    fn add_candidates(&mut self, value: &serde_json::Value) {
        if let Some(list) = value.as_array() {
            for candidate in list {
                self.add_candidate_value(candidate);
            }
        }
    }

    fn add_candidate_value(&mut self, value: &serde_json::Value) {
        if let Ok(candidate) = serde_json::from_value::<Candidate>(value.clone()) {
            self.rtc.add_remote_candidate(candidate);
        }
    }

    pub fn poll(&mut self, wait: Duration) -> Result<Vec<NetEvent>, NetError> {
        if self.closed {
            return Ok(Vec::new());
        }
        let events = Vec::new();
        let wait = wait.min(Duration::from_millis(20));
        if let Some(ws) = &self.ws {
            match ws.events.recv_timeout(wait) {
                Ok(event) => self.handle_ws(event)?,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.ws = None,
            }
            while let Some(event) = self.ws.as_ref().and_then(|w| w.events.try_recv().ok()) {
                self.handle_ws(event)?;
            }
        } else if !wait.is_zero() {
            thread::sleep(wait.min(self.next_timeout.saturating_duration_since(Instant::now())));
        }
        self.drain_rtc(events)
    }

    fn handle_ws(&mut self, event: WsEvent) -> Result<(), NetError> {
        match event {
            WsEvent::Binary(data) => match decode_signal(&data) {
                Ok(SignalFrame::IceCandidate(candidate)) => {
                    self.add_candidate_value(&candidate);
                }
                _ => {}
            },

            WsEvent::Closed(e @ NetError::Rejected(_)) if !self.connected => return Err(e),
            WsEvent::Closed(_) => self.ws = None,
        }
        Ok(())
    }

    fn poll_rtc_output(&mut self, events: &mut Vec<NetEvent>) -> Result<(), NetError> {
        loop {
            match self.rtc.poll_output()? {
                Output::Timeout(timeout) => {
                    self.next_timeout = timeout;
                    break;
                }
                Output::Transmit(transmit) => {
                    let _ = self
                        .socket
                        .send_to(&transmit.contents, transmit.destination);
                }
                Output::Event(event) => {
                    self.handle_rtc_event(event, events)?;
                    if self.closed {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn drain_rtc(&mut self, mut events: Vec<NetEvent>) -> Result<Vec<NetEvent>, NetError> {
        if let Err(error) = self.pump_rtc(&mut events) {

            if events.is_empty() {
                return Err(error);
            }
            self.closed = true;
            events.push(NetEvent::Closed(error.to_string()));
        }
        Ok(events)
    }

    fn pump_rtc(&mut self, events: &mut Vec<NetEvent>) -> Result<(), NetError> {
        if self.channel_closing.is_none() {
            self.outbox.flush(&mut self.rtc, &self.channels)?;
        }
        self.poll_rtc_output(events)?;

        let mut buffer = [0u8; 2048];
        while !self.closed {
            match self.socket.recv_from(&mut buffer) {
                Ok((len, source)) => {
                    let destination = self.socket.local_addr()?;
                    if let Ok(receive) =
                        Receive::new(Protocol::Udp, source, destination, &buffer[..len])
                    {
                        self.rtc
                            .handle_input(Input::Receive(Instant::now(), receive))?;
                        self.poll_rtc_output(events)?;
                    }
                }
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
            }
        }

        if self.closed {
            return Ok(());
        }
        let now = Instant::now();
        if now >= self.next_timeout {
            self.rtc.handle_input(Input::Timeout(now))?;
            self.poll_rtc_output(events)?;
        }

        if self.closed {
            return Ok(());
        }
        if let Some(at) = self.channel_closing {

            if at.elapsed() >= Duration::from_millis(200) {
                self.closed = true;
                events.push(NetEvent::Closed("The peer closed the connection.".into()));
            }
            return Ok(());
        }
        let elapsed_ms = now.duration_since(self.started).as_secs_f64() * 1000.0;
        events.extend(
            expire_ping_samples(&mut self.pending_pings, elapsed_ms)
                .into_iter()
                .map(NetEvent::PingSample),
        );
        if self.local_id.is_some()
            && now.duration_since(self.last_ping) >= Duration::from_millis(500)
        {
            self.last_ping = now;
            let timestamp = self.started.elapsed().as_secs_f64() * 1000.0;
            let message = ClientMessage::Ping {
                timestamp,
                value: self.rtt.median() as u32,
            };
            self.send_channel(2, &encode_client_message(&message)?)?;
            self.pending_pings.push_back(timestamp);
            if self.pending_pings.len() > 64 {
                self.pending_pings.pop_front();
            }
        }

        let limit = if !self.connected {
            CONNECT_TIMEOUT
        } else if self.local_id.is_none() {
            LOAD_TIMEOUT
        } else {
            PEER_TIMEOUT
        };
        if !self.closed && self.pending_offer.is_none() && self.last_rx.elapsed() >= limit {
            return Err(NetError::Timeout("the peer"));
        }
        Ok(())
    }

    fn handle_rtc_event(
        &mut self,
        event: Event,
        events: &mut Vec<NetEvent>,
    ) -> Result<(), NetError> {
        match event {
            Event::Connected => {
                self.connected = true;
                self.last_rx = Instant::now();
                events.push(NetEvent::Connected);
            }
            Event::ChannelOpen(id, _label) => {
                if let Some(index) = self.channels.iter().position(|c| *c == id) {
                    if index == 0 {
                        self.ws = None;
                    }
                    events.push(NetEvent::ChannelOpen(index as u8));
                }
            }
            Event::ChannelData(data) => {

                if self.channels.contains(&data.id) {
                    self.last_rx = Instant::now();
                    self.handle_game_message(&data.data, events)?;
                }
            }
            Event::ChannelClose(_) if !self.closed => {
                self.channel_closing.get_or_insert_with(Instant::now);
            }
            Event::Closed if !self.closed => {
                self.closed = true;
                events.push(NetEvent::Closed("The peer closed the connection.".into()));
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_game_message(
        &mut self,
        data: &[u8],
        events: &mut Vec<NetEvent>,
    ) -> Result<(), NetError> {
        let message = match decode_host_message(data) {
            Ok(message) => message,
            Err(_) => return Ok(()),
        };
        match message {
            HostMessage::Accept(challenge) => self.send_accept_reply(challenge.as_deref())?,
            HostMessage::FullState(mut state) => {

                for r in self.before_state.drain(..) {
                    if (r.frame > state.frame || r.frame == state.frame && r.delta >= state.lead)
                        && !state
                            .frames
                            .iter()
                            .any(|f| f.frame == r.frame && f.delta == r.delta)
                    {
                        state.frames.push(r);
                    }
                }
                self.local_id = Some(state.local_id);
                events.push(NetEvent::FullState(state));
            }
            HostMessage::Frame(record) if self.local_id.is_none() => {
                if self.before_state.len() < 4096 {
                    self.before_state.push(record)
                } else {
                    self.closed = true;
                    events.push(NetEvent::Closed("Game state timeout".into()));
                }
            }
            HostMessage::Frame(record) => events.push(NetEvent::Frame(record)),
            HostMessage::Event(event) => events.push(NetEvent::Event(event)),
            HostMessage::KickBan { banned, reason, by } => {
                events.push(NetEvent::KickBan { banned, reason, by });
                self.closed = true;
            }
            HostMessage::Ping { frame, tick } => {
                events.push(NetEvent::Clock { frame, count: tick })
            }
            HostMessage::PingData { sent, received } => {
                let at = Instant::now();
                let now = (at - self.started).as_secs_f64() * 1000.;
                let ms = now - received;
                events.extend(
                    settle_ping_samples(&mut self.pending_pings, received, ms)
                        .into_iter()
                        .map(NetEvent::PingSample),
                );
                if ms.is_finite() && ms >= 0. && sent.is_finite() {
                    self.rtt.add(ms);
                    self.offset.add(sent - received * 0.06);
                    events.push(NetEvent::Estimate {
                        at,
                        frame: now * 0.06 + self.offset.median(),
                        rtt_ms: self.rtt.median() as u32,
                    });
                }
            }
        }
        Ok(())
    }

    fn send_accept_reply(&mut self, challenge: Option<&[u8]>) -> Result<(), NetError> {
        if self.accept_sent {
            return Ok(());
        }
        let mut extra = Writer::new(false);
        extra.string(&self.player_name);
        extra.string(&self.country);
        extra.nullable_string(self.avatar.as_deref());
        let data = accept_auth_data(self.auth_key.as_ref(), challenge)
            .map_err(|error| NetError::Authentication(error.to_string()))?;
        let message = ClientMessage::AcceptReply {
            data,
            extra: extra.into_bytes(),
        };
        self.send_channel(0, &encode_client_message(&message)?)?;
        self.accept_sent = true;
        Ok(())
    }

    fn send_channel(&mut self, index: usize, data: &[u8]) -> Result<(), NetError> {
        self.outbox.send(&mut self.rtc, &self.channels, index, data)
    }

    pub fn send_chat(&mut self, text: &str) -> Result<(), NetError> {
        self.send_action(
            0,
            LiveEvent::PlayerChat {
                message: text.into(),
            },
        )
        .map(|_| ())
    }

    pub fn send_action(&mut self, frame: u32, event: LiveEvent) -> Result<u32, NetError> {
        let action_id = self.next_action_id;
        self.send_action_with_id(frame, action_id, event)?;
        Ok(action_id)
    }

    pub fn send_action_with_id(
        &mut self,
        frame: u32,
        action_id: u32,
        event: LiveEvent,
    ) -> Result<(), NetError> {
        let message = ClientMessage::Action {
            frame,
            action_id,
            event,
        };
        self.send_channel(0, &encode_client_message(&message)?)?;
        self.next_action_id = action_id.wrapping_add(1);
        Ok(())
    }

    pub fn send_input(&mut self, frame: u32, input: u32) -> Result<(), NetError> {
        self.send_action(frame, LiveEvent::PlayerInput { input })
            .map(|_| ())
    }

    pub fn close(mut self) {
        self.closed = true;
        transport::close_rtc(&mut self.rtc, &self.socket);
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

