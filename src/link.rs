mod direct;
// Native Messaging conveys the private URL and all controls. A second local
// channel carries packed video planes, never executable commands or file paths.
use std::{
    io::{self, Read},
    net::TcpListener,
    os::unix::net::UnixDatagram,
    sync::mpsc,
    thread,
    time::Duration,
};
use tungstenite::{
    accept_hdr_with_config,
    handshake::server::{Request, Response},
    protocol::WebSocketConfig,
    Bytes, Message,
};

pub struct Link {
    pub wake: UnixDatagram,
    pub url: Option<String>,
    frames: mpsc::Receiver<Bytes>,
}
impl Link {
    pub fn open() -> Self {
        let (wake, notify) = UnixDatagram::pair().unwrap();
        let (tx, frames) = mpsc::sync_channel(1);
        let url = Self::listen(tx, notify).ok();
        Self { wake, url, frames }
    }
    pub fn pop(&self) -> Option<Bytes> {
        self.wake.recv(&mut [0]).ok()?;
        self.frames.try_recv().ok()
    }
    fn listen(tx: mpsc::SyncSender<Bytes>, notify: UnixDatagram) -> io::Result<String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let mut secret = [0; 24];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut secret)?;
        let path = format!(
            "/{}",
            secret
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        let url = format!("ws://{}{}", listener.local_addr()?, path);
        thread::spawn(move || {
            while let Ok((stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = stream.set_nodelay(true);
                let config = WebSocketConfig::default()
                    .max_message_size(Some(direct::MAX))
                    .max_frame_size(Some(direct::MAX));
                #[allow(clippy::result_large_err)]
                let auth = |req: &Request, resp: Response| {
                    if req.uri().path() == path {
                        Ok(resp)
                    } else {
                        Err(tungstenite::http::Response::builder()
                            .status(403)
                            .body(None)
                            .unwrap())
                    }
                };
                let Ok(mut ws) = accept_hdr_with_config(stream, auth, Some(config)) else {
                    continue;
                };
                drop(listener);
                let _ = ws.get_ref().set_read_timeout(None);
                if std::env::var("PIP2PIP_RECEIVER").as_deref() != Ok("standard") {
                    direct::receive(&mut ws, |data| {
                        tx.send(data).is_ok() && notify.send(&[1]).is_ok()
                    });
                    break;
                }
                while let Ok(msg) = ws.read() {
                    if let Message::Binary(data) = msg {
                        if tx.send(data).is_err() || notify.send(&[1]).is_err() {
                            break;
                        }
                    }
                }
                break;
            }
        });
        Ok(url)
    }
}
