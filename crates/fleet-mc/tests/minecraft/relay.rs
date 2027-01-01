//! A relay between a bot and its server that can hand on the server's packets late or one at a
//! time, as a slow or busy way between them does: [`Relay`].
//!
//! What a server says in one go reaches a bot on the same machine in one go and at once, so on a
//! direct connection a test would never see a bot that knows half of it, or that still waits for
//! an answer.

use core::sync::atomic::{AtomicU8, Ordering};
use core::time::Duration;
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use fleet_core::value::ServerAddress;

/// How long the next packet waits when they come one at a time: one tick.
const APART: Duration = Duration::from_millis(50);

/// How a relay hands on what the server says. The bot's own words always go on at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Pace {
    AtOnce,
    /// Each packet alone, [`APART`] from the last one.
    OneAtATime,
    /// Nothing for now.
    Not,
}

/// Listens on 127.0.0.1 until the test's process ends.
pub(crate) struct Relay {
    address: ServerAddress,
    pace: Arc<AtomicU8>,
}

impl Relay {
    pub(crate) fn to(server: &ServerAddress) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap().to_string().parse().unwrap();
        let pace = Arc::new(AtomicU8::new(Pace::AtOnce as u8));
        let (server, paced) = (server.to_string(), Arc::clone(&pace));
        thread::spawn(move || {
            for bot in listener.incoming() {
                let (bot, server) = (bot.unwrap(), TcpStream::connect(&server).unwrap());
                let (from_bot, to_server) = (bot.try_clone().unwrap(), server.try_clone().unwrap());
                let pace = Arc::clone(&paced);
                // Either end's hang-up is passed on, and ends its thread.
                thread::spawn(move || {
                    let _ = io::copy(&mut &from_bot, &mut &to_server);
                    let _ = to_server.shutdown(Shutdown::Both);
                });
                thread::spawn(move || {
                    let _ = packets(&server, &bot, &pace);
                    let _ = bot.shutdown(Shutdown::Both);
                });
            }
        });
        Self { address, pace }
    }

    pub(crate) const fn address(&self) -> &ServerAddress {
        &self.address
    }

    pub(crate) fn hands_on(&self, pace: Pace) {
        self.pace.store(pace as u8, Ordering::Relaxed);
    }
}

/// Hands on packet by packet: each has its length before it, seven bits a byte. An offline-mode
/// server encrypts nothing.
fn packets(server: &TcpStream, mut bot: &TcpStream, pace: &AtomicU8) -> io::Result<()> {
    bot.set_nodelay(true)?;
    let mut server = BufReader::new(server);
    loop {
        let (mut packet, mut length, mut byte) = (Vec::new(), 0, [0x80]);
        while byte[0] & 0x80 != 0 {
            server.read_exact(&mut byte)?;
            length |= u64::from(byte[0] & 0x7f) << (7 * packet.len());
            packet.push(byte[0]);
        }
        server.by_ref().take(length).read_to_end(&mut packet)?;
        if pace.load(Ordering::Relaxed) != Pace::AtOnce as u8 {
            thread::sleep(APART);
        }
        while pace.load(Ordering::Relaxed) == Pace::Not as u8 {
            thread::sleep(APART);
        }
        bot.write_all(&packet)?;
    }
}
