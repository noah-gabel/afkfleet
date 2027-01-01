//! A relay between a bot and its server that can hand on the server's packets one at a time, as
//! a slow or busy way between them does: [`Relay`].
//!
//! What a server says in one go reaches a bot on the same machine in one go, so on a direct
//! connection a test would never see a bot that knows half of it.

use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use fleet_core::value::ServerAddress;

/// How long the next packet waits when they come one at a time: one tick.
const APART: Duration = Duration::from_millis(50);

/// Listens on 127.0.0.1 until the test's process ends.
pub(crate) struct Relay {
    address: ServerAddress,
    one_at_a_time: Arc<AtomicBool>,
}

impl Relay {
    pub(crate) fn to(server: &ServerAddress) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap().to_string().parse().unwrap();
        let one_at_a_time = Arc::<AtomicBool>::default();
        let (server, slow) = (server.to_string(), Arc::clone(&one_at_a_time));
        thread::spawn(move || {
            for bot in listener.incoming() {
                let (bot, server) = (bot.unwrap(), TcpStream::connect(&server).unwrap());
                let (from_bot, to_server) = (bot.try_clone().unwrap(), server.try_clone().unwrap());
                let slow = Arc::clone(&slow);
                // Either end's hang-up is passed on, and ends its thread.
                thread::spawn(move || {
                    let _ = io::copy(&mut &from_bot, &mut &to_server);
                    let _ = to_server.shutdown(Shutdown::Both);
                });
                thread::spawn(move || {
                    let _ = packets(&server, &bot, &slow);
                    let _ = bot.shutdown(Shutdown::Both);
                });
            }
        });
        Self {
            address,
            one_at_a_time,
        }
    }

    pub(crate) const fn address(&self) -> &ServerAddress {
        &self.address
    }

    /// Whether every packet of the server's comes alone from now on.
    pub(crate) fn one_at_a_time(&self, on: bool) {
        self.one_at_a_time.store(on, Ordering::Relaxed);
    }
}

/// Hands on packet by packet: each has its length before it, seven bits a byte. An offline-mode
/// server encrypts nothing.
fn packets(server: &TcpStream, mut bot: &TcpStream, slow: &AtomicBool) -> io::Result<()> {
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
        if slow.load(Ordering::Relaxed) {
            thread::sleep(APART);
        }
        bot.write_all(&packet)?;
    }
}
