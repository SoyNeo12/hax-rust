use hb_net::{CaptchaChallenge, HostEvent, HostOptions, NetError, NetHost};
pub use hb_proto::host::{HostOut, HostSession};
use hb_proto::{encode_host_message, HostMessage};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum HostCommand {
    Send {
        client_id: u32,
        channel: u8,
        data: Vec<u8>,
    },
    SetState(Vec<u8>),
    SetPaused(bool),
    SetPassword(Option<String>),
    ClearBans,
    DropPeer {
        client_id: u32,
        reason: Option<u16>,
    },
    Close,
}

#[derive(Clone, Debug)]
pub enum HostNetEvent {
    Started,
    CaptchaRequired(CaptchaChallenge),
    Failed(String),
    RoomId(String),
    Token(String),
    PeerConnected(u32),
    PeerMessage {
        client_id: u32,
        message: hb_proto::ClientMessage,
    },
    PeerClosed(u32),
    PeerRejected {
        client_id: u32,
        reason: u16,
    },
    Closed(String),
}

pub struct HostLink {
    pub commands: Sender<HostCommand>,
    pub events: Receiver<HostNetEvent>,
}

impl HostLink {

    pub fn start(options: HostOptions) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut host = match NetHost::host(&options) {
                Ok(host) => host,
                Err(NetError::CaptchaRequired(challenge)) => {
                    let _ = event_tx.send(HostNetEvent::CaptchaRequired(challenge));
                    return;
                }
                Err(error) => {
                    let _ = event_tx.send(HostNetEvent::Failed(error.to_string()));
                    return;
                }
            };
            if event_tx.send(HostNetEvent::Started).is_err() {
                host.close();
                return;
            }
            let mut pending = None;
            loop {
                loop {
                    match pending.take().map_or_else(|| command_rx.try_recv(), Ok) {
                        Ok(HostCommand::Send {
                            client_id,
                            channel,
                            data,
                        }) => {
                            if host.send(client_id, channel as usize, &data).is_err() {
                                let _ = host.drop_peer(client_id, None);
                            }
                        }
                        Ok(HostCommand::SetState(state)) => {
                            let _ = host.set_room_state(&state);
                        }
                        Ok(HostCommand::SetPaused(paused)) => {
                            let _ = host.set_paused(paused);
                        }
                        Ok(HostCommand::SetPassword(password)) => {
                            host.set_password(password);
                        }
                        Ok(HostCommand::ClearBans) => {
                            host.clear_bans();
                        }
                        Ok(HostCommand::DropPeer { client_id, reason }) => {
                            let _ = host.drop_peer(client_id, reason);
                        }
                        Ok(HostCommand::Close) | Err(TryRecvError::Disconnected) => {
                            host.close();
                            return;
                        }
                        Err(TryRecvError::Empty) => break,
                    }
                }

                match host.poll(Duration::ZERO) {
                    Ok(events) => {
                        for event in events {
                            let mapped = match event {
                                HostEvent::RoomId(id) => HostNetEvent::RoomId(id),
                                HostEvent::Token(token) => HostNetEvent::Token(token),
                                HostEvent::PeerConnected(id) => HostNetEvent::PeerConnected(id),
                                HostEvent::PeerMessage { client_id, message } => {
                                    HostNetEvent::PeerMessage { client_id, message }
                                }
                                HostEvent::PeerClosed(id) => HostNetEvent::PeerClosed(id),
                                HostEvent::PeerRejected { client_id, reason } => {
                                    HostNetEvent::PeerRejected { client_id, reason }
                                }
                                HostEvent::Closed(reason) => HostNetEvent::Closed(reason),
                            };
                            if event_tx.send(mapped).is_err() {
                                host.close();
                                return;
                            }
                        }
                    }
                    Err(error) => {
                        let _ = event_tx.send(HostNetEvent::Failed(error.to_string()));
                        break;
                    }
                }
                // Sleeps up to 1 ms, but an outgoing message wakes the thread at once.
                match command_rx.recv_timeout(Duration::from_millis(1)) {
                    Ok(command) => pending = Some(command),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            host.close();
        });
        Self {
            commands: command_tx,
            events: event_rx,
        }
    }
}

pub fn accept_challenge() -> Vec<u8> {
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_err() {
        let now = Instant::now();
        bytes.copy_from_slice(&(now.elapsed().as_nanos() as u64).to_be_bytes());
    }
    encode_host_message(&HostMessage::Accept(Some(bytes.to_vec()))).unwrap_or_default()
}

pub fn parse_identity(extra: &[u8]) -> Option<(String, String, Option<String>)> {
    let mut reader = hb_proto::Reader::new(extra, false);
    let name = reader.string().ok()?;
    let country = reader.string().ok()?;
    let avatar = reader.nullable_string().ok()?;
    Some((name, country, avatar))
}
