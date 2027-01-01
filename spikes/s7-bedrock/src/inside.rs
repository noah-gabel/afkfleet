//! What a run inside the rig's own containers needs (compose.stay.yaml): the server's console over the
//! rig's network, since there's no Docker in there, and files that outlive whoever started the run.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

const AUTH: i32 = 3;
const COMMAND: i32 = 2;

/// One connection to the server's console. A line that breaks is opened anew.
pub struct Console(tokio::sync::Mutex<Option<TcpStream>>);

/// Whether the run is inside: `S7_RCON` names the console, and the file next to it has its password.
fn way() -> Option<&'static (String, PathBuf)> {
    static WAY: OnceLock<Option<(String, PathBuf)>> = OnceLock::new();
    WAY.get_or_init(|| Some((std::env::var("S7_RCON").ok()?, std::env::var_os("S7_RCON_PASSWORD")?.into()))).as_ref()
}

/// The console for whatever isn't busy with one of its own; none outside.
pub fn console() -> Option<&'static Console> {
    static ONE: Console = Console::new();
    way().map(|_| &ONE)
}

impl Console {
    pub const fn new() -> Self {
        Self(tokio::sync::Mutex::const_new(None))
    }

    pub async fn run(&self, command: &str) -> String {
        if way().is_none() {
            return super::docker(&["exec", super::paper(), "rcon", command]).await; // a run from outside
        }
        let mut line = self.0.lock().await;
        let mut why = String::new();
        for _ in 0..2 {
            match tokio::time::timeout(Duration::from_secs(20), ask(&mut line, command)).await {
                Ok(Ok(answer)) => return answer.trim().to_owned(),
                Ok(Err(error)) => why = error.to_string(),
                Err(_) => why = "no answer within 20 s".into(),
            }
            *line = None;
        }
        format!("the console failed: {why}")
    }
}

async fn ask(line: &mut Option<TcpStream>, command: &str) -> std::io::Result<String> {
    let (address, password) = way().ok_or_else(|| std::io::Error::other("no console here"))?;
    if line.is_none() {
        let mut stream = TcpStream::connect(address).await?;
        let password = std::fs::read_to_string(password)?;
        let password = password.trim().trim_start_matches("rcon.password=");
        if exchange(&mut stream, AUTH, password).await?.0 != 1 {
            return Err(std::io::Error::other("the console refused the password"));
        }
        *line = Some(stream);
    }
    let Some(stream) = line.as_mut() else { return Err(std::io::Error::other("no line")) };
    Ok(exchange(stream, COMMAND, command).await?.1)
}

async fn exchange(stream: &mut TcpStream, kind: i32, body: &str) -> std::io::Result<(i32, String)> {
    let mut packet = Vec::new();
    for number in [10 + body.len() as i32, 1, kind] {
        packet.extend(number.to_le_bytes());
    }
    packet.extend(body.as_bytes());
    packet.extend([0, 0]);
    stream.write_all(&packet).await?;
    let length = stream.read_i32_le().await?;
    if !(10..=1 << 20).contains(&length) {
        return Err(std::io::Error::other(format!("a packet of {length} bytes")));
    }
    let mut rest = vec![0; length as usize];
    stream.read_exact(&mut rest).await?;
    let id = i32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
    Ok((id, String::from_utf8_lossy(&rest[8..rest.len() - 2]).into_owned()))
}

/// The run's folder.
pub fn folder() -> PathBuf {
    super::out().into()
}

/// One line behind the others in a file of the run's, and on the screen.
pub fn note(file: &str, line: &str) {
    let line = format!("{} {line}", chrono::Utc::now().format("%H:%M:%S"));
    println!("{file}: {line}");
    let written = std::fs::OpenOptions::new().create(true).append(true).open(folder().join(file)).and_then(|mut to| writeln!(to, "{line}"));
    if let Err(error) = written {
        println!("{file} couldn't be written: {error}");
    }
}
