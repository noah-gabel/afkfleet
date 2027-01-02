//! A small server before the real one that answers a bot's live view itself
//! (Plan.md P18.9; ADR-0081) and passes everything else on: the real server
//! has no route for the view yet. fleet-client's tests and the desktop app's
//! bridge tests share it.
//!
//! **Every word it says is the contract's own type** (`fleet_api_types`), so
//! it can't come to differ from what the server will be built to. What it
//! can't show is the server's side: who may watch, how many, and when a view
//! ends. It holds one request a connection: whoever asks again connects anew.

use std::collections::{HashMap, VecDeque};
use std::io::Write as _;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use flate2::Compression;
use flate2::write::ZlibEncoder;
use fleet_api_types::live_view::{
    LIVE_VIEW_TICKET_MAX_SECS, LiveViewAsk, LiveViewClose, LiveViewLacks, LiveViewRefusal,
    LiveViewRequest, LiveViewResponse, LiveViewStatus,
};
use fleet_api_types::{BoundedText, ErrorBody, ErrorCode, ErrorResponse, SecretText};
use fleet_client::ServerUrl;
use futures_util::{SinkExt as _, StreamExt as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, mpsc};
use tokio::task::JoinSet;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role};

/// The front; dropping it ends every connection it carries, a view's own
/// sockets excepted, which are their test's.
pub(crate) struct ViewFront {
    /// Its URL, for the client.
    pub(crate) url: ServerUrl,
    shared: Arc<Shared>,
    sockets: mpsc::Receiver<ViewSocket>,
    _running: JoinSet<()>,
}

/// What the front's connections share.
struct Shared {
    upstream: SocketAddr,
    /// What the next requests for a ticket are answered; a ticket, if
    /// nothing.
    answers: Mutex<VecDeque<Answer>>,
    /// The requests for a ticket, in order.
    asked: Mutex<Vec<AskedFor>>,
    /// The tickets nobody spent yet, with the bot each is for.
    tickets: Mutex<HashMap<String, String>>,
    /// Every ticket and access token it saw.
    secrets: Mutex<Vec<String>>,
    sockets: mpsc::Sender<ViewSocket>,
}

/// An answer to a request for a ticket.
pub(crate) enum Answer {
    /// There's no view, for this reason.
    Refused(LiveViewRefusal),
    /// The server's error.
    Error(u16, ErrorCode),
    /// A ticket, once it's released.
    Held(Arc<Held>),
}

/// A held answer: `arrived` once its request is there, then `release`d.
#[derive(Default)]
pub(crate) struct Held {
    pub(crate) arrived: Notify,
    pub(crate) release: Notify,
}

/// A request for a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AskedFor {
    pub(crate) bot: String,
    pub(crate) take_over: bool,
}

/// One request's head, and what was read behind it.
struct Request {
    head: String,
    /// The head as it came, and everything read after it.
    bytes: Vec<u8>,
}

impl Request {
    /// A header's value.
    fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    /// The bot and the query, if it's for a bot's live view.
    fn view(&self) -> Option<(&str, &str)> {
        let target = self.head.split(' ').nth(1)?;
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let bot = path.strip_prefix("/api/v1/bots/")?.strip_suffix("/view")?;
        Some((bot, query))
    }
}

impl ViewFront {
    /// A front on 127.0.0.1:0 before `upstream`.
    pub(crate) async fn start(upstream: &ServerUrl) -> Self {
        let upstream = upstream
            .as_str()
            .strip_prefix("http://")
            .and_then(|rest| rest.strip_suffix('/'))
            .unwrap()
            .parse()
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = ServerUrl::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let (opened, sockets) = mpsc::channel(8);
        let shared = Arc::new(Shared {
            upstream,
            answers: Mutex::default(),
            asked: Mutex::default(),
            tickets: Mutex::default(),
            secrets: Mutex::default(),
            sockets: opened,
        });
        let accepting = Arc::clone(&shared);
        let mut running = JoinSet::new();
        running.spawn(async move {
            // The connections live in this task's own set, so they end with
            // it, when the front is dropped.
            let mut connections = JoinSet::new();
            // No timeout: the accept waits for the test's client, and the
            // front's drop ends it.
            while let Ok((client, _)) = listener.accept().await {
                connections.spawn(carry(client, Arc::clone(&accepting)));
            }
        });
        Self {
            url,
            shared,
            sockets,
            _running: running,
        }
    }

    /// The next request for a ticket that nothing was said for yet gets
    /// `answer`.
    pub(crate) fn answer(&self, answer: Answer) {
        self.shared.answers.lock().unwrap().push_back(answer);
    }

    /// The requests for a ticket so far.
    pub(crate) fn asked(&self) -> Vec<AskedFor> {
        self.shared.asked.lock().unwrap().clone()
    }

    /// Every ticket and access token it saw.
    pub(crate) fn secrets(&self) -> Vec<String> {
        self.shared.secrets.lock().unwrap().clone()
    }

    /// The next view's socket.
    pub(crate) async fn socket(&mut self) -> ViewSocket {
        self.sockets.recv().await.unwrap()
    }

    /// Whether a view's socket opened that nobody took yet.
    pub(crate) fn has_socket(&self) -> bool {
        !self.sockets.is_empty()
    }
}

/// Carries one connection: its one request, and a socket it opens.
async fn carry(mut client: TcpStream, shared: Arc<Shared>) {
    let Some(request) = request(&mut client).await else {
        return;
    };
    let Some((bot, query)) = request.view() else {
        pass_on(client, &request, shared.upstream).await;
        return;
    };
    let token = request
        .header("authorization")
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default();
    shared.secrets.lock().unwrap().push(token.to_owned());
    if request.head.starts_with("POST ") {
        let (status, body) = ticket(&shared, bot, body(&request)).await;
        reply(&mut client, status, &body).await;
        return;
    }
    let spent = query
        .strip_prefix("ticket=")
        .and_then(|ticket| shared.tickets.lock().unwrap().remove(ticket));
    let key = request.header("sec-websocket-key");
    let (Some(_), Some(key), false) = (spent.filter(|issued| issued == bot), key, token.is_empty())
    else {
        reply(&mut client, 404, &error(ErrorCode::NotFound)).await;
        return;
    };
    let accept = derive_accept_key(key.as_bytes());
    let head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\n\
         sec-websocket-accept: {accept}\r\n\r\n"
    );
    if client.write_all(head.as_bytes()).await.is_ok() {
        let socket = WebSocketStream::from_raw_socket(client, Role::Server, None).await;
        // The test may be over.
        let _ = shared.sockets.send(ViewSocket { socket }).await;
    }
}

/// The first request on `client`, its body included; `None` if it ends
/// before that.
async fn request(client: &mut TcpStream) -> Option<Request> {
    let mut bytes = Vec::new();
    loop {
        if let Some(end) = bytes.windows(4).position(|four| four == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
            let request = Request { head, bytes };
            let length = request
                .header("content-length")
                .map_or(0, |length| length.parse().unwrap());
            if request.bytes.len() >= end + 4 + length {
                return Some(request);
            }
            bytes = request.bytes;
        }
        // No timeout: the client's own bounds end its requests, and the
        // front's drop ends this.
        if client.read_buf(&mut bytes).await.ok()? == 0 {
            return None;
        }
    }
}

/// What came behind the head.
fn body(request: &Request) -> &[u8] {
    &request.bytes[request.head.len() + 4..]
}

/// Passes `request` on, and then whatever either side says. An ordinary
/// request's connection ends with its answer.
async fn pass_on(mut client: TcpStream, request: &Request, upstream: SocketAddr) {
    let Ok(mut server) = TcpStream::connect(upstream).await else {
        return;
    };
    let line = request.head.lines().next().unwrap_or_default();
    let close = if request.header("upgrade").is_none() {
        "connection: close\r\n"
    } else {
        ""
    };
    let sent = async {
        server
            .write_all(format!("{line}\r\n{close}").as_bytes())
            .await?;
        server.write_all(&request.bytes[line.len() + 2..]).await?;
        // The connection ends with either side, or with the front.
        copy_bidirectional(&mut client, &mut server).await
    };
    let _ = sent.await;
}

/// The answer to a request for `bot`'s ticket.
async fn ticket(shared: &Shared, bot: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let request: LiveViewRequest = serde_json::from_slice(body).unwrap();
    let number = {
        let mut asked = shared.asked.lock().unwrap();
        asked.push(AskedFor {
            bot: bot.to_owned(),
            take_over: request.take_over,
        });
        asked.len()
    };
    let answer = shared.answers.lock().unwrap().pop_front();
    let answer = match answer {
        Some(Answer::Refused(why)) => LiveViewResponse::refused(why),
        Some(Answer::Error(status, code)) => return (status, error(code)),
        Some(Answer::Held(held)) => {
            held.arrived.notify_one();
            held.release.notified().await;
            issue(shared, bot, number)
        }
        None => issue(shared, bot, number),
    };
    (200, serde_json::to_vec(&answer).unwrap())
}

/// A new ticket for `bot`, the `number`th.
fn issue(shared: &Shared, bot: &str, number: usize) -> LiveViewResponse {
    let ticket = format!("afk_vt_{number:0>43}");
    shared.secrets.lock().unwrap().push(ticket.clone());
    shared
        .tickets
        .lock()
        .unwrap()
        .insert(ticket.clone(), bot.to_owned());
    LiveViewResponse::ticket(SecretText::new(ticket), LIVE_VIEW_TICKET_MAX_SECS)
}

/// The API's envelope for `code`.
fn error(code: ErrorCode) -> Vec<u8> {
    serde_json::to_vec(&ErrorResponse {
        error: ErrorBody::new(code, BoundedText::new("front"), None),
    })
    .unwrap()
}

async fn reply(client: &mut TcpStream, status: u16, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status} Status\r\ncontent-type: application/json\r\n\
         content-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    // A client that's gone needs no answer.
    let _ = client.write_all(head.as_bytes()).await;
    let _ = client.write_all(body).await;
    let _ = client.shutdown().await;
}

/// The server's end of a view's socket.
pub(crate) struct ViewSocket {
    socket: WebSocketStream<TcpStream>,
}

impl ViewSocket {
    /// Says how the view stands.
    pub(crate) async fn status(&mut self, no_picture: bool) {
        let status = LiveViewStatus {
            no_picture,
            lacks: LiveViewLacks::Nothing.into(),
        };
        let text = serde_json::to_string(&status).unwrap();
        self.socket.send(Message::text(text)).await.unwrap();
    }

    /// Sends `message`, as an agent deflates it. Answers whether the client
    /// was still there.
    pub(crate) async fn message(&mut self, message: &[u8]) -> bool {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(message).unwrap();
        self.frame(encoder.finish().unwrap()).await
    }

    /// Sends a binary frame of `bytes` as they are.
    pub(crate) async fn frame(&mut self, bytes: Vec<u8>) -> bool {
        self.socket
            .send(Message::Binary(bytes.into()))
            .await
            .is_ok()
    }

    /// Closes the socket, and reads the client's answer.
    pub(crate) async fn close(mut self, close: LiveViewClose) {
        let frame = CloseFrame {
            code: CloseCode::from(close.code()),
            reason: "closing".into(),
        };
        let _ = self.socket.send(Message::Close(Some(frame))).await;
        while let Some(Ok(_)) = self.socket.next().await {}
    }

    /// The next ask of the client's; anything else isn't one.
    pub(crate) async fn ask(&mut self) -> Option<LiveViewAsk> {
        match self.socket.next().await {
            Some(Ok(Message::Text(text))) => serde_json::from_str(&text).ok(),
            _ => None,
        }
    }

    /// Reads until the client is gone: the code it closed with, if it said
    /// goodbye.
    pub(crate) async fn gone(mut self) -> Option<u16> {
        let mut code = None;
        while let Some(Ok(message)) = self.socket.next().await {
            if let Message::Close(Some(frame)) = message {
                code = Some(frame.code.into());
            }
        }
        code
    }
}
