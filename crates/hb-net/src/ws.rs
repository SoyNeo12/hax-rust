use crate::NetError;
use std::{
    net::TcpStream,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::Duration,
};
use tungstenite::{client::IntoClientRequest, stream::MaybeTlsStream, Message};
pub(crate) enum WsEvent {
    Binary(Vec<u8>),
    Closed(NetError),
}
pub(crate) struct WsTransport {
    tx: Sender<Vec<u8>>,
    pub events: Receiver<WsEvent>,
}
impl WsTransport {
    pub fn connect(url: &str) -> Result<Self, NetError> {
        let mut req = url
            .into_client_request()
            .map_err(|e| NetError::Websocket(e.to_string()))?;
        req.headers_mut().insert(
            "origin",
            tungstenite::http::HeaderValue::from_static("https://www.haxball.com"),
        );
        let (mut ws, _) = tungstenite::connect(req).map_err(|e| match e {
            tungstenite::Error::Http(response) => NetError::SignalHttp(response.status().as_u16()),
            other => NetError::Websocket(other.to_string()),
        })?;
        set_read_timeout(ws.get_mut(), Some(Duration::from_millis(5)));
        let (tx, commands) = mpsc::channel::<Vec<u8>>();
        let (send, events) = mpsc::channel();
        thread::spawn(move || {
            let mut run = || -> Result<(), NetError> {
                loop {
                    loop {
                        match commands.try_recv() {
                            Ok(bytes) => ws
                                .send(Message::Binary(bytes.into()))
                                .map_err(|e| NetError::Websocket(e.to_string()))?,
                            Err(TryRecvError::Empty) => break,
                            Err(TryRecvError::Disconnected) => {
                                let _ = ws.close(None);
                                return Ok(());
                            }
                        }
                    }
                    match ws.read() {
                        Ok(Message::Binary(b)) => {
                            if send.send(WsEvent::Binary(b.to_vec())).is_err() {
                                return Ok(());
                            }
                        }
                        Ok(Message::Close(frame)) => {
                            let _ = ws.flush();
                            if let Some(f) = frame {
                                let code = u16::from(f.code);
                                if (4000..5000).contains(&code) {
                                    return Err(NetError::Rejected(code));
                                }
                                return Err(NetError::Closed(format!(
                                    "signalling {code}: {}",
                                    f.reason
                                )));
                            }
                            return Err(NetError::Closed("signalling socket closed".into()));
                        }
                        Ok(Message::Ping(_)) => {
                            let _ = ws.flush();
                        }
                        Ok(_) => {}
                        Err(tungstenite::Error::Io(e))
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::Interrupted
                                    | std::io::ErrorKind::WouldBlock
                                    | std::io::ErrorKind::TimedOut
                            ) => {}
                        Err(e) => return Err(NetError::Websocket(e.to_string())),
                    }
                }
            };
            if let Err(e) = run() {
                let _ = send.send(WsEvent::Closed(e));
            }
        });
        Ok(Self { tx, events })
    }
    pub fn send(&self, bytes: Vec<u8>) -> Result<(), NetError> {
        self.tx
            .send(bytes)
            .map_err(|_| NetError::Closed("signalling socket closed".into()))
    }
}
fn set_read_timeout(stream: &mut MaybeTlsStream<TcpStream>, timeout: Option<Duration>) {
    if let MaybeTlsStream::Plain(socket) = stream {
        let _ = socket.set_read_timeout(timeout);
    }
    if let MaybeTlsStream::Rustls(stream) = stream {
        let _ = stream.sock.set_read_timeout(timeout);
    }
}
